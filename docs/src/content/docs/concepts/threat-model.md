---
title: Threat model
description: What sefy protects against, what it does not, and why it says so plainly.
---

sefy is **inconspicuous, not deniable**. That phrase is the whole promise, and
everything below is an expansion of it.

## What it protects against

- **A passing glance.** Someone scrolling through your files sees `notes.bak`
  among other backups and has no reason to look twice.
- **A file listing.** There is no extension, no name convention, no length and no
  structure that marks the file as a secret store.
- **A cloud-side scanner.** Services that index or classify uploads look for
  known formats. A `.kdbx` announces itself; this does not.
- **Anyone without the password.** The contents are sealed with
  XChaCha20-Poly1305 under an Argon2id-derived key. Without the password there
  is nothing to read, and a changed file does not open. What a guess at the
  password costs, and who has looked at the code, is on the page about
  [cryptography](/sefy/concepts/cryptography/).
- **Memory sefy has finished with.** Everything sefy frees is overwritten
  first: the password, the key, the decrypted database and every value read out
  of it. A desktop app that has locked, or a command that has moved on, leaves
  nothing for whoever reads that memory later. On Linux other programs of yours
  cannot read a running command's memory either, and a crash leaves no core
  file.
- **The network, where it can be.** sefy has no network code: neither the command
  line nor the desktop app links anything that could open a connection. A
  [transport](/sefy/guides/syncing/) runs `git` or `sftp`, and
  [`self-update`](/sefy/reference/self-update/) runs `curl`, each when you ask for
  it and never on its own. Nothing is checked at the start, and nothing is counted
  or reported.
- **What sefy starts.** An editor, a browser, a transport and the `git` or
  `ssh` under it never find a password in their environment: a variable named
  with `--password-env` or an option like it is taken out as sefy begins.

## What it does not protect against

- **Forensic analysis.** A file of uniformly high entropy with no header is
  itself a signal to an examiner: it is *some* kind of encrypted container.
  sefy hides *which* tool made it and *what* is inside — not the fact that
  something encrypted exists.
- **Somebody who can write to the file.** They can delete it, or put an older copy
  of your own vault in its place, and that one opens: it is genuine.
- **A password that is easy to guess.** Whoever has a copy of the file can try
  passwords at it without a limit and without your knowing.
- **Coercion.** If someone can compel you to give up the password, the
  encryption is irrelevant. sefy has no duress password, no hidden volume and
  no plausible-deniability layer, and does not pretend to.
- **A compromised machine.** A keylogger sees your master password; malware
  with your privileges can read the decrypted database out of sefy's memory
  while it runs. The system may also have written some of that memory to its
  page file or a hibernation image while it was in use, and sefy cannot reach
  there: encrypting the disk is what covers it.
- **Your own clipboard, beyond the timer.** `sefy get` and the desktop app
  clear the clipboard after 45 seconds, or the time set for the vault, and mark
  every copy so that the
  Windows clipboard history, the cloud clipboard and the clipboard managers
  that honour the mark do not keep it. Anything that reads the clipboard
  during those seconds and ignores the mark still gets the secret.
- **An unlocked vault, against your own programs.** While the
  [agent](/sefy/reference/agent/) runs, or a vault is unlocked in the desktop
  app, the password is in that process's memory, where the system may page it
  like anything else. The socket keeps other users out, and it cannot tell one
  of your programs from another: anything running as you can ask for a key and
  read the vault until it locks. It locks by itself after 15 minutes of nobody
  using it, or the time set for the vault, and at 12 hours, wiping the password rather than only refusing to
  use it; without an agent, none of this applies. The pipe or the socket says that sefy
  is running, not which file: `sefy agent` is never told the path, and nothing
  that crosses the socket names one.
- **A screen someone else can see.** The [desktop app](/sefy/guides/desktop-app/)
  shows titles, tags and public fields while the vault is open. It shows a
  secret only when you press **Show**, and from then until the window's page
  forgets it the secret is a string in a webview's memory, which no program
  can wipe; so is a secret you type into its form. Copy never brings the secret
  into the page at all, and neither does a password the window generates.
