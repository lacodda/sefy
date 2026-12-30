//! `sefy wipe`: destroying the vault, once its name is typed back.
//!
//! The one command with no way to say yes in advance. Every other confirmation
//! in sefy has a `--yes` for scripts; this one has none, because a wipe in a
//! script is a wipe that runs again the next time the script does, and the
//! line in a shell history is one key away from being repeated.

use crate::autosync::remote_setting;
use crate::cli::{TRANSPORT_ENV, WipeArgs};
use crate::commands::{self, now, size};
use crate::output;
use crate::session::{self, Master};
use crate::when;
use anyhow::{Context, Result, bail};
use sefy_core::plugin::{Operation, Plugin};
use sefy_core::wipe::{Part, Role};
use sefy_core::{MergeReport, Vault};
use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

/// What typing at the question came to.
#[derive(Debug, PartialEq, Eq)]
enum Answer {
    /// Nothing: the person changed their mind.
    Declined,
    /// The vault's name, exactly.
    Confirmed,
    /// Something else, which is not a yes however close it is.
    Mistyped,
}

/// Reads what was typed against the vault's name.
///
/// Only the name itself goes ahead. Case counts and so does every character:
/// a near miss means the person was not reading what they were destroying.
fn answer(typed: &str, name: &str) -> Answer {
    match typed.trim() {
        "" => Answer::Declined,
        typed if typed == name => Answer::Confirmed,
        _ => Answer::Mistyped,
    }
}

/// The copy at a remote that a wipe is to take with it.
struct Remote {
    plugin: Plugin,
    /// What it is called there.
    name: String,
    /// How large it is, sealed.
    size: u64,
    /// What it holds and the vault here does not.
    only_there: MergeReport,
}

impl Remote {
    /// Finds the remote copy and makes sure of whose it is.
    ///
    /// The bar is the one a wipe holds a file here to (ADR 0009): what says
    /// that a blob is a vault, and this one, is that the password opens it. A
    /// name does not: two vaults pushed as "vault" through one repository are
    /// one file there, and it is whoever pushed last whose copy it holds.
    fn find(vault: &Vault, master: &Master, args: &WipeArgs) -> Result<Self> {
        let last = vault.last_sync()?.map(|stamp| stamp.transport);
        let transport = args.transport.clone().or_else(|| remote_setting(TRANSPORT_ENV)).or(last);
        let plugin = commands::transport(transport.as_deref())?;
        let name = args.name.clone().unwrap_or_else(sefy_core::sync::remote_name);

        for operation in [Operation::Delete, Operation::Pull] {
            if !plugin.supports(operation) {
                let lacking = match operation {
                    Operation::Delete => "delete the copy it holds",
                    _ => "fetch the copy it holds, to see that it is this vault's",
                };
                bail!("{} cannot {lacking}\ndelete {name:?} there by hand", plugin.name());
            }
        }

        let fetched = sefy_core::fetch(&plugin, &name)?;
        let theirs = match fetched.open(master.opener()) {
            Err(sefy_core::Error::WrongPasswordOrNotAVault) => bail!(
                "the copy called {name:?} through {} does not open with this vault's password,\n\
                 so nothing says it is this vault's; if it is, delete it there by hand",
                plugin.name()
            ),
            opened => opened?,
        };
        let only_there = sefy_core::merge::preview(vault, &theirs)?;
        Ok(Self { size: fetched.sealed.len() as u64, plugin, name, only_there })
    }

    /// What will be deleted, and what of it stays.
    fn describe(&self) -> Vec<String> {
        let mut lines = vec![format!(
            "And deletes the remote copy, {:?} through {} ({}).",
            self.name,
            self.plugin.name(),
            size(self.size)
        )];
        if !self.only_there.is_empty() {
            lines.push("It holds what this vault does not:".to_owned());
            lines.extend(commands::preview_lines(&self.only_there, true));
        }
        let deletion = self.plugin.manifest.as_ref().and_then(|manifest| manifest.delete.as_ref());
        if let Some(leaves) = deletion.and_then(|deletion| deletion.leaves.as_deref()) {
            lines.push(format!("What a delete leaves there: {}.", leaves.trim().trim_end_matches('.')));
        }
        lines
    }

    fn delete(&self) -> Result<()> {
        let report = sefy_core::sync::delete(&self.plugin, &self.name)?;
        println!("deleted the remote copy, {:?} through {}", self.name, self.plugin.name());
        if let Some(message) = report.message {
            println!("{message}");
        }
        Ok(())
    }
}

