//! An update, from the question to the new program in the old one's place.
//!
//! The releases are served by this test, and what they hold are stand-ins that
//! say which version they are: what is checked is what an update makes of the
//! files, on each system's own way of naming, packing and replacing them.

#![cfg(feature = "update")]

mod releases;

use releases::{NEWER, Stand, run};
use sefy_core::update::{Channel, Installed, Layout, Part, Problem, Releases, sweep};
use semver::Version;
use std::path::{Path, PathBuf};

/// Nothing is released for a Mac with an Intel processor, which a release is
/// sometimes checked on.
const NOT_BUILT_HERE: bool = cfg!(all(target_os = "macos", target_arch = "x86_64"));

/// A machine with everything the installer puts there, at an older version.
struct Machine {
    home: tempfile::TempDir,
}

impl Machine {
    fn new() -> Self {
        let machine = Self { home: tempfile::tempdir().unwrap() };
        for directory in [machine.programs(), machine.transports()] {
            std::fs::create_dir_all(directory).unwrap();
        }
        releases::program("1.0.0", &machine.program());
        releases::program("1.0.0", &machine.transport("github"));
        // Somebody's own, which no release of sefy brings.
        releases::program("0.3.0", &machine.transport("shelf"));
        releases::window("1.0.0", &machine.window());
        machine
    }

    fn programs(&self) -> PathBuf {
        self.home.path().join("programs")
    }

    fn transports(&self) -> PathBuf {
        self.home.path().join("plugins")
    }

    fn program(&self) -> PathBuf {
        self.programs().join(format!("sefy{}", std::env::consts::EXE_SUFFIX))
    }

    fn transport(&self, name: &str) -> PathBuf {
        self.transports().join(format!("sefy-plugin-{name}{}", std::env::consts::EXE_SUFFIX))
    }

    fn window(&self) -> PathBuf {
        if cfg!(windows) {
            self.programs().join("sefy-gui.exe")
        } else if cfg!(target_os = "macos") {
            self.home.path().join("sefy.app")
        } else {
            self.home.path().join("sefy-gui.AppImage")
        }
    }

    fn installed(&self) -> Installed {
        let layout = Layout {
            programs: Some(self.programs()),
            windows: vec![self.home.path().join("nowhere"), self.window()],
            transports: Some(self.transports()),
        };
        Installed::beside(&self.program(), &layout)
    }

    /// What each of the three says it is.
    fn says(&self) -> [String; 3] {
        [
            run(&self.program(), "--version"),
            run(&self.transport("github"), "--manifest"),
            run(&releases::started_as(&self.window()), "--version"),
        ]
    }

    /// Everything that lies in the directories an update writes to.
    fn files(&self) -> Vec<String> {
        let mut files: Vec<String> = [self.home.path().to_path_buf(), self.programs(), self.transports()]
            .iter()
            .flat_map(|directory| std::fs::read_dir(directory).unwrap())
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        files.sort();
        files
    }
}

fn newer() -> Version {
    Version::parse(NEWER).unwrap()
}

#[test]
fn everything_that_is_installed_is_replaced() {
    if NOT_BUILT_HERE {
        return;
    }
    let stand = Stand::new();
    let machine = Machine::new();
    let before = machine.files();
    let installed = machine.installed();
    assert_eq!(installed.transports(), Some(machine.transports().as_path()), "{installed:?}");

    let releases = Releases::at(&stand.place());
    assert_eq!(releases.newest(Channel::Stable).unwrap(), newer());
    let mut told = Vec::new();
    let brought = releases.bring(&newer(), &installed, |file, _| told.push(file.to_owned())).unwrap();
    assert!(brought.left.is_none());
    for said in machine.says() {
        assert!(said.contains("1.0.0"), "it changed before it was told to: {said}");
    }

    let replaced = brought.put_in_place().unwrap();
    assert_eq!(replaced, [machine.program(), machine.transport("github"), machine.window()]);
    for said in machine.says() {
        assert!(said.contains(NEWER), "{said}");
    }
    assert!(run(&machine.transport("shelf"), "--manifest").contains("0.3.0"), "somebody's own transport was touched");
    // Nothing is left over, and the transport nobody had was not added.
    assert_eq!(machine.files(), before);
}

