//! A newer sefy: whether there is one, and putting it in this one's place.
//!
//! Nothing here runs unless somebody asks. A question sent to the releases by
//! itself, every day, would say on the network what the vault's file takes care
//! not to say on the disk: that sefy is used here.
//!
//! sefy has no network code, and this adds none. A release is brought by the
//! system's own `curl`, the way a transport runs `git` or `sftp`, and unpacked
//! by the system's `tar`: both come with Windows 10, macOS and any Linux the
//! installer ran on. What opens vaults stays a program that cannot talk to
//! anybody.
//!
//! # What is trusted
//!
//! The files are held to the `SHA256SUMS` of the release, which comes from the
//! same page over HTTPS. That answers for a file that came down whole, not for
//! who put it there: an update is trusted exactly as far as the installer was.
//!
//! # What is replaced
//!
//! What the installer put here and nothing else: the command line, its
//! transports and the window, whichever of them there are ([`Installed`]). Each new
//! program is started once, where it will live, before any old one is touched.
//! If one does not start, or cannot be put in place, everything stays as it was.

use semver::Version;
use sha2::{Digest, Sha256};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;
use tempfile::TempDir;

/// Where sefy is released.
const PLACE: &str = "https://github.com/lacodda/sefy/releases";

/// Names another place that answers as it does: a mirror, or the test that
/// serves a release of its own. The installers read the same variable.
pub const PLACE_VARIABLE: &str = "SEFY_RELEASES_URL";

/// The digests of a release's files, as `sha256sum` writes them.
const SUMS: &str = "SHA256SUMS";

/// What each channel offers, on the page of the latest finished version: an
/// early build is never "the latest", so nothing else leads to one.
const CHANNELS: &str = "channels.json";

/// How often a file that is coming down is measured.
const MEASURED_EVERY: Duration = Duration::from_millis(150);

/// Why there is no update. Nothing that is installed was changed when one is
/// returned.
#[derive(Debug, thiserror::Error)]
pub enum Problem {
    /// The system has no `curl`, or would not start it.
    #[error("curl, which brings a release, could not be started: {0}")]
    NoCurl(std::io::Error),

    /// The releases did not answer, in curl's own words.
    #[error("the releases could not be read: {0}")]
    NoAnswer(String),

    /// Nothing was made for this system, or for this kind of processor.
    #[error("sefy {0} has no build for this system")]
    NoBuild(Version),

    /// There was nowhere to put what came down.
    #[error("the release could not be written to the disk: {0}")]
    NotWritten(std::io::Error),

    /// A file is not the one the release names.
    #[error("{0} is not the file the release names: it was cut short or changed on the way")]
    Differs(String),

    /// An archive could not be taken apart.
    #[error("{file} could not be unpacked: {reason}")]
    NotUnpacked {
        /// The archive.
        file: String,
        /// Why.
        reason: String,
    },

    /// A new program does not start here.
    #[error("the new {program} does not start on this machine: {reason}")]
    DoesNotStart {
        /// Which of them.
        program: String,
        /// Why, in the system's words or its own.
        reason: String,
    },

    /// A new program could not be put where the old one is.
    #[error("cannot replace {}: {source}", path.display())]
    NotReplaced {
        /// What was to be replaced.
        path: PathBuf,
        /// Why not.
        source: std::io::Error,
    },
}

/// Which releases to look among.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Finished versions.
    Stable,
    /// Early builds of the next major version as well, whichever is newer.
    Alpha,
}

impl Channel {
    /// The channel a version came from.
    ///
    /// Which one somebody follows is written down nowhere, like everything else
    /// about sefy: an early build goes on with the early builds and a finished
    /// version with the finished ones, until asked for the other.
    pub fn of(version: &Version) -> Self {
        if version.pre.is_empty() { Self::Stable } else { Self::Alpha }
    }
}

/// The version this was built as.
pub fn current() -> Version {
    Version::parse(env!("CARGO_PKG_VERSION")).expect("cargo holds a package to a version that parses")
}

/// Whether to go over to `newest`: when it is newer, and back to a finished
/// version, whose number is the lower one, for whoever leaves the early builds.
pub fn wanted(newest: &Version, channel: Channel, current: &Version) -> bool {
    newest > current || (channel == Channel::Stable && Channel::of(current) == Channel::Alpha)
}

