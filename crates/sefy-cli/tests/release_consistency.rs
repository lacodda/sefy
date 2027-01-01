//! Guards the facts that must agree before a version is published.
//!
//! sefy ships to three places — GitHub, crates.io and npm — and each renders
//! its own copy of the metadata. They drift silently: nothing fails when
//! `npm/package.json` still says 0.1.0 after the crate moved on, or when the
//! npm page describes the product differently from the crate. The drift only
//! becomes visible after publishing, when it cannot be taken back.
//!
//! These checks run in CI, so a mismatch fails the build instead of shipping.

use std::fs;
use std::path::{Path, PathBuf};

/// Root of the repository, two levels above this crate.
fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("the crate lives at crates/sefy-cli")
        .to_path_buf()
}

fn read(path: impl AsRef<Path>) -> String {
    let path = repo_root().join(path);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()))
}

/// Extracts a top-level `key = "value"` from a manifest's `[section]`.
///
/// Deliberately naive: it reads one block, which is all these checks need, and
/// avoids adding a TOML parser as a dev-dependency.
fn manifest_field(file: &str, section: &str, key: &str) -> String {
    let manifest = read(file);
    let mut inside = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            // Stop at the next section: `version` also appears under [lib],
            // [[bin]] and in every dependency.
            if inside {
                break;
            }
            inside = line == section;
            continue;
        }
        if !inside {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        // Exact match, so `rust-version` cannot answer a lookup for `version`.
        if name.trim() != key {
            continue;
        }
        return value.trim().trim_end_matches(',').trim().trim_matches('"').to_string();
    }
    panic!("`{key}` not found in the {section} block of {file}");
}

/// The version every published artifact must carry.
fn workspace_version() -> String {
    manifest_field("Cargo.toml", "[workspace.package]", "version")
}

/// Extracts a `"key": "value"` from a JSON file, without a JSON dependency.
fn json_field(file: &str, key: &str) -> String {
    let text = read(file);
    let needle = format!("\"{key}\"");
    let start = text.find(&needle).unwrap_or_else(|| panic!("`{key}` not found in {file}"));
    let after = &text[start + needle.len()..];
    let after = after.trim_start().trim_start_matches(':').trim_start();
    let after = after.strip_prefix('"').unwrap_or_else(|| panic!("`{key}` in {file} is not a string"));
    after[..after.find('"').expect("unterminated string")].to_string()
}

#[test]
fn npm_package_version_matches_the_crate() {
    let crate_version = workspace_version();
    let npm_version = json_field("npm/package.json", "version");

    assert_eq!(
        npm_version, crate_version,
        "npm/package.json version ({npm_version}) differs from Cargo.toml ({crate_version}); \
         the npm page would advertise a version that was never released"
    );
}

#[test]
fn npm_wrapper_downloads_the_matching_binary() {
    let crate_version = workspace_version();
    let binary_tag = json_field("npm/package.json", "binary");

    assert_eq!(
        binary_tag,
        format!("v{crate_version}"),
        "the npm wrapper points at release {binary_tag} while this is {crate_version}; \
         installing from npm would fetch the wrong binary"
    );
}

#[test]
fn the_product_is_described_the_same_way_everywhere() {
    let crate_description = manifest_field("crates/sefy-cli/Cargo.toml", "[package]", "description");
    let npm_description = json_field("npm/package.json", "description");

    assert_eq!(
        npm_description, crate_description,
        "crates.io and npm describe the product differently; \
         the CLI crate's `description` is the single source"
    );
}

#[test]
fn readme_is_shared_rather_than_duplicated() {
    // A second copy under npm/ is what lets the two pages drift apart. The
    // publish workflow copies the root README into npm/ at publish time.
    let duplicate = repo_root().join("npm/README.md");
    assert!(
        !duplicate.exists(),
        "npm/README.md exists again; it will drift from the root README. \
         The publish workflow copies the root one into npm/ instead."
    );
}

