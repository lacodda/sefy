// Unpacking a release archive the way the published wrapper does it, on the
// system the test runs on. The archive is a stand-in with the release's
// layout; what is under test is that the binary comes out of it whatever
// shell npm was started from.
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { spawnSync } = require("node:child_process");
const { test } = require("node:test");

const { unpack, systemTar, transportEnv } = require("../download");

const windows = process.platform === "win32";
const exe = windows ? "sefy.exe" : "sefy";
const transports = windows
  ? ["sefy-plugin-github.exe", "sefy-plugin-sftp.exe"]
  : ["sefy-plugin-github", "sefy-plugin-sftp"];
const NAME = "sefy-vX.Y.Z-test-target";
const ARCHIVE = windows ? "archive.zip" : "archive.tar.gz";

// A directory with an archive in it laid out as release.yml lays one out: a
// single directory holding the binary and its neighbours.
function releaseArchive() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "sefy-npm-"));
  const inside = path.join(dir, NAME);
  fs.mkdirSync(inside);
  fs.writeFileSync(path.join(inside, exe), "the binary");
  for (const transport of transports) fs.writeFileSync(path.join(inside, transport), transport);
  fs.writeFileSync(path.join(inside, "LICENSE"), "the licence");
  fs.writeFileSync(path.join(inside, "README.md"), "the readme");
  // bsdtar writes zip when told to by the suffix (-a); release.yml makes the
  // zip with Compress-Archive, which this test must not depend on.
  const flags = windows ? ["-a", "-cf", ARCHIVE, NAME] : ["-czf", ARCHIVE, NAME];
  const made = spawnSync(systemTar(), flags, { cwd: dir });
  assert.equal(made.status, 0, `cannot make the archive: ${made.stderr}`);
  fs.rmSync(inside, { recursive: true });
  return dir;
}

// Runs `body` with environment variables replaced, putting them back after.
function withEnv(changes, body) {
  const before = {};
  for (const key of Object.keys(changes)) {
    before[key] = process.env[key];
    process.env[key] = changes[key];
  }
  try {
    return body();
  } finally {
    for (const [key, value] of Object.entries(before)) {
      if (value === undefined) delete process.env[key];
      else process.env[key] = value;
    }
  }
}

test("the binary and its transports come out of the archive and nothing else stays behind", () => {
  const dir = releaseArchive();

  const binary = unpack(dir, ARCHIVE, NAME);

  assert.equal(binary, path.join(dir, exe));
  assert.equal(fs.readFileSync(binary, "utf8"), "the binary");
  assert.deepEqual(fs.readdirSync(dir).sort(), [exe, ...transports].sort());
  for (const transport of transports) {
    assert.equal(fs.readFileSync(path.join(dir, transport), "utf8"), transport);
  }
  if (!windows) {
    for (const file of [exe, ...transports]) {
      assert.ok(fs.statSync(path.join(dir, file)).mode & 0o100, `${file} must be executable`);
    }
  }
});

// sefy finds transports in its plugins directory and then on PATH: the
// package's own directory goes last, after whatever the person installed.
test("sefy runs with the package's directory at the end of PATH", () => {
  const dir = path.join(os.tmpdir(), "package");

  assert.deepEqual(transportEnv({ PATH: "first" }, dir), { PATH: `first${path.delimiter}${dir}` });
  assert.deepEqual(transportEnv({ HOME: "home" }, dir), { HOME: "home", PATH: dir });
});

// Windows spells it `Path`; adding `PATH` beside it would hand sefy two
// variables, and which one it reads would be up to the C runtime.
test("the PATH sefy gets keeps the spelling the environment has", () => {
  const dir = path.join(os.tmpdir(), "package");

  assert.deepEqual(transportEnv({ Path: "first" }, dir), { Path: `first${path.delimiter}${dir}` });
});

test("a broken archive is an error, not a missing binary later", () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "sefy-npm-"));
  fs.writeFileSync(path.join(dir, ARCHIVE), "not an archive");

  assert.throws(() => unpack(dir, ARCHIVE, NAME));
  assert.ok(!fs.existsSync(path.join(dir, exe)));
});

// npm started from PowerShell 7 hands every child its PSModulePath, and
// Windows PowerShell then loads 7's Archive module, which it cannot run. A
// module path whose Archive module fails outright stands in for that: an
// unpack that goes through PowerShell at all fails here.
test("unpacking does not go through the module path PowerShell 7 leaves behind", { skip: !windows }, () => {
  const dir = releaseArchive();
  const modules = fs.mkdtempSync(path.join(os.tmpdir(), "sefy-psmodules-"));
  const archiveModule = path.join(modules, "Microsoft.PowerShell.Archive");
  fs.mkdirSync(archiveModule);
  fs.writeFileSync(
    path.join(archiveModule, "Microsoft.PowerShell.Archive.psm1"),
    [
      "function Expand-Archive { throw 'the Archive module of another PowerShell' }",
      "function Compress-Archive { throw 'the Archive module of another PowerShell' }",
      "Export-ModuleMember -Function Expand-Archive, Compress-Archive",
      "",
    ].join("\r\n"),
  );

  withEnv({ PSModulePath: modules }, () => unpack(dir, ARCHIVE, NAME));

  assert.equal(fs.readFileSync(path.join(dir, exe), "utf8"), "the binary");
});

// Git Bash puts a GNU tar on PATH, and GNU tar cannot read zip. A `tar` that
// fails on anything stands first on PATH here: an unpack that looks tar up by
// name fails.
test("unpacking does not pick up a tar that happens to be first on PATH", { skip: !windows }, () => {
  const dir = releaseArchive();
  const impostor = fs.mkdtempSync(path.join(os.tmpdir(), "sefy-path-"));
  // Node itself, renamed: it refuses tar's flags and exits non-zero.
  fs.copyFileSync(process.execPath, path.join(impostor, "tar.exe"));

  withEnv({ PATH: `${impostor}${path.delimiter}${process.env.PATH}` }, () => unpack(dir, ARCHIVE, NAME));

  assert.equal(fs.readFileSync(path.join(dir, exe), "utf8"), "the binary");
});
