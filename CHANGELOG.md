# Changelog

All notable changes to this project are documented in this file.

A vault stays readable by every later sefy. The **file format** is frozen at
version 1; the **database schema** inside the ciphertext is versioned separately
and does move — 0.2.0 gave items an identity, 0.7.0 turned records into named
fields, 0.8.0 gave the vault a place to record facts about itself, 0.12.0 gave
every item a history of its contents — and an older vault is migrated in on
load.

What an *older build* makes of a migrated vault depends on the change. The
0.2.0 migration left everything readable by 0.1.x. The 0.7.0 one does not: a
login is a kind 0.6.0 has never heard of, so that build lists, exports and syncs
it while saying to upgrade before reading it — the forward-compatibility
contract from 0.6.0, not a break.

Any change that would break an existing file gets its own "Breaking Changes"
section here, with the migration path or a plain statement that there is none.
This paragraph survives regenerating the file.

## [0.25.0] - 2027-01-01

### Bug Fixes
- Take passwords out of the environment at the start
- Keep the person and the program out of a commit
- Stop the length of a vault from naming sefy
- Keep the vault's path out of the help
- Keep the place in the list, and offer early builds at the door

### Build
- Sign the Mac app whole, with nobody's name

### CI
- Give the test job its steps back
- Keep the X server up between the clipboard tests
- Release in one pass, by the line's standard 2027.1
- Give the vault the reader opens a login

### Documentation
- Add a page about the cryptography

### Features
- Wipe everything a vault leaves in memory
- Take a copy back on Ctrl+C, and reach Wayland
- Keep the file as it was before a newer schema
- Add self-update, with early builds for whoever asks
- Update sefy from the window
- Run the command line on any Linux
- Bring the desktop app on Windows as an archive
- Say when a master password is easy to guess
- Tell someone with no vault how one is made

### Testing
- Hold version 1 of the protocol to what 0.3.0 described
- Answer valid json whatever the vault is called
- Have an installed sefy update itself in CI
- List the digests without a tool of the shell

## [0.24.0] - 2026-12-30

Coming from 1Password or Proton Pass with everything, changing a password in one
command, and an end that reaches the remote copy too.

**`import` reads 1Password's `.1pux` and Proton Pass's export** (ADR-0017). Both are
archives with every kind of item, extra fields and attachments, where the CSV they were
read from before held logins alone. 1Password's previous passwords become versions in
an item's history. The archive is read in memory: nothing of it is unpacked to disk. An
error in a JSON file names the place in it and no longer quotes the value found there,
which could be a password.

**`gen --into ITEM`** puts a new password in place of the one an item has. The old one
goes to the item's history, and the answer says the command that brings it back.
`--field` picks another secret field.

**`edit --secret-env NAME=VAR`** takes a secret from the environment, as `add` does: a
script can change one without a terminal and without the value in a process listing.

**`audit` names logins kept with an `http://` address.** Addresses that never leave
your own network are left alone, and only the host is printed.

**`wipe --remote`** deletes the copy a transport holds along with the vault (ADR-0018).
That copy is fetched first and has to open with this vault's password; what it holds
that this vault does not, and what a delete leaves behind in that kind of place, is
said before the name is asked for. If it cannot be deleted, nothing is wiped. The
transports learned to delete in a way an older sefy passes over, so either can be
updated first.

**The window keeps a failed sync until it is read.** One that failed while the Sync
screen was elsewhere left no trace. Now the screen says it on coming back, with when
and why, until it is dismissed or another one starts.