/// What one release brought, as the changelog has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// The version.
    pub version: Version,
    /// The day it came out, as `2026-12-30`.
    pub released: String,
    /// The words, in the changelog's Markdown.
    pub notes: String,
}

/// The releases a changelog tells of, in its order: every part under a heading
/// that names a version, `## [0.24.0] - 2026-12-30`. What stands above the first
/// of them is about the file and is left out.
pub fn sections(changelog: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for line in changelog.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            let named = heading.split_once('[').and_then(|(_, rest)| rest.split_once(']'));
            if let Some((version, rest)) = named
                && let Ok(version) = Version::parse(version.trim_start_matches('v'))
            {
                let released = rest.trim_start_matches([' ', '-']).trim().to_owned();
                sections.push(Section { version, released, notes: String::new() });
                continue;
            }
        }
        if let Some(section) = sections.last_mut() {
            section.notes.push_str(line);
            section.notes.push('\n');
        }
    }
    for section in &mut sections {
        section.notes = section.notes.trim().to_owned();
    }
    sections
}

/// The place the releases are at.
#[derive(Debug, Clone)]
pub struct Releases {
    place: String,
}

impl Releases {
    /// Where the environment says, or where sefy is released.
    pub fn here() -> Self {
        let named = std::env::var(PLACE_VARIABLE).ok().filter(|place| !place.is_empty());
        Self::at(named.as_deref().unwrap_or(PLACE))
    }

    /// At `place`, laid out as GitHub lays releases out.
    pub fn at(place: &str) -> Self {
        Self { place: place.trim_end_matches('/').to_owned() }
    }

    /// The page of one release, for a person to read.
    pub fn page(&self, version: &Version) -> String {
        format!("{}/tag/v{version}", self.place)
    }

    /// The newest version `channel` offers.
    pub fn newest(&self, channel: Channel) -> Result<Version, Problem> {
        if channel == Channel::Alpha
            && let Ok(list) = self.read(&format!("{}/latest/download/{CHANNELS}", self.place))
            && let Some(version) = offered_to_alpha(&list)
        {
            return Ok(version);
        }
        // Where the page of the latest release leads, rather than the REST API:
        // that one answers 60 questions an hour from everybody behind one
        // address, and starts refusing for reasons of somebody else's making.
        let address = format!("{}/latest", self.place);
        let nowhere = if cfg!(windows) { "NUL" } else { "/dev/null" };
        let answer = self.curl(&["--output", nowhere, "--write-out", "%{redirect_url}", &address])?;
        let led = String::from_utf8_lossy(&answer.stdout);
        // A project with no release leads to the list of them.
        led.trim()
            .rsplit('/')
            .next()
            .and_then(version_in)
            .ok_or_else(|| Problem::NoAnswer(format!("{address} names no release")))
    }

    /// The changelog as of `version`, which says what every release before it
    /// brought as well.
    pub fn changelog(&self, version: &Version) -> Result<String, Problem> {
        let project = self.place.strip_suffix("/releases").unwrap_or(&self.place);
        self.read(&format!("{project}/raw/v{version}/CHANGELOG.md"))
    }

    /// Brings what `version` has for what is `installed` and makes sure of it:
    /// every file is the one the release names, and every program starts here.
    /// Nothing that is installed has changed when it returns.
    ///
    /// `told` hears which file is coming down and how many bytes of it there
    /// are.
    pub fn bring(
        &self,
        version: &Version,
        installed: &Installed,
        mut told: impl FnMut(&str, u64),
    ) -> Result<Brought, Problem> {
        let parts = &installed.parts;
        let sums = self.read(&self.file(version, SUMS))?;
        let downloads = tempfile::Builder::new()
            .prefix("sefy-update-")
            .tempdir()
            .map_err(|error| Problem::NotWritten(without_path(error)))?;

        let mut unpacked = Vec::new();
        for archive in Archive::for_parts(version, parts).ok_or_else(|| Problem::NoBuild(version.clone()))? {
            let digest = digest_in(&sums, &archive.name).ok_or_else(|| Problem::NoBuild(version.clone()))?;
            let file = downloads.path().join(&archive.name);
            self.download(&self.file(version, &archive.name), &file, |size| told(&archive.name, size))?;
            let bytes = std::fs::read(&file).map_err(Problem::NotWritten)?;
            if hex(&Sha256::digest(&bytes)) != digest {
                return Err(Problem::Differs(archive.name));
            }
            unpacked.push((archive, file));
        }

        let mut brought = Brought { ready: Vec::new(), left: None };
        for (archive, file) in &unpacked {
            let inside = downloads.path().join(format!("{}.unpacked", archive.name));
            if archive.packed {
                std::fs::create_dir(&inside).map_err(Problem::NotWritten)?;
                unpack(file, &archive.name, &inside)?;
            }
            for part in parts.iter().filter(|part| part.comes_in(archive)) {
                let new = if archive.packed { part.find_in(&inside) } else { Some(file.clone()) };
                // A transport that did not come with sefy stays as it is; the
                // program itself is what the archive is for.
                let Some(new) = new else {
                    if matches!(part, Part::Transport(_)) {
                        continue;
                    }
                    return Err(Problem::NotUnpacked {
                        file: archive.name.clone(),
                        reason: format!("there is no {} in it", part.name()),
                    });
                };
                match Ready::stage(part, &new, version) {
                    Ok(ready) => brought.ready.push(ready),
                    // The command line works without the window, and a security
                    // program that holds back a window few machines have seen is
                    // no reason to keep it at the old version as well.
                    Err(problem @ Problem::DoesNotStart { .. })
                        if matches!(part, Part::Window(_)) && !installed.from_the_window =>
                    {
                        brought.left = Some(problem);
                    }
                    Err(problem) => return Err(problem),
                }
            }
        }
        Ok(brought)
    }

