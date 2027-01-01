//! The promise made to plugin authors: version 1 of the protocol is what 0.3.0
//! described, and a transport written then works without a change.
//!
//! `fixtures/plugin_of_0_3.rs.txt` is such a transport, compiled here and run by
//! today's sefy through everything a transport can be asked for. What the
//! published programs of then and now make of each other is checked beside this,
//! by `tools/check-published.sh`.

use assert_cmd::Command;
use predicates::prelude::PredicateBooleanExt;
use predicates::str::contains;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

const MASTER: &str = "master password";

/// The transport of 0.3.0, compiled once for all the tests.
fn transport() -> &'static Path {
    static BUILT: OnceLock<PathBuf> = OnceLock::new();
    BUILT.get_or_init(|| {
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/plugin_of_0_3.rs.txt");
        let output = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("shelf{}", std::env::consts::EXE_SUFFIX));
        let status = std::process::Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .args(["--edition=2024", "--crate-name=shelf"])
            .arg(source)
            .arg("-o")
            .arg(&output)
            .status()
            .expect("rustc must be available: it is what built these tests");
        assert!(status.success(), "the transport of 0.3.0 does not compile");
        output
    })
}

/// A vault with one note, on a machine where the transport of 0.3.0 is the only
/// one installed.
struct Fixture {
    directory: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let fixture = Self { directory: tempfile::tempdir().unwrap() };
        std::fs::create_dir(fixture.plugins()).unwrap();
        // Linked rather than copied: a program just written can be refused
        // with "text file busy" while another test is starting one of its own.
        let plugin = fixture.plugins().join(format!("sefy-plugin-shelf{}", std::env::consts::EXE_SUFFIX));
        if std::fs::hard_link(transport(), &plugin).is_err() {
            std::fs::copy(transport(), &plugin).unwrap();
        }
        fixture.sefy("here").arg("init").assert().success();
        fixture.sefy("here").args(["add", "note", "first", "--text", "one"]).assert().success();
        fixture
    }

    fn plugins(&self) -> PathBuf {
        self.directory.path().join("plugins")
    }

    /// `sefy` on the vault called `vault`, which sees no transport but this one.
    fn sefy(&self, vault: &str) -> Command {
        let nowhere = self.directory.path().join("nowhere");
        let mut command = Command::cargo_bin("sefy").unwrap();
        command
            .env("SEFY_VAULT", self.directory.path().join(vault))
            .env("SEFY_TEST_PASSWORD", MASTER)
            .env("SEFY_AGENT_SOCKET", self.directory.path().join("no-agent"))
            .env("PATH", self.plugins())
            .env("APPDATA", &nowhere)
            .env("XDG_DATA_HOME", &nowhere)
            .env("HOME", &nowhere)
            .env_remove("SEFY_AUTO_SYNC")
            .env_remove("SEFY_TRANSPORT")
            .env_remove("SEFY_REMOTE_NAME")
            .args(["--password-env", "SEFY_TEST_PASSWORD"]);
        command
    }

    /// Makes the transport answer the way the named sentinel stands for.
    fn told_to(&self, sentinel: &str) {
        std::fs::write(self.plugins().join(sentinel), "").unwrap();
    }
}

#[test]
fn it_is_listed_with_what_it_offers() {
    let fixture = Fixture::new();
    fixture
        .sefy("here")
        .args(["plugin", "list"])
        .assert()
        .success()
        .stdout(contains("shelf").and(contains("pull, push")).and(contains("unusable").not()));
    fixture.sefy("here").arg("doctor").assert().stdout(contains("shelf"));
}

#[test]
fn it_carries_a_vault_to_another_machine_and_back() {
    let fixture = Fixture::new();
    // Every shape of a name the request has to carry.
    for name in ["vault", "with space", "a\"quote"].into_iter().filter(|name| !cfg!(windows) || !name.contains('"')) {
        fixture.sefy("here").args(["push", "--name", name]).assert().success().stdout(contains("pushed"));
    }

    std::fs::copy(fixture.directory.path().join("here"), fixture.directory.path().join("there")).unwrap();
    fixture.sefy("there").args(["add", "note", "second", "--text", "two"]).assert().success();
    fixture.sefy("there").args(["sync", "--name", "vault"]).assert().success();

    fixture.sefy("here").args(["pull", "--dry-run", "--name", "vault"]).assert().success().stdout(contains("second"));
    fixture.sefy("here").args(["pull", "--name", "vault"]).assert().success();
    fixture.sefy("here").args(["get", "second", "--stdout"]).assert().success().stdout(contains("two"));
}

#[test]
fn a_change_is_carried_by_itself_when_asked_to_be() {
    let fixture = Fixture::new();
    fixture.sefy("here").arg("push").assert().success();
    fixture.sefy("here").args(["--auto-sync", "on", "add", "note", "later", "--text", "three"]).assert().success();
    std::fs::copy(fixture.plugins().join("vault.kept"), fixture.directory.path().join("kept")).unwrap();
    fixture.sefy("kept").args(["get", "later", "--stdout"]).assert().success().stdout(contains("three"));
}

#[test]
fn its_three_ways_to_answer_mean_what_they_did() {
    let silent = Fixture::new();
    silent.told_to("silent");
    silent.sefy("here").arg("push").assert().success();

    let complains = Fixture::new();
    complains.told_to("complains");
    complains.sefy("here").arg("push").assert().failure().stderr(contains("no room on the shelf"));

    let fails = Fixture::new();
    fails.told_to("fails");
    fails.sefy("here").arg("push").assert().failure().stderr(contains("the shelf is out of reach"));
}

/// Deleting came with 0.24.0, through a field this manifest does not have.
#[test]
fn it_is_not_asked_to_delete() {
    let fixture = Fixture::new();
    fixture.sefy("here").arg("push").assert().success();
    fixture.sefy("here").args(["wipe", "--remote"]).assert().failure();
    assert!(fixture.plugins().join("vault.kept").exists());
}
