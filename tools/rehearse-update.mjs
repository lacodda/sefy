// Installs a sefy and has it update itself to a newer one, for real.
//
//   node tools/rehearse-update.mjs <older version> <newer version>
//
// The two lie in releases/<version>/ as a release page has them, without the list
// of digests: see .github/workflows/update.yml, which builds them. This is the one part of a
// program nothing else can check in time: an updater that is broken is found out
// by the release after it, on every machine that has it.
//
// On Windows it begins with the last release that put the desktop app there with
// an installer of its own, and goes through the window. On macOS and Linux, where
// a runner has no screen to speak of, `sefy self-update` does the same work.
//
// It installs sefy over whatever sefy the machine has, so it runs in CI and
// nowhere else.

import { execFileSync, spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { existsSync, mkdtempSync, readFileSync, readdirSync } from 'node:fs'
import http from 'node:http'
import { createRequire } from 'node:module'
import { homedir, tmpdir } from 'node:os'
import { join } from 'node:path'

if (process.env.CI !== 'true') {
  console.error('This installs sefy over the one the machine has: it is for a runner in CI.')
  process.exit(2)
}

const [OLDER, NEWER] = process.argv.slice(2)
// historical versions
/** The last one whose desktop app came as an NSIS installer. */
const WITH_A_SETUP = 'v0.24.0'
// /historical versions
const PASSWORD = 'not a real password'
const DEBUGGING_PORT = 9334
const windows = process.platform === 'win32'
const mac = process.platform === 'darwin'
const work = mkdtempSync(join(tmpdir(), 'rehearsal-'))
const vault = join(work, 'notes.bak')

const step = (words) => console.log(`\n== ${words}`)
const digest = (file) => createHash('sha256').update(readFileSync(file)).digest('hex')
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

function must(truth, words) {
  if (!truth) throw new Error(`not so: ${words}`)
  console.log(`   ${words}`)
}

async function until(words, ask, seconds = 60) {
  const end = Date.now() + seconds * 1000
  let last
  while (Date.now() < end) {
    try {
      const answer = await ask()
      if (answer) {
        console.log(`   ${words}`)
        return answer
      }
    } catch (error) {
      last = error
    }
    await sleep(250)
  }
  throw new Error(`not in ${seconds} s: ${words}${last ? ` (${last})` : ''}`)
}

// ----------------------------------------------------------- the releases --

/** What the releases say is the latest, and the file that is not what it was. */
const offered = { version: OLDER, spoiled: null }
const asked = []

const server = http.createServer((request, response) => {
  asked.push(request.url)
  const [, version, file] = request.url.match(/^\/releases\/download\/v([^/]+)\/([^/]+)$/) ?? []
  if (request.url === '/releases/latest') {
    response.writeHead(302, { location: `${place}/tag/v${offered.version}` }).end()
  } else if (request.url === `/raw/v${NEWER}/CHANGELOG.md`) {
    response.end(`# Changelog\n\n## [${NEWER}] - 2027-01-14\n\nWhat is new.\n\n## [${OLDER}] - 2027-01-02\n\nWhat was.\n`)
  } else if (file === 'SHA256SUMS') {
    const files = readdirSync(join('releases', version))
    response.end(files.map((name) => `${digest(join('releases', version, name))}  ${name}\n`).join(''))
  } else if (file && existsSync(join('releases', version, file))) {
    const bytes = readFileSync(join('releases', version, file))
    response.end(offered.spoiled === file ? Buffer.concat([bytes, Buffer.from('.')]) : bytes)
  } else {
    response.writeHead(404).end('no such page')
  }
})
await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve))
const place = `http://127.0.0.1:${server.address().port}/releases`

// ------------------------------------------------------- what is installed --

const programs = windows ? join(process.env.LOCALAPPDATA, 'Programs', 'sefy') : join(homedir(), '.local', 'bin')
const data = windows
  ? join(process.env.APPDATA, 'sefy')
  : mac
    ? join(homedir(), 'Library', 'Application Support', 'sefy')
    : join(homedir(), '.local', 'share', 'sefy')
const named = (name) => (windows ? `${name}.exe` : name)
const sefy = join(programs, named('sefy'))
const window = windows
  ? join(programs, 'sefy-gui.exe')
  : mac
    ? join(homedir(), 'Applications', 'sefy.app', 'Contents', 'MacOS', 'sefy-gui')
    : join(data, 'sefy-gui.AppImage')
const transports = ['sefy-plugin-github', 'sefy-plugin-sftp'].map((name) => join(data, 'plugins', named(name)))

// An AppImage mounts itself with FUSE 2, which a runner does not have.
const env = { ...process.env, SEFY_RELEASES_URL: place, SEFY_VAULT: vault, REHEARSED: PASSWORD, APPIMAGE_EXTRACT_AND_RUN: '1' }

