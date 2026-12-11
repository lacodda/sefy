---
title: "extract"
description: Write a stored file back to disk.
---

Writes a stored file back to disk, byte for byte.

## Usage

```sh
sefy extract <REFERENCE> [OPTIONS]
```

| Option | Meaning |
| --- | --- |
| `-o, --output <PATH>` | Where to write it; defaults to the stored file name in the current directory. |
| `--force` | Overwrite the destination if it exists. |

```console
$ sefy extract id_ed25519 -o ~/.ssh/id_ed25519
wrote /home/you/.ssh/id_ed25519 (387 bytes)
```

An existing file is never overwritten silently:

```console
$ sefy extract id_ed25519 -o ~/.ssh/id_ed25519
error: /home/you/.ssh/id_ed25519 already exists; pass --force to overwrite
```

## Whole or not at all

The file is written beside the destination under a random name, flushed to
disk, and only then moved into place. A destination that is there is replaced
in one step, so nothing ever finds half a key in it — not after a full disk,
not after a crash. If the write fails, the destination is as it was and
nothing is left beside it.

## Contents, not metadata

The bytes come back identical. Ownership and timestamps do not — they were
never stored. On Linux and macOS the file is readable and writable by its owner
alone (`0600`), which is what an ssh key, a certificate or a recovery file
wants; loosen it with `chmod` if something else is to read it. On Windows it
takes the folder's permissions.

Once extracted, the file is a plain file on disk like any other; the vault
protects what is inside it, not the copy you just wrote out.

## From the desktop app

A file's card has **Save as…**: the system's save dialog, offering the stored
file name, then the same write as here. The bytes go from the vault to the disk
in the app's own process and never pass through its window. The dialog is told
not to add the file to the recently used list and to forget the folder it was
in when it closes — see
[the desktop app](/sefy/guides/desktop-app/#files).

## Related

- [`add`](/sefy/reference/add/) — storing a file in the first place
- [`get`](/sefy/reference/get/) — why files do not come out through the clipboard
- [Keeping ssh keys in a vault](/sefy/guides/ssh-keys/)
