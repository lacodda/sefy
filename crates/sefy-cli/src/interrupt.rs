//! Ctrl+C while a secret is on the clipboard.
//!
//! `sefy get` sits there for the time a copy lasts, and the natural thing to do
//! after pasting is to press Ctrl+C and have the terminal back. Ending there and
//! then would leave the secret on the clipboard for good, with nobody left to
//! take it off. So an interrupt means "I am done with it": the copy is taken
//! back, and then sefy ends.

use anyhow::Result;
use sefy_core::clipboard::Clipboard;
use std::sync::{Mutex, Once, PoisonError};
use zeroize::Zeroizing;

/// What is on the clipboard because of this process, if anything is.
static HELD: Mutex<Option<Zeroizing<String>>> = Mutex::new(None);

/// What a program ended by an interrupt exits with, as a shell reports it.
const INTERRUPTED: i32 = 130;

/// Until the answer is dropped, an interrupt takes `value` off the clipboard on
/// the way out.
pub fn takes_back(value: &str) -> Result<Guard> {
    static LISTENING: Once = Once::new();
    let mut listening = Ok(());
    LISTENING.call_once(|| listening = listen());
    listening?;
    *HELD.lock().unwrap_or_else(PoisonError::into_inner) = Some(Zeroizing::new(value.to_owned()));
    Ok(Guard(()))
}

/// Says that a copy is out; see [`takes_back`].
pub struct Guard(());

impl Drop for Guard {
    fn drop(&mut self) {
        HELD.lock().unwrap_or_else(PoisonError::into_inner).take();
    }
}

/// Takes back what is out, and ends.
fn end() -> ! {
    // Held to the end: the command must not go on to copy the next thing.
    let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(value) = held.take()
        && let Ok(mut clipboard) = Clipboard::open()
        && clipboard.take_back(&value)
    {
        // On a line of its own, below the `^C` a terminal prints.
        eprintln!("\nclipboard cleared");
    }
    std::process::exit(INTERRUPTED);
}

#[cfg(unix)]
fn listen() -> Result<()> {
    Ok(ctrlc::set_handler(|| end())?)
}

/// Windows calls the handler on a thread of its own and, when the console is
/// being closed, ends the process as soon as it returns: so everything is done
/// inside it.
#[cfg(windows)]
fn listen() -> Result<()> {
    type Handler = unsafe extern "system" fn(u32) -> i32;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetConsoleCtrlHandler(handler: Option<Handler>, add: i32) -> i32;
    }
    unsafe extern "system" fn handler(_: u32) -> i32 {
        end()
    }
    // SAFETY: registers a function that lives as long as the program does.
    if unsafe { SetConsoleCtrlHandler(Some(handler), 1) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}