    fn file(&self, version: &Version, name: &str) -> String {
        format!("{}/download/v{version}/{name}", self.place)
    }

    /// A small text, whole.
    fn read(&self, address: &str) -> Result<String, Problem> {
        let answer = self.curl(&["--location", "--max-time", "60", address])?;
        Ok(String::from_utf8_lossy(&answer.stdout).into_owned())
    }

    fn curl(&self, arguments: &[&str]) -> Result<Output, Problem> {
        let output = self.ask(arguments).output().map_err(Problem::NoCurl)?;
        if output.status.success() { Ok(output) } else { Err(Problem::NoAnswer(said_by_curl(&output))) }
    }

    fn download(&self, address: &str, to: &Path, mut told: impl FnMut(u64)) -> Result<(), Problem> {
        let mut curl = self.ask(&["--location", "--retry", "2", "--output"]);
        let mut child = curl.arg(to).arg(address).spawn().map_err(Problem::NoCurl)?;
        while child.try_wait().map_err(Problem::NoCurl)?.is_none() {
            std::thread::sleep(MEASURED_EVERY);
            told(std::fs::metadata(to).map_or(0, |file| file.len()));
        }
        // What it had to say is a line, and waits in the pipe.
        let output = child.wait_with_output().map_err(Problem::NoCurl)?;
        if output.status.success() { Ok(()) } else { Err(Problem::NoAnswer(said_by_curl(&output))) }
    }

    fn ask(&self, arguments: &[&str]) -> Command {
        // By its full path on Windows, where a bare name is looked for in the
        // directory sefy was started in as well.
        let mut curl = quietly(system_program("curl"));
        curl.args(["--fail", "--silent", "--show-error", "--connect-timeout", "15"]);
        // GitHub sends a download on to another address of its own, and none of
        // them may be a plain one. A mirror that was named without TLS is the
        // person's own word.
        if self.place.starts_with("https://") {
            curl.args(["--proto", "=https", "--proto-redir", "=https"]);
        }
        curl.args(arguments).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        curl
    }
}

/// One thing the installer put here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// The command line.
    Program(PathBuf),
    /// A transport in sefy's plugin directory.
    Transport(PathBuf),
    /// The desktop app: a program on Windows, an application on macOS, an
    /// AppImage on Linux.
    Window(PathBuf),
}

impl Part {
    /// Where it is.
    pub fn path(&self) -> &Path {
        match self {
            Self::Program(path) | Self::Transport(path) | Self::Window(path) => path,
        }
    }

    /// What its file is called.
    fn name(&self) -> String {
        file_name(self.path())
    }

    fn comes_in(&self, archive: &Archive) -> bool {
        matches!(self, Self::Window(_)) == archive.window
    }

    /// The new one, in an unpacked archive: under the name the release gives it,
    /// whatever somebody called the one that is here.
    fn find_in(&self, directory: &Path) -> Option<PathBuf> {
        let name = match self {
            Self::Program(_) => program_name("sefy"),
            Self::Transport(path) => file_name(path),
            Self::Window(_) if cfg!(target_os = "macos") => APPLICATION.to_owned(),
            Self::Window(_) => program_name("sefy-gui"),
        };
        find(directory, OsStr::new(&name))
    }