#[test]
fn readme_links_resolve_off_github() {
    // The same file is rendered on crates.io and npm, where a relative path has
    // no repository to resolve against: the banner turns into a broken image
    // and the links 404.
    let readme = read("README.md");

    for (line_no, line) in readme.lines().enumerate() {
        for (marker, kind) in [("src=\"", "image"), ("](", "link")] {
            let mut rest = line;
            while let Some(at) = rest.find(marker) {
                let target = &rest[at + marker.len()..];
                let end = if marker == "](" { ')' } else { '"' };
                let target = &target[..target.find(end).unwrap_or(target.len())];

                let relative = !target.starts_with("http") && !target.starts_with('#') && !target.is_empty();
                assert!(
                    !relative,
                    "README line {}: relative {kind} `{target}` breaks on crates.io and npm; \
                     use an absolute URL",
                    line_no + 1
                );

                rest = &rest[at + marker.len()..];
            }
        }
    }
}

#[test]
fn the_unix_installer_redirects_windows_shells() {
    // Field report from kasl, 19.08: run in Git Bash on Windows, the script
    // matched no case arm and answered "No prebuilt binary for MINGW64_NT-…",
    // which reads as "unsupported platform" although a Windows release exists
    // - it is just installed by the other script.
    let installer = read("tools/install.sh");

    for shell in ["MINGW*", "MSYS*", "CYGWIN*"] {
        assert!(
            installer.contains(shell),
            "install.sh does not recognise {shell}; Windows shells fall through to the              generic 'no prebuilt binary' message"
        );
    }
    assert!(
        installer.contains("install.ps1"),
        "install.sh does not name the PowerShell installer, leaving Windows users at a dead end"
    );
}

#[test]
fn installers_name_the_crate_that_actually_exists() {
    // A `cargo install <name>` fallback that does not resolve is worse than
    // none: in kasl the suggestion named `kasl` while the crate is published
    // as `kasl-cli`, so the advice in the error message failed. Here the CLI
    // crate is the published one, not the workspace directory it lives in.
    let crate_name = manifest_field("crates/sefy-cli/Cargo.toml", "[package]", "name");

    for file in ["tools/install.sh", "tools/install.ps1"] {
        let text = read(file);
        for (line_no, line) in text.lines().enumerate() {
            let Some(at) = line.find("cargo install ") else {
                continue;
            };
            // Trim shell quoting around the suggestion, e.g. `... sefy" >&2`.
            let named = line[at + "cargo install ".len()..]
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_');
            assert_eq!(
                named,
                crate_name,
                "{file} line {} suggests `cargo install {named}`, but the crate is `{crate_name}`",
                line_no + 1
            );
        }
    }
}

#[test]
fn readme_only_shows_commands_that_exist() {
    // Documentation for a command that no longer exists is worse than none: it
    // sends people to an error. Every `sefy <word>` in a console block must
    // name a real subcommand.
    let readme = read("README.md");
    let help = String::from_utf8(
        std::process::Command::new(env!("CARGO_BIN_EXE_sefy"))
            .arg("--help")
            .output()
            .expect("cannot run sefy --help")
            .stdout,
    )
    .expect("help output is not utf-8");

    // Subcommand names are the indented first words in the Commands block.
    let known: Vec<String> = help
        .lines()
        .skip_while(|l| !l.starts_with("Commands:"))
        .skip(1)
        .take_while(|l| l.starts_with("  ") && !l.trim().is_empty())
        .filter_map(|l| l.split_whitespace().next())
        .map(str::to_string)
        .collect();

    assert!(!known.is_empty(), "could not parse subcommands out of --help");

    // Only lines typed at a prompt inside a fenced block count. Matching bare
    // "sefy " anywhere would read prose like "sefy is a secret store" as a
    // command and force the text to be written around the test.
    let mut in_block = false;
    for line in readme.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("```") {
            in_block = !in_block;
            continue;
        }
        if !in_block {
            continue;
        }

        let Some(rest) = trimmed.strip_prefix("$ sefy ") else {
            continue;
        };
        let Some(word) = rest.split_whitespace().next() else {
            continue;
        };
        if word.starts_with('-') {
            continue; // a flag on the bare binary, e.g. `sefy --version`
        }
        assert!(
            known.contains(&word.to_string()),
            "README shows `sefy {word}`, which is not a command; known: {known:?}"
        );
    }
}

#[test]
fn the_documented_vault_format_version_matches_the_code() {
    // The README promises a stable on-disk format. If the code ever writes a
    // different version, that promise silently becomes false.
    assert_eq!(
        sefy_core::FORMAT_VERSION,
        1,
        "the vault format version changed; the README promises v1 files stay \
         readable, so this needs a migration path and a Breaking Changes entry"
    );
}