- **A command's environment.** `sefy run` puts secrets in the environment of
  the command it starts. Any process running as you can read another's
  environment, and the command passes it on to every process it starts in
  turn. It keeps secrets out of files, shell history and process listings —
  not out of reach of the machine they are used on.
- **An old value, after you change it.** The vault keeps every earlier version
  of an item's contents — that is what [history](/sefy/reference/history/) is
  for. Changing a password that leaked retires it at the site, not in the
  vault: anyone who later opens the vault can read the old one too. Removing
  the item with [`rm`](/sefy/reference/rm/) removes its history, and nothing
  short of that does.
- **What the copies beside the vault still hold.** Before a merge, a pull, a
  sync or an import changes the vault, sefy keeps the file as it was as
  `FILE.1`, `FILE.2` and `FILE.3` — sealed, under the same password. An item
  removed after a copy was taken is still in that copy until three more merges
  rotate it out. They are named like any rotated backup and say nothing about
  sefy, but they are three more files that open with the vault's password;
  delete them by hand to be rid of them sooner, and
  [`sefy wipe`](/sefy/reference/wipe/) destroys them with the vault. See
  [A copy before every merge](/sefy/guides/syncing/#a-copy-before-every-merge).
- **What a wipe cannot reach.** [`sefy wipe`](/sefy/reference/wipe/)
  overwrites the vault and its copies on the blocks the file system shows for
  them. An SSD, a copy-on-write file system, a snapshot, a backup or a synced
  folder's history can keep older blocks of the vault, and every earlier save
  handed its blocks back to the file system long before. What survives is
  still sealed - under the password, or an earlier one - so a wipe does not
  help against someone who has both. The same goes for a remote: `--remote`
  deletes the copy there, and a git repository's history keeps every version it
  was given.

- **A password that leaked but looks fine.** [`sefy audit`](/sefy/reference/audit/)
  works from the vault alone and never checks a list of breached passwords - not
  even by sending part of a hash - so a strong password used in one place that
  turned up in someone else's breach is not flagged. The site's own notice, or a
  breach service you check yourself, is how that one is found.

## Where sefy itself comes from

The installer and [`self-update`](/sefy/reference/self-update/) bring a release from
GitHub over HTTPS and hold every file to the digests on its page. That answers for a
file that was cut short or altered on the way. It does not answer for the page:
whoever took over the repository, or GitHub, could put out a sefy of their own, and
its digests would agree with it.

Releases are built in the open, by the repository's own workflow from the tagged
source. Building it yourself is `cargo install --git https://github.com/lacodda/sefy
sefy`, and asks you to trust the source and the crates it is made of instead.

## Why not deniability

Plausible deniability is a much stronger claim: that an examiner cannot prove
encrypted data exists at all. It needs hidden volumes, decoy content and very
careful handling of everything around the file — filesystem timestamps, backup
copies, editor swap files, shell history.

Half-implemented deniability is worse than none, because people rely on it.
sefy makes the smaller, honest promise instead: your secrets are encrypted, and
the file carrying them does not advertise what it is.

## The one deliberate exception

Three features handle plaintext on purpose, and each says so:

- **`sefy export`** produces a file - sefy JSON, KeePass XML or CSV - with
  every secret in the clear. It exists so a vault is never a trap — you can
  always move your data elsewhere — and it refuses to run until you acknowledge
  what the file is. Earlier versions of each value stay behind unless
  `--with-history` asks for them. An item written by a
  [newer sefy](/sefy/concepts/versions/) is listed in a sefy export with its
  contents left out and marked as such, so the file never quietly claims to
  hold more than it does.
- **`sefy import`** reads such a file from another program. sefy only reads
  it, but the file is as exposed as the export that made it, and the import
  ends by saying so: delete it once the import looks right.
- **`--editor`** puts a note in a temporary file while your editor is open.
  sefy overwrites and removes that file on exit, but an editor's own swap, undo
  and backup files are its business, not sefy's.