    /// Starts the new one at `path` and hears which version it says it is.
    fn try_out(&self, path: &Path, version: &Version) -> Result<(), String> {
        let (program, argument) = match self {
            Self::Program(_) => (path.to_path_buf(), "--version"),
            Self::Transport(_) => (path.to_path_buf(), "--manifest"),
            Self::Window(_) if cfg!(target_os = "macos") => (path.join("Contents/MacOS/sefy-gui"), "--version"),
            Self::Window(_) => (path.to_path_buf(), "--version"),
        };
        let mut left = 20;
        let output = loop {
            let started = quietly(&program)
                .arg(argument)
                // An AppImage mounts itself through a library a machine may not
                // have. Whether this one is the right one is told without it.
                .env("APPIMAGE_EXTRACT_AND_RUN", "1")
                .stdin(Stdio::null())
                .output();
            match started {
                // Another thread of this process was starting a program of its
                // own while this one was being written, and the child holds the
                // file open for a moment.
                Err(error) if left > 0 && error.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                    left -= 1;
                    std::thread::sleep(Duration::from_millis(50));
                }
                started => break started.map_err(|error| error.to_string())?,
            }
        };
        if !output.status.success() {
            let said = String::from_utf8_lossy(&output.stderr);
            return Err(match said.trim() {
                "" => format!("it ended with {}", output.status),
                said => said.to_owned(),
            });
        }
        let said = String::from_utf8_lossy(&output.stdout);
        if said.contains(&version.to_string()) { Ok(()) } else { Err(format!("it does not say it is {version}")) }
    }
}

/// The application's directory on macOS.
const APPLICATION: &str = "sefy.app";

/// Where the installers put things, for this user.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    /// The command line's directory, and on Windows the window's.
    pub programs: Option<PathBuf>,
    /// The window's, elsewhere.
    pub windows: Vec<PathBuf>,
    /// sefy's plugin directory.
    pub transports: Option<PathBuf>,
}

impl Layout {
    /// As the installers have it by default.
    pub fn here() -> Self {
        let home = std::env::var_os("HOME").filter(|home| !home.is_empty()).map(PathBuf::from);
        let (programs, windows) = if cfg!(windows) {
            (std::env::var_os("LOCALAPPDATA").map(|local| PathBuf::from(local).join("Programs").join("sefy")), vec![])
        } else if cfg!(target_os = "macos") {
            let own = home.as_ref().map(|home| home.join("Applications").join(APPLICATION));
            (
                home.map(|home| home.join(".local/bin")),
                own.into_iter().chain([Path::new("/Applications").join(APPLICATION)]).collect(),
            )
        } else {
            let data = crate::plugin::data_directory();
            (
                home.map(|home| home.join(".local/bin")),
                data.map(|data| data.join("sefy").join("sefy-gui.AppImage")).into_iter().collect(),
            )
        };
        Self { programs, windows, transports: crate::plugin::plugin_directory() }
    }
}

/// What there is to replace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    /// Each thing, where it is.
    pub parts: Vec<Part>,
    /// The window is the one asking, rather than the command line.
    pub from_the_window: bool,
}

impl Installed {
    /// What the program at `running` replaces when it is the one asking: itself,
    /// and what the installer put here with it.
    pub fn beside(running: &Path, layout: &Layout) -> Self {
        let from_the_window = running.file_stem() == Some(OsStr::new("sefy-gui"));
        let program = if !from_the_window {
            Some(running.to_path_buf())
        } else {
            // On Windows the two lie in one directory, wherever that is.
            let directory = if cfg!(windows) { running.parent() } else { layout.programs.as_deref() };
            directory.map(|directory| directory.join(program_name("sefy"))).filter(|program| program.is_file())
        };
        let window = if from_the_window {
            window_running_as(running)
        } else if cfg!(windows) {
            running.parent().map(|directory| directory.join(program_name("sefy-gui"))).filter(|window| window.is_file())
        } else {
            layout.windows.iter().find(|window| window.exists()).cloned()
        };
        let parts = program
            // One that a package manager put here is its own to replace.
            .filter(|program| Keeper::of(program).is_none())
            .map(Part::Program)
            .into_iter()
            .chain(transports_in(layout.transports.as_deref()).into_iter().map(Part::Transport))
            .chain(window.map(Part::Window))
            .collect();
        Self { parts, from_the_window }
    }

