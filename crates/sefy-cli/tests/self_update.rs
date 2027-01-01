//! `sefy self-update` replaces the program it is run from.
//!
//! The sefy here is the real one, copied to where an installer would have put
//! it; the release it finds is served by this test, and holds stand-ins.

#[path = "../../sefy-core/tests/releases/mod.rs"]
mod releases;

use assert_cmd::Command;
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;
use releases::{NEWER, Stand, run};
use std::path::{Path, PathBuf};

/// A home with sefy installed in it, and nothing else of sefy's anywhere.
struct Home {
    directory: tempfile::TempDir,
}

impl Home {
    fn new() -> Self {
        Self::with_sefy_in("programs")
    }

    fn with_sefy_in(place: &str) -> Self {
        let home = Self { directory: tempfile::tempdir().unwrap() };
        let program = home.directory.path().join(place).join(format!("sefy{}", std::env::consts::EXE_SUFFIX));
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::copy(assert_cmd::cargo::cargo_bin("sefy"), &program).unwrap();
        home
    }

    fn program(&self, place: &str) -> PathBuf {
        self.directory.path().join(place).join(format!("sefy{}", std::env::consts::EXE_SUFFIX))
    }

    fn sefy(&self, place: &str, stand: &Stand) -> Command {
        let mut command = Command::new(self.program(place));
        let home = self.directory.path();
        command
            .arg("self-update")
            .env("SEFY_RELEASES_URL", stand.place())
            .env("SEFY_AGENT_SOCKET", home.join("no-agent"))
            .env("APPDATA", home)
            .env("LOCALAPPDATA", home)
            .env("XDG_DATA_HOME", home)
            .env("HOME", home);
        command
    }
}

fn names_in(directory: &Path) -> Vec<String> {
    let mut names: Vec<_> =
        std::fs::read_dir(directory).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

#[test]
fn it_says_what_is_out_and_asks_before_it_changes_anything() {
    let stand = Stand::new();
    let home = Home::new();
    home.sefy("programs", &stand)
        .arg("--check")
        .assert()
        .success()
        .stdout(contains(format!("sefy {NEWER} is out")).and(contains(format!("/releases/tag/v{NEWER}"))));
    // Without a terminal there is nobody to ask.
    home.sefy("programs", &stand).assert().failure().stderr(contains("--yes"));
    assert!(!run(&home.program("programs"), "--version").contains(NEWER));
}

#[test]
#[cfg_attr(all(target_os = "macos", target_arch = "x86_64"), ignore = "nothing is released for this processor")]
fn it_replaces_the_program_it_is_run_from() {
    let stand = Stand::new();
    let home = Home::new();
    home.sefy("programs", &stand)
        .arg("--yes")
        .assert()
        .success()
        .stdout(contains(format!("updated to sefy {NEWER}")).and(contains("desktop app").not()));
    assert!(run(&home.program("programs"), "--version").contains(NEWER));
}

/// Windows does not let go of a program that is running, so the one that was
/// replaced waits under another name for the next command to clear it away.
#[test]
#[cfg(windows)]
fn what_was_replaced_is_gone_after_the_next_command() {
    let stand = Stand::new();
    let home = Home::new();
    home.sefy("programs", &stand).arg("--yes").assert().success();
    let directory = home.directory.path().join("programs");
    assert_eq!(names_in(&directory), ["sefy.exe", "sefy.exe.old-1"]);

    // The next one of a real release; a stand-in would not know to.
    std::fs::copy(assert_cmd::cargo::cargo_bin("sefy"), home.program("programs")).unwrap();
    Command::new(home.program("programs")).arg("--version").assert().success();
    assert_eq!(names_in(&directory), ["sefy.exe", "sefy.exe.old-1"], "--version only answers");
    Command::new(home.program("programs")).args(["plugin", "list"]).assert().success();
    assert_eq!(names_in(&directory), ["sefy.exe"]);
}

#[test]
fn a_program_npm_put_here_is_left_to_npm() {
    let stand = Stand::new();
    let place = "node_modules/sefy-cli/bin";
    let home = Home::with_sefy_in(place);
    home.sefy(place, &stand)
        .arg("--yes")
        .assert()
        .success()
        .stdout(contains("npm install -g sefy-cli@latest").and(contains("updated").not()));
    assert!(!run(&home.program(place), "--version").contains(NEWER));

    // An early build is in no registry.
    stand.offer_an_alpha("100.0.0-alpha.1");
    home.sefy(place, &stand)
        .args(["--yes", "--channel", "alpha"])
        .assert()
        .success()
        .stdout(contains("SEFY_VERSION").and(contains("v100.0.0-alpha.1")).and(contains("npm install").not()));
    assert_eq!(names_in(&home.directory.path().join(place)).len(), 1);
}