**An operating system's error is printed once.** It came out twice, as in `cannot read
notes.bak: No such file: No such file`.

**Dependencies.** The week's updates, among them Tauri 2.13.1 and a replacement for a
yanked crate. The docs site takes css-what 8 and domutils 4 ahead of the packages that
ask for them, which closes nine advisories in its build tooling.

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database schema is
unchanged at 5. The plugin protocol is still version 1.

For code built on `sefy-core`: `Error::Io` carries what went wrong as `cause` instead of
`source`, since its message already says it; `plugin::Request::file` is an `Option`,
and a request is only written, not read; `plugin::Manifest` and `audit::Report` have
new fields.

## [0.23.0] - 2026-12-11

The repository on the line's standard, and a release that proves what it put out.

**Audits on every push and every Monday.** `cargo deny` holds the crates to the
advisory database and to the licenses the project accepts; `pnpm audit` and the same
license list hold the window's packages, and `pnpm audit` the docs site's. An advisory
with no fixed version yet is accepted in the configuration with its reason beside it -
three, all in the site's build tooling. Dependabot stays off (ADR-0016): dependencies
are updated by hand, in one commit, majors included.

**Dependencies.** rusqlite 0.44 brings the bundled SQLite past the C library's
advisory RUSTSEC-2026-0459; the refreshed lock closes the cookie, serde_json and url
advisories and four yanked crates. Tauri 2.13, windows 0.101, dowel-ui 1.5.

**The npm package carries the transports.** It kept `sefy` alone and deleted
`sefy-plugin-github` and `sefy-plugin-sftp` from the archive, so `sefy sync`
installed through npm had nothing to call. They stay beside the binary in the
package, and sefy runs with that directory at the end of `PATH`: found after any
installed by hand, removed with the package, always of the same release.

**The installers.** `install.ps1` unpacks with the system's `tar.exe`, by its full
path - `Expand-Archive` failed in Windows PowerShell started from PowerShell 7. With
`SEFY_NO_PATH=1` both installers put the binary alone into `SEFY_INSTALL_DIR` and leave
the `PATH`, the transports and the desktop app as they are.

**The release.** Nothing reaches crates.io or npm before the release page has every
file: the publish workflow waits for the release workflow on the tag's commit.
`release.toml` names the packages, the six files of the release page and the install,
for the line's release tooling; the tests hold the docs site's address and the
transports' versions in sample output to the release.

The mark's rasters and the executable's icon are drawn by `lyrn assets`, by the line's
rule. The `add` page names the options a script passes secrets through
(`--number-env`, `--cvv-env`, `--pin-env`, `--passphrase-env`) and `sefy add bank`;
the ssh-key guide adds a key the way `sefy add ssh-key` takes it now.

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database schema is
unchanged at 5.

The minimum Rust for `cargo install sefy` is 1.89, which rusqlite 0.44 needs.

For code built on `sefy-core`: `Vault::save` and `db::dump` take the vault and the
connection mutably - SQLite may hand back its own pages, and nothing may write to them
while they are read.

## [0.22.0] - 2026-12-11

The window and the command line on par for a single item and the vault's settings:
what was left to one of them, the other now does too (ADR-0015).

**Save as…** on a file's card is `sefy extract` from the window. The system's save
dialog offers the name the file was kept under and every kind of file, is told not to
add it to the recently used list, and forgets the folder once it closes. The window's
process writes the file; its bytes never reach the page.

`sefy extract` and Save as write through one function, `Vault::extract`: beside the
destination under a random name, flushed, then renamed over it. A file that is there is
replaced in one step and never left half written, and a failed write leaves nothing
behind. On Linux and macOS the file is readable by its owner alone.

**Bring back** beside each field of an earlier version is `sefy restore --field`: that
field takes the value it had then and the others keep theirs, without the value coming
to the page.

**`sefy settings`** shows and sets the two settings the window has under Settings: how
long the vault stays unlocked with nobody using it (`--lock-after`) and how long a copy
stays on the clipboard (`--clear-after`), to the same choices the window offers.

**Sync now** and **Push…** belong to the window's process: leave the Sync screen while
one runs and come back, and it still says so until it ends.

**Edit** says when the item changed elsewhere while the form was open - the command
line, a sync - and offers to start again from the item as it is now; if it was
deleted, it says that, and there is nothing to save to.

The npm package unpacks the Windows archive with the system's own `tar.exe`, by its
full path, rather than through PowerShell, which a PowerShell 7 session broke.

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database schema is
unchanged at 5.

`sefy extract` on Linux and macOS writes the file with mode `0600` instead of the
umask's; `chmod` it if something else is to read it.

## [0.21.0] - 2026-12-09

The window edits: **New item**, **Edit** and **Delete**, as the approved design has
them. Adding, changing and removing an item no longer needs the command line; taking a
file out of the vault and bringing back one field alone still do.

**New item** (Ctrl+N) offers the fields `sefy add` offers for the kind, with the same
help under each, and holds each value to the same shape: a one-time password key, a
card's `03/29`, a token's last day. A field left empty is not kept, and **Add a field**
keeps anything else. A file item takes a file from the system's dialog and is read
when it is saved. An empty vault now offers New item rather than sending you to a
terminal.

**Edit** turns the card into the same form. A secret already in the vault is not
brought onto the page to be edited: it says *unchanged*, and can be typed anew,
generated or removed. Only what you changed is saved, on top of the item as the file
has it then, so whatever the command line or a sync changed meanwhile and you left
alone keeps what they wrote, and whatever you changed keeps theirs in the history.

**Generate** beside a password, a Wi-Fi password or a key's passphrase is `sefy gen` -
random characters, pronounceable ones or words, the same defaults - and says how many
bits that is before anything is made. The password is made by the window's process
when you save and never shown in the form: Show or Copy it from the card. In place of
a password the item already has, that is a rotation, and the old one stays in the
history.

**Delete** asks as `sefy rm` does, saying how many earlier versions go with the item,
and that a copy of the vault elsewhere brings it back on the next sync unless it is
deleted there too.

For the library: `sefy_core::model::set_field` is the one rule for changing a field of
a record (it moved from the command line), `FieldSpec` says whether a value runs to
several lines and whether a generator may make it, and `Recipe::check`, `Recipe::bits`
and `Recipe::default` answer before anything is drawn (ADR-0014).

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database schema is
unchanged at 5; a vault the window writes is read and written by 0.20.0 as before.

`sefy_core::FieldSpec` has a new public field, `multiline`, so code that builds one
with a struct literal has to name it.

## [0.20.0] - 2026-11-06

The window stops being a place to read: it syncs, it brings back an earlier version
of an item, it sets how long the vault stays unlocked, and it wipes.

**Sync** lists every transport on the machine, working or not, and says why one
cannot be used. **Sync now** is `sefy sync`, and asks for the remote copy's own
password when this vault's does not open it; **Push…** is `sefy push`, for a first
copy, and asks first. What a sync brought is shown by title for as long as the vault
stays unlocked, with an item changed on both machines marked **kept both**: the name
goes to the other version, in the item's history.

**An item's history** is under its fields: every version, on which machine, which
fields it changed. A version reads by the same rules as the card, secrets named until
you ask, and **Bring back** makes it current, keeping what it replaced as a version of
its own.

**Settings** sets how long the vault stays unlocked and how long a copy stays on the
clipboard, changes the master password, says what `sefy status` says, and wipes,
taking the vault's name and the password typed. The two times are kept **inside the
vault**: there is still no settings file, the command line obeys them unless a flag
says otherwise (`agent --ttl`, `--clear-after`), and `sefy status` shows them. A merge
does not carry them, so each copy of a vault can have its own.

**A save no longer writes over a file it did not read.** Until now a command that
opened the vault and saved it later erased whatever was written in between, without a
word: `sefy edit` with a note open in an editor, two terminals, a sync client
replacing the file. Now it writes nothing and says to run it again, except `sefy edit`,
which goes on top of the file as it is and keeps what it replaced in the item's
history. The file's salt names its version, so nothing was added to the format
(ADR-0013). The window looks at the file every couple of seconds and keeps up with what
the command line wrote, which until now it did not see before the next unlock.

Also fixed:

- `sefy status | head -4`, and any printing command with nobody left reading, panicked.
  It now carries on quietly, and what it changes still gets saved.
- An empty `SEFY_VAULT` or `SEFY_AUTO_SYNC` stopped every command, including `sefy lock`,
  while parsing arguments. Empty now means not set.
- When Windows refuses the desktop app's installer, the one-line installer says so and
  finishes: the command line is in place by then. These installers are not code signed,
  and Microsoft Defender may stop one few machines have seen.
- A build for Linux from Windows looked for a resource compiler it had no use for.
- Versions the window writes now say which machine, as the command line's do.
- The window is on dowel-ui 0.43, with overlay scrollbars that move nothing when they
  appear.

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database schema is
unchanged at 5. The two new settings are entries in a table every build since 0.8.0
has, which an older build does not read and carries along.

A command can now fail with "changed on disk, run the command again" where it used to
overwrite. An older build goes on overwriting, as it always did.

## [0.19.0] - 2026-11-03

Asked once, for as long as you say: the master password in the memory of one
process, and commands that stop asking.

**`sefy agent`** asks for the password, checks it against the vault and leaves a
process holding it. Commands get what they need from that process until it locks:
after 15 minutes of nobody using the vault (`--ttl`), after 12 hours however busy
it has been, or at **`sefy lock`**. Locking wipes the password and ends the process,
with nobody having to ask, and a machine that sleeps through the time is locked
when it wakes. `--password-env` still means the password it names; `change-password`
and `wipe` always want it typed, and lock whatever was holding it.

**The password never crosses the socket.** What does is keys, one version of the
file at a time, since every write has a salt of its own: the file format is
untouched, and what the agent seals is a file the password alone opens. A command
sends nothing but a salt and checks the answer against the file, so there is nothing
to gain by posing as an agent, and a key from an agent that has since changed its
password does not get to seal the vault (ADR-0012).

**The window does the same while a vault is unlocked in it.** The command line stops
asking, with the same limits, and the window now locks by itself: pressing, typing
and scrolling count as someone being there, a one-time code running on a card does
not. `sefy lock` reaches it too. There is one window now: a second launch hands its
file over, and another file locks the vault that is open.

**`sefy status` says whether the vault is locked**, which one holds it and for how
much longer, and it no longer asks for the password to say so. `sefy doctor` says
who holds it.

The installers lock the vault before replacing the program. On Windows, before
updating through npm or cargo, run `sefy lock` yourself: a running program cannot be
replaced.

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database
schema is unchanged at 5.

**`sefy status` on a locked vault no longer asks for the password.** It prints the
file, its size and `lock locked`, and exits zero. A script after the counts passes
`--password-env`, as it had to, or runs `sefy agent` first.

**`sefy-core` library:** a new `agent` feature (`agent::Keeper`, `agent::Client`,
`agent::serve`) and a `keys` module (`KeySource`, `FreshKey`, `Opener`), with
`Vault::open_through` and `Opener::opens`. `pull`, `sync`, `preview_pull`,
`preview_sync` and `Fetched::open` take `impl Into<Opener>`, which a password in a
byte slice still is. `Error` gained `KeysGone`, `KeysChanged` and `PasswordNeeded` -
a match over `Error` without a wildcard arm needs them.

### Build
- Lock the vault before an installer replaces the program

### Features
- Hold the master password in an agent, and give out keys
- Add sefy agent and sefy lock, and the lock state in status
- Answer the command line from the window, and lock when idle

## [0.18.0] - 2026-10-28

The window becomes something to use, and this is the first release that
carries it.

**The desktop app browses, searches and copies.** A rail of kinds and tags, a
list searched the way `sefy find` searches - with titles that match ahead of
matches inside - and an item opened the way `sefy show` prints it: every
secret named and hidden until Show. Copy puts the field on the clipboard from
the program itself, never through the page, counts the 45 seconds down in
amber, and takes it back - also at lock and when the window closes. A
one-time password shows and copies its code, never its key. Adding and
editing items stay on the command line.

**Quick search from anywhere.** Ctrl+Alt+Space (Cmd+Shift+Space on macOS)
brings up a search line over whatever is on the screen, and Enter copies what
`sefy get` would take. It shows nothing until something is typed, exists only
while a vault is open, and over a locked vault brings the main window forward
instead.

**Copies stay out of the clipboard history.** Every copy - `get`, `otp`,
`fill`, `gen` and the window's - is marked as a secret. On Windows it no
longer lands in the Win+V history or the cloud clipboard, where 0.17 left it
after "clipboard cleared"; macOS and Linux get the marker their clipboard
managers read.

**The window ships.** Releases carry a per-user installer for Windows,
`sefy.app` for macOS and an AppImage for Linux, and both one-line installers
put it beside the command line - no administrator asked. The program is
`sefy-gui`, so it never takes the command line's name (ADR-0011).

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database
schema is unchanged at 5.

**`sefy-core` library:** the clipboard mechanism moved in, behind a new
`clipboard` feature (`clipboard::Clipboard`, `clipboard::Held`), and `Error`
gained a `Clipboard` variant - a match over `Error` without a wildcard arm
needs one.

### Build
- Ship the desktop app with releases and installers

### CI
- Build with the newest Node 22 Astro accepts

### Features
- Keep copied secrets out of clipboard history
- Browse, search and copy items, with quick search

## [0.17.0] - 2026-10-22

The first window over the same vault, and a core that says once what the
command line and the window both show.

**`sefy status` has a `sealed` line**: the key derivation and what it costs,
the cipher and the file format - `Argon2id (64 MiB, 3 passes, 4 lanes),
XChaCha20-Poly1305, format v1` - read from the numbers the key derivation runs
on rather than from a sentence written beside them.

**A desktop app has started**, in `gui/`, on Tauri and the line's design
system. It unlocks a vault and describes it the way `sefy status` does; the
items themselves are the next version. It is built and tested in CI on all
three systems and not released yet - see CONTRIBUTING to run it from source.
It keeps no list of the vaults it has opened, and on Windows its file dialog
is told to leave no trace of the file in the system's own lists either
(ADR-0010).

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database
schema is unchanged at 5.

**`sefy-core` library:** additions only - `Vault::status` and `Status`,
`Stats::written_by_newer`, `format::SEALING` and `Sealing`, and
`clipboard::HOLD_SECONDS`, the clipboard lifetime the CLI's `--clear-after`
defaults to.

### Features
- Describe a vault's status and sealing in one place
- Start the desktop app on Tauri and dowel

## [0.16.0] - 2026-10-16

An end for a vault, when one is needed: everything of it sefy wrote on this
disk, destroyed on purpose, with a plain account of what no program reaches.

**`sefy wipe`** asks for the master password, lists every file it will
destroy - the vault, the copies kept beside it before a merge, and the
temporary file of a save that crashed - and goes ahead only once the vault's
file name is typed back. Each file is overwritten in place with random bytes, synced and
deleted. There is no `--yes`, and without a terminal it refuses before it asks
for the password, even when the name arrives on stdin. A file it cannot
overwrite is left as it was and named, the rest are destroyed anyway, and the
exit status is `1`. The remote copy is not touched; the wipe says which
transport last carried the vault.

The overwrite reaches the blocks the file system shows for each file. An SSD,
a copy-on-write file system, a snapshot, a backup, a synced folder's history
and every earlier save can keep older blocks of the vault; the reference page
and the threat model say so.

### Fixed

- **The `--editor` draft is overwritten where it is.** It used to be truncated
  before the zeros were written, which handed its blocks - holding the note in
  the clear - back to the file system first. It is now overwritten in place
  with random bytes, like a wiped vault, and a draft that cannot be is named
  on stderr.

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database
schema is unchanged at 5.

**`sefy-core` library:** new `wipe` module (`parts`, `destroy`, `Part`, `Role`,
`Wiped`) and `Vault::wipe`, which consumes the vault.

### Features
- Destroy a vault on purpose with `sefy wipe`

## [0.15.0] - 2026-10-13

An audit that stays home: what in the vault deserves a second look, worked out
on this machine from the vault alone, and a date on every record that says when
it stops working.

**`sefy audit`** names the passwords that are easy to guess (zxcvbn below 3 of
4, with the record's own title, login and address counting against it), the
ones shared by more than one item, and the ones that have had their value for
over a year - read from the history, so a new address for a login does not make
its password any younger. It names a card, a token, a key or an account kept in
two items, and every record past or within 30 days of its date. Nothing is
looked up anywhere, and no value is printed: places, not secrets. The exit
status is `1` when it finds anything, so a scheduled audit is a check.

What is checked is the template's word: each field of a kind now says whether
it is a password someone chose, a secret someone issued, or nothing to audit. A
PIN and a CVV are not checked - every PIN is four digits.

**`expires`**, on any record, is the last day it works: `2027-01-31`, or a
month, `2027-01`, the way a card prints it. `add` and `edit` refuse a value that
is not a date and read a card's `01/27` as its month. `show` says how far off it
is, and `get`, `open`, `fill`, `otp` and `run` warn on stderr when a record is
past it or within 30 days of it. `fill` hands a card's month to a form as
printed. A KeePass entry's own expiry comes in as `expires` and goes back out as
one; a Bitwarden card's month and year come in as its `expires`.

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database
schema is unchanged at 5; checked both ways with the published 0.14.0 binary.

**A card's date is `expires`, no longer `expiry`.** One name for one thing on
every kind, kept as a month rather than as typed. `sefy add card --expiry` is
now `--expires`. Nothing needs migrating: a card stored, kept in history or
exported with `expiry` reads with its date under the new name. A printed date
that is not one - a year on its own - stays as an `expiry` field, and `audit`
names it. 0.14.0 opens a vault 0.15.0 has written and shows a card's `expires`
as an extra field, but no longer fills it; and 0.14.0 merging a card that
0.15.0 edited may call it changed on both sides, keeping the other copy current
and its own in the history. Update every machine that shares a vault.

**`sefy-core` library:** `FieldSpec` gains `audit: AuditAs`; `FieldSpec::new`
is private, as before. New: the `audit` module (`audit()`, `Report`, `Weak`,
`Old`, `Due`, `Unreadable`, `Place`), the `expiry` module (`Expiry`,
`normalize`, `of`, `Stated`), `model::normalize_value`, `AuditAs::of`, and
`Error::UnreadableExpiry`.

### Features
- Audit the vault, and give every record a date it stops working

## [0.14.0] - 2026-10-09

Syncing without surprises: see what a sync would do before it does it, have
it happen after every change without being remembered, and keep a way back if
a merge ever goes wrong.

**`--dry-run`** on `sync`, `pull` and `merge` fetches what it needs, runs the
merge on a copy of the vault held in memory, and names every item it would
touch - for a sync, on both sides: what would come here and what the remote
copy would gain from the push. It is the merge itself, so it cannot disagree
with what the real command then does. Nothing is written, nothing is sent, and
no transfer is recorded.

**A copy before every merge.** Before a merge, a pull, a sync or an import
changes the vault, the file as it was is kept beside it as `FILE.1`, older
copies moving to `FILE.2` and `FILE.3`. The copy is the sealed file byte for
byte, named after the vault with nothing that says sefy. A change that touches
nothing keeps no copy; a copy that cannot be made stops the change before it
writes. `change-password` re-seals the copies under the new password, and
`status` says how many there are.

**`--auto-sync on`**, or `SEFY_AUTO_SYNC=on`, ends every command that changed
the vault with the sync `sefy sync` would run here - same transport, same
remote name. The change is on disk first: a sync that fails warns on stderr and
the command still succeeds. After `change-password` the remote copy is opened
with the old password and replaced under the new one.

**`sefy doctor`** checks what sefy needs on this machine: the vault opens and
so do its copies, the plugins answer, the transport fetches the remote copy -
into a scratch file - and that copy opens and is compared both ways, auto-sync
would work, the clipboard is there. Nothing is changed or sent, and the exit
status is `1` when a check fails.

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database
schema is unchanged at 5; checked both ways with the published 0.13.0 binary.
The copies beside a vault are vault files like any other.

**Behaviour:** a merge, a pull or an import that changes nothing no longer
rewrites the vault file; one that changes something leaves `FILE.1` beside it.

**`sefy-core` library:** `MergeReport.added` and `.updated` are lists of
`MergedItem` (id and title) instead of counts, and `MergeReport` gains
`kept_copy` and `changed()`. `ImportReport` gains `kept_copy`.
`Vault::change_password` returns a `PasswordChange` saying which copies it
re-sealed and which it left. New: the `copies` module, `merge::preview`,
`sync::fetch` and `Fetched`, `sync::preview_pull`, `sync::preview_sync` and
`SyncPreview`, `sync::both_ways`, `Vault::writes`.

### Features
- Preview merges, keep copies before them, sync after writes

## [0.13.0] - 2026-10-05

A vault is not a trap in either direction: what KeePass, Bitwarden or a
browser holds comes in with one command, and what sefy holds leaves in a form
they read.

**`sefy import`** tells the format from the file - a sefy export, KeePass XML
(KeePass 2 or KeePassXC), a Bitwarden JSON export, or a CSV of passwords from
Chrome, Edge, Firefox, Safari or a password manager - and maps each entry onto
a sefy kind: logins, notes, cards, SSH keys, bank accounts. Folders, groups and
collections become tags. Earlier contents the other program kept arrive as the
item's history: a KeePass entry's history snapshots, and Bitwarden's password
history, including the old values of hidden fields. An entry with an identity
in its source - a KeePass UUID, a Bitwarden id, Firefox's guid - keeps it, so
importing the same file twice adds nothing the second time.

Nothing is dropped in silence. The import names every entry that did not come
across exactly as it was: left behind (a trash, a recycle bin, a type sefy does
not know), brought in part (a passkey, a Bitwarden linked field, an attachment
KeePassXC's XML leaves out), or brought in another shape (an identity or a
passport as a note listing its fields, a KeePass attachment as a file item, a
one-time password key sefy cannot read as a field named `otp`). CSV columns
that are a browser's own bookkeeping are listed as left out; any other column
is kept as a field. The last line reminds you that the file you imported from
is still on disk in the clear.

**`sefy export --format keepass|csv`** writes KeePass XML, which KeePass 2,
KeePassXC and Bitwarden import, or the CSV every browser imports. KeePass XML
carries every kind - the sefy kind travels in the entry's custom data, so a
card that goes to KeePass and comes back is a card - and one-time password keys
the way each program keeps them natively. A CSV carries logins, and the export
says on stderr what it had no place for. **`--with-history`** adds every item's
earlier versions to sefy's JSON or KeePass XML; without it an export holds the
current contents only.

Checked against KeePassXC 2.7.12: a vault exported as KeePass XML imports
there with every field, the one-time codes it shows match sefy's, and its own
XML export comes back into sefy identical - kinds, identities, times and
history - apart from attachments, whose bytes KeePassXC's XML does not carry.

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database
schema is unchanged at 5.

**Export files: none.** sefy's JSON is still `sefy_export: 1`. Each entry now
also carries `created_at`, `updated_at` and `version` - the identity of its
current contents - and with `--with-history`, `history`. An export imported
into another vault can therefore be merged with the one it came from later
without a false conflict. Every new key is optional on the way in, and 0.12.0
imports a file written by this build, taking the current contents and leaving
the rest; this build imports one written by 0.12.0. Both checked with the
published 0.12.0 binary.

**`sefy import`:** a file that is none of the four formats is refused as "not
a file sefy can import" rather than "not a sefy export", and the summary line
names the format and the kinds added.

**`sefy-core` library:** `exchange::export(vault, target)` takes a `Target`
(`Sefy { history }`, `KeePass { history }`, `Csv`) and returns `Exported` -
the text and an `ExportReport`. `exchange::import(vault, text)` takes the
file's text and detects its format; `exchange::detect` is public.
`ImportReport` now holds `format`, `added` by kind, `skipped`, `versions`,
`notices` and `columns_left_out`; `unsupported` became notices with
`Outcome::NotImported`. `from_json` and `to_json` are gone. `ExportItem` gains
`created_at`, `updated_at`, `version` and `history` (`ExportStamp`,
`ExportVersion`). `Error::UnreadableExport` became `UnreadableImport`, and
`Error` gains `UnrecognizedImport`, `SealedImport` and `Unexportable`. The new
`time` module holds the calendar arithmetic, and `Totp` gains `from_parts` and
`stored`.

### Documentation
- Introduce imports from other password managers and the export formats

### Features
- Read and write KeePass, Bitwarden and CSV exports

## [0.12.0] - 2026-09-29

Every value keeps its past: an edit keeps what it replaced, and a merge that
has to choose keeps what it did not choose.

**`sefy history`** lists the earlier versions of an item's contents, oldest
first: when each was written, on which machine, and which fields it changed.
`sefy history mail 2` compares version 2 with what the item holds now. Text is
compared line by line, with long unchanged stretches of a note folded, and a
secret is only ever said to have changed. Neither the listing nor a comparison
prints a secret value, old or current.

**`sefy restore`** brings a version back: `sefy restore mail 2`, whole, or
`--field password` alone, with every other field left as it is now. That
covers a password changed in the vault that the site never accepted, and a
one-time password key replaced before the site confirmed the new one. A restore
is an edit like any other, so it can itself be undone.

A version is a state of the **contents**: a note's text, a record's fields, a
file's bytes. A new title or new tags make no version, and restoring does not
bring an old name back. `show` says when an item has earlier versions, and `rm`
says how many will go with it.

**Merge decides by versions, not by clocks.** Each side knows which versions its
contents have been through, so "the other copy is behind" and "both copies
changed" can be told apart, and only the second is a conflict. A conflict no
longer adds a second item called `… (conflicted copy)`. The copy changed more
recently is current, on a tie this one, and the other is kept in the item's
history, marked with the machine it was written on. History travels with a
sync and is kept once however often it arrives, so a conflict settled on one
machine reaches the others as history rather than as a new conflict.

### Fixed

- **A merge no longer overwrites a local edit when the other side is newer.**
  When both copies had changed an item and the incoming one was more recent,
  the local contents were replaced and nothing was kept. The local version now
  stays in the item's history.

### Breaking Changes

**Vault files: none.** The file format is still version 1. The database schema
moves from 4 to 5: a `versions` table, and four columns on `items` naming the
version their contents are. A vault from an earlier release is migrated on open,
and each item's contents become its first version. Two copies of one old vault
migrated on different machines give those versions the same identity, so the
first edit after upgrading both does not read as a conflict. We checked with the
published 0.11.1 binary, in both directions: 0.11.1 created a vault, this build
edited it, 0.11.1 read it, edited, added and removed items, and this build read
everything back with the history intact. What 0.11.1 does to a migrated vault is
the same as ever: its edits keep nothing, its removals take the history with
them, and its merges settle conflicts the old way.

**`sefy merge`, `pull` and `sync`:** a conflict ends in the history, not in a
`(conflicted copy)` item. Scripts that looked for that title will not find it.

**`sefy-core` library:** `Conflict` carries `id` and `current: Side` instead of
`kept_as`, and `MergeReport` gains `versions`. `Vault` gains `set_device`,
`history`, `earlier_versions` and `restore`, and the new `history` module holds
`Version`, `compare`, `changed`, `lines` and `text_of`. `db::insert_item`,
`insert_item_with_uuid` and `update_item` take the new version's origin.
`Error` gains `VersionNotFound`, `FieldNotInVersion` and `UnreadableVersion`.
Code that matches `Error` exhaustively has to follow.

### Documentation
- Build the site without warnings
- Introduce history in the readme, landing page, guides and concepts

### Features
- Keep earlier versions of every item's contents

## [0.11.1] - 2026-09-26

### Fixed

- **The npm launcher no longer dies on Ctrl+C.** Ctrl+C reaches every process
  on the console, and the `sefy-cli` launcher used to exit at once. The prompt
  came back while `sefy run` and its command were still running, and the
  command's exit status was lost. The launcher now waits for sefy and ends the
  way sefy ended. Installs from crates.io, the installers and the release
  archives were never affected.

## [0.11.0] - 2026-09-26

Secrets for a process: a script gets its token from the vault, not from a
`.env` file or an `export` in the shell history.

**`sefy run`** starts a command with secrets in its environment:
`sefy run -e GITHUB_TOKEN=github -e DB_USER=db#login -- ./deploy.sh`. Each
`--env` sets one variable from one item. The value is what `get` would take,
the item's own secret, and `#FIELD` names another field of a record. Every
variable is settled before the command starts. A reference that matches
nothing or several items stops the run, so the command never starts with half
of what it needs. The variable that carried the master password is left out of
the command's environment: the command was given a token, not the key to the
whole vault.