/// The page about cryptography is read by people who will check it, and a number
/// on it that the code left behind is worse than no page.
#[test]
fn the_page_about_cryptography_says_what_the_code_does() {
    let page = read("docs/src/content/docs/concepts/cryptography.md");
    let sealing = sefy_core::SEALING;
    let row = |name: &str| {
        page.lines()
            .find(|line| line.starts_with(&format!("| {name} |")))
            .unwrap_or_else(|| panic!("the page has no row {name:?}"))
            .to_owned()
    };
    let derivation = format!(
        "{}, version 1.3: {} MiB, {} passes, {} lanes",
        sealing.kdf,
        sealing.memory_kib / 1024,
        sealing.passes,
        sealing.lanes
    );
    assert!(row("Key derivation").contains(&derivation), "{} is not {derivation:?}", row("Key derivation"));
    assert!(row("Encryption").contains(sealing.cipher));
    assert!(row("Salt").contains(&format!("{} random bytes", sealing.salt_len)));
    assert!(row("Tag").contains(&format!("{} bytes", sealing.tag_len)));
    assert!(row("Nonce").contains(&format!("{} random bytes", sealing.nonce_len)));

    // The script is there to be copied off the page, and what CI runs is the file.
    let script = read("tools/open-vault.py");
    assert!(
        page.contains(&format!("```python\n{}\n```", script.trim_end())),
        "the page shows another tools/open-vault.py"
    );

    // Each crate the page names is one this build has, and none of the workspace's
    // own choices for the sealing goes unnamed.
    let lock = read("Cargo.lock");
    for name in ["chacha20poly1305", "chacha20", "poly1305", "argon2", "blake2", "getrandom"] {
        assert!(
            page.contains(&format!("[`{name}`](https://crates.io/crates/{name})")),
            "the page does not name {name}"
        );
        assert!(lock.contains(&format!("name = \"{name}\"\n")), "{name} is not in Cargo.lock");
    }
}

/// Every workspace member, as its path from the repository root:
/// `crates/sefy-core`, `gui/src-tauri`.
///
/// Reads the whole `members = [...]` block rather than one line: the list was
/// written on a single line until a fourth crate made rustfmt spread it out,
/// and a parser that stopped at the first line would then quietly find nothing.
/// And every member, not only those under `crates/`: the desktop app lives
/// beside its frontend in `gui/`, and a gate that read one directory would not
/// fail on it - it would not see it.
fn workspace_members() -> Vec<String> {
    let manifest = read("Cargo.toml");
    let mut members = Vec::new();
    let mut inside = false;

    for line in manifest.lines() {
        let trimmed = line.trim();
        if !inside {
            if !trimmed.starts_with("members") {
                continue;
            }
            inside = true;
        }

        members.extend(trimmed.split('"').skip(1).step_by(2).map(str::to_owned));

        if trimmed.contains(']') {
            break;
        }
    }

    assert!(members.len() >= 4, "found {members:?}; the manifest's `members` list is not being read");
    for member in &members {
        assert!(
            repo_root().join(member).join("Cargo.toml").is_file(),
            "{member} is listed as a member and has no Cargo.toml"
        );
    }
    members
}

/// Whether a member's manifest says `publish = false`.
fn unpublished(member: &str) -> bool {
    read(format!("{member}/Cargo.toml")).lines().any(|line| line.trim().replace(' ', "") == "publish=false")
}

/// Whether a member is the desktop app: a Tauri crate, recognised by the
/// configuration Tauri reads beside its manifest.
fn is_desktop_app(member: &str) -> bool {
    repo_root().join(member).join("tauri.conf.json").is_file()
}

#[test]
fn every_binary_the_workspace_builds_reaches_the_release() {
    // A crate added to the workspace does not add itself to the release, and
    // nothing fails when it is missing: the release goes out, the archive is one
    // file short, and whoever downloads it finds `sefy sync` with no transport to
    // call.
    let workflow = read(".github/workflows/ci.yml");
    let build = workflow.lines().find(|line| line.contains("cargo build --release")).expect("ci.yml builds a release");
    let packing = read("tools/pack.sh");
    let packed =
        packing.lines().find(|line| line.trim().starts_with("for program in ")).expect("pack.sh packs programs");

    let binaries: Vec<String> = workspace_members()
        .into_iter()
        // Libraries have nothing to ship in an archive of executables, and the
        // desktop app ships as an application of its own, not as one more file
        // beside the command line (see the_desktop_app_reaches_the_release_and_both_installers).
        .filter(|member| repo_root().join(member).join("src/main.rs").is_file())
        .filter(|member| !is_desktop_app(member))
        .collect();

    assert!(binaries.len() >= 2, "expected the CLI and at least one transport, found {binaries:?}");

    for member in binaries {
        // Three names that need not agree: the directory, the package cargo
        // builds, and the executable that lands in the archive.
        let manifest = format!("{member}/Cargo.toml");
        let package = manifest_field(&manifest, "[package]", "name");
        let binary = manifest_field(&manifest, "[[bin]]", "name");
        let named = |line: &str, name: &str| line.split([' ', ';']).any(|word| word == name);
        assert!(named(build, &package), "ci.yml does not build {package}; the release would ship without it");
        assert!(named(packed, &binary), "tools/pack.sh does not pack {binary}");
    }
}

