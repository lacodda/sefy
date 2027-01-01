//! Command-line interface for sefy.
//!
//! Every command that touches a vault follows the same shape: resolve the file,
//! read the master password, open the vault in memory, act, and — for anything
//! that changed something — seal it back to disk.

// Before the modules, so that what they print goes through these: a macro is in
// scope for whatever is written after it.
#[macro_use]
mod output;

mod agent;
mod audit;
mod autosync;
mod browser;
mod cli;
mod commands;
mod diff;
mod doctor;
mod editor;
mod environment;
mod interrupt;
mod launch;
mod picker;
mod qr;
mod self_update;
mod session;
mod when;
mod wipe;

use anyhow::Result;
use autosync::AutoSync;
use clap::CommandFactory;
use cli::{Cli, Command, PluginAction};
use std::process::ExitCode;

/// What `sefy run` ends with when sefy itself failed before the command
/// started: the vault, the password, a reference. The status `env` uses for
/// its own failures, so it is never mistaken for one the command returned.
const RUN_FAILED: u8 = 125;

/// Everything freed is overwritten first: every password typed, every value
/// read out of a vault, whichever string it was in.
#[global_allocator]
static ALLOCATOR: sefy_core::memory::Wiping = sefy_core::memory::Wiping::new();

fn main() -> ExitCode {
    keep_to_itself();
    // SAFETY: nothing has been started yet, so no other thread is there to be
    // reading the environment this takes the secrets out of.
    let arguments = unsafe { cli::parse() };
    let runs_a_command = matches!(arguments.command, Some(Command::Run(_)));
    match run(arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            // `{error:#}` prints the whole context chain on one line, which is
            // what makes "cannot read X: permission denied" readable.
            eprintln!("error: {error:#}");
            if !runs_a_command {
                return ExitCode::FAILURE;
            }
            match error.downcast_ref::<launch::NotStarted>() {
                Some(not_started) => ExitCode::from(not_started.status()),
                None => ExitCode::from(RUN_FAILED),
            }
        }
    }
}

/// Keeps other processes of the same user out of this one, where the platform
/// has a way to.
///
/// On Linux a process can say that nothing may attach to it or read its memory
/// short of root, whatever the system's own rule about debuggers. It is what
/// ssh-agent does, and it also means no core file with a password in it. What
/// `sefy run` becomes is not held to it: starting a program sets this back.
/// Windows and macOS have nothing a program can ask for that its owner cannot
/// undo.
fn keep_to_itself() {
    #[cfg(target_os = "linux")]
    {
        const PR_SET_DUMPABLE: std::ffi::c_int = 4;
        unsafe extern "C" {
            fn prctl(option: std::ffi::c_int, ...) -> std::ffi::c_int;
        }
        // SAFETY: sets a flag on this process and reads no memory. A failure
        // leaves it as any other process, which the threat model states.
        unsafe {
            prctl(PR_SET_DUMPABLE, 0 as std::ffi::c_ulong);
        }
    }
}