The command behaves as if it had been typed on its own. On Linux and macOS
sefy replaces itself with it, so signals, job control and the exit status are
the command's. On Windows sefy starts it, leaves Ctrl+C to it and exits with its
status. A bare name is found the way a shell finds it, so `npm`, `pnpm` and
other `.cmd` tools work as typed. When the command never ran, the exit status
says why, the way `env` does: 125 when sefy could not set the variables, 126
when the program would not start, 127 when there is no such program.

### Fixed

- **The master password is asked for with stdin piped.** The prompt reads the
  terminal itself, yet sefy refused to ask whenever stdin was not a terminal.
  Now `echo text | sefy add note draft` and `cat data | sefy run ...` ask as
  they should. With no terminal at all, sefy still refuses rather than hanging.
- **`get --field` on a note is refused.** It used to hand back the note's text
  and ignore the field. Someone who names a field expects a record, and the
  text may not be what they meant to take.

## [0.10.0] - 2026-09-24

Two-factor sign-in without a second app, and three more kinds of record.

**`sefy otp`** makes the one-time code a site asks for after the password, and
puts it on the clipboard with the same timeout `get` uses. It says how many
seconds the code has left. `--set` stores the key the site shows when
two-factor sign-in is turned on and answers with the first code in the same
command, because that is what the site asks for next. Either shape works: the
`otpauth://` link inside the QR code, or the text key printed beside it. A
link is kept word for word, so its issuer, digits, period and hash are the
site's own. A text key is kept without the spaces it was printed with.
`--qr` draws the key as a QR code for an authenticator app on a phone. The
picture is the key, so it is drawn only on a terminal and wiped from the screen
and the scrollback once Enter is pressed. Codes follow RFC 6238, with SHA-1,
SHA-256 or SHA-512, and the tests check them against the RFC's own vectors.

