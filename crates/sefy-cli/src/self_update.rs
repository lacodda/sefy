//! `sefy self-update`: looking for a newer sefy and putting it in this one's
//! place (`sefy_core::update`).

use crate::cli::{self, SelfUpdateArgs};
use crate::commands::confirm;
use crate::session;
use anyhow::{Context, Result};
use sefy_core::update::{self, Channel, Installed, Keeper, Layout, Part, Releases};
use std::path::PathBuf;

pub fn run(args: &SelfUpdateArgs) -> Result<()> {
    let running = running()?;
    let current = update::current();
    let channel = match args.channel {
        Some(cli::Channel::Stable) => Channel::Stable,
        Some(cli::Channel::Alpha) => Channel::Alpha,
        None => Channel::of(&current),
    };

    let releases = Releases::here();
    let newest = releases.newest(channel)?;
    if !update::wanted(&newest, channel, &current) {
        match channel {
            Channel::Stable => println!("sefy {current} is the latest release"),
            Channel::Alpha => println!("sefy {current} is the latest there is, early builds included"),
        }
        return Ok(());
    }
    if newest > current {
        println!("sefy {newest} is out, and this is {current}");
    } else {
        println!("the latest finished release is {newest}, and this is the early build {current}");
    }
    println!("what it brings: {}", releases.page(&newest));
    if args.check {
        return Ok(());
    }

    if let Some(keeper) = Keeper::of(&running) {
        println!("{}", left_to(keeper, channel, &newest.to_string()));
        return Ok(());
    }

    let installed = Installed::beside(&running, &Layout::here());
    println!("it replaces:");
    for part in &installed.parts {
        // Which transports come with the release is known once it is here.
        if !matches!(part, Part::Transport(_)) {
            println!("  {}", part.path().display());
        }
    }
    if let Some(directory) = installed.transports() {
        println!("  the transports that came with it, in {}", directory.display());
    }
    if !args.yes && !confirm("replace them now? [y/N] ")? {
        println!("nothing was changed");
        return Ok(());
    }

    let mut named = String::new();
    let brought = releases.bring(&newest, &installed, |file, _| {
        if file != named {
            println!("downloading {file}");
            file.clone_into(&mut named);
        }
    })?;
    // An agent is this very program, holding a password, and would go on as the
    // old one for hours.
    let locked = session::lock_everywhere();
    if !locked.is_empty() {
        println!("locked the {}", locked.join(" and the "));
    }
    let left = brought.left.as_ref().map(ToString::to_string);
    brought.put_in_place()?;

    println!("updated to sefy {newest}");
    if let Some(problem) = left {
        eprintln!("warning: the desktop app stays at the version it was: {problem}");
    } else if installed.has_window() {
        println!("a desktop app that is open goes on as it was until you start it again");
    }
    Ok(())
}

/// Clears away the program an earlier update replaced while it was running.
///
/// Only Windows leaves one: it does not let go of a file that is being run.
pub fn clear_the_last_one_away() {
    if cfg!(windows)
        && let Ok(running) = std::env::current_exe()
    {
        update::sweep(&running);
    }
}

/// The file this process was started from. Elsewhere than on Windows it may be a
/// link, and the program is what it leads to.
fn running() -> Result<PathBuf> {
    let path = std::env::current_exe().context("cannot find this program to replace it")?;
    Ok(if cfg!(windows) { path } else { path.canonicalize().unwrap_or(path) })
}

/// How to update a sefy that a package manager put here.
fn left_to(keeper: Keeper, channel: Channel, newest: &str) -> String {
    let whose = match keeper {
        Keeper::Cargo => "cargo put this one here, and keeps its own record of it",
        Keeper::Npm => "npm put this one here, and keeps its own record of it",
        Keeper::System => "this one lies where the system's packages do",
    };
    match keeper.command() {
        Some(command) if channel == Channel::Stable => format!("{whose}\nupdate it with: {command}"),
        // Early builds go to no registry: there they would be what everybody
        // installs.
        _ => format!("{whose}\ninstall the new one beside it with: {}", installer(newest)),
    }
}

/// The line that installs `version` from its release.
fn installer(version: &str) -> String {
    const SCRIPTS: &str = "https://raw.githubusercontent.com/lacodda/sefy/main/tools";
    if cfg!(windows) {
        format!("$env:SEFY_VERSION='v{version}'; irm {SCRIPTS}/install.ps1 | iex")
    } else {
        format!("curl -fsSL {SCRIPTS}/install.sh | SEFY_VERSION=v{version} sh")
    }
}
