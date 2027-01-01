// Writes the version being released into the samples that show it.
//
//   node tools/stamp-version.mjs
//
// furca's bump rewrites every `vX.Y.Z` and `sefy X.Y.Z` of the last release; a
// bare number it leaves alone, since in prose that is as often a dependency's.
// The transports' versions in the output of `sefy plugin list` and `sefy doctor`
// are bare and are the release's all the same: a test holds each of them to the
// manifest (crates/sefy-cli/tests/release_consistency.rs). It runs right after
// the bump (see release.toml), so the release commit carries them.
import { readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { join, relative } from 'node:path'

const root = join(import.meta.dirname, '..')

const manifest = readFileSync(join(root, 'Cargo.toml'), 'utf8')
// The first `version =` at the start of a line is the workspace's: a dependency
// names its version inside braces.
const version = /^version\s*=\s*"(\d+\.\d+\.\d+)"/m.exec(manifest)?.[1]
if (version === undefined) {
  console.error('stamp-version: Cargo.toml has no [workspace.package] version')
  process.exit(1)
}

const pages = readdirSync(join(root, 'docs/src/content/docs'), { recursive: true, withFileTypes: true })
  .filter((entry) => entry.isFile() && /\.mdx?$/.test(entry.name))
  .map((entry) => join(entry.parentPath, entry.name))

for (const page of pages) {
  const was = readFileSync(page, 'utf8')
  const now = was.replace(/\b(github|sftp)( +)\d+\.\d+\.\d+\b/g, (_, name, gap) => `${name}${gap}${version}`)
  if (now === was) continue
  writeFileSync(page, now)
  console.log(`stamped ${relative(root, page)}`)
}