    /// The directory the transports are in, when there are any.
    pub fn transports(&self) -> Option<&Path> {
        self.parts.iter().find(|part| matches!(part, Part::Transport(_)))?.path().parent()
    }

    /// The window, when it is among them. One built from the sources is not: it
    /// is in no application, and was started from no AppImage.
    pub fn window(&self) -> Option<&Path> {
        self.parts.iter().find(|part| matches!(part, Part::Window(_))).map(Part::path)
    }

    /// Whether the window is among them.
    pub fn has_window(&self) -> bool {
        self.window().is_some()
    }
}

/// Every transport there is, whoever made it: which of them come with a release
/// is for the release to say, and the others stay as they are.
fn transports_in(directory: Option<&Path>) -> Vec<PathBuf> {
    let entries = directory.and_then(|directory| std::fs::read_dir(directory).ok());
    let mut transports: Vec<PathBuf> = entries
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let name = file_name(path);
            name.starts_with(crate::plugin::PREFIX) && !name.contains(ASIDE) && path.is_file()
        })
        .collect();
    transports.sort();
    transports
}

/// What the window running at `running` was installed as: on macOS the
/// application it is in, on Linux the AppImage it was started from.
fn window_running_as(running: &Path) -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        let application = running.ancestors().find(|path| path.extension() == Some(OsStr::new("app")));
        return application.map(Path::to_path_buf);
    }
    if cfg!(target_os = "linux") {
        return std::env::var_os("APPIMAGE").filter(|image| !image.is_empty()).map(PathBuf::from);
    }
    Some(running.to_path_buf())
}

/// A tool that put sefy here and keeps its own record of what is installed.
/// Replacing the file behind its back would leave it sure of the old version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keeper {
    /// `cargo install sefy`.
    Cargo,
    /// `npm install -g sefy-cli`.
    Npm,
    /// The system's own packages.
    System,
}

impl Keeper {
    /// Whose the program at `path` is, by where it lies. `None` is the
    /// installer's, or a copy unpacked by hand.
    pub fn of(path: &Path) -> Option<Self> {
        let text = path.to_string_lossy().replace('\\', "/");
        let cargo = std::env::var_os("CARGO_HOME").map(|home| PathBuf::from(home).join("bin"));
        if text.contains("/.cargo/bin/") || cargo.is_some_and(|bin| path.starts_with(bin)) {
            return Some(Self::Cargo);
        }
        if text.contains("/node_modules/") {
            return Some(Self::Npm);
        }
        ["/usr/", "/opt/", "/bin/", "/nix/"].iter().any(|own| text.starts_with(own)).then_some(Self::System)
    }

    /// The command that brings the newest finished version, when there is one
    /// to name.
    pub fn command(self) -> Option<&'static str> {
        match self {
            Self::Cargo => Some("cargo install sefy"),
            Self::Npm => Some("npm install -g sefy-cli@latest"),
            Self::System => None,
        }
    }
}

/// A file of a release that has something for this system in it.
struct Archive {
    name: String,
    /// The window's, rather than the command line's with its transports.
    window: bool,
    /// An AppImage is the program itself.
    packed: bool,
}

impl Archive {
    /// The ones `parts` come in; `None` where no release is built.
    fn for_parts(version: &Version, parts: &[Part]) -> Option<Vec<Self>> {
        let (program, window, packed) = match (std::env::consts::OS, std::env::consts::ARCH) {
            ("windows", "x86_64") => (
                format!("sefy-v{version}-x86_64-pc-windows-msvc.zip"),
                format!("sefy-gui-v{version}-x86_64-pc-windows-msvc.zip"),
                true,
            ),
            ("linux", "x86_64") => (
                format!("sefy-v{version}-x86_64-unknown-linux-musl.tar.gz"),
                format!("sefy_{version}_amd64.AppImage"),
                false,
            ),
            ("macos", "aarch64") => (
                format!("sefy-v{version}-aarch64-apple-darwin.tar.gz"),
                format!("sefy_{version}_aarch64.app.tar.gz"),
                true,
            ),
            _ => return None,
        };
        let both = [Self { name: program, window: false, packed: true }, Self { name: window, window: true, packed }];
        Some(both.into_iter().filter(|archive| parts.iter().any(|part| part.comes_in(archive))).collect())
    }
}

