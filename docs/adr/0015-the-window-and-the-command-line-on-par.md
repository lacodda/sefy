# ADR-0015: The window and the command line on par

- **Status:** accepted
- **Date:** 2026-12-11

## Context

After ADR-0014 the window could do almost everything the command line does, and the
command line almost everything the window does. The gaps left were each a place
where one front end knew something the other did not:

- A file came into the vault from the window but went out only with `sefy extract`.
- One field of an earlier version came back only with `sefy restore --field`.
- The vault's two settings (ADR-0011) were set only in the window; the command line
  obeyed them and showed them in `status`, but could not change them.
- A transfer started in the window was state of the Sync screen: leave the screen
  while it ran and come back, and the buttons said nothing was running.
- An edit form open while the command line or a sync changed the item kept quiet
  about it. The write was safe (ADR-0014), but the person kept typing over a form
  that no longer showed what the file held.

## Decision

### A file leaves the vault through one function, called by both

`Vault::extract` writes a file item to a path: to a temporary file beside it under a
random name, flushed, then renamed over the destination. It replaces a file that is
there in one step, never leaves half a file, and leaves nothing beside the
destination when it fails. On Unix the file is `0600`, as `tempfile` creates it:
what is kept in a vault is rarely meant to be read by other users. `sefy extract`
and the window both call it; neither writes the bytes itself.

The window's **Save as…** asks the system's save dialog where, from the process
(ADR-0010): on Windows the common item dialog under sefy's own client id, with
`FOS_DONTADDTORECENT`, the dialog's state cleared once it closes, no file types
offered and the stored file name proposed; elsewhere Tauri's dialog. The process
writes the file and tells the page the path and the size. The bytes never cross
into the page.

Asking before replacing is the dialog's own (`FOS_OVERWRITEPROMPT`), as `--force` is
the command line's.

### One field comes back by name, in the process

The history's version view has a **Bring back** beside each field. The page sends
the item, the version and the field's name; the process calls the same
`Vault::restore(id, version, Some(field))` as `sefy restore --field`. A secret value
moves from the old version to the current one inside the vault and is not shown.

### Settings from the command line, to the same choices

`sefy settings` prints the two settings with what each can be set to, and
`--lock-after` and `--clear-after` set them. Only to a value in
`policy::LOCK_AFTER_CHOICES` and `policy::CLIPBOARD_CHOICES`, the lists the window
offers: a value set from a terminal that the window cannot show would be one it
can only replace. Both options are checked before either is set.

The alternative was a free time on the command line and the list in the window.
Rejected: a vault opened on two machines would show a setting in the window that
nobody chose there and nobody can choose again.

### A transfer belongs to the process

The session records which transfer is under way (`Underway`: transport and
operation), next to the guard that lets one run at a time. `under_way` asks it, and
`transfer-ended` is sent when one ends, however it ended. The Sync screen asks on
arriving and listens for the end; the screen's own state only covers the moment
between a click and the process taking the transfer.

How a transfer that ended while the screen was elsewhere ended is not kept: the
last transfer recorded in the vault, and the items it changed, show what came of it.
A failure that recorded nothing is said only on the screen that started it.

### The form says when the item moved under it

Whenever the window reads the file again, an open edit form asks the process for its
item by id and compares it with what the form was opened on, with the uuid to tell a
reused id from the same item. The time left before a date is not compared: it changes
by itself. Changed, the form says so and offers to start again from the item as it is
now; gone, it says so and has nothing to save to. What the form sends is still only
what changed, applied to the file as it is (ADR-0014); the line is for the person,
not for the write.

## Consequences

- Everything the window does to the vault, a command does too, and everything the
  window had left to the command line for one item - taking its file out, bringing
  back one field - the window now does. Moving a whole vault in or out (`import`,
  `export`, `merge`) and `audit` are still the command line's, and `run` and
  `completions` belong to a terminal.
- A file written out from the window is plain on disk like one written by
  `sefy extract`, with the same mode and the same atomic replace.
- `sefy extract` now writes `0600` files on Unix where it wrote with the umask, and
  replaces an existing file atomically with `--force` where it truncated it.
- Nothing about the format, the schema or what older builds read changes.