/** What a program says, without blocking the server it may be asking. */
function say(program, args, more = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(program, args, { env: { ...env, ...more }, stdio: ['ignore', 'pipe', 'pipe'] })
    let said = ''
    child.stdout.on('data', (bytes) => (said += bytes))
    child.stderr.on('data', (bytes) => (said += bytes))
    child.on('error', reject)
    child.on('close', (code) => {
      if (code === 0) resolve(said)
      else reject(new Error(`${program} ${args.join(' ')} ended with ${code}:\n${said}`))
    })
  })
}

const powershell = (command, more) =>
  say('powershell', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', command], more)

/** The one-line installer, from this commit. */
async function install(version) {
  offered.version = version
  console.log(windows ? await powershell('Get-Content -Raw tools/install.ps1 | Invoke-Expression') : await say('sh', ['tools/install.sh']))
}

/** Everything the installer put there is of one version. */
async function allAre(version) {
  for (const program of [sefy, window]) {
    must((await say(program, ['--version'])).includes(version), `${program} is ${version}`)
  }
  for (const transport of transports) {
    must(JSON.parse(await say(transport, ['--manifest'])).version === version, `${transport} is ${version}`)
  }
}

const digests = () => [sefy, window, ...transports].map(digest).join()
const leftAside = () =>
  [programs, join(data, 'plugins')].flatMap((directory) => readdirSync(directory)).filter((name) => name.includes('.old-'))

// -------------------------------------------------------------- the window --

let browser
let page

async function connect(chromium) {
  browser = await until(
    'the window answers',
    () => chromium.connectOverCDP(`http://127.0.0.1:${DEBUGGING_PORT}`, { timeout: 2000 }),
    90,
  )
  page = await until('its page is there', () =>
    browser
      .contexts()
      .flatMap((context) => context.pages())
      .find((candidate) => candidate.url().includes('localhost') && !candidate.url().includes('quick')),
  )
}

async function unlock() {
  await page.getByText('notes.bak', { exact: true }).waitFor()
  await page.getByRole('textbox', { name: 'Master password' }).fill(PASSWORD)
  await page.getByRole('button', { name: 'Unlock' }).click()
  await page.getByText('Settings', { exact: true }).click()
  await page.getByRole('button', { name: 'Check for updates' }).waitFor()
}

const says = (words) => page.getByText(words).first().waitFor({ timeout: 90_000 })

/** Where every shortcut of this user that has to do with sefy leads. */
async function shortcuts() {
  const list = await powershell(`
    $shell = New-Object -ComObject WScript.Shell
    Get-ChildItem ([Environment]::GetFolderPath('Programs')), ([Environment]::GetFolderPath('DesktopDirectory')) -Filter *.lnk |
      ForEach-Object { $_.Name + '>' + $shell.CreateShortcut($_.FullName).TargetPath } | Where-Object { $_ -match 'sefy' }`)
  return new Map(list.split(/\r?\n/).filter(Boolean).map((line) => line.split('>')))
}

async function throughTheWindow() {
  const { chromium } = createRequire(new URL('../gui/package.json', import.meta.url))('playwright-core')
  const before = join(process.env.LOCALAPPDATA, 'sefy')
  const entry = 'HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\sefy'
  const listed = () => powershell(`Test-Path 'Registry::${entry.replace('HKCU', 'HKEY_CURRENT_USER')}'`).then((said) => said.trim())

  step(`The installation of ${WITH_A_SETUP}, desktop app and all`)
  const script = `https://raw.githubusercontent.com/lacodda/sefy/${WITH_A_SETUP}/tools/install.ps1`
  console.log(await powershell(`irm ${script} | iex`, { SEFY_VERSION: WITH_A_SETUP }))
  must(existsSync(join(before, 'uninstall.exe')), 'the desktop app came with an uninstaller')
  must((await listed()) === 'True', 'and is in the list of installed apps')
  await powershell(`
    $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) 'my sefy.lnk'))
    $shortcut.TargetPath = '${join(before, 'sefy-gui.exe')}'
    $shortcut.Save()`)

  step('The installer of today over it')
  await install(OLDER)
  await allAre(OLDER)
  must(!existsSync(before), 'nothing is left where the desktop app was')
  must((await listed()) === 'False', 'nor in the list of installed apps')
  const lead = await shortcuts()
  must(lead.get('sefy.lnk') === window, 'the Start menu leads to the new one')
  must(lead.get('my sefy.lnk') === window, 'and so does a shortcut somebody made')
  must([...lead.values()].every((target) => target === window), 'no shortcut leads anywhere else')
  must(leftAside().length === 0, 'nothing that was replaced is left lying about')

  step('A vault, opened in the window')
  await say(sefy, ['--password-env', 'REHEARSED', 'init'])
  await say(sefy, ['--password-env', 'REHEARSED', 'add', 'note', 'first', '--text', 'kept'])
  // The window is driven through the engine's own debugging port. By the registry,
  // since the window an update starts takes no arguments of ours. The machine's
  // half and not the user's: a runner's programs are elevated, and the engine does
  // not let the user's settings reach an elevated program.
  execFileSync('reg', [
    'add', 'HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments',
    '/v', 'sefy-gui.exe', '/t', 'REG_SZ', '/d', `--remote-debugging-port=${DEBUGGING_PORT}`, '/f',
  ])
  const first = spawn(window, [vault], { env, stdio: 'ignore' })
  const firstEnded = new Promise((resolve) => first.on('exit', resolve))
  await connect(chromium)
  const told = asked.length
  await unlock()
  await says('sefy never looks for a newer version by itself.')
  await sleep(3000)
  must(asked.length === told, 'it asked the releases nothing')
  must((await say(sefy, ['status'])).includes('unlocked by the window'), 'the command line is let in')

  step('It asks, and there is nothing newer')
  await page.getByRole('button', { name: 'Check for updates' }).click()
  await says('This is the latest version.')

  step('It is offered a file that is not the one the release names')
  offered.version = NEWER
  offered.spoiled = `sefy-gui-v${NEWER}-x86_64-pc-windows-msvc.zip`
  await page.getByRole('button', { name: 'Check for updates' }).click()
  await says(`sefy ${NEWER} is out.`)
  await page.getByRole('button', { name: 'What is new…' }).click()
  await says('What is new.')
  must((await page.getByText('What was.').count()) === 0, 'it says what is new, and nothing this one has')
  const untouched = digests()
  await page.getByRole('button', { name: 'Update and restart' }).click()
  await says('sefy was not updated:')
  must(digests() === untouched && leftAside().length === 0, 'nothing was replaced')
  must((await say(sefy, ['status'])).includes('unlocked by the window'), 'and the vault is open as it was')

  step('It is offered the real one')
  offered.spoiled = null
  await page.getByRole('button', { name: 'Update and restart' }).click()
  const code = await Promise.race([firstEnded, sleep(120_000).then(() => 'still open')])
  must(code === 0, 'the older window closed')

  step('The newer one comes up by itself')
  await browser.close().catch(() => {})
  await connect(chromium)
  await page.getByText('notes.bak', { exact: true }).waitFor()
  must(!(await say(sefy, ['status'])).includes('unlocked by'), 'the vault is locked')
  await unlock()
  await says(`sefy ${NEWER}`)
  await allAre(NEWER)
  await until('the older ones are cleared away', () => leftAside().length === 0)
  await page.getByText('All items', { exact: true }).first().click()
  await page.getByText('first', { exact: true }).first().waitFor()
  console.log('   and the vault holds what it held')

  step('The command line updates under an open window')
  await install(OLDER)
  must((await say(window, ['--version'])).includes(NEWER), 'the installer leaves an open window alone')
  must((await say(sefy, ['--version'])).includes(OLDER), 'and puts the command line there')
  offered.version = NEWER
  await say(sefy, ['self-update', '--yes'])
  await allAre(NEWER)
  must((await page.getByText('notes.bak', { exact: true }).count()) + (await page.getByText('Settings', { exact: true }).count()) > 0, 'the window is still there')
}

async function throughTheCommandLine() {
  step('The installer of today')
  await install(OLDER)
  await allAre(OLDER)
  must((await say(sefy, ['self-update', '--check'])).includes('is the latest'), 'it asks, and there is nothing newer')

  step('It is offered a file that is not the one the release names')
  offered.version = NEWER
  offered.spoiled = mac ? `sefy_${NEWER}_aarch64.app.tar.gz` : `sefy_${NEWER}_amd64.AppImage`
  const untouched = digests()
  const refused = await say(sefy, ['self-update', '--yes']).then(() => '', (error) => String(error))
  must(refused.includes(offered.spoiled), 'it refuses, and says which file it is')
  must(digests() === untouched && leftAside().length === 0, 'nothing was replaced')

  step('It is offered the real one')
  offered.spoiled = null
  console.log(await say(sefy, ['self-update', '--yes']))
  await allAre(NEWER)
  await say(sefy, ['--password-env', 'REHEARSED', 'init'])
  must(leftAside().length === 0, 'nothing that was replaced is left lying about')
}

try {
  await (windows ? throughTheWindow() : throughTheCommandLine())
  step('Done')
} catch (error) {
  console.error(error)
  console.error(`asked of the releases: ${JSON.stringify(asked)}`)
  await page?.screenshot({ path: 'update-failed.png', timeout: 5000 }).catch(() => {})
  process.exitCode = 1
} finally {
  if (windows) {
    try {
      execFileSync('taskkill', ['/F', '/IM', 'sefy-gui.exe'], { stdio: 'ignore' })
    } catch {
      // None was running.
    }
  }
  server.close()
  process.exit()
}