#[test]
fn the_desktop_app_is_one_crate_and_never_a_published_one() {
    // The window is built from its frontend by Tauri; `cargo install` of the
    // crate alone would compile a window with nothing in it to show. So it is
    // not published, and it is the only member the archive check above lets
    // by - into the bundles the next check holds it to. A second Tauri crate,
    // or this one losing `publish = false`, is a decision about how sefy
    // ships and fails here until it is made.
    let apps: Vec<String> = workspace_members().into_iter().filter(|member| is_desktop_app(member)).collect();
    assert_eq!(apps, ["gui/src-tauri"], "the desktop apps the workspace builds");
    assert!(unpublished("gui/src-tauri"), "gui/src-tauri/Cargo.toml must say `publish = false`");
}

/// A string field of the desktop app's `tauri.conf.json`, read the naive way
/// the manifest fields above are: `"key": "value"`, the first one in the file.
fn tauri_field(key: &str) -> String {
    let conf = read("gui/src-tauri/tauri.conf.json");
    let marker = format!("\"{key}\": \"");
    let at = conf.find(&marker).unwrap_or_else(|| panic!("tauri.conf.json has no {key}"));
    let rest = &conf[at + marker.len()..];
    rest[..rest.find('"').expect("the value is closed")].to_owned()
}

#[test]
fn the_desktop_app_reaches_the_release_and_both_installers() {
    // Kept out of the archive check above, the window still has to ship: a
    // release whose installers fetch a file nobody built fails for every new
    // user, and one that builds a file no installer fetches leaves the window on
    // the release page and off every machine. The executable is the crate's
    // binary, which must not be `sefy`: the two lie in one directory on Windows,
    // and share one PATH elsewhere.
    let product = tauri_field("productName");
    let binary = tauri_field("mainBinaryName");
    assert_eq!(product, "sefy");
    assert_eq!(
        binary,
        manifest_field("gui/src-tauri/Cargo.toml", "[[bin]]", "name"),
        "the bundle should carry the binary the crate builds, under its own name"
    );
    assert_ne!(binary, "sefy", "the window would take the command line's name");

    let ci = read(".github/workflows/ci.yml");
    assert!(ci.contains("tauri build"), "ci.yml never builds the desktop app, so packaging breaks first in a release");

    // Every name as release.toml has it, whatever a file calls its version.
    let named = |file: &str| {
        ["${version}", "$version", "${VERSION}", "{version}"]
            .iter()
            .fold(read(file), |text, variable| text.replace(variable, "{v}"))
            .replace("{tag}", "v{v}")
            .replace("$TAG", "v{v}")
            .replace("$tag", "v{v}")
            .replace("$target", "x86_64-pc-windows-msvc")
    };
    let windows = format!("{binary}-v{{v}}-x86_64-pc-windows-msvc");
    let linux = format!("{product}_{{v}}_amd64.AppImage");
    let macos = format!("{product}_{{v}}_aarch64.app.tar.gz");
    let everywhere = ["release.toml", "tools/pack.sh", "crates/sefy-core/src/update.rs"];
    let installers = [("tools/install.ps1", &windows), ("tools/install.sh", &linux), ("tools/install.sh", &macos)];
    for (file, name) in
        everywhere.into_iter().flat_map(|file| [(file, &windows), (file, &linux), (file, &macos)]).chain(installers)
    {
        assert!(named(file).contains(name.as_str()), "{file} does not name {name}");
    }
}

