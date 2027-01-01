---
title: The desktop app
description: The same vault in a window - browse and search it, add and change items, copy a secret without it touching the screen, sync it, set how long it stays unlocked, and find an item from anywhere with quick search.
---

The desktop app is the same vault as the command line, in a window: the same
file, the same core, the same rules about what leaves it. It opens a vault,
lists what is in it, shows one item and its history at a time, adds, changes and
deletes items, copies a field to the clipboard, syncs, and looks after the vault
itself.

## Install

The one-line installers from [Getting Started](/sefy/getting-started/#install)
put the desktop app beside the command line:

- **Windows** - `sefy-gui.exe` beside `sefy.exe`, in
  `%LOCALAPPDATA%\Programs\sefy`, and sefy in the Start menu. No administrator is
  asked for. The page in the window is drawn by Microsoft Edge WebView2, which
  Windows 11 has, and Windows 10 gets with its updates.
- **macOS** - `sefy.app` in `~/Applications`.
- **Linux** - an AppImage in `~/.local/share/sefy/`, a menu entry, and
  `sefy-gui` on your `PATH`. The AppImage needs FUSE 2 (`libfuse2`).

The program is `sefy-gui`, so it never takes the command line's `sefy` on
`PATH`.

Without the one-line installer, take the desktop app from
[Releases](https://github.com/lacodda/sefy/releases/latest): the archive with
`sefy-gui` in its name for Windows, the `.AppImage` for Linux, the `.app.tar.gz` for
macOS. It is one program, and runs from wherever you put it.

### Updating

**Check for updates**, under **Settings**, asks whether there is a newer sefy, shows
what it brings, and at a press puts it in place of this one: the window, the command
line and its transports together. Nobody asks for you: see
[`self-update`](/sefy/reference/self-update/), which does the same from a terminal.

The new version is brought while you go on working, and takes over at the end. By
then the vault is locked and the clipboard cleared, and the new window opens on the
same file, waiting for the password. An update that does not work out leaves this
version as it was, and says why.

A vault written by a newer sefy cannot be opened by an older one. The screen that says so
has **Check for updates** too.

Running the one-line installer again also updates. It leaves a window that is open
alone, and says to close it first.

### If Windows refuses the window

sefy is not code signed, and a security program may stop a file few machines have
seen yet. The one-line installer then says so, without treating it as the end: the
command line is already in place by that point and works without the window. Nothing
about the vault format depends on the desktop app.

Do not turn your protection off for it. The program is built in the open by this
repository's [workflow](https://github.com/lacodda/sefy/actions/workflows/ci.yml)
from the tagged source, and the release page lists the digest of every file. You
can also [run the window from source](https://github.com/lacodda/sefy/blob/main/CONTRIBUTING.md#the-desktop-app).

### Removing it

There is no uninstaller, and no entry in the list of installed apps. What the
installer put on a machine, the desktop app and the command line together, is:

| | Windows | macOS | Linux |
| --- | --- | --- | --- |
| The programs | `%LOCALAPPDATA%\Programs\sefy` | `~/.local/bin/sefy`, `~/Applications/sefy.app` | `~/.local/bin/sefy`, `~/.local/bin/sefy-gui` |
| The transports | `%APPDATA%\sefy` | `~/Library/Application Support/sefy` | `~/.local/share/sefy`, with the AppImage |
| The way to start it | the `sefy` shortcut in the Start menu, and the directory above in your `PATH` | | `~/.local/share/applications/sefy.desktop`, and its icon in `~/.local/share/icons/hicolor/512x512/apps` |
| What the webview keeps | `%LOCALAPPDATA%\com.lacodda.sefy` | `~/Library/WebKit/com.lacodda.sefy`, `~/Library/Caches/com.lacodda.sefy` | `~/.local/share/com.lacodda.sefy` |

Delete those. Your vaults are where you put them, and stay: to destroy one, see
[`wipe`](/sefy/reference/wipe/).

### One window

There is one window. Starting the program again brings it forward, and starting
it on a file hands the file over: another file locks the vault that is open and
offers the new one, since you asked for another vault and the first should not
stay unlocked behind it.

## Opening a vault

There is no list of recent vaults, by design: a list of the files sefy opened,
in a predictable place under your profile, would name exactly the files the
[format](/sefy/concepts/vault-format/) works to make unremarkable. The window
takes the file from:

1. the file it was started on - "Open with", or `sefy-gui notes.bak`;
2. otherwise `SEFY_VAULT`, the variable the command line reads;
3. otherwise the file you drop on the window or pick with **Browse…**.

On Windows the file dialog is told not to add the vault to the system's recent
documents either.

The window opens vaults, and does not make them yet. The first one is made on the
command line, which the same installer puts on the machine:
[`sefy init --vault FILE`](/sefy/reference/init/).

## Finding an item

The rail on the left lists every item and each kind with how many there are,
then the tags. The search box (<kbd>Ctrl</kbd> <kbd>K</kbd>) looks where
[`sefy find`](/sefy/reference/find/) looks - titles, notes and the fields that
are not secret, never a password - and puts the items whose **title** matches
ahead of those that match only inside. <kbd>↓</kbd> steps from the box into
the list, <kbd>Enter</kbd> opens the first match, and the arrows walk the list.

## An item, opened

The card shows what [`sefy show`](/sefy/reference/show/) prints: the public
fields as they are, a note's text, a file's name and size - and every secret
field **named and hidden**. The page in the window does not receive a secret
at all until you press **Show** beside it, and it forgets it when you press
**Hide**, open another item, or lock.

A one-time password key is shown as the code it makes, with a ring for the
seconds the code has left; the key itself never leaves the vault.

## Files

A file's card has **Save as…**, which is [`sefy extract`](/sefy/reference/extract/)
with the system's save dialog in place of the path. The dialog offers the name the
file was kept under and lists every kind of file; it is told not to put the file in
the recently used list, and to forget the folder it was in once it closes. The bytes
go from the vault to the disk in the window's own process, never through its page,
and they are written whole or not at all: a file already there is replaced in one
step, after the dialog has asked.

The card then says where it went. That copy is a plain file outside the vault:
delete it when you are done with it.

## Adding an item

**New item** (<kbd>Ctrl</kbd> <kbd>N</kbd>) puts an empty item where the card is,
of the kind the rail shows, or a login. The fields are the ones
[`sefy add`](/sefy/reference/add/) offers for that kind, with the same help under
each, the secret ones typed masked. A field left empty is not kept, and a value
with a shape is held to it as on the command line: a one-time password key or an
`otpauth://` link, a card's `03/29`, a token's `2027-01-31`. **Add a field** keeps
anything else, secret unless you say otherwise.

A **File** item takes a file from the system's dialog; the window reads it when
you save, and it is kept byte for byte.

## Changing an item

**Edit** on the card turns it into the same form, filled in. Public values are
there to change in place; emptying one takes the field away. A secret is not: the
window does not bring a password onto the page to edit it. It says
**unchanged**, and offers **Change** to type a new one, **Generate** where a
generator makes sense, and **Remove**.

Only what you changed is saved, on top of the item as the file has it at that
moment. If the command line or a sync changed the item while the form was open,
whatever you left alone keeps what they wrote - the form shows the item as it was
when you opened it - and whatever you changed replaces theirs, which stays in the
[history](#history). Nothing about the kind changes: a login stays a login. A
file, and an item of a kind written by a newer sefy, can only be retitled and
retagged.

The form does not keep that to itself. As soon as the window sees the item changed
elsewhere, a line at the top of the form says so, and **Start again from it as it is
now** opens the form afresh on what the file holds, dropping what you typed. If the
item was deleted elsewhere, the line says that instead, and there is nothing left to
save to.

## Generating a password

**Generate** beside a password, a Wi-Fi password or a key's passphrase offers what
[`sefy gen`](/sefy/reference/gen/) does: random characters, pronounceable ones, or
words, with the same defaults - twenty characters of every class - and says how
many bits of entropy that is, before anything is made. It is not offered for a
card number, a token or a key: those are issued by someone else.

The password is made when you save, and never shown in the form: **Show** or
**Copy** it from the card once it is saved. Generating one in place of a password
the item already has is rotating it: the old one stays in the history, ready for
the site's "current password" box.

## Deleting an item

**Delete** asks first, and says what goes with the item: every earlier version of
it. There is no trash. A copy of the vault elsewhere still holds the item, and a
sync brings it back from there unless it is deleted there too - see
[Syncing](/sefy/guides/syncing/).

## History

An item with earlier versions has a **History** button under its fields: every
version, newest first, with when it was written, on which machine, and which fields
it changed. Open one to read it, by the same rules as the card: public fields as
they are, secrets named until you ask. Comparing them line by line is what
[`sefy history`](/sefy/reference/history/) does.

**Bring back** makes an earlier version current. What it replaces becomes a version
of its own, so bringing one back can be undone the same way.

Each field of an earlier version has a **Bring back** of its own, as
[`sefy restore --field`](/sefy/reference/restore/) does: that field takes the value
it had then, the others keep what they hold now, and what it replaced is kept as a
version too. The value is moved inside the vault; the page never holds it. A field
that already holds that value is left alone, and the card says so.

## Copying

**Copy** beside a field puts it on the clipboard without it passing through
the window's page. The button counts down in amber while the secret is out,
and after 45 seconds sefy takes it back off - the same hold as
[`sefy get`](/sefy/reference/get/), and the same rule: only if it is still
what is on the clipboard, so whatever you copied since is left alone.

Every copy is marked as one the clipboard history (<kbd>Win</kbd>
<kbd>V</kbd>) and the cloud clipboard must not keep, and that clipboard
managers should pass by - see [the clipboard](/sefy/reference/get/#the-clipboard-timeout).

## Sync

**Sync**, at the foot of the rail, lists the [transports](/sefy/reference/plugin/)
on this machine, working or not, and says why one cannot be used. The window finds
them where [`sefy plugin`](/sefy/reference/plugin/#where-plugins-live) does, and they
read the same environment: set a transport up as in
[Syncing through a transport](/sefy/guides/syncing/), then start the window.

**Sync now** is [`sefy sync`](/sefy/reference/sync/): it takes what is at the remote,
folds it in, and sends the result back up, keeping a copy of the vault as it was if
anything changed. When the copy at the remote is under another password, it asks for
that one, for this sync only.

**Push…** is [`sefy push`](/sefy/reference/push/), and asks first, because it
replaces what the remote holds. It is how a first copy gets to a remote that has
none.

A transfer belongs to the window's process, not to the screen: leave **Sync** while
one runs and come back, and its button still says it is under way, until it ends.
One transfer runs at a time. One that failed while you were elsewhere is said at the
top of the screen when you come back, with when and why, until you dismiss it or start
another - even if the vault locked in between.

Below the transports is what the last sync brought, by title, for as long as the
vault stays unlocked. An item changed on both machines is marked **kept both**: both
versions are in the vault, the one changed more recently is current, and the name
takes you to the other one in the item's history. If the result could not be sent
back up, it says so; what came down is in the vault all the same.

## Settings

**Settings**, at the foot of the rail, sets how long what the vault lets out stays
out, and says what the vault is.

- **Auto-lock** is how long the vault stays unlocked with nobody using it.
- **Clear the clipboard** is how long a copy stays there.

Both are kept **inside the vault**, encrypted: sefy keeps no settings file, which
would be one more thing on disk saying it is used here. So they apply wherever this
copy of the vault is opened, and the command line obeys them too - see
[`sefy status`](/sefy/reference/status/) - unless a flag says otherwise.
[`sefy settings`](/sefy/reference/settings/) shows and sets the same two, to the same
choices. A merge does not carry them, so another copy of the vault can have its own.

**Master password** takes the current one, typed, not a vault found unlocked, and
the new one twice. The vault and the copies beside it are sealed under the new one,
and a [`sefy agent`](/sefy/reference/agent/) holding the old one is locked.

The rest is what [`sefy status`](/sefy/reference/status/) says: how many items of
each kind, where the file is, how it is sealed, when it last travelled. Never a
title.

**Wipe…** is [`sefy wipe`](/sefy/reference/wipe/): it lists every file it destroys,
and takes the vault's name typed back and the password typed again. Everything is
locked before the first file is overwritten, and the window goes back to asking for
a file.

## Quick search

<kbd>Ctrl</kbd> <kbd>Alt</kbd> <kbd>Space</kbd> (<kbd>Cmd</kbd>
<kbd>Shift</kbd> <kbd>Space</kbd> on macOS) brings up a search line over
whatever is on the screen. Type a few letters, and <kbd>Enter</kbd> copies the
item's secret - what `sefy get` would take: a login's password, a card's
number, a note's text - and the line goes away. <kbd>Esc</kbd> or a click
elsewhere puts it away without copying.

- It shows nothing until you type, so bringing it up does not put a list of
  your items on the screen.
- With the vault locked, the shortcut brings the main window forward to unlock
  it instead: the master password is typed in one place only.
- It works while the window is running, minimized or not. Closing the window
  closes sefy, and the shortcut with it.
- If another program already holds the keys, the status line at the foot of
  the window says so, and the window works without quick search.

## Locking

**Lock** closes the vault in the window's process, takes back whatever sefy
put on the clipboard, and closes quick search - which has titles in it, so it
is destroyed rather than hidden. Closing the window does the same.

The window also does this by itself after the **Auto-lock** time of nobody using it,
15 minutes unless set otherwise, and after 12 hours however busy it has been.
Pressing, typing and scrolling count as using it; a one-time code running on a card
does not. The file stays offered on the Unlock screen.

[`sefy lock`](/sefy/reference/lock/) in a terminal locks the window too.

## The command line while it is unlocked

While a vault is unlocked here, `sefy` commands on the same vault do not ask for
the password: the window is an [agent](/sefy/reference/agent/) for as long as it
holds it. Using the vault from the command line counts as using it.

```console
$ sefy status
vault    /home/you/backups/notes.bak
size     84.1 KB
lock     unlocked by the window, locks in 14m
```

## When something else changes the file

The window looks at the file every couple of seconds, and when the command line or
a sync client has changed it, reads it again: what it shows catches up by itself, and
that does not count as anyone using the vault. Anything the window writes goes on top
of the file as it is, so it never erases what was written elsewhere.

A file that changed into something the window cannot read - a sync client halfway
through, or a copy under another password - leaves what was read on the screen, with
a line saying so, and the window writes nothing until it can read the file again.

## What the window does not protect against

The [threat model](/sefy/concepts/threat-model/) is the command line's, with
two additions: an open window shows titles to whoever is looking at the
screen, and a secret you **Show** - or type into the form - is a string in the
window's page from then until the page is gone, something no program can wipe
from a webview's memory. That is why a secret is shown only when you ask, a
generated one is made outside the page, and a copy is made without the secret
being shown at all. The webview's form autofill is off, so nothing typed into
the window is kept by it on disk.

## Related

- [`add`](/sefy/reference/add/) and [`edit`](/sefy/reference/edit/) - the same items, from a terminal
- [`get`](/sefy/reference/get/) - the command line's copy, and the clipboard rules
- [`status`](/sefy/reference/status/) - what **Settings** shows
- [`settings`](/sefy/reference/settings/) - **Auto-lock** and **Clear the clipboard** from a terminal
- [`extract`](/sefy/reference/extract/) - what **Save as…** does
- [`sync`](/sefy/reference/sync/) - what **Sync now** does
- [Threat model](/sefy/concepts/threat-model/)