#[test]
fn a_file_that_is_not_the_released_one_changes_nothing() {
    if NOT_BUILT_HERE {
        return;
    }
    let stand = Stand::new();
    stand.spoil(releases::program_archive());
    let machine = Machine::new();
    let before = machine.files();

    let problem = Releases::at(&stand.place()).bring(&newer(), &machine.installed(), |_, _| {}).unwrap_err();
    assert!(matches!(problem, Problem::Differs(_)), "{problem}");
    assert_eq!(machine.files(), before);
    assert!(machine.says()[0].contains("1.0.0"));
}

#[test]
fn a_program_that_does_not_start_changes_nothing() {
    if NOT_BUILT_HERE {
        return;
    }
    let stand = Stand::of(releases::Broken::Program);
    let machine = Machine::new();
    let before = machine.files();

    let problem = Releases::at(&stand.place()).bring(&newer(), &machine.installed(), |_, _| {}).unwrap_err();
    assert!(problem.to_string().contains("it was made for another machine"), "{problem}");
    assert_eq!(machine.files(), before);
    for said in machine.says() {
        assert!(said.contains("1.0.0"), "{said}");
    }
}

/// A window a security program holds back is no reason to keep the command line
/// old, and is every reason to leave the window that works.
#[test]
fn a_window_that_does_not_start_holds_back_only_itself() {
    if NOT_BUILT_HERE {
        return;
    }
    let stand = Stand::of(releases::Broken::Window);
    let machine = Machine::new();
    let releases = Releases::at(&stand.place());

    let brought = releases.bring(&newer(), &machine.installed(), |_, _| {}).unwrap();
    let left = brought.left.as_ref().expect("the window is said to be left").to_string();
    assert!(left.contains("it was made for another machine"), "{left}");
    brought.put_in_place().unwrap();
    let [program, transport, window] = machine.says();
    assert!(program.contains(NEWER) && transport.contains(NEWER), "{program} {transport}");
    assert!(window.contains("1.0.0"), "{window}");

    // Asked by the window itself, there is no update without it.
    let mut asked_by_the_window = machine.installed();
    asked_by_the_window.from_the_window = true;
    let problem = releases.bring(&newer(), &asked_by_the_window, |_, _| {}).unwrap_err();
    assert!(matches!(problem, Problem::DoesNotStart { .. }), "{problem}");
}

/// One of several cannot be replaced: the ones before it go back.
#[test]
fn a_replacement_that_stops_half_way_is_undone() {
    if NOT_BUILT_HERE {
        return;
    }
    let stand = Stand::new();
    let machine = Machine::new();
    let brought = Releases::at(&stand.place()).bring(&newer(), &machine.installed(), |_, _| {}).unwrap();

    // Gone between the two steps: there is nothing to move aside.
    std::fs::remove_file(machine.transport("github")).unwrap();
    let problem = brought.put_in_place().unwrap_err();
    assert!(matches!(&problem, Problem::NotReplaced { path, .. } if *path == machine.transport("github")), "{problem}");
    assert!(run(&machine.program(), "--version").contains("1.0.0"));
    assert!(machine.files().iter().all(|file| !file.contains(".old-")), "{:?}", machine.files());
}

/// The old one was moved aside and the new one cannot follow - a security
/// program took it in between: the old one goes back too.
#[test]
fn a_program_moved_aside_for_nothing_comes_back() {
    if NOT_BUILT_HERE {
        return;
    }
    let stand = Stand::new();
    let machine = Machine::new();
    let brought = Releases::at(&stand.place()).bring(&newer(), &machine.installed(), |_, _| {}).unwrap();

    let mut taken = 0;
    for entry in std::fs::read_dir(machine.transports()).unwrap().flatten() {
        if entry.file_name().to_string_lossy().starts_with(".sefy-") {
            for new in std::fs::read_dir(entry.path()).unwrap().flatten() {
                std::fs::remove_file(new.path()).unwrap();
                taken += 1;
            }
        }
    }
    assert_eq!(taken, 1, "the new transport waits beside the old one");
    let problem = brought.put_in_place().unwrap_err();
    assert!(matches!(&problem, Problem::NotReplaced { path, .. } if *path == machine.transport("github")), "{problem}");
    assert!(run(&machine.transport("github"), "--manifest").contains("1.0.0"));
    assert!(run(&machine.program(), "--version").contains("1.0.0"));
    assert!(machine.files().iter().all(|file| !file.contains(".old-")), "{:?}", machine.files());
}