#[test]
fn an_update_asks_for_what_a_release_carries() {
    // The program that updates itself is the one before the release that breaks
    // this, and it finds out on every machine that has it.
    let page = read("release.toml").replace("{tag}", "v{version}");
    let updater = read("crates/sefy-core/src/update.rs");
    let assets: Vec<&str> = page
        .split_once("assets = [")
        .and_then(|(_, rest)| rest.split_once(']'))
        .expect("release.toml lists the files of a release")
        .0
        .split('"')
        .skip(1)
        .step_by(2)
        .collect();
    assert!(assets.len() >= 8, "found {assets:?}");
    for asset in assets {
        assert!(updater.contains(&format!("\"{asset}\"")), "the updater does not know of {asset}");
    }
}

#[test]
fn every_crate_that_is_published_is_named_in_the_publish_workflow() {
    // Same trap on the crates.io side, and just as quiet: the tag publishes
    // what the workflow lists, not what the workspace holds.
    let workflow = read(".github/workflows/publish.yml");
    let published: Vec<&str> = workflow
        .lines()
        .find_map(|line| line.trim().strip_prefix("for crate in ")?.strip_suffix("; do"))
        .expect("publish.yml goes through the crates")
        .split(' ')
        .collect();

    for member in workspace_members() {
        // The crate's published name, which need not match its directory.
        let name = manifest_field(&format!("{member}/Cargo.toml"), "[package]", "name");
        if unpublished(&member) {
            assert!(
                !published.contains(&name.as_str()),
                "publish.yml publishes {name}, whose manifest says it is never published"
            );
            continue;
        }
        assert!(
            published.contains(&name.as_str()),
            "publish.yml never publishes {name}; a release would leave it behind on crates.io"
        );
    }
    assert_eq!(published[0], "sefy-core", "the rest depend on the library");
}

#[test]
fn the_installers_place_the_transports_the_release_carries() {
    // The archive gained a transport in 0.4.0; an installer that only unpacks
    // the CLI leaves it in the temporary directory it deletes on the way out.
    // The failure is quiet: sefy installs, `sefy sync` says no transport is
    // installed, and nothing points at the installer as the reason.
    for (file, marker) in [("tools/install.sh", "sefy-plugin-*"), ("tools/install.ps1", "sefy-plugin-*.exe")] {
        let text = read(file);
        assert!(text.contains(marker), "{file} never looks for {marker}, so a transport in the archive is discarded");
        assert!(text.contains("plugins"), "{file} does not install anything into sefy's plugins directory");
    }
}

#[test]
fn the_windows_installer_does_not_flatten_the_user_path() {
    // `[Environment]::SetEnvironmentVariable("Path", …, "User")` is the obvious
    // way to do this and it is destructive. PATH is stored as REG_EXPAND_SZ,
    // holding entries like `%JAVA_HOME%\bin` unexpanded; the .NET API reads
    // them expanded and writes the whole value back as a plain REG_SZ. Every
    // such entry is then frozen at whatever the variable was during the
    // install and stops following it afterwards.
    //
    // Nothing reports it. The install succeeds, sefy runs, and some other
    // program breaks weeks later when its own variable moves. The damage is
    // done to somebody else's PATH by an installer for this program - which is
    // why it is a gate rather than a note: the destructive call is shorter to
    // type than the correct one, and would come back as a simplification.
    //
    // Found on rigger's installer at v0.1.0, and fixed the same way here.
    let installer = read("tools/install.ps1");

    assert!(
        !installer.contains("SetEnvironmentVariable"),
        "install.ps1 writes PATH through the .NET environment API, which rewrites \
         REG_EXPAND_SZ as REG_SZ and freezes every %VARIABLE% entry already in it"
    );

    // The pieces of writing it correctly. Each is load-bearing on its own: the
    // read tells the registry not to expand, the write says what type to keep,
    // and the broadcast is what lets a terminal opened right after the install
    // find sefy at all.
    for (needle, why) in [
        ("DoNotExpandEnvironmentNames", "reads PATH expanded, so unexpanded entries are written back resolved"),
        ("ExpandString", "does not write PATH back as REG_EXPAND_SZ, changing the value's type"),
        ("SendMessageTimeout", "does not broadcast WM_SETTINGCHANGE, so the new PATH waits for a sign-out"),
    ] {
        assert!(installer.contains(needle), "install.ps1 {why} (no `{needle}`)");
    }
}

