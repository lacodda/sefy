---
title: "wipe"
description: Destroy the vault - overwrite it and every copy of it beside it, delete them, and the remote copy too when asked.
---

Destroys the vault: the file, the copies kept beside it and any save a crash
left unfinished. Each is overwritten in place with random bytes, synced to the
disk and deleted.

It always asks for the password, however unlocked the vault is, and it locks
whatever is holding it: the [agent](/sefy/reference/agent/) and the
[desktop app](/sefy/guides/desktop-app/#locking), first, before any file is
touched.

## Usage

```sh
sefy wipe [--remote [--transport NAME] [--name NAME]]
```

| Option | Meaning |
| --- | --- |
| `--remote` | Delete [the remote copy](#the-remote-copy-too) as well. |
| `-p`, `--transport NAME` | The transport holding it. Without it, the one in `SEFY_TRANSPORT`, else the one the vault last went through. |
| `--name NAME` | What it is called there. Without it, `SEFY_REMOTE_NAME`, else `vault`. |

It asks for the master password, lists every file it will destroy, and goes
ahead only once the vault's file name is typed back:

```console
$ sefy wipe
Master password:
This overwrites with random bytes and deletes, in /home/me/backups:
  notes.bak          the vault           86.1 KB
  notes.bak.1        copy 1              84.9 KB
  notes.bak.3        copy 3              85.3 KB
  .notes.bak.Ab3xY9  an unfinished save  86.7 KB
Not touched: the remote copy, last reached through github 2026-10-12 08:40 UTC (4 days ago).
sefy wipe --remote deletes it too, where the transport can.
An SSD, a snapshot, a backup or a synced folder's history can keep
older blocks of these files out of a wipe's reach: see sefy wipe --help.
Nothing brings it back. Type the vault's name to wipe it (notes.bak): notes.bak
wiped  notes.bak
wiped  notes.bak.1
wiped  notes.bak.3
wiped  .notes.bak.Ab3xY9
the remote copy is not touched: delete it through github
```

Enter on its own changes nothing:

```console
Nothing brings it back. Type the vault's name to wipe it (notes.bak):
nothing was wiped
```

Anything else that is not the name exactly - `y`, `yes`, `Notes.bak` - is a
refusal as well, and ends with an error so that it is never mistaken for a
wipe that happened:

```console
error: that is not "notes.bak"; nothing was wiped
```

## Why the password, and why the name

The password is what says the file is a vault, and this one. A vault has no
header, so to anything without the password it is a file like any other - and
a wipe aimed at the wrong path by a typo in `SEFY_VAULT` would be just as
final. A wrong password stops the wipe before a single file is touched.

The name is what says you are looking at what you are about to destroy. A `y`
is a reflex, and so is `--yes`; typing `notes.bak` is not.

## No `--yes`, no script

Every other question sefy asks has a `--yes` for scripts. This one has none,
and without a terminal `wipe` refuses before it asks for the password - even
when the name arrives through a pipe:

```console
$ echo notes.bak | sefy wipe
error: wipe asks for the vault's name on a terminal, and input is not one
there is no --yes: what a wipe destroys does not come back
```

A wipe in a script runs again the next time the script does, and a line in a
shell history is one key away from being repeated. `--password-env` still
works for the password; the name is always typed.

## The remote copy too

```console
$ sefy wipe --remote
Master password:
This overwrites with random bytes and deletes, in /home/me/backups:
  notes.bak  the vault  84.1 KB
And deletes the remote copy, "vault" through github (84.1 KB).
It holds what this vault does not:
  add       "router"
  12 unchanged
What a delete leaves there: every version pushed so far, in the repository's history.
An SSD, a snapshot, a backup or a synced folder's history can keep
older blocks of these files out of a wipe's reach: see sefy wipe --help.
Nothing brings it back. Type the vault's name to wipe it (notes.bak): notes.bak
deleted the remote copy, "vault" through github
deleted "vault"; the repository's history keeps every version pushed so far, until the repository is deleted
wiped  notes.bak
```

The copy is fetched first and has to open with this vault's password. A name is
all a remote copy has, and another vault may have been pushed under it. If it
holds something this vault does not - an item added on another machine and never
pulled here - that is listed before the question, because the wipe takes it too.

It is deleted before anything here is destroyed. If the network is down or the
remote refuses, nothing is wiped, here or there, and the command can be run
again; once the vault is gone there is nothing left to say whose copy that is.
Without `--remote` the vault here can still be wiped alone.

Deleting is not overwriting, and what it leaves depends on who holds the copy:

| Transport | What it does | What stays |
| --- | --- | --- |
| `github` | removes the file with a commit, and deletes the working copy the transport kept on this machine | the repository's history holds every version ever pushed, for anyone who can read it; to be rid of them, delete the repository |
| `sftp` | overwrites the file with random bytes, then deletes it and what an interrupted push left | the server's snapshots and backups, and older blocks of its disk |

A transport that cannot delete says so, and nothing is wiped. The working copy
`github` keeps is left alone when `SEFY_GITHUB_DIR` names it: a directory you
chose may hold more than sefy put there. A plain `sefy wipe` leaves it as it
leaves the remote copy: it holds the same history, on this disk, in
`sefy-plugin-github` in your data directory.

Every other machine the vault was synced to still has its own copy.

## What is destroyed

Every file sefy writes beside a vault, and nothing else:

| File | What it is |
| --- | --- |
| `FILE` | the vault |
| `FILE.1`, `FILE.2`, `FILE.3` | the [copies](/sefy/guides/syncing/#a-copy-before-every-merge) kept before a merge, a pull, a sync or an import |
| `.FILE.XXXXXX`, `.FILE.1.XXXXXX` ... | a save that crashed before it was put in place, six letters and digits at the end; `FILE.sefy-tmp` from a sefy before 0.25 |

A copy goes whether or not the current password opens it: a copy under a
retired password is exactly what a wipe must not leave behind. Files that only
look related - `FILE.4`, `FILE.old` - are not sefy's and are left alone.

Each file is overwritten once, with random bytes rather than zeros: what is
left where the vault was looks like what was there, not like a wipe. One pass
is enough - on drives built this century a second one finds nothing the first
left.

## What a wipe cannot reach

The overwrite reaches the blocks the file system shows for each file, and no
others. Older blocks of a vault can outlive a wipe where no program reaches:

- **An SSD** writes a changed block to a fresh place and keeps the old one
  until it needs the room. The drive decides when, not the file system.
- **A copy-on-write file system** - APFS, btrfs, ZFS, ReFS - does the same a
  level up.
- **Earlier saves.** Every save writes the vault anew and hands the old file's
  blocks back to the file system, long before any wipe.
- **Snapshots and backups** - Time Machine, File History, Volume Shadow
  Copies, a backup of the folder.
- **A synced folder.** OneDrive, Dropbox, Google Drive and the like keep
  earlier versions of a file, and a recycle bin of their own.
- **The remote copy** a transport holds, unless [`--remote`](#the-remote-copy-too)
  says to delete it, and every other machine the vault was synced to. A git
  remote keeps every version it was given in its history either way.

What survives in any of these is the sealed vault: it still needs the
password, or an earlier one for a save from before the password changed. A
wipe is the end of the vault on this disk as far as software can see, not a
guarantee against a lab. If the password itself may be in the wrong hands, a wipe cannot
take back what an old block still opens to.

## When it does not finish

A file that cannot be written - read-only, or held open by another program -
is not deleted: it stays as it was, so a second attempt can still overwrite
it. `wipe` carries on with the rest, names what it could not destroy, and ends
with status `1`:

```console
wiped  notes.bak
wiped  notes.bak.2
not wiped: cannot open /home/me/backups/notes.bak.1 to overwrite it: Permission denied (os error 13)
error: 1 file still on disk; once a file can be written, wipe it on its own:
sefy wipe --vault FILE
```

The vault itself may be gone by then. Pointed at a copy, `wipe` destroys it as
a vault of its own, under whichever password opens it.

## Related

- [Threat model](/sefy/concepts/threat-model/) - what sefy promises and what it does not
- [`change-password`](/sefy/reference/change-password/) - retire a password without destroying the vault
- [Syncing](/sefy/guides/syncing/) - the copies beside the vault, and the remote one
- [`rm`](/sefy/reference/rm/) - remove one item instead
- [The desktop app](/sefy/guides/desktop-app/#settings) - the same wipe, from Settings
