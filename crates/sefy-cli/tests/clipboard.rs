//! `sefy get` and the real clipboard, as the program beside it sees them.
//!
//! Ignored by default, like the core's own: they throw away what a person had
//! copied. CI runs them on every system:
//!
//!     cargo test -p sefy --test clipboard -- --ignored --test-threads=1

#[path = "../../sefy-core/tests/outsider/mod.rs"]
mod outsider;

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const MASTER: &str = "master password";
const SECRET: &str = "not-a-real-secret: correct horse";

struct Fixture {
    directory: tempfile::TempDir,
}

impl Fixture {
    /// A vault holding one login, and the clipboard with nothing on it.
    fn new() -> Self {
        let fixture = Self { directory: tempfile::tempdir().unwrap() };
        fixture.run(&["init"]);
        fixture.run(&["add", "login", "mail", "--login", "ada", "--item-password-env", "SEFY_ITEM_PASSWORD"]);
        outsider::copy("before");
        fixture
    }

    fn sefy(&self, arguments: &[&str]) -> Command {
        let vault: PathBuf = self.directory.path().join("notes.bak");
        let mut command = Command::new(assert_cmd::cargo::cargo_bin("sefy"));
        command
            .env("SEFY_VAULT", vault)
            .env("SEFY_TEST_PASSWORD", MASTER)
            .env("SEFY_ITEM_PASSWORD", SECRET)
            .env("SEFY_AGENT_SOCKET", self.directory.path().join("no-agent"))
            .env_remove("SEFY_AUTO_SYNC")
            .args(["--password-env", "SEFY_TEST_PASSWORD"])
            .args(arguments)
            .stdin(Stdio::null());
        command
    }

    fn run(&self, arguments: &[&str]) {
        assert!(self.sefy(arguments).status().unwrap().success(), "{arguments:?}");
    }

    /// `sefy get`, started and left to hold the secret.
    fn copying(&self, seconds: &str) -> Child {
        let mut command = self.sefy(&["get", "mail", "--clear-after", seconds]);
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        // A group of its own, so that the interrupt below reaches it and not
        // the tests.
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x200;
            command.creation_flags(CREATE_NEW_PROCESS_GROUP);
        }
        command.spawn().unwrap()
    }
}

#[test]
#[ignore = "writes to the system clipboard"]
fn a_copied_password_can_be_pasted_until_its_time_is_up() {
    let fixture = Fixture::new();
    let started = Instant::now();
    let copying = fixture.copying("4");
    assert!(outsider::comes_to_hold(Some(SECRET)), "the password cannot be pasted");

    let output = copying.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(started.elapsed() >= Duration::from_secs(4), "it ended after {:?}", started.elapsed());
    let said = String::from_utf8_lossy(&output.stdout);
    assert!(said.contains("clearing in 4s") && said.contains("clipboard cleared"), "{said}");
    assert!(outsider::comes_to_hold(None), "the password is still there after sefy has ended");
}

/// Having pasted, a person presses Ctrl+C to have the terminal back.
#[test]
#[ignore = "writes to the system clipboard"]
fn an_interrupt_takes_the_password_off_the_clipboard() {
    let fixture = Fixture::new();
    let started = Instant::now();
    let copying = fixture.copying("60");
    assert!(outsider::comes_to_hold(Some(SECRET)));

    interrupt(&copying);
    let output = copying.wait_with_output().unwrap();
    assert!(started.elapsed() < Duration::from_secs(50), "the interrupt was not heard");
    assert_eq!(output.status.code(), Some(130), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(String::from_utf8_lossy(&output.stderr).contains("clipboard cleared"));
    assert!(outsider::comes_to_hold(None), "the password outlived the command");
}

#[cfg(unix)]
fn interrupt(child: &Child) {
    assert!(Command::new("kill").args(["-INT", &child.id().to_string()]).status().unwrap().success());
}

/// Ctrl+Break rather than Ctrl+C: a process started in a group of its own
/// ignores the second, and sefy treats them alike.
#[cfg(windows)]
fn interrupt(child: &Child) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
    }
    const CTRL_BREAK_EVENT: u32 = 1;
    // SAFETY: sends an event to the group the child was started in.
    assert_ne!(unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, child.id()) }, 0, "no console to send it through");
}