#[test]
fn nothing_outside_a_transport_knows_which_transport_it_is() {
    // The point of the protocol: sefy moves a sealed file through something it
    // cannot see into. A transport's own vocabulary leaking into the core or
    // the CLI would mean the protocol was shaped around whichever one was
    // written first — the thing a second transport exists to disprove.
    //
    // Checked as a gate rather than remembered, because the leak would arrive
    // as a small convenience: one `if plugin.name() == "github"` and the next
    // transport starts asking for exceptions.
    // The desktop app too, both halves: a window that knew which transport it
    // was showing would be the same leak with buttons on it.
    for area in ["crates/sefy-core/src", "crates/sefy-cli/src", "gui/src-tauri/src", "gui/src"] {
        for file in source_files(&repo_root().join(area)) {
            let text = fs::read_to_string(&file).unwrap();
            for (number, line) in text.lines().enumerate() {
                let code = line.split("//").next().unwrap_or("").to_lowercase();
                // `ssh` alone stopped being a transport word in 0.7.0: `ssh-key`
                // is a kind of item, stored and read like any other, and it
                // reaches nothing outside the vault. The gate keeps asking the
                // same question — does this code know which transport it is
                // talking to — by naming the transport spellings rather than
                // the three letters they share with an item kind.
                // The item kind is the one legitimate `ssh` in here, so it is
                // subtracted before the line is judged: what is left is `ssh`
                // meaning the program, which nothing outside a transport may
                // know about.
                // Spelled four ways: `ssh-key` on the command line and in the
                // database, `SshKey`/`sshKey` in types and Bitwarden's JSON,
                // `ssh_key` as a field holding one, and `SSH key` where the
                // window names the kind to a person.
                let without_the_kind =
                    code.replace("ssh-key", "").replace("sshkey", "").replace("ssh_key", "").replace("ssh key", "");
                let mentions_ssh = without_the_kind.contains("ssh");
                assert!(
                    !mentions_ssh,
                    "{}:{} mentions ssh as a transport; transports are known by the protocol only",
                    file.display(),
                    number + 1
                );
                for word in ["github", "sftp", " git ", "scp"] {
                    assert!(
                        !code.contains(word),
                        "{}:{} mentions {word:?}; transports are known by the protocol only",
                        file.display(),
                        number + 1
                    );
                }
            }
        }
    }
}

/// Every Rust and TypeScript source file under a directory, recursively.
fn source_files(directory: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let entries = fs::read_dir(directory).unwrap_or_else(|e| panic!("cannot read {}: {e}", directory.display()));

    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            found.extend(source_files(&path));
        } else if path
            .extension()
            .is_some_and(|extension| ["rs", "ts", "tsx"].contains(&extension.to_str().unwrap_or("")))
        {
            found.push(path);
        }
    }
    found
}

#[test]
fn every_command_has_a_reference_page() {
    // The project's release ritual says to check this by hand, in the step
    // most likely to be rushed: "a command without documentation does not
    // exist". A new subcommand does not announce itself to the docs, and
    // nothing fails when it is missing - the site simply has a hole in it that
    // only a reader finds.
    //
    // The standard is one page per top-level command, named after it, with
    // subcommands living on their parent's page.
    let help = String::from_utf8(
        std::process::Command::new(env!("CARGO_BIN_EXE_sefy"))
            .arg("--help")
            .output()
            .expect("cannot run sefy --help")
            .stdout,
    )
    .expect("help output is not utf-8");

    let commands: Vec<String> = help
        .lines()
        .skip_while(|line| !line.starts_with("Commands:"))
        .skip(1)
        .take_while(|line| line.starts_with("  ") && !line.trim().is_empty())
        .filter_map(|line| line.split_whitespace().next())
        // `help` is clap's own, and documenting it would say nothing.
        .filter(|name| *name != "help")
        .map(str::to_string)
        .collect();

    assert!(commands.len() > 10, "could not parse the command list out of --help: {commands:?}");

    let reference = repo_root().join("docs/src/content/docs/reference");
    for command in &commands {
        let page = reference.join(format!("{command}.md"));
        assert!(page.is_file(), "`sefy {command}` has no page at docs/src/content/docs/reference/{command}.md");
    }

    // And the other way, so a page for a command that was renamed or removed
    // does not sit there describing something that is gone.
    for entry in fs::read_dir(&reference).expect("cannot read the reference directory") {
        let path = entry.expect("cannot read a directory entry").path();
        let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if name == "commands" {
            continue; // the overview, not a command
        }
        assert!(
            commands.iter().any(|command| command == name),
            "docs/src/content/docs/reference/{name}.md documents `sefy {name}`, \
             which is not a command"
        );
    }
}