**`sefy fill`** hands over a record's fields one at a time, in the order a
form asks for them: a login gives its login, then its password, then a fresh
code. Enter moves to the next. The code is made when its turn comes, so time
spent on the first two fields does not eat into it. The kind decides what is
filled, from the template: a card gives number, holder, expiry and CVV, but
never its PIN.

**Wi-Fi networks, API tokens and bank accounts** join notes, logins, cards,
ssh keys and files: `sefy add wifi`, `add api-token`, `add bank`. They take
public fields as `--set NAME=VALUE` and ask for secret ones in turn, or read
them with `--secret-env NAME=VAR`. A secret passed with `--set` is refused,
because the shell history already has it.

A one-time password key is now checked on every way in: `add login --totp`,
`edit --set`, `edit --set-secret` and `otp --set`. A key that cannot make a
code is found out while the setup page is still open. An empty answer to a
secret prompt now leaves the field out for every kind; cards and ssh keys used
to store an empty string. Two error messages about
items from a newer sefy were printed with stray indentation in the middle;
they no longer are.

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database
schema is still 4. A Wi-Fi network, an API token or a bank account is a kind
0.9.0 has not heard of: that build lists, exports and syncs one, can retitle
and retag it, and says to upgrade before reading it - the forward-compatibility
contract from 0.6.0. We checked with the published 0.9.0 binary, in both
directions: 0.9.0 created a vault, this build added the new kinds and made a
code from the key 0.9.0 stored, 0.9.0 wrote to it again, and this build read
everything back.

