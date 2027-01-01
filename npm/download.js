// Downloads the sefy binary matching this package version from GitHub Releases.
// Shared by install.js (postinstall, where lifecycle scripts are allowed) and
// run.js (first-run fallback: npm v12 skips install scripts by default).
const fs = require("fs");
const https = require("https");
const path = require("path");
const { spawnSync } = require("child_process");

const pkg = require("./package.json");
const REPO = "lacodda/sefy";
// The wrapper can be patched independently of the Rust binary: an explicit
// sefy.binary field pins the release tag, otherwise it follows the version.
const TAG = (pkg.sefy && pkg.sefy.binary) || `v${pkg.version}`;

const TARGETS = {
  "win32-x64": ["x86_64-pc-windows-msvc", "zip"],
  "linux-x64": ["x86_64-unknown-linux-musl", "tar.gz"],
  "darwin-arm64": ["aarch64-apple-darwin", "tar.gz"],
};

const exe = process.platform === "win32" ? "sefy.exe" : "sefy";
const exePath = path.join(__dirname, exe);

// The tar that unpacks the archive, named so that nothing on the user's
// machine can stand in for it. On Windows that is the system's own bsdtar,
// which reads zip, by absolute path: a GNU tar earlier on PATH (Git Bash
// ships one) cannot read zip, and PowerShell - the previous way in - loads
// whichever Archive module PSModulePath names first, which under
// PowerShell 7 is a module Windows PowerShell cannot run.
function systemTar() {
  if (process.platform !== "win32") return "tar";
  const root = process.env.SystemRoot || process.env.windir || "C:\\Windows";
  return path.join(root, "System32", "tar.exe");
}

// The transports a release archive carries beside the binary: sefy-plugin-github,
// sefy-plugin-sftp.
function isTransport(file) {
  return file.startsWith("sefy-plugin-") && (process.platform !== "win32" || file.endsWith(".exe"));
}

// Unpacks a release archive lying in `dir` and leaves the binary at
// `dir/<exe>`, with the transports beside it: the archive holds one
// directory, `name`, with the binary and its neighbours, and the licence and
// the README are not kept. Throws on any failure, so the caller decides how
// to report it.
function unpack(dir, archiveFile, name) {
  const flags = archiveFile.endsWith(".zip") ? "-xf" : "-xzf";
  // The archive goes by its name relative to `dir`: a GNU tar reads `C:` in an
  // absolute Windows path as a remote host.
  const result = spawnSync(systemTar(), [flags, archiveFile], { cwd: dir, stdio: "inherit" });
  if (result.error) {
    throw new Error(`cannot run ${systemTar()}: ${result.error.message}`);
  }
  if (result.status !== 0) {
    throw new Error(`${systemTar()} could not extract ${archiveFile} (exit ${result.status})`);
  }
  const target = path.join(dir, exe);
  fs.renameSync(path.join(dir, name, exe), target);
  const kept = [target];
  for (const file of fs.readdirSync(path.join(dir, name)).filter(isTransport)) {
    const transport = path.join(dir, file);
    fs.renameSync(path.join(dir, name, file), transport);
    kept.push(transport);
  }
  fs.rmSync(path.join(dir, name), { recursive: true, force: true });
  fs.rmSync(path.join(dir, archiveFile), { force: true });
  if (process.platform !== "win32") {
    for (const file of kept) fs.chmodSync(file, 0o755);
  }
  return target;
}

// The environment sefy runs in: this one, with the package's directory added
// to the end of PATH. sefy looks for transports in its plugins directory and
// then on PATH, so the ones unpacked beside the binary are found - after any
// the person installed themselves - and leave with the package on uninstall,
// never older or newer than the sefy beside them. Windows names the variable
// `Path`, and an environment carrying both spellings is two variables.
function transportEnv(env, dir = __dirname) {
  const key = Object.keys(env).find((name) => name.toUpperCase() === "PATH") || "PATH";
  const paths = env[key] ? `${env[key]}${path.delimiter}${dir}` : dir;
  return { ...env, [key]: paths };
}

function download(url, file, redirects, done) {
  if (redirects > 5) return done(new Error("too many redirects"));
  https
    .get(url, { headers: { "user-agent": "sefy-cli" } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        res.resume();
        return download(res.headers.location, file, redirects + 1, done);
      }
      if (res.statusCode !== 200) {
        res.resume();
        return done(new Error(`HTTP ${res.statusCode} for ${url}`));
      }
      const out = fs.createWriteStream(file);
      res.pipe(out);
      out.on("finish", () => out.close(done));
      out.on("error", done);
    })
    .on("error", done);
}

function install(done) {
  const key = `${process.platform}-${process.arch}`;
  const entry = TARGETS[key];
  if (!entry) {
    console.error(`sefy-cli: no prebuilt binary for ${key}; install with: cargo install sefy`);
    process.exit(1);
  }
  const [target, ext] = entry;
  const name = `sefy-${TAG}-${target}`;
  const url = `https://github.com/${REPO}/releases/download/${TAG}/${name}.${ext}`;
  const archiveFile = `archive.${ext}`;

  console.log(`sefy-cli: downloading ${url}`);
  download(url, path.join(__dirname, archiveFile), 0, (err) => {
    if (err) {
      console.error(`sefy-cli: download failed: ${err.message}`);
      process.exit(1);
    }
    try {
      unpack(__dirname, archiveFile, name);
    } catch (error) {
      console.error(`sefy-cli: cannot extract the archive: ${error.message}`);
      process.exit(1);
    }
    console.log(`sefy-cli: installed sefy ${TAG}`);
    done();
  });
}

module.exports = { install, unpack, systemTar, transportEnv, exePath };