fn run(arguments: Cli) -> Result<()> {
    self_update::clear_the_last_one_away();
    let password_env = arguments.password_env.as_deref();

    // No subcommand: browse the vault. It still needs the file and the
    // password, so it falls through to the block below rather than being
    // handled here with the commands that need neither.
    let Some(command) = arguments.command else {
        let path = session::vault_path(arguments.vault)?;
        let (vault, _) = session::unlock(&path, password_env)?;
        return commands::browse(&vault);
    };

    // None of these needs a vault, so they come before the file is resolved.
    match command {
        Command::Plugin { action } => {
            return match action {
                PluginAction::List { paths } => commands::plugin_list(paths),
            };
        }
        Command::Agent(args) => {
            return agent::run(args, arguments.vault, password_env);
        }
        Command::Lock => return agent::lock(),
        Command::SelfUpdate(args) => return self_update::run(&args),
        // Whether a vault is locked is not a question to answer only for
        // whoever has the password, so it opens the vault itself or not at all.
        Command::Status => {
            let path = session::vault_path(arguments.vault)?;
            return commands::status(&path, password_env);
        }
        Command::Completions { shell } => {
            let mut command = Cli::command();
            let name = command.get_name().to_owned();
            // Into a buffer first: the generator treats a failed write as a bug,
            // and a reader who has gone away is not one.
            let mut script = Vec::new();
            clap_complete::generate(shell, &mut command, name, &mut script);
            print!("{}", String::from_utf8_lossy(&script));
            return Ok(());
        }
        // Only keeping the result needs the vault.
        Command::Gen(args) if args.save.is_none() && args.into.is_none() => {
            return commands::generate(None, args, &mut AutoSync::off());
        }
        Command::Init => {
            let path = session::vault_path(arguments.vault)?;
            return commands::init(&path, password_env);
        }
        // The doctor reports a missing vault or a wrong password as findings,
        // so it resolves both itself rather than failing on them here.
        Command::Doctor(remote) => {
            return doctor::run(arguments.vault, password_env, remote, arguments.auto_sync);
        }
        // A wipe asks its question before the password, and ends with no
        // vault left to sync.
        Command::Wipe(args) => {
            let path = session::vault_path(arguments.vault)?;
            return wipe::run(&path, &args, password_env);
        }
        _ => {}
    }

    let path = session::vault_path(arguments.vault)?;
    // Retiring a password takes knowing it, not having found the vault
    // unlocked.
    let (mut vault, master) = if matches!(command, Command::ChangePassword { .. }) {
        session::typed(&path, password_env)?
    } else {
        session::unlock(&path, password_env)?
    };

    // Comes back only when the command could not be started; it takes the
    // vault with it, and changes nothing that could need syncing.
    let command = match command {
        Command::Run(args) => match commands::run(vault, args)? {},
        other => other,
    };

    // A transfer is a sync already; syncing after it would be a second one.
    let transfers = matches!(command, Command::Push(_) | Command::Pull(_) | Command::Sync(_));
    let mut auto = if transfers { AutoSync::off() } else { AutoSync::new(arguments.auto_sync, &master) };

    let outcome = match command {
        Command::Add { kind } => commands::add(&mut vault, kind),
        Command::Get(args) => commands::get(&vault, args),
        Command::Show { reference } => commands::show(&vault, &reference),
        Command::Ls(args) => commands::ls(&vault, args),
        Command::Find(args) => commands::find(&vault, args),
        Command::Edit(args) => commands::edit(&mut vault, args),
        Command::History(args) => commands::history(&vault, args),
        Command::Restore(args) => commands::restore(&mut vault, args),
        Command::Rm { reference, yes } => commands::rm(&mut vault, &reference, yes),
        Command::Extract { reference, output, force } => commands::extract(&vault, &reference, output, force),
        Command::Tags => commands::tags(&vault),
        Command::Gen(args) => commands::generate(Some(&mut vault), args, &mut auto),
        Command::Open(args) => commands::open(&vault, args),
        Command::Otp(args) => commands::otp(&mut vault, args, &mut auto),
        Command::Fill(args) => commands::fill(&vault, args),
        Command::Audit => audit::run(&vault),
        Command::Settings(args) => commands::settings(&mut vault, args),
        Command::Export { output, format, with_history, i_know_this_writes_plaintext, force } => {
            commands::export(&vault, output, format, with_history, i_know_this_writes_plaintext, force)
        }
        Command::Import { input } => commands::import(&mut vault, input),
        Command::Merge { other, other_password_env, dry_run } => {
            commands::merge(&mut vault, &other, other_password_env.as_deref(), dry_run)
        }
        Command::ChangePassword { new_password_env } => {
            commands::change_password(&mut vault, new_password_env.as_deref())
        }
        Command::Push(args) => commands::push(&mut vault, args),
        Command::Pull(args) => commands::pull(&mut vault, args, &master),
        Command::Sync(args) => commands::sync(&mut vault, args, &master),
        // Handled above: these before the vault is opened, `run` just after.
        // A wipe opens the vault itself, once it knows there is a terminal
        // to ask on.
        Command::Init
        | Command::Plugin { .. }
        | Command::Completions { .. }
        | Command::Doctor(_)
        | Command::Wipe(_)
        | Command::Agent(_)
        | Command::Lock
        | Command::SelfUpdate(_)
        | Command::Status
        | Command::Run(_) => unreachable!(),
    };

    // Whether or not the command went on to fail: a write it made before
    // failing is on disk all the same, and belongs on the remote with the rest.
    auto.catch_up(&mut vault);
    outcome
}