**`sefy-core` library:** `ItemKind` gains `Wifi`, `ApiToken` and `Bank`, and
`ItemKind::known` returns eight kinds. `FieldSpec` gains `fill`, and `Template`
gains `fill_order`. `Error` gains `InvalidOtpKey`. The new `otp` module holds
`Totp`, `Algorithm`, `normalize` and `FIELD`. Code that matches `ItemKind` or
`Error` exhaustively has to follow.

### Documentation
- Document one-time passwords, fill and the new kinds of record

### Features
- Make one-time password codes and add wifi, api-token and bank records
- Add sefy otp, sefy fill and the wifi, api-token and bank kinds

## [0.9.0] - 2026-09-22

New passwords, made where they are kept.

**`sefy gen`** makes a secret and puts it on the clipboard, with the same
timeout `get` uses. It needs no vault. There are three recipes: random
characters (the default: 20 of them, every class that is in appearing at least
once), pronounceable consonant-vowel strings for secrets that are read out, and
**diceware passphrases** (`--words N`) for secrets typed by hand, such as a
master password. The word lists are built into the binary: the EFF large list
for English, and Russian Diceware 4d6 for Russian, where `ё` is written as `е`
so a keyboard layout cannot turn a correctly remembered phrase into a failed
sign-in.

**`--save TITLE`** keeps the result as a new login in the same gesture, with
`--login`, `--url` and `--tag` for the rest of the record. The record is written
before the clipboard is touched, and a wrong master password stops the command
before anything is generated. A password a site has already accepted should
never exist only on a clipboard.