#[test]
fn the_alpha_is_offered_to_whoever_asks_for_it() {
    let stand = Stand::new();
    let releases = Releases::at(&stand.place());
    // Nothing was said about channels yet: the finished version is the answer.
    assert_eq!(releases.newest(Channel::Alpha).unwrap(), newer());
    stand.offer_an_alpha("100.0.0-alpha.1");
    assert_eq!(releases.newest(Channel::Alpha).unwrap().to_string(), "100.0.0-alpha.1");
    assert_eq!(releases.newest(Channel::Stable).unwrap(), newer());
    assert!(releases.changelog(&newer()).unwrap().contains("## [99.0.0]"));
}

#[test]
fn an_answer_that_does_not_come_is_said_plainly() {
    let machine = Machine::new();
    // A port that was free a moment ago, and that nobody listens at.
    let gone = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let nobody = Releases::at(&format!("http://{gone}/releases"));
    let problem = nobody.newest(Channel::Stable).unwrap_err().to_string();
    assert!(problem.starts_with("the releases could not be read: "), "{problem}");
    assert!(!problem.contains("curl: ("), "{problem}");

    let stand = Stand::new();
    let releases = Releases::at(&stand.place());
    let unreleased = Version::parse("98.0.0").unwrap();
    let problem = releases.bring(&unreleased, &machine.installed(), |_, _| {}).unwrap_err();
    assert!(matches!(&problem, Problem::NoAnswer(said) if said.contains("404")), "{problem}");
}

/// A release that was built for other systems only.
#[test]
fn a_release_without_a_build_for_this_system_is_not_an_update() {
    let stand = Stand::new();
    stand.forget(releases::program_archive());
    let machine = Machine::new();
    let problem = Releases::at(&stand.place()).bring(&newer(), &machine.installed(), |_, _| {}).unwrap_err();
    assert!(matches!(problem, Problem::NoBuild(_)), "{problem}");
}

#[test]
fn what_was_moved_aside_is_cleared_away_and_nothing_else_is() {
    let directory = tempfile::tempdir().unwrap();
    let program = directory.path().join("sefy.exe");
    // The second is the installer's own way of naming one.
    for name in ["sefy.exe", "sefy.exe.old-1", "sefy.exe.old-2f6c", "sefy-gui.exe.old-1", "sefy.exe.older"] {
        std::fs::write(directory.path().join(name), "").unwrap();
    }
    sweep(&program);
    let mut left: Vec<_> = std::fs::read_dir(directory.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    left.sort();
    assert_eq!(left, ["sefy-gui.exe.old-1", "sefy.exe", "sefy.exe.older"]);
}

/// The window replaces itself as what it was installed as, and the command line
/// that came with it.
#[test]
fn the_window_knows_what_it_was_installed_as() {
    let machine = Machine::new();
    let layout = Layout { programs: Some(machine.programs()), windows: vec![], transports: Some(machine.transports()) };
    let installed = Installed::beside(&releases::started_as(&machine.window()), &layout);
    assert!(installed.from_the_window);
    assert!(installed.parts.contains(&Part::Program(machine.program())), "{installed:?}");
    // On Linux the AppImage says where it is through the environment, which a
    // test shares with the others.
    if !cfg!(target_os = "linux") {
        assert!(installed.parts.contains(&Part::Window(machine.window())), "{installed:?}");
        assert!(installed.has_window());
    }

    // Built from the sources: nothing of the window's to replace.
    if !cfg!(windows) {
        let built = Installed::beside(Path::new("/home/someone/sefy/target/debug/sefy-gui"), &layout);
        assert!(!built.has_window(), "{built:?}");
    }
}

/// npm and cargo keep their own record of what is installed.
#[test]
fn a_program_a_package_manager_put_here_is_left_to_it() {
    let installed = Installed::beside(
        Path::new("/home/someone/.cargo/bin/sefy"),
        &Layout { programs: None, windows: vec![], transports: None },
    );
    assert_eq!(installed.parts, []);
}
