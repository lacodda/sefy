//! Releases that answer the way GitHub's do, and stand-ins for what is in them.
//!
//! Used by the tests of the core, of the command line and of the window.

#![allow(dead_code, reason = "each test that includes this uses a part of it")]

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};

/// The version on offer.
pub const NEWER: &str = "99.0.0";

/// What of a release does not start here.
#[derive(Clone, Copy, PartialEq)]
pub enum Broken {
    Nothing,
    Program,
    Window,
}

/// The command line's archive for this system.
pub fn program_archive() -> &'static str {
    if cfg!(windows) {
        "sefy-v99.0.0-x86_64-pc-windows-msvc.zip"
    } else if cfg!(target_os = "macos") {
        "sefy-v99.0.0-aarch64-apple-darwin.tar.gz"
    } else {
        "sefy-v99.0.0-x86_64-unknown-linux-musl.tar.gz"
    }
}

/// The window's.
pub fn window_archive() -> &'static str {
    if cfg!(windows) {
        "sefy-gui-v99.0.0-x86_64-pc-windows-msvc.zip"
    } else if cfg!(target_os = "macos") {
        "sefy_99.0.0_aarch64.app.tar.gz"
    } else {
        "sefy_99.0.0_amd64.AppImage"
    }
}

/// Puts a stand-in that says it is `version` at `path`.
///
/// One does for all of them: it answers a command line's question with a
/// version and a transport's with a manifest. Compiled once for every version.
pub fn program(version: &str, path: &Path) {
    let source = r#"
        fn main() {
            let version = env!("STAND_IN_VERSION");
            if version == "broken" {
                eprintln!("it was made for another machine");
                std::process::exit(1);
            }
            match std::env::args().nth(1).as_deref() {
                Some("--version") => println!("sefy {version}"),
                Some("--manifest") => println!("{{\"protocol_version\":1,\"version\":\"{version}\"}}"),
                other => panic!("a stand-in was asked for {other:?}"),
            }
        }
    "#;
    static BUILDING: Mutex<()> = Mutex::new(());
    let one = BUILDING.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let directory = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("stand-ins-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let built = directory.join(format!("{version}{}", std::env::consts::EXE_SUFFIX));
    if !built.exists() {
        let text = directory.join("stand_in.rs");
        std::fs::write(&text, source).unwrap();
        let status = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
            .args(["--edition=2024", "--crate-name=stand_in"])
            .arg(&text)
            .arg("-o")
            .arg(&built)
            .env("STAND_IN_VERSION", version)
            .status()
            .expect("rustc must be available: it is what built these tests");
        assert!(status.success(), "the stand-in does not compile");
    }
    drop(one);
    std::fs::copy(&built, path).unwrap();
}

/// A stand-in for the window: on macOS an application with it inside.
pub fn window(version: &str, path: &Path) {
    let program_in_it = started_as(path);
    std::fs::create_dir_all(program_in_it.parent().unwrap()).unwrap();
    program(version, &program_in_it);
}

/// The program that is started for the window at `path`.
pub fn started_as(path: &Path) -> PathBuf {
    if cfg!(target_os = "macos") { path.join("Contents/MacOS/sefy-gui") } else { path.to_path_buf() }
}

/// What a program says when asked `argument`.
pub fn run(program: &Path, argument: &str) -> String {
    let output = Command::new(program).arg(argument).output().unwrap();
    assert!(output.status.success(), "{}: {output:?}", program.display());
    String::from_utf8(output.stdout).unwrap()
}

/// A server with one release on it.
pub struct Stand {
    address: std::net::SocketAddr,
    files: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
}

impl Stand {
    pub fn new() -> Self {
        Self::of(Broken::Nothing)
    }

    pub fn of(broken: Broken) -> Self {
        let version = |of: Broken| if of == broken { "broken" } else { NEWER };
        let work = tempfile::tempdir().unwrap();
        let inside = work.path().join("sefy-v99.0.0");
        std::fs::create_dir(&inside).unwrap();
        let named = |name: &str| format!("{name}{}", std::env::consts::EXE_SUFFIX);
        program(version(Broken::Program), &inside.join(named("sefy")));
        for transport in ["sefy-plugin-github", "sefy-plugin-sftp"] {
            program(NEWER, &inside.join(named(transport)));
        }

        let window_at = if cfg!(windows) {
            let directory = work.path().join("sefy-gui-v99.0.0");
            std::fs::create_dir(&directory).unwrap();
            directory.join("sefy-gui.exe")
        } else if cfg!(target_os = "macos") {
            work.path().join("sefy.app")
        } else {
            work.path().join(window_archive())
        };
        window(version(Broken::Window), &window_at);

        let program_archive_bytes = pack(work.path(), "sefy-v99.0.0", program_archive());
        let window_bytes = if cfg!(windows) {
            pack(work.path(), "sefy-gui-v99.0.0", window_archive())
        } else if cfg!(target_os = "macos") {
            pack(work.path(), "sefy.app", window_archive())
        } else {
            std::fs::read(&window_at).unwrap()
        };

        let sums = format!(
            "{}  {}\n{}  {}\n",
            hex(&program_archive_bytes),
            program_archive(),
            hex(&window_bytes),
            window_archive()
        );
        let mut files = BTreeMap::new();
        files.insert(format!("/releases/download/v{NEWER}/{}", program_archive()), program_archive_bytes);
        files.insert(format!("/releases/download/v{NEWER}/{}", window_archive()), window_bytes);
        files.insert(format!("/releases/download/v{NEWER}/SHA256SUMS"), sums.into_bytes());
        files.insert(
            format!("/raw/v{NEWER}/CHANGELOG.md"),
            b"# Changelog\n\n## [99.0.0] - 2099-01-01\n\nEverything is better.\n\n## [1.0.0] - 2026-01-01\n\nIt works.\n"
                .to_vec(),
        );
        Self::serving(files)
    }

    fn serving(files: BTreeMap<String, Vec<u8>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let files = Arc::new(Mutex::new(files));
        let served = files.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut request = String::new();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let _ = reader.read_line(&mut request);
                let mut header = String::new();
                while reader.read_line(&mut header).is_ok_and(|read| read > 2) {
                    header.clear();
                }
                let path = request.split(' ').nth(1).unwrap_or("").to_owned();
                if path == "/releases/latest" {
                    let _ = write!(
                        stream,
                        "HTTP/1.1 302 Found\r\nLocation: http://{address}/releases/tag/v{NEWER}\r\n\
                         Content-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    continue;
                }
                let found = served.lock().unwrap().get(&path).cloned();
                let (status, body) = match found {
                    Some(body) => ("200 OK", body),
                    None => ("404 Not Found", b"<html>no such page</html>".to_vec()),
                };
                let _ =
                    write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(&body);
            }
        });
        Self { address, files }
    }

    /// Where the releases are.
    pub fn place(&self) -> String {
        format!("http://{}/releases", self.address)
    }

    /// The file under this name is another one than the release names.
    pub fn spoil(&self, name: &str) {
        let mut files = self.files.lock().unwrap();
        files.get_mut(&format!("/releases/download/v{NEWER}/{name}")).unwrap().push(0);
    }

    /// The release never had a file under this name.
    pub fn forget(&self, name: &str) {
        let mut files = self.files.lock().unwrap();
        files.remove(&format!("/releases/download/v{NEWER}/{name}")).unwrap();
        let sums = files.get_mut(&format!("/releases/download/v{NEWER}/SHA256SUMS")).unwrap();
        let kept: Vec<&str> = std::str::from_utf8(sums).unwrap().lines().filter(|line| !line.ends_with(name)).collect();
        *sums = kept.join("\n").into_bytes();
    }

    pub fn offer_an_alpha(&self, version: &str) {
        let list = format!(r#"{{"format":1,"channels":{{"alpha":{{"version":"{version}"}}}}}}"#);
        self.files.lock().unwrap().insert("/releases/latest/download/channels.json".to_owned(), list.into_bytes());
    }
}

/// Packs `what` of `directory` the way a release does, with the system's tar.
fn pack(directory: &Path, what: &str, archive: &str) -> Vec<u8> {
    let tar = if cfg!(windows) {
        PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"System32\tar.exe")
    } else {
        PathBuf::from("tar")
    };
    // `-a`: packed as the name says, a zip among them on Windows.
    let status = Command::new(tar).current_dir(directory).args(["-a", "-cf", archive, what]).status().unwrap();
    assert!(status.success());
    std::fs::read(directory.join(archive)).unwrap()
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}