**Each secret reports its strength twice.** The first figure is its entropy in
bits, which is exact because it is counted from how the secret was drawn. The
second is a 0-4 score from **zxcvbn**, worked out offline. zxcvbn judges a
string by how it looks, and it rates two words from the list at the top of its
scale. So for a generated secret the score is capped by the entropy: two words
are 26 bits, and they score as 26 bits. Anything under 64 bits also gets a
warning: that is enough behind a site that limits sign-in attempts, but too few
for a master password, which can be attacked offline.

Every draw comes from the operating system's random source. Each choice is
made by rejection sampling, never by a bare modulo, and the tests are shown to
fail when either guarantee is removed.

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the database
schema is still 4. A login saved by `gen` is an ordinary login. We checked with
the published 0.8.0 binary, which shows a record `gen --save` wrote, hands back
its password and writes to the same vault. The new build then reads everything
back.

**`sefy-core` library:** additions only. The new `generate` module holds
`Recipe`, `Classes`, `Language`, `Generated`, `generate` and `OFFLINE_BITS`.
The new `strength` module holds `Strength`, `estimate` and
`estimate_generated`. `Error` gains `GeneratorLength`.

### Documentation
- Make the readme a shopfront
- Drop the duplicate heading and lead with the promise
- Introduce gen in the readme, landing page and getting started

