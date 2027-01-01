//! A newer sefy, from the window.
//!
//! What is looked for, trusted and replaced is `sefy_core::update`, the same as
//! `sefy self-update`. What is the window's own is the end of it: a program that
//! has just been replaced is still running as the old one, so the vault locks,
//! everything only one window can hold is let go of, and the new window opens on
//! the file that was open here.

use crate::session::Session;
use crate::wire::{Bringing, Brings, Failure, FailureKind, Newer};
use sefy_core::update::{self, Channel, Installed, Keeper, Layout, Releases};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

/// The event the page is sent while a release is coming down.
pub const PROGRESS: &str = "update-progress";

/// How long the page is given to say that the window is starting over. A window
/// that vanished at the press of a button would look like one that fell over.
const LAST_WORD: Duration = Duration::from_millis(900);

/// How long a window that has just started leaves the program it replaced alone:
/// the old one is still on its way out, and Windows keeps its file until then.
const SWEPT_AFTER: Duration = Duration::from_secs(10);

/// The update under way, if one is, and what comes after it.
#[derive(Default)]
pub struct Updating {
    busy: AtomicBool,
    /// What the page was last told of, which is the only thing it can ask for.
    offered: Mutex<Option<semver::Version>>,
    next: Mutex<Option<Next>>,
}

/// The window to start when this one has ended.
struct Next {
    program: PathBuf,
    file: Option<PathBuf>,
}

/// Holds [`Updating::busy`] for as long as an update lasts, however it ends.
struct OneUpdate<'a>(&'a AtomicBool);

impl Drop for OneUpdate<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Updating {
    fn begin(&self) -> Result<OneUpdate<'_>, Failure> {
        if self.busy.swap(true, Ordering::SeqCst) {
            return Err(refused("sefy is being updated already"));
        }
        Ok(OneUpdate(&self.busy))
    }

    /// Starts the window that takes over from this one. The last thing this
    /// process does: what both would hold has been let go of by now.
    pub fn hand_over(&self) {
        let Some(next) = self.next.lock().unwrap_or_else(PoisonError::into_inner).take() else { return };
        let _ = Command::new(&next.program)
            .args(next.file)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
    }
}

fn refused(message: &str) -> Failure {
    Failure { kind: FailureKind::Other, message: message.to_owned() }
}

/// What `channel` has that is newer than this, if anything.
pub fn look(updating: &Updating, channel: Channel) -> Result<Option<Newer>, Failure> {
    let current = update::current();
    let releases = Releases::here();
    let newest = releases.newest(channel)?;
    if !update::wanted(&newest, channel, &current) {
        *updating.offered.lock().unwrap_or_else(PoisonError::into_inner) = None;
        return Ok(None);
    }
    let running = running()?;
    let newer = Newer {
        version: newest.to_string(),
        early: Channel::of(&newest) == Channel::Alpha,
        page: releases.page(&newest),
        by_hand: !replaces_itself(&running, &Installed::beside(&running, &Layout::here())),
        // What is new is worth reading and not worth failing over: the page of
        // the release says it too.
        brings: releases
            .changelog(&newest)
            .map(|changelog| update::sections(&changelog).into_iter().map(Brings::from).collect())
            .unwrap_or_default(),
    };
    *updating.offered.lock().unwrap_or_else(PoisonError::into_inner) = Some(newest);
    Ok(Some(newer))
}

/// Brings the version the page was last told of, puts it in this one's place and
/// starts over as it. Until the last step nothing has changed, and a failure
/// leaves the window as it was, with the vault open in it.
pub fn update(app: &AppHandle, opened_on: Option<PathBuf>) -> Result<(), Failure> {
    let updating = app.state::<Updating>();
    let _one = updating.begin()?;
    let version = updating.offered.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let version = version.ok_or_else(|| refused("there is no newer sefy to update to"))?;
    let session = app.state::<Session>();
    nothing_under_way(&session)?;
    // Before the download: the vault can lock by itself while it lasts.
    let file = session.status().map(|status| PathBuf::from(status.path)).ok().or(opened_on);

    let running = running()?;
    let installed = Installed::beside(&running, &Layout::here());
    if !replaces_itself(&running, &installed) {
        return Err(refused("this sefy was not put here by its installer, which is what an update replaces"));
    }
    let window = installed.window().map(Path::to_path_buf).unwrap_or_else(|| running.clone());
    let brought = Releases::here().bring(&version, &installed, |_, bytes| {
        let _ = app.emit_to(crate::quick::MAIN, PROGRESS, Bringing { bytes });
    })?;
    nothing_under_way(&session)?;
    brought.put_in_place()?;

    *updating.next.lock().unwrap_or_else(PoisonError::into_inner) = Some(Next { program: inside(&window), file });
    crate::commands::lock_everything(app);
    // An agent is the program that has just been replaced, holding a password.
    crate::commands::lock_the_agent();
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(LAST_WORD);
        app.exit(0);
    });
    Ok(())
}

/// Lets go of what only one window on the machine can hold, so that the next one
/// gets it: a second launch would be handed to this one, which is leaving, and
/// the quick search keys would be somebody else's.
pub fn let_go(app: &AppHandle) {
    let _ = app.global_shortcut().unregister_all();
    tauri_plugin_single_instance::destroy(app);
}

/// Clears away the window an earlier update moved aside, once it has ended.
pub fn sweep_later() {
    let Ok(running) = std::env::current_exe() else { return };
    let _ = std::thread::Builder::new().name("sweeping".to_owned()).spawn(move || {
        std::thread::sleep(SWEPT_AFTER);
        for part in Installed::beside(&running, &Layout::here()).parts {
            update::sweep(part.path());
        }
    });
}

fn running() -> Result<PathBuf, Failure> {
    std::env::current_exe().map_err(|error| refused(&format!("cannot tell which program this is: {error}")))
}

/// Whether the window is one an update can replace: put here by the installer or
/// unpacked by hand, rather than built from the sources or kept by the system's
/// packages.
fn replaces_itself(running: &Path, installed: &Installed) -> bool {
    installed.window().is_some_and(|window| Keeper::of(window).is_none() && Keeper::of(running).is_none())
}

/// The program to start: on macOS it is inside the application.
fn inside(window: &Path) -> PathBuf {
    if cfg!(target_os = "macos") { window.join("Contents/MacOS/sefy-gui") } else { window.to_path_buf() }
}

fn nothing_under_way(session: &Session) -> Result<(), Failure> {
    match session.under_way() {
        Some(_) => Err(refused("a transfer is under way: update once it has ended")),
        None => Ok(()),
    }
}

impl From<update::Problem> for Failure {
    fn from(problem: update::Problem) -> Self {
        refused(&problem.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_update_at_a_time() {
        let updating = Updating::default();
        let one = updating.begin().unwrap();
        assert!(updating.begin().is_err());
        drop(one);
        assert!(updating.begin().is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn a_window_replaces_itself_unless_a_package_manager_keeps_it() {
        let home = tempfile::tempdir().unwrap();
        let replaced = |directory: &str| {
            let window = home.path().join(directory).join("sefy-gui.exe");
            replaces_itself(&window, &Installed::beside(&window, &Layout::default()))
        };
        assert!(replaced("Programs/sefy"));
        assert!(!replaced("node_modules/sefy-cli"));
    }
}
