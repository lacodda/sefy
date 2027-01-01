# ADR-0021: What the file gives away without the password

- **Status:** accepted
- **Date:** 2027-01-01
- **Amends:** ADR-0001 (what is under the seal, and how a save is named), ADR-0009
  (the names a wipe looks for)

## Context

The promise is that a vault says nothing about what made it. Every byte of it is
random to whoever has no password. Taking stock before 1.0 of everything *around*
those bytes turned up four things that did say.

**Its length.** What is sealed is a version byte and an SQLite database, which is
whole pages of 4096 bytes. So every vault ever written was 57 bytes longer than a
multiple of 4096, and a new one was 86 073 bytes, always. One file in 4096 has such
a length by chance; a random-looking one that has it is a vault of sefy.

**The name of an unfinished save.** Each save went by way of `<vault>.sefy-tmp`. It
lives for a moment, and a sync client, a backup or an indexer watching the
directory can record it. The name was also fixed, so two programs saving one vault
at the same moment wrote into one file.

**The author of a commit.** The git transport signed every commit `sefy
<sefy@localhost>`, in a repository whose files are careful to be nobody's.

**The person's own git.** `GIT_AUTHOR_NAME` in the environment outranks the name the
transport gave, `commit.gpgsign` signs with their key, and a commit carries the
offset of their clock.

## Decision

### Zeros after the database, as many as chance has it

Between the database and the tag go from 0 to 4095 zeros, the number drawn afresh at
every save. Any remainder of the length is then as likely as any other, two new
vaults are of different lengths, and they are no longer than they were by more than
a page.

This is not a new format. SQLite goes by the number of pages its header states, and
every published sefy since 0.1.0 reads such a file and writes to it: checked with the
binaries of 0.1.0, 0.2.0, 0.4.0, 0.12.0 and 0.24.0. An older one drops the zeros and
writes a length of its own kind. This one cuts them off as it reads, so they do not
pile up.

What the length still says is how much is in the vault, to within a page or two.

### A save goes by way of `.<vault>.XXXXXX`

Six random letters and digits, the way rsync names a file it has not finished. No
two saves share one, and a name that is somebody else's is never taken. A crash can
leave one behind, where the fixed name would have been used again: `sefy doctor`
names it, and a wipe destroys it. Both still look for `.sefy-tmp`.

`<vault>.0`, beside the numbered copies, would have read as well, and could be a file
of somebody's: ADR-0009 had already left it to its owner.

### Commits are by `backup <backup@localhost>`

With the name and the address given through the environment, where nothing outranks
them, unsigned, and dated in UTC. Commits already in a repository keep the name they
have; starting a new repository is how to be rid of them.

## What is left as it is

- The copies are `<vault>.1` to `.3`. That is how logrotate names things.
- The remote name is `vault` unless another is given, which
  [the guide](https://lacodda.github.io/sefy/guides/syncing/) says.
- A file of random bytes is unusual in itself, and sefy is installed on the machine
  that opens it. The threat model says both.

## Alternatives

**Rounding the length up** to a multiple of something else trades one mark for
another. **Padding in proportion to the size**, as Padmé does, would hide more of how
much is inside, and make every sync carry more; that is not something sefy promises
to hide.

**Format version 2 with a length field** would be tidier to read, and would shut out
every sefy that is installed.
