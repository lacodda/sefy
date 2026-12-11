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

const { unpack, systemTar } = require("../download");

const windows = process.platform === "win32";
const exe = windows ? "sefy.exe" : "sefy";
const NAME = "sefy-v0.0.0-test-target";
const ARCHIVE = windows ? "archive.zip" : "archive.tar.gz";

// A directory with an archive in it laid out as release.yml lays one out: a
// single directory holding the binary and its neighbours.
function releaseArchive() {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "sefy-npm-"));
  const inside = path.join(dir, NAME);
  fs.mkdirSync(inside);
  fs.writeFileSync(path.join(inside, exe), "the binary");
  fs.writeFileSync(path.join(inside, "LICENSE"), "the licence");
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

test("the binary comes out of the archive and nothing else stays behind", () => {
  const dir = releaseArchive();

  const binary = unpack(dir, ARCHIVE, NAME);

  assert.equal(binary, path.join(dir, exe));
  assert.equal(fs.readFileSync(binary, "utf8"), "the binary");
  assert.deepEqual(fs.readdirSync(dir), [exe]);
  if (!windows) {
    assert.ok(fs.statSync(binary).mode & 0o100, "the binary must be executable");
  }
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
