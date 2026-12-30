# ADR-0018: Deleting the remote copy

- **Status:** accepted
- **Date:** 2026-12-30
- **Amends:** ADR-0002 (two operations), ADR-0009 (the remote copy is not touched)

## Context

`sefy wipe` ends a vault here and names the transport that still holds a copy of
it. Deleting that copy was left to its owner, because the plugin protocol had no
delete and because a delete at a git remote is not a wipe. Both reasons stand,
and yet the person wiping a vault is the one person who wants the other copy
gone, and after the wipe nothing on the machine remembers where it was.

## Decision

### `wipe --remote`, under the one confirmation there is

It is an option of `wipe` and not a command of its own. A command that deletes
only the remote copy would be one typo away from `push`, for something `push`
undoes; what is asked for here is the end of the vault, and that already has a
confirmation a reflex cannot give.

`--transport` and `--name` are read only beside `--remote`. The environment
variables of the same meaning choose which copy, and never whether.

### The remote copy has to open first

ADR-0009 asks for the password because nothing else tells a vault from any other
file. That holds more strongly for a name on a shared remote. The copy is
fetched and opened with the vault's password; one that does not open is left
alone, with the reason. Opening it also shows what it holds that this vault does
not - an item added elsewhere and never pulled - and that is printed before the
question.

### Remote first, and nothing here if it fails

A remote that cannot be reached is a reason to try again, and the vault is what
the second attempt proves itself with. So the order is: check, ask, delete there,
wipe here. A failed delete stops the wipe with both copies in place, and says how
to wipe what is here alone.

### The protocol grows by an optional manifest field

`"delete": {"leaves": "..."}` says that a plugin can delete, and what a delete
leaves behind in that kind of place. The request is
`{"operation":"delete","name":"vault"}`, with no `file`.

An operation in the `operations` list would have been shorter. Every sefy up to
0.23 refuses a manifest that lists an operation it does not know, so a transport
updated ahead of sefy would have stopped working altogether. A field it does not
know, it ignores. The protocol stays at version 1, as ADR-0002 allows. Listed in
`operations`, `delete` is refused by new builds as well, so a plugin's author
finds out on their own machine.

`leaves` exists because the honest sentence differs by transport and has to be
read before the vault's name is typed, not after.

### What the two transports do

`github` removes the file with a commit like any other and leaves the history
alone. Rewriting it would take a force push, would reach no other clone, and
would not reach what the host keeps of commits nothing points at; the answer says
that deleting the repository is what gets rid of it.

It also deletes its own working copy, which holds that same history on this disk.
The copy is deleted and **not overwritten**. git clones a repository on the same
disk by linking to its objects, so overwriting the clone overwrites the remote:
the first version of this did, and destroyed the repository it was tested
against. A working copy placed by `SEFY_GITHUB_DIR` is left where it is and named.

`sftp` overwrites the file in place on the server and deletes it, along with the
`.incoming` file an interrupted push leaves. Where the overwrite does not work
the file is deleted all the same, and the answer says which of the two happened.

## Consequences

- A transport that only pushes cannot be asked: without fetching the copy there
  is no telling whose it is.
- The window's Wipe still leaves the remote copy alone and says so. The option
  there is a change to a screen, with a mockup first.
- `sefy_core::sync::delete` deletes whatever is under the name. The check that it
  is the right vault is the caller's, as it is the caller that has a vault open.
