//! The clipboard as another program of this desktop sees it.
//!
//! What sefy puts there is meant for somebody else, so the tests read it the
//! way somebody else would: through the system's own tools, and not through the
//! library that wrote it.

#![allow(dead_code)]

#[cfg(windows)]
mod system {
    use clipboard_win::{get_clipboard_string, raw, register_format, set_clipboard_string};

    pub fn paste() -> Option<String> {
        get_clipboard_string().ok()
    }

    pub fn copy(text: &str) {
        set_clipboard_string(text).unwrap();
    }

    /// What Win+V and the cloud clipboard read before they keep a copy, and
    /// what clipboard managers read before they watch it.
    pub const MARKS: [&str; 3] =
        ["CanIncludeInClipboardHistory", "CanUploadToCloudClipboard", "ExcludeClipboardContentFromMonitorProcessing"];

    pub fn carries(mark: &str) -> bool {
        raw::is_format_avail(register_format(mark).expect("the format registers").get())
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::{given, told};

    pub fn paste() -> Option<String> {
        told("pbpaste", &[]).filter(|text| !text.is_empty())
    }

    pub fn copy(text: &str) {
        given("pbcopy", &[], text);
    }

    /// What clipboard managers on macOS agreed to read: <http://nspasteboard.org>.
    pub const MARKS: [&str; 1] = ["org.nspasteboard.ConcealedType"];

    pub fn carries(mark: &str) -> bool {
        let script = "ObjC.import('AppKit'); $.NSPasteboard.generalPasteboard.types.js.map(t => t.js).join(' ')";
        told("osascript", &["-l", "JavaScript", "-e", script]).unwrap().split_whitespace().any(|name| name == mark)
    }
}

#[cfg(target_os = "linux")]
mod system {
    use super::{given, told};

    /// Without an X server to fall back to, so that what is tested is Wayland.
    fn wayland() -> bool {
        std::env::var_os("WAYLAND_DISPLAY").is_some()
    }

    pub fn paste() -> Option<String> {
        if wayland() { told("wl-paste", &["--no-newline"]) } else { told("xclip", &["-selection", "clipboard", "-o"]) }
            .filter(|text| !text.is_empty())
    }

    pub fn copy(text: &str) {
        if wayland() {
            given("wl-copy", &[], text);
        } else {
            given("xclip", &["-selection", "clipboard", "-i"], text);
        }
    }

    /// What Klipper reads, and the clipboard managers that followed it.
    pub const MARKS: [&str; 1] = ["x-kde-passwordManagerHint"];

    pub fn carries(mark: &str) -> bool {
        let listed = if wayland() {
            told("wl-paste", &["--list-types"])
        } else {
            told("xclip", &["-selection", "clipboard", "-o", "-t", "TARGETS"])
        };
        listed.unwrap().lines().any(|name| name == mark)
    }
}

// Each of the three that share this uses what it needs of it.
#[allow(unused_imports)]
pub use system::{MARKS, carries, copy, paste};

/// What a tool prints, or nothing when it fails: the way these say that the
/// clipboard is empty.
#[cfg(unix)]
fn told(program: &str, arguments: &[&str]) -> Option<String> {
    let output = std::process::Command::new(program)
        .args(arguments)
        .output()
        .unwrap_or_else(|error| panic!("{program} is needed to look at the clipboard: {error}"));
    output.status.success().then(|| String::from_utf8(output.stdout).unwrap())
}

/// Runs a tool that takes what to copy on its input. On Linux it stays behind
/// to serve the copy, so nothing here waits for its output to end.
#[cfg(unix)]
fn given(program: &str, arguments: &[&str], text: &str) {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let mut child = Command::new(program)
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap_or_else(|error| panic!("{program} is needed to use the clipboard: {error}"));
    child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success());
}

/// Waits for the clipboard to hold `expected`, for as long as a busy machine
/// may take.
pub fn comes_to_hold(expected: Option<&str>) -> bool {
    for _ in 0..100 {
        if paste().as_deref() == expected {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    false
}
