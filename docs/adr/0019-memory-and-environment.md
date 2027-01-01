# ADR-0019: What sefy leaves in memory, and what it hands on

- **Status:** accepted
- **Date:** 2026-12-31
- **Amends:** ADR-0010 (the desktop app holds an unlocked vault)

## Context

The plaintext of a vault exists only in memory, and the types that carry a
password or a field wipe themselves when they are dropped. A pass over the code
before 0.25 looked for what those types do not cover, and searched a process's
own memory for a vault it had just closed. All of it was still there:

- SQLite allocates for itself. Closing an in-memory database gives its pages back
  as they stand, and every row it handed over was copied out of a buffer of its
  own. In a terminal the process ends a moment later. The desktop app locks and
  goes on running, for days.
- A string that grows moves, and leaves its first bytes where they were.
- Argon2 works in 64 MiB, allocated inside the crate and freed unwiped: the key
  is one hash away from the last of it.
- The cipher and the key derivation leave the key in stack frames nobody owns
  any more, and the crates were built without the feature that wipes their own
  copies.

The environment was the other way out. `--password-env` names a variable holding
the master password, and only `sefy run` took it out of what it started. The
editor, the browser and the transports inherited it, along with `git` and `ssh`
under them, while the documentation promised a transport sealed bytes and nothing
else.

## Decision

### The allocator wipes, not the types

`sefy_core::memory::Wiping` overwrites every block before giving it back, and both
programs make it their global allocator. SQLite is told to do the same, through
the allocator it can be given before it is first used. The types that wipe
themselves stay - they say what is a secret, and a program that embeds the core
without the allocator still has them - but the guarantee no longer rests on every
buffer having been thought of.

It costs one pass over each freed block, which does not show beside a key
derivation of a third of a second.

`unsafe_code` in the core goes from `forbid` to `deny`, allowed in that one
module.

### The key stays in one place

A derived key lives behind a pointer, so moving it copies nothing. Argon2 is given
its memory and that memory is wiped. After each derivation, sealing and opening,
the stack below is overwritten.

### Variables that hold secrets are taken out at the start

Before any thread exists, every option whose name ends in `-env` is looked up, and
the variables they name are read and removed. On Unix the bytes are overwritten as
well: taking a variable out of the list leaves it on the stack, which is what
`/proc/<pid>/environ` and `ps e` show.

The options are told by their names, so one added later cannot be forgotten, and a
test holds them to that.

### Every command is undumpable on Linux

The agent already was. Now every command is, from its first line. The desktop app
is not: the desktop portals it opens files through read its `/proc`.

## Alternatives

**Locking pages in memory** (`mlock`, `VirtualLock`). It would keep secrets out of
the page file, and the limits are against it: an ordinary Linux user may lock
8 MiB, and Argon2 alone works in 64. Locking some of it would promise what it does
not do. The threat model says to encrypt the disk.

**Wiping field by field.** It is what was there. Each new buffer is a new hole, and
nothing notices it.

**Refusing `--password-env`.** Scripts and CI have no terminal, and the other ways
to hand a password over - an argument, a file - are worse.

## Consequences

- `crates/sefy-core/tests/memory.rs` opens a vault, closes it, and searches the
  whole process for the password, the key, a field, an earlier version of it and a
  long note. It runs on Windows and Linux.
- Values still pass through places no program can wipe: the page of the desktop
  app while it shows one, the clipboard, the environment of what `sefy run` starts.
  The threat model lists them.
- A plugin that read the master password out of its environment stops finding it.
  None should have.
