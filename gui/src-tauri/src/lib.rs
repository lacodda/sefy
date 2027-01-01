//! The desktop app of [sefy](https://github.com/lacodda/sefy): the same vault
//! as the command line, in a window.
//!
//! A thin layer over `sefy-core`. The vault is opened, held and locked in this
//! process; the page in the window draws what it is told and asks for what it
//! needs through [`commands`], whose answers are the [`wire`] types. Nothing
//! the page could do on its own touches the disk.

#![deny(unsafe_code)]

pub mod clip;
pub mod commands;
pub mod pick;
pub mod quick;
pub mod session;
pub mod updating;
pub mod wire;

use sefy_core::agent::{self, Seat};
use std::path::Path;
use tauri::{Emitter, Manager, RunEvent, WindowEvent};

/// Everything freed is overwritten first. This program goes on running after it
/// has locked, for days, and what it held has to be gone by then rather than
/// waiting for something to be allocated over it.
#[global_allocator]
static ALLOCATOR: sefy_core::memory::Wiping = sefy_core::memory::Wiping::new();

/// Says the version and nothing else: what an update asks of a new window before
/// it puts it in the old one's place. Starting is what is being tried, so this
/// comes before anything that would look for a window already open.
pub fn answers_for_itself(mut args: impl Iterator<Item = std::ffi::OsString>) -> Option<String> {
    let only = args.nth(1)?;
    (only == "--version" && args.next().is_none()).then(|| format!("sefy-gui {}", env!("CARGO_PKG_VERSION")))
}

/// Builds and runs the window.
pub fn run() {
    let opening = session::opening(std::env::args_os(), std::env::var_os("SEFY_VAULT"));

    let builder = tauri::Builder::default()
        // First, before anything else registers: a second launch hands its
        // file to this window and exits inside this plugin, without building a
        // window of its own.
        .plugin(tauri_plugin_single_instance::init(|app, args, launched_in| {
            if let Some(file) = session::handed_over(&args, Path::new(&launched_in)) {
                // Another file is someone asking for another vault: the one
                // open here does not stay unlocked behind it. The same file is
                // only someone looking for the window.
                if app.state::<session::Session>().holds_other_than(Path::new(&file)) {
                    commands::lock_everything(app);
                }
                app.state::<session::Handover>().offer(file);
                let _ = app.emit_to(quick::MAIN, session::HANDED_OVER, ());
            }
            quick::bring_forward(app);
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build());
    // Windows has a dialog of its own (`pick`); elsewhere it is the plugin's.
    #[cfg(not(windows))]
    let builder = builder.plugin(tauri_plugin_dialog::init());

    let app = builder
        .manage(session::Session::default())
        .manage(session::Handover::default())
        .manage(clip::Clip::start())
        .manage(updating::Updating::default())
        .manage(opening)
        .setup(|app| {
            let shortcut = quick::register(app.handle());
            app.manage(shortcut);

            // The clock runs whatever happens below: a window that cannot
            // listen for the command line still locks when nobody is using it.
            let keeper = app.state::<session::Session>().keeper();
            let handle = app.handle().clone();
            keeper.when_locked(move || commands::lock_everything(&handle));
            agent::start_ticking(keeper.clone());
            listen(keeper);
            updating::sweep_later();

            // The file can change under the window: the command line writes it
            // through the window's own keys, a sync client replaces it.
            let handle = app.handle().clone();
            std::thread::Builder::new()
                .name("watching the file".to_owned())
                .spawn(move || {
                    loop {
                        std::thread::sleep(session::LOOK_EVERY);
                        match handle.state::<session::Session>().look_again() {
                            session::Seen::Nothing => {}
                            session::Seen::Moved => commands::tell_changed(&handle),
                            session::Seen::Unreadable => {
                                let _ = handle.emit_to(quick::MAIN, session::UNREADABLE, ());
                            }
                        }
                    }
                })
                .expect("the thread that watches the file starts");
            Ok(())
        })
        .on_window_event(|window, event| {
            // The quick search window is a second window, and an application
            // whose last visible window closed would otherwise keep running
            // behind it. Closing the main window is closing sefy.
            if window.label() == quick::MAIN && matches!(event, WindowEvent::Destroyed) {
                window.app_handle().exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::opening,
            commands::take_handover,
            commands::touch,
            commands::choose_file,
            commands::save_file,
            commands::unlock,
            commands::lock,
            commands::status,
            commands::items,
            commands::tags,
            commands::item,
            commands::forms,
            commands::worth,
            commands::add_item,
            commands::edit_item,
            commands::delete_item,
            commands::history,
            commands::restore,
            commands::reveal,
            commands::copy,
            commands::policy,
            commands::set_policy,
            commands::strength,
            commands::change_password,
            commands::wipe_preview,
            commands::wipe,
            commands::transports,
            commands::sync_now,
            commands::push_now,
            commands::last_transfer,
            commands::failed_transfer,
            commands::dismiss_failed_transfer,
            commands::under_way,
            commands::dismiss,
            commands::this_program,
            commands::look_for_update,
            commands::update,
        ])
        .build(tauri::generate_context!())
        .expect("the window could not be started");

    app.run(|app, event| {
        // A window that closes with a secret on the clipboard has no timer
        // left to take it back: on Windows and macOS it would stay there
        // until something else is copied. It is taken back on the way out.
        if let RunEvent::Exit = event {
            app.state::<clip::Clip>().take_back();
            agent::leave(Seat::Window);
            updating::let_go(app);
            app.state::<updating::Updating>().hand_over();
        }
    });
}

/// Answers the command line for as long as the window lives.
///
/// A window that cannot listen works as before: the command line goes on asking
/// for the password, which is all it loses. The place can be taken for a moment
/// by the window this one replaced, so it is asked for again.
fn listen(keeper: std::sync::Arc<agent::Keeper>) {
    if agent::serve(Seat::Window, keeper.clone()).is_ok() {
        return;
    }
    let _ = std::thread::Builder::new().name("waiting for the seat".to_owned()).spawn(move || {
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(500));
            if agent::serve(Seat::Window, keeper.clone()).is_ok() {
                return;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_is_said_only_when_it_is_all_that_is_asked() {
        let asked = |args: &[&str]| answers_for_itself(args.iter().map(std::ffi::OsString::from));
        assert_eq!(asked(&["sefy-gui", "--version"]).unwrap(), format!("sefy-gui {}", env!("CARGO_PKG_VERSION")));
        assert_eq!(asked(&["sefy-gui"]), None);
        assert_eq!(asked(&["sefy-gui", "notes.bak"]), None);
        assert_eq!(asked(&["sefy-gui", "--version", "notes.bak"]), None);
    }
}