/// `site`, `base`, the crates' `homepage` and `documentation` and the npm
/// page's `homepage` name the same place.
///
/// A docs site lives either on github.io under `/sefy` (needs `base`) or on a
/// domain of its own from the root (`docs/public/CNAME`, no `base`). A mix of
/// the two builds fine and serves bare HTML with every asset 404 - it lived on
/// a sibling project's production site for a month with no gate noticing.
#[test]
fn the_docs_site_agrees_with_itself_about_where_it_lives() {
    let astro = read("docs/astro.config.mjs");
    let setting = |key: &str| {
        astro
            .lines()
            .map(str::trim)
            .filter(|line| !line.starts_with("//"))
            .find_map(|line| line.strip_prefix(key))
            .map(|value| value.trim().trim_end_matches(',').trim_matches(['\'', '"']).to_owned())
    };
    let site = setting("site:").expect("`site` not found in docs/astro.config.mjs");
    let base = setting("base:");
    let cname = fs::read_to_string(repo_root().join("docs/public/CNAME")).ok().map(|text| text.trim().to_owned());

    let home = match &cname {
        Some(domain) => {
            assert_eq!(
                site,
                format!("https://{domain}"),
                "docs/public/CNAME says `{domain}` but astro.config.mjs builds for `{site}`"
            );
            assert!(base.is_none(), "astro.config.mjs keeps `base` while {domain} serves from the root");
            format!("https://{domain}/")
        }
        None => {
            assert_eq!(
                site, "https://lacodda.github.io",
                "no docs/public/CNAME, so the site must build for lacodda.github.io"
            );
            assert_eq!(
                base.as_deref(),
                Some("/sefy"),
                "a github.io project site needs `base: '/sefy'`, or every asset resolves to the wrong path"
            );
            "https://lacodda.github.io/sefy/".to_owned()
        }
    };

    for (file, section, key) in
        [("Cargo.toml", "[workspace.package]", "homepage"), ("Cargo.toml", "[workspace.package]", "documentation")]
    {
        assert_eq!(
            manifest_field(file, section, key),
            home,
            "{key} in {file} sends crates.io readers somewhere other than where the docs are served"
        );
    }
    assert_eq!(
        json_field("npm/package.json", "homepage"),
        home,
        "the npm page's homepage is not where the docs are served"
    );
}

/// Every page of the docs site, by its path under the repository.
fn docs_pages() -> Vec<(String, String)> {
    fn walk(dir: &Path, out: &mut Vec<(String, String)>) {
        for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("cannot read {}: {e}", dir.display())) {
            let path = entry.expect("cannot read a directory entry").path();
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "md" || ext == "mdx") {
                let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("cannot read {}: {e}", path.display()));
                out.push((path.display().to_string(), text));
            }
        }
    }
    let mut pages = Vec::new();
    walk(&repo_root().join("docs/src/content/docs"), &mut pages);
    pages
}

/// The transports' versions in sample output are the release's.
///
/// `sefy plugin list` and `sefy doctor` print each transport's version, and
/// the pages show that output. The release engine bumps a version written
/// after the product's name; `github  X.Y.Z` is neither, so these were
/// bumped by hand, and a release that forgot one would show last month's
/// number as what the release installs.
#[test]
fn sample_output_names_the_transports_of_this_release() {
    let version = workspace_version();
    let mut seen = 0;
    for (file, text) in docs_pages() {
        for (number, line) in text.lines().enumerate() {
            let words: Vec<&str> = line.split([' ', ',']).filter(|word| !word.is_empty()).collect();
            for pair in words.windows(2) {
                let [name, value] = pair else { continue };
                if !matches!(*name, "github" | "sftp") {
                    continue;
                }
                let is_version =
                    value.split('.').count() == 3 && value.split('.').all(|part| part.parse::<u32>().is_ok());
                if !is_version {
                    continue;
                }
                seen += 1;
                assert_eq!(
                    *value,
                    version,
                    "{file}:{}: the {name} transport is shown at {value}, and this release is {version}",
                    number + 1
                );
            }
        }
    }
    assert!(
        seen > 0,
        "no transport version found in the docs' sample output; has `sefy plugin list` changed its shape?"
    );
}