/// A new program, in a directory beside the one it replaces: on the same disk,
/// so that putting it in place is a rename, and where programs are allowed to
/// run, which a temporary directory is not everywhere.
#[derive(Debug)]
struct Ready {
    target: PathBuf,
    new: PathBuf,
    /// Removes what is left of itself.
    _beside: TempDir,
}

impl Ready {
    fn stage(part: &Part, from: &Path, version: &Version) -> Result<Self, Problem> {
        let target = part.path().to_path_buf();
        let not_replaced = |source| Problem::NotReplaced { path: target.clone(), source };
        let directory = target.parent().unwrap_or_else(|| Path::new("."));
        let beside = tempfile::Builder::new()
            .prefix(".sefy-")
            .tempdir_in(directory)
            .map_err(without_path)
            .map_err(not_replaced)?;
        let new = beside.path().join(from.file_name().unwrap_or_default());
        copy(from, &new).map_err(not_replaced)?;
        part.try_out(&new, version).map_err(|reason| Problem::DoesNotStart { program: part.name(), reason })?;
        Ok(Self { target, new, _beside: beside })
    }
}

/// A newer sefy, whole and known to start here, waiting to be put in place.
#[derive(Debug)]
pub struct Brought {
    ready: Vec<Ready>,
    /// Why the window stays at its old version, when the command line asked and
    /// the new window does not start here.
    pub left: Option<Problem>,
}

impl Brought {
    /// Puts every new program in the old one's place, or none of them.
    ///
    /// A program may be running. Windows keeps its file from being written and
    /// removed, and allows moving it aside, so that is what happens to it
    /// everywhere; [`sweep`] clears it away once it has ended.
    pub fn put_in_place(self) -> Result<Vec<PathBuf>, Problem> {
        let mut done: Vec<(PathBuf, PathBuf)> = Vec::new();
        for ready in &self.ready {
            let aside = aside_of(&ready.target);
            let moved = rename(&ready.target, &aside).and_then(|()| {
                rename(&ready.new, &ready.target).inspect_err(|_| {
                    let _ = rename(&aside, &ready.target);
                })
            });
            if let Err(source) = moved {
                for (target, aside) in done.iter().rev() {
                    let _ = remove(target);
                    let _ = rename(aside, target);
                }
                return Err(Problem::NotReplaced { path: ready.target.clone(), source });
            }
            done.push((ready.target.clone(), aside));
        }
        for (target, _) in &done {
            sweep(target);
        }
        Ok(done.into_iter().map(|(target, _)| target).collect())
    }
}

/// What is written after the name of a program that was moved aside. The
/// installer on Windows moves one aside under the same name.
const ASIDE: &str = ".old-";

/// Removes what earlier updates moved aside from `program`, except what is
/// still running.
pub fn sweep(program: &Path) {
    let prefix = format!("{}{ASIDE}", file_name(program));
    let Some(Ok(entries)) = program.parent().map(std::fs::read_dir) else { return };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&prefix) {
            let _ = remove(&entry.path());
        }
    }
}

/// A free name beside `program` to move it to.
fn aside_of(program: &Path) -> PathBuf {
    let name = file_name(program);
    (1..)
        .map(|number| program.with_file_name(format!("{name}{ASIDE}{number}")))
        .find(|path| path.symlink_metadata().is_err())
        .expect("some number is free")
}

/// Renames, trying again for a moment: a program that has just been started is
/// still being read by whatever watches new programs on Windows.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut left = if cfg!(windows) { 20 } else { 0 };
    loop {
        match std::fs::rename(from, to) {
            Err(error) if left > 0 && error.kind() == std::io::ErrorKind::PermissionDenied => {
                left -= 1;
                std::thread::sleep(Duration::from_millis(100));
            }
            done => return done,
        }
    }
}

fn remove(path: &Path) -> std::io::Result<()> {
    if path.is_dir() { std::fs::remove_dir_all(path) } else { std::fs::remove_file(path) }
}

/// A program, or an application with everything in it. A link inside one is made
/// again rather than followed.
fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    let kind = from.symlink_metadata()?.file_type();
    if kind.is_dir() {
        std::fs::create_dir(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy(&entry.path(), &to.join(entry.file_name()))?;
        }
        return Ok(());
    }
    #[cfg(unix)]
    if kind.is_symlink() {
        return std::os::unix::fs::symlink(std::fs::read_link(from)?, to);
    }
    std::fs::copy(from, to)?;
    #[cfg(unix)]
    if to.extension() == Some(OsStr::new("AppImage")) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