### Features
- Generate passwords and passphrases, and estimate strength offline
- Add sefy gen

## [0.8.0] - 2026-09-16

Three ways into a vault that do not require remembering exactly what you called
something.

**`sefy` on its own** opens a picker: type a few letters, press Enter. The
command line is exact and remembering is not — `sefy get github-work` only
helps someone who knows the title is not `github (work)`. It appears only when
there is a terminal at both ends; run from a script it says so and stops,
rather than drawing a prompt into a pipe and waiting for a keystroke that never
comes. `find` is unchanged and still always prints a listing, so a script and a
person get the same command.

**`sefy open`** does the two halves of signing in at once: the browser loads
while the password waits on the clipboard, with the same timeout `get` uses.
Only `http` and `https` addresses are opened — a `file:///` path or a
`javascript:` string is something a launcher would act on and is not a site a
login belongs to, so sefy shows what is stored and refuses.

**`sefy status`** answers the question asked after a new machine, a restore or a
week away: the file being used, how many items and of what kinds, how many
tags, the schema version, the installed transports, and when this vault last
reached a remote. It never prints a title or a value — a status is often read
with somebody else in the room.

That last line is new information, so the vault now records it. It lives inside
the sealed file rather than beside it: sefy keeps nothing on disk but the vault
and its transports, and a state file next to a vault would annotate the one
file that is deliberately unremarkable. It also travels — copy a vault to
another machine and it still knows when it last synced, because that is a fact
about the vault rather than about the computer holding it.

### Breaking Changes

**Vault files: none.** The file format is still version 1 and the file on disk
does not change shape. The database schema inside the ciphertext goes from 3 to
4, adding a small table for facts about the vault itself; a vault written by an
earlier release is migrated when it is opened and there is nothing to do by
hand.

**A migrated vault stays usable by 0.7.1.** Unlike the 2 → 3 move, this one
takes nothing away and renames nothing: 0.7.1 does not know the new table,
writes into the ones it does know, and leaves the rest as it found it. Checked
with the published 0.7.1 binary in both directions — it opens a migrated vault,
lists it, writes into it, and the newer build reads back both the new items and
the record of the last sync. A vault written before 0.8.0 reports `never`,
which is the honest answer.

**`sefy-core` library.** `sync::push` now takes `&mut Vault` rather than
`&Vault`: it records the transfer and saves before handing the file over, so
that the copy arriving at the remote carries the note about its own journey.
`Vault` gains `stats`, `last_sync` and `record_sync`, and the crate exports
`Stats` and `SyncStamp`.

### Features
- Record when a vault last reached a remote
- Add sefy status
- Add sefy open
- Open a picker when sefy is run with no command

### Testing
- Hold the docs site's mark to the repository's
- Hold every command to having a reference page

## [0.7.1] - 2026-09-16

A patch about the two things that meet a new user first: the icon on the file
they downloaded, and what the installer does to their machine.

sefy has carried a mark since 0.1.0, exported to a multi-size `.ico` and read
by nothing — the CLI had no build step for it, and a Windows executable with no
icon resource gets the generic one in Explorer, on a pinned shortcut and in the
properties dialog. It now carries the mark, and carries the right drawing at
each size: the filled tile up to 27px, the outlined tile to 63, the full mark
above. The exporter had been taking the smallest master for every size, so a
256px icon was a flat teal lozenge; that is fixed with it, along with the
directory order, which was smallest-first where some readers take the first
entry as the window icon.

