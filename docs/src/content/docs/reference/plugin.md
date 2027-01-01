---
title: "plugin"
description: Inspect the transports installed on this machine.
---

A **plugin** is a transport: it moves your vault file between this machine and
somewhere else — a git remote, an FTP server, a cloud drive. sefy itself knows
nothing about any of them.

`sefy plugin` reports on the transports installed here — what sefy can see, and
why it will not run anything it refuses. Moving the vault is done by
[`push`](/sefy/reference/push/), [`pull`](/sefy/reference/pull/) and
[`sync`](/sefy/reference/sync/).

Two transports ship alongside the CLI: **github** keeps the vault in a git
repository ([guide](/sefy/guides/syncing/)), and **sftp** keeps it on a server
you control ([guide](/sefy/guides/syncing-over-ssh/)).

## Usage

```sh
sefy plugin list [--paths]
```

| Option | Meaning |
| --- | --- |
| `--paths` | Also print the directories sefy searched. |

```console
$ sefy plugin list
broken  ?         unusable: it refused to describe itself
ftp     0.2.1     push
future  9.0.0     unusable: it speaks protocol 99 and this build speaks 1
github  0.24.0    delete, pull, push
sftp    0.24.0    delete, pull, push
```

Three columns: the plugin's name, its version, and either the operations it
offers or why it cannot be used.

Everything found is listed, working or not. A broken plugin that was quietly
omitted would look exactly like one that was never installed — and those two
call for opposite fixes.

## What a plugin never sees

A transport is handed **the path of the sealed vault file** and nothing else.
It never receives your master password, a key derived from it, or the contents
of a single item. What it carries is what anyone would find on your disk: a
blob it cannot read.

That is also why a plugin cannot merge two copies. It fetches the other one to
a file, and sefy folds the two together itself with
[`merge`](/sefy/reference/merge/), where both sides can actually be read.

## Where plugins live

sefy looks in two places, in this order:

| Order | Location |
| --- | --- |
| 1 | `%APPDATA%\sefy\plugins` (Windows) · `~/Library/Application Support/sefy/plugins` (macOS) · `$XDG_DATA_HOME/sefy/plugins`, else `~/.local/share/sefy/plugins` (Linux) |
| 2 | Every directory on `PATH` |

The first copy of a given name wins, as with any other command. The npm
package keeps the transports of its release beside its own copy of sefy and
starts sefy with that directory at the end of `PATH`: they are found after any
you installed yourself, and leave with the package. `--paths` shows the list as
sefy resolved it:

```console
$ sefy plugin list --paths
looked in:
  C:\Users\you\AppData\Roaming\sefy\plugins
  C:\Users\you\bin
  ...
```

Nothing is ever looked for **beside the vault file**. A `plugins/` directory
sitting next to an otherwise anonymous blob would announce what that blob is,
which is the one thing the file format spends all its effort avoiding.

## Writing a plugin

A plugin is any executable named `sefy-plugin-<name>` — a compiled binary, a
shell script, a Python file. It answers two invocations.

**`--manifest`** prints a JSON description and exits:

```json
{
  "protocol_version": 1,
  "name": "github",
  "version": "0.7.0",
  "description": "Keeps a vault in a git repository",
  "operations": ["push", "pull"],
  "delete": { "leaves": "every version pushed so far, in the repository's history" }
}
```

| Field | Meaning |
| --- | --- |
| `protocol_version` | Must be `1`. Anything else is listed but refused. |
| `name` | Short name, shown in `plugin list`. |
| `version` | The plugin's own version, for diagnosis. |
| `description` | Optional single line. |
| `operations` | Some of `push`, `pull`. Any other word makes the manifest unreadable. |
| `delete` | Optional. Present, even as `{}`, it says the plugin can delete the copy it holds. `leaves` ends the sentence "What a delete leaves there:", which [`wipe --remote`](/sefy/reference/wipe/#the-remote-copy-too) prints before it asks. |

A manifest that offers nothing at all makes the plugin unusable.

**`run`** reads a request as JSON on stdin and prints a report on stdout:

```console
$ echo '{"operation":"push","file":"/tmp/vault.bin","name":"vault"}' | sefy-plugin-github run
{"message":"pushed to origin"}
```

| Request field | Meaning |
| --- | --- |
| `operation` | `push` — upload the file at `file`. `pull` — download the remote copy *to* `file`. `delete` — delete the remote copy. |
| `file` | Local path of the sealed vault. Read it to push; write it to pull. A `delete` has none. |
| `name` | What the remote copy should be called. |

The report may carry a `message` to show the user, or an `error` to report
failure without a non-zero exit. Printing nothing at all means success with
nothing to say.

```json
{ "message": "pushed 4.2 KiB to origin" }
{ "error": "no credentials for the remote" }
```

A plugin runs for the duration of one call; nothing here starts a service.

### What will not change

A plugin written to this page keeps working. Version 1 of the protocol has the
same two invocations, the same three request fields and the same replies it was
described with in sefy 0.3.0, and every build of sefy is tested against a
transport written then and against the first one published. What is added is
added the way `delete` was: in a field of the manifest that an older sefy passes
over and an older plugin does not have, so that nothing new is ever sent to a
plugin that did not ask for it. Anything else would be a version 2, accepted
beside this one.

A plugin finds the environment sefy was started with, less the variables a
password was passed in.

### Why the operations are declared

sefy refuses an operation a plugin did not declare, rather than running it and
interpreting whatever comes back. A transport that can only publish says
`["push"]`, and asking it to pull fails with that reason instead of an error
message written for somebody else's tool.

`delete` is a field of its own and not one more word in that list because a
sefy older than 0.24.0 refuses a manifest with an operation it does not know,
and passes over a field it does not know. A plugin that learns to delete goes on
pushing for everyone who has not updated.

### What sefy will not print back

If a plugin's reply cannot be read, sefy says so without quoting the reply. A
transport may well print a URL with a token in it, and that message can end up
in a log or an issue.

## Related

- [`push`](/sefy/reference/push/), [`pull`](/sefy/reference/pull/) and
  [`sync`](/sefy/reference/sync/) — the commands that call a transport
- [`merge`](/sefy/reference/merge/) — folding a fetched copy into this vault
- [Syncing through a transport](/sefy/guides/syncing/) and
  [Syncing to your own server](/sefy/guides/syncing-over-ssh/) — the two that ship
- [Moving a vault between machines](/sefy/guides/moving-a-vault/) — doing it by hand