/// Unpacks with the system's `tar`, which takes a zip on Windows.
fn unpack(archive: &Path, name: &str, to: &Path) -> Result<(), Problem> {
    let not_unpacked = |reason| Problem::NotUnpacked { file: name.to_owned(), reason };
    let output = quietly(system_program("tar"))
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(to)
        .stdin(Stdio::null())
        .output()
        .map_err(|error| not_unpacked(format!("tar could not be started: {error}")))?;
    if output.status.success() {
        return Ok(());
    }
    Err(not_unpacked(String::from_utf8_lossy(&output.stderr).trim().to_owned()))
}

/// The first file or directory called `name` under `directory`.
fn find(directory: &Path, name: &OsStr) -> Option<PathBuf> {
    let entries: Vec<PathBuf> = std::fs::read_dir(directory).ok()?.flatten().map(|entry| entry.path()).collect();
    let here = entries.iter().find(|path| path.file_name() == Some(name)).cloned();
    here.or_else(|| entries.iter().filter(|path| path.is_dir()).find_map(|inside| find(inside, name)))
}

/// A program of the system's. On Windows by its full path: a bare name is
/// looked for in other places first.
fn system_program(name: &str) -> PathBuf {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
        return PathBuf::from(root).join("System32").join(program_name(name));
    }
    PathBuf::from(name)
}