The Windows installer no longer damages the user PATH. Writing it through the
.NET environment API — the obvious way, and what the script did — reads entries
like `%JAVA_HOME%\bin` expanded and writes the whole value back as a plain
string, so every such entry freezes at whatever the variable held during the
install and stops following it afterwards. The install succeeds, sefy runs, and
some unrelated program breaks weeks later. It now reads the value unexpanded,
writes it back with its type intact, and tells running shells, so a terminal
opened right after installing finds `sefy` without a sign-out.

Nothing about the vault file, the schema or any command changes.

### Bug Fixes
- Stop the Windows installer flattening the user PATH

### Features
- Give the executable its mark, one level per size

### Testing
- Hold the installers' example tag to the current release

## [0.7.0] - 2026-09-01

A login, a payment card and an SSH key differ in which fields they carry and
which of those are secret — not in how they are stored. From this release every
such record is an ordered set of named fields, and a kind of record is a
template over them rather than a table, a payload variant and a branch in every
function that reads an item. `card` and `ssh-key` arrive as two entries in that
template list; the next kind costs the same.

A field carries its own secrecy rather than having it looked up by name, so a
field no template mentions — one you add with `edit --set`, or one a future sefy
wrote — is still hidden when it should be. `sefy get --field` accordingly takes
any field name instead of four fixed ones, and without it takes what the kind is
mostly about: a login's password, a card's number, an SSH key's private key.

The kind `credential` is renamed to `login`. The old name still **parses**
everywhere it used to appear — in vaults, in exports, as `--kind credential`,
and as `sefy add credential` — but it is no longer **written**.

### Breaking Changes

**Vault files.** The file format is still version 1 and nothing about the file
on disk changes shape. The database schema inside the ciphertext goes from 2 to
3: a vault written by 0.6.0 or earlier is migrated when it is opened, with each
`credentials` row becoming fields in the same order and an absent optional
producing no field rather than an empty one. There is nothing to do by hand.

**A migrated vault is not fully readable by 0.6.0.** A login is a kind that
build has never heard of, so it lists the item, exports it, merges it and says
to upgrade before reading it — the forward-compatibility contract added in
0.6.0, working as intended. Nothing is lost and the newer build reads
everything, but if you sync a vault between machines, upgrade both.

**`sefy edit` lost its per-field credential flags.** `--login`, `--password`,
`--url`, `--totp`, `--notes` and `--item-password-env` are replaced by:

- `--set NAME=VALUE` — set a field; a field the record lacks is added.
- `--set-secret NAME` — prompt for the value and mark the field secret.
- `--unset NAME` — remove a field.

`sefy edit mail --login someone` becomes `sefy edit mail --set login=someone`.
`sefy add login` keeps `--item-password-env`; only `edit` lost it.

**`sefy-core` library.** `Payload::Credential` and the `Credential` struct are
gone, replaced by `Payload::Fields { kind, fields }` over the new `Field { name,
value, secret }`. `ItemKind::Credential` is now `ItemKind::Login`, joined by
`Card` and `SshKey`. `ItemKind::parse` still accepts `"credential"`.

### Documentation
- Describe records, their fields and the 0.7.0 migration

### Features
- Make a record a set of named fields
- Add card and ssh-key, and edit records field by field

### Testing
- Let the transport gate tell ssh-key from ssh

## [0.6.0] - 2026-08-27

### Bug Fixes
- An item from a newer sefy no longer breaks the vault it sits in

### Documentation
- Publishing a crate by hand does not connect it to this repository
- Say what holds when two machines run different versions
- V0.6.0

## [0.5.0] - 2026-08-21

### Documentation
- Note that a new crate's first version goes up by hand

### Features
- A transport that keeps the vault on a server over SSH

## [0.4.0] - 2026-08-21

### Bug Fixes
- Keep both versions when two edits share a timestamp
- Commit as sefy rather than as whoever is at the keyboard

### Documentation
- The landing page lists syncing among what sefy does

### Features
- Move a vault through a transport without opening it to one
- Push, pull and sync a vault through a transport
- A transport that keeps the vault in a git repository

### Refactoring
- One rule for what name addresses a plugin

### Testing
- Find the fixture transport the way a real one is found
- Put the fixture transport where macOS looks for one

## [0.3.1] - 2026-08-19

### Bug Fixes
- Point Windows shells at the PowerShell installer

## [0.3.0] - 2026-08-16

### Documentation
- Changelog and stability note for v0.3.0

### Features
- Let transports carry the vault without seeing it

### Testing
- Make the fixture plugin need nothing on PATH

## [0.2.0] - 2026-08-12

### Bug Fixes
- Declare the MSRV that actually builds
- Collapse a nested if into a let chain
- Give an identity to rows an older build inserted

### Documentation
- Add the Guides section
- Give every command its own page
- Changelog and README for v0.2.0

### Features
- Add one-line installers for Windows and Unix
- Give items an identity and merge two vaults on it

## [0.1.2] - 2026-08-10

### Bug Fixes
- Put the README back in the package

### CI
- Publish on tags again

## [0.1.1] - 2026-08-10

### Bug Fixes
- Publish as sefy-cli, not sefy

## [0.1.0] - 2026-08-09

### Bug Fixes
- Align the labels in sefy show

### Build
- Set up the release pipeline for v0.1.0

### CI
- Run fmt, clippy and tests on Linux, macOS and Windows
- Publish by hand for the first release

### Documentation
- Add MIT license and project readme
- Add lacodda line brand assets and readme banner
- Add the documentation site and brand rasters
- Stop the home page title rendering as "sefy | sefy"

### Features
- Rewrite the vault as a library with modern cryptography
- Resolve items by id, exact title or search text
- Add the sefy command-line tool
- Export and import a vault as plain JSON
- Clear the clipboard after a timeout
- Add export, import and $EDITOR support

### Testing
- Explain why the truncation test uses multi-byte data