/// Lists everything a wipe would destroy, asks for the vault's name, and
/// destroys it.
pub fn run(path: &Path, args: &WipeArgs, password_env: Option<&str>) -> Result<()> {
    // Before the password: a script cannot answer the question, and should
    // learn so without being asked for a password it has no use for.
    if !std::io::stdin().is_terminal() {
        bail!(
            "wipe asks for the vault's name on a terminal, and input is not one\n\
             there is no --yes: what a wipe destroys does not come back"
        );
    }

    let (vault, master) = session::typed(path, password_env)?;
    let remote = args.remote.then(|| Remote::find(&vault, &master, args)).transpose().context(NOTHING_YET)?;
    // It holds the password too, and a wipe is no moment to keep it.
    drop(master);
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();

    let parts = sefy_core::wipe::parts(vault.path());
    println!("This overwrites with random bytes and deletes, in {}:", directory(path).display());
    print_parts(&parts);
    if let Some(remote) = &remote {
        commands::print_lines(&remote.describe());
    }
    if let Some(stamp) = vault.last_sync()?.filter(|stamp| !reaches(remote.as_ref(), &stamp.transport)) {
        println!(
            "Not touched: the remote copy, last reached through {} {}.",
            stamp.transport,
            when::moment(stamp.at, now())
        );
        if remote.is_none() {
            println!("sefy wipe --remote deletes it too, where the transport can.");
        }
    }
    println!(
        "An SSD, a snapshot, a backup or a synced folder's history can keep\n\
         older blocks of these files out of a wipe's reach: see sefy wipe --help."
    );
    print!("Nothing brings it back. Type the vault's name to wipe it ({name}): ");
    std::io::stdout().flush()?;

    let mut typed = String::new();
    std::io::stdin().read_line(&mut typed)?;
    match answer(&typed, &name) {
        Answer::Declined => {
            println!("nothing was wiped");
            return Ok(());
        }
        Answer::Mistyped => bail!("that is not {name:?}; nothing was wiped"),
        Answer::Confirmed => {}
    }

    // First: whatever happens to the files, a wipe is the wrong moment to leave
    // the password in a process that outlives this one.
    let locked = session::lock_everywhere();
    if !locked.is_empty() {
        println!("locked the {}", locked.join(" and the "));
    }
    // Before the files here: a network that is down is a reason to try again,
    // and there is nothing to try again with once the vault is gone - it is
    // what says whose copy that is.
    if let Some(remote) = &remote
        && let Err(error) = remote.delete()
    {
        bail!(
            "{error:#}\n\
             the remote copy was not deleted, and nothing here was wiped\n\
             to wipe what is here alone: sefy wipe"
        );
    }
    let wiped = vault.wipe();
    for part in &wiped.destroyed {
        println!("wiped  {}", file_name(part));
    }
    for part in &wiped.vanished {
        println!("gone   {} (deleted before the wipe reached it)", file_name(part));
    }
    if let Some(stamp) = wiped.last_sync.as_ref().filter(|stamp| !reaches(remote.as_ref(), &stamp.transport)) {
        println!("the remote copy is not touched: delete it through {}", stamp.transport);
    }

    if wiped.complete() {
        return Ok(());
    }
    for (_, error) in &wiped.failed {
        eprintln!("not wiped: {error}");
    }
    bail!(
        "{} still on disk; once a file can be written, wipe it on its own:\n\
         sefy wipe --vault FILE",
        output::count(wiped.failed.len(), "file")
    )
}

/// Said over a reason not to have started.
const NOTHING_YET: &str = "nothing was wiped";

/// Whether the copy a wipe takes with it is the one behind this transport.
fn reaches(remote: Option<&Remote>, transport: &str) -> bool {
    remote.is_some_and(|remote| remote.plugin.answers_to(transport))
}

/// The directory a vault is in, whole: every file a wipe destroys is there,
/// so it is said once and the files by name.
fn directory(vault: &Path) -> PathBuf {
    let absolute = std::path::absolute(vault).unwrap_or_else(|_| vault.to_path_buf());
    match absolute.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// A part by its name alone, for a listing that has said where.
fn file_name(part: &Part) -> String {
    part.path.file_name().map_or_else(|| part.path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// One line per file: its name, what it is, how large.
fn print_parts(parts: &[Part]) {
    let rows: Vec<(String, String, String)> = parts
        .iter()
        .map(|part| (file_name(part), describe(part.role), part.size.map_or_else(|| "size unknown".to_owned(), size)))
        .collect();
    let path_width = rows.iter().map(|row| row.0.chars().count()).max().unwrap_or(0);
    let role_width = rows.iter().map(|row| row.1.chars().count()).max().unwrap_or(0);
    for (path, role, size) in rows {
        println!("  {path:path_width$}  {role:role_width$}  {size}");
    }
}

/// What a file is to the vault, as the listing says it.
fn describe(role: Role) -> String {
    match role {
        Role::Vault => "the vault".to_owned(),
        Role::Copy(number) => format!("copy {number}"),
        Role::Unfinished => "an unfinished save".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_name_itself_goes_ahead() {
        assert_eq!(answer("notes.bak\n", "notes.bak"), Answer::Confirmed);
        assert_eq!(answer("  notes.bak \r\n", "notes.bak"), Answer::Confirmed);
    }

    #[test]
    fn a_yes_is_not_the_name() {
        for typed in ["y\n", "yes\n", "Y\n", "wipe\n"] {
            assert_eq!(answer(typed, "notes.bak"), Answer::Mistyped, "{typed:?}");
        }
    }

    #[test]
    fn a_near_miss_is_not_the_name() {
        for typed in ["Notes.bak", "notes.ba", "notes.bak.1", "notes"] {
            assert_eq!(answer(typed, "notes.bak"), Answer::Mistyped, "{typed:?}");
        }
    }

    #[test]
    fn nothing_typed_is_a_no() {
        assert_eq!(answer("\n", "notes.bak"), Answer::Declined);
        assert_eq!(answer("", "notes.bak"), Answer::Declined);
    }

    #[test]
    fn a_vault_with_no_name_cannot_be_confirmed_by_typing_nothing() {
        // `--vault ..` has no file name; an empty name must not turn the
        // empty answer, which means no, into the matching one.
        assert_eq!(answer("\n", ""), Answer::Declined);
    }
}