/// A command that opens no console window on Windows, where the desktop app has
/// none for it to share.
fn quietly(program: impl AsRef<OsStr>) -> Command {
    #[allow(unused_mut, reason = "changed on Windows only")]
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

fn program_name(name: &str) -> String {
    format!("{name}{}", std::env::consts::EXE_SUFFIX)
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// What curl said on its way out, without its own name and number in front:
/// `curl: (6) Could not resolve host: github.com`.
fn said_by_curl(output: &Output) -> String {
    let said = String::from_utf8_lossy(&output.stderr);
    let line = said.lines().map(str::trim).rfind(|line| !line.is_empty()).unwrap_or("");
    match line.strip_prefix("curl: (").and_then(|rest| rest.split_once(") ")) {
        Some((_, reason)) => reason.to_owned(),
        None if line.is_empty() => format!("curl ended with {}", output.status),
        None => line.to_owned(),
    }
}

fn version_in(tag: &str) -> Option<Version> {
    Version::parse(tag.strip_prefix('v')?).ok()
}

/// What the list of channels offers to whoever follows the alpha.
fn offered_to_alpha(list: &str) -> Option<Version> {
    let list: serde_json::Value = serde_json::from_str(list).ok()?;
    // A later shape of the file may mean something else by the same words.
    if list["format"] != 1 {
        return None;
    }
    Version::parse(list["channels"]["alpha"]["version"].as_str()?).ok()
}

/// The digest `sums` has for `name`: `<hex>  <name>` a line, with a star before
/// the name where the file was read as a binary one.
fn digest_in(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let (digest, file) = line.split_once(char::is_whitespace)?;
        (file.trim_start().trim_start_matches('*') == name).then(|| digest.to_ascii_lowercase())
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The system's own error: tempfile puts a path of its own making into it.
fn without_path(error: std::io::Error) -> std::io::Error {
    match error.raw_os_error() {
        Some(code) => std::io::Error::from_raw_os_error(code),
        None => error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(version: &str) -> Version {
        Version::parse(version).unwrap()
    }

    #[test]
    fn a_changelog_is_taken_apart_by_version() {
        let changelog = "# Changelog\n\nAbout the file.\n\n## Not a version\n\n## [0.24.0] - 2026-12-30\n\nComing in.\n\n\
                         ### Fixed\n\n- One\n\n## 🎉 [2.0.0-alpha.1] - 2026-12-01\n\nEarly.\n\n## [Unreleased]\n\nLate.\n";
        let found = sections(changelog);
        let told: Vec<(String, &str, &str)> =
            found.iter().map(|s| (s.version.to_string(), s.released.as_str(), s.notes.as_str())).collect();
        assert_eq!(
            told,
            [
                ("0.24.0".to_owned(), "2026-12-30", "Coming in.\n\n### Fixed\n\n- One"),
                // A heading that names no version is the words of the one above.
                ("2.0.0-alpha.1".to_owned(), "2026-12-01", "Early.\n\n## [Unreleased]\n\nLate."),
            ]
        );
    }

    #[test]
    fn our_own_changelog_tells_of_this_version() {
        let changelog = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../CHANGELOG.md");
        let found = sections(&std::fs::read_to_string(changelog).unwrap());
        assert!(found.len() > 20, "{}", found.len());
        assert!(found.iter().all(|s| !s.notes.is_empty() && s.released.len() == 10), "{found:?}");
    }

    #[test]
    fn a_build_goes_on_with_the_channel_it_came_from() {
        assert_eq!(Channel::of(&v("1.4.0")), Channel::Stable);
        assert_eq!(Channel::of(&v("2.0.0-alpha.3")), Channel::Alpha);
    }

    #[test]
    fn the_newer_version_is_wanted_and_a_finished_one_when_the_alpha_is_left() {
        assert!(wanted(&v("1.5.0"), Channel::Stable, &v("1.4.0")));
        assert!(!wanted(&v("1.4.0"), Channel::Stable, &v("1.4.0")));
        // A build of the sources is ahead of what was released.
        assert!(!wanted(&v("1.4.0"), Channel::Stable, &v("1.5.0")));
        assert!(wanted(&v("2.0.0-alpha.1"), Channel::Alpha, &v("1.9.0")));
        assert!(wanted(&v("2.0.0"), Channel::Alpha, &v("2.0.0-alpha.9")));
        assert!(!wanted(&v("1.9.0"), Channel::Alpha, &v("2.0.0-alpha.1")));
        assert!(wanted(&v("1.9.0"), Channel::Stable, &v("2.0.0-alpha.1")));
    }

    #[test]
    fn a_list_of_channels_of_another_shape_says_nothing() {
        let list = r#"{"format":1,"channels":{"stable":{"version":"1.9.0"},"alpha":{"version":"2.0.0-alpha.2"}}}"#;
        assert_eq!(offered_to_alpha(list), Some(v("2.0.0-alpha.2")));
        assert_eq!(offered_to_alpha(&list.replace(":1,", ":2,")), None);
        assert_eq!(offered_to_alpha("<html>"), None);
        assert_eq!(offered_to_alpha(r#"{"format":1,"channels":{}}"#), None);
    }

    #[test]
    fn a_digest_is_the_one_of_that_very_file() {
        let sums = "aa  sefy-v1.0.0.zip.sig\nBB  sefy-v1.0.0.zip\ncc *read-as-binary\n";
        assert_eq!(digest_in(sums, "sefy-v1.0.0.zip").as_deref(), Some("bb"));
        assert_eq!(digest_in(sums, "read-as-binary").as_deref(), Some("cc"));
        assert_eq!(digest_in(sums, "v1.0.0.zip"), None);
    }

    /// The digests come from where the files do, so what stands between them and
    /// a stranger is TLS all the way.
    #[test]
    fn nothing_is_asked_for_without_tls_unless_the_mirror_was_named_so() {
        let arguments = |releases: Releases| {
            let asked = releases.ask(&["address"]);
            asked.get_args().map(|argument| argument.to_string_lossy().into_owned()).collect::<Vec<_>>()
        };
        let own = arguments(Releases::at(PLACE));
        for option in ["--proto", "--proto-redir"] {
            let at = own.iter().position(|argument| argument == option).expect(option);
            assert_eq!(own[at + 1], "=https");
        }
        assert!(!arguments(Releases::at("http://mirror.example.com/releases")).contains(&"--proto".to_owned()));
    }

    #[test]
    fn a_program_is_its_package_managers_by_where_it_lies() {
        for (path, keeper) in [
            ("/home/someone/.cargo/bin/sefy", Some(Keeper::Cargo)),
            ("/home/someone/.npm/lib/node_modules/sefy-cli/bin/sefy", Some(Keeper::Npm)),
            ("C:/Users/someone/AppData/Roaming/npm/node_modules/sefy-cli/bin/sefy.exe", Some(Keeper::Npm)),
            ("/usr/bin/sefy", Some(Keeper::System)),
            ("/home/someone/.local/bin/sefy", None),
            ("C:/Users/someone/AppData/Local/Programs/sefy/sefy.exe", None),
        ] {
            assert_eq!(Keeper::of(Path::new(path)), keeper, "{path}");
        }
    }
}
