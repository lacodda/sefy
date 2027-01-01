---
title: "Commands"
description: Every sefy command, and the conventions they all share.
---

Every command that touches items works on one vault file, asks for one master
password, and does one thing to the items inside it.
[`plugin`](/sefy/reference/plugin/) and
[`completions`](/sefy/reference/completions/) are the exceptions: they report on
the installation itself and need neither a vault nor a password. So is
[`gen`](/sefy/reference/gen/), until it is asked to keep what it made, and
[`lock`](/sefy/reference/lock/). [`status`](/sefy/reference/status/) never asks,
and says what it can on a locked vault;
[`doctor`](/sefy/reference/doctor/) checks a vault when it is given one and the
rest of the machine either way.

## `sefy` on its own

With no command at all, sefy opens a picker over the vault: type a few letters,
see what matches, press Enter to show the item.

```console
$ sefy
? Item ›
❯ bank code  note  [money]
  mail       login  [home, work]
  example    login  [work]
```

The command line is exact and remembering is not — `sefy get github-work` only
helps someone who knows the title is not `github (work)`. This is the way in for
"it is in there somewhere".

It is offered only when there is a terminal at both ends. Run from a script it
says so and stops, rather than drawing a prompt into a pipe and waiting for a
keystroke that is never coming:

```console
$ sefy | cat
error: sefy with no command opens an interactive picker, and this is not a terminal
list items with: sefy ls
```

[`find`](/sefy/reference/find/) is the opposite choice on purpose: it always
prints a listing, in a terminal and in a pipe alike, so a script and a person
get the same command.

## The commands

### Making and reading a vault

- [`init`](/sefy/reference/init/) — create a new vault
- [`ls`](/sefy/reference/ls/) — list items
- [`find`](/sefy/reference/find/) — search items by text, kind and tags
- [`show`](/sefy/reference/show/) — show an item without its secret fields
- [`status`](/sefy/reference/status/) — what and where this vault is, without its contents
- [`audit`](/sefy/reference/audit/) — weak, reused and old passwords, secrets kept twice, sites without encryption, dates coming up

### Items

- [`add`](/sefy/reference/add/) — add a note, a login, a card, an ssh key, a Wi-Fi network, an API token, a bank account or a file
- [`get`](/sefy/reference/get/) — copy a secret to the clipboard
- [`gen`](/sefy/reference/gen/) — generate a password or a passphrase, and keep it as a new login or in place of an old password
- [`open`](/sefy/reference/open/) — open an item's site and copy its password
- [`otp`](/sefy/reference/otp/) — copy a one-time code, store its key, or draw it for a phone
- [`fill`](/sefy/reference/fill/) — login, password and code to the clipboard in turn
- [`run`](/sefy/reference/run/) — run a command with secrets in its environment
- [`edit`](/sefy/reference/edit/) — change a title, contents or tags
- [`history`](/sefy/reference/history/) — earlier versions of an item's contents, and how each differs from now
- [`restore`](/sefy/reference/restore/) — bring an earlier version back, whole or one field
- [`rm`](/sefy/reference/rm/) — remove an item
- [`extract`](/sefy/reference/extract/) — write a stored file back to disk
- [`tags`](/sefy/reference/tags/) — list the tags in use

### Moving data in and out

- [`export`](/sefy/reference/export/) — write the contents out as sefy JSON, KeePass XML or CSV
- [`import`](/sefy/reference/import/) — add what sefy, KeePass, Bitwarden, 1Password, Proton Pass or a browser exported
- [`merge`](/sefy/reference/merge/) — fold another vault file into this one

### Between machines

- [`push`](/sefy/reference/push/) — send this vault to the remote
- [`pull`](/sefy/reference/pull/) — fetch the remote copy and fold it in
- [`sync`](/sefy/reference/sync/) — pull, then push
- [`doctor`](/sefy/reference/doctor/) — check that the vault, the transport and the clipboard work here

### The vault itself

- [`agent`](/sefy/reference/agent/) — keep the vault unlocked for a while, so that commands stop asking
- [`lock`](/sefy/reference/lock/) — lock it now
- [`settings`](/sefy/reference/settings/) — how long it stays unlocked, and how long a copy stays on the clipboard
- [`change-password`](/sefy/reference/change-password/) — replace the master password
- [`wipe`](/sefy/reference/wipe/) — overwrite and delete the vault, the copies beside it and, when asked, the remote one
- [`plugin`](/sefy/reference/plugin/) — inspect the installed transports
- [`self-update`](/sefy/reference/self-update/) — look for a newer sefy and put it in this one's place
- [`completions`](/sefy/reference/completions/) — print a shell completion script

## Choosing the vault

sefy has **no default location**: pass `--vault <FILE>` or set `SEFY_VAULT`. A
vault at a predictable path like `~/.sefy/vault` would undo the point of a file
that looks like nothing.

```sh
export SEFY_VAULT=~/backups/notes.bak
```

| Variable | Meaning |
| --- | --- |
| `SEFY_VAULT` | Path of the vault to work on, when `--vault` is not given. |

## The master password

The password is asked for on the terminal, without echo. For scripts,
`--password-env <VAR>` reads it from an environment variable instead.

A password cannot be passed as an argument: it would land in the shell history
and in every process listing. Password variables are never fixed names either —
you name them yourself and point sefy at them with `--password-env`,
`--item-password-env` or `--new-password-env`.

sefy reads such a variable as it starts and takes it out of its own environment,
so nothing it starts later - an editor, a browser, a transport - inherits it.
The shell or the CI job that set the variable still has it: keep it to the one
command, `VAULT_PW="$(…)" sefy --password-env VAULT_PW …`, where you can.

The prompt talks to the terminal itself rather than to stdin, so a command
whose input comes from a pipe can still ask — `cat notes.txt | sefy add note
draft` works. With no terminal at all — a script, CI, a service — sefy refuses
to prompt rather than hanging.

With an [agent](/sefy/reference/agent/) running, or the vault unlocked in the
[desktop app](/sefy/guides/desktop-app/#the-command-line-while-it-is-unlocked),
commands do not ask at all, terminal or not. `--password-env` still means that
password when it is given, and `change-password` and `wipe` always want it.

| Variable | Meaning |
| --- | --- |
| `SEFY_AGENT_SOCKET` | Where agents listen, in place of the usual place: see [`agent`](/sefy/reference/agent/#environment). |

## Syncing after a change

`--auto-sync on`, or `SEFY_AUTO_SYNC=on` in the environment, makes every command
that changes the vault end with a [`sync`](/sefy/reference/sync/) — the one
`sefy sync` would run here with no options. `--auto-sync off` turns it off for
one command. It is off unless asked for.

| Variable | Meaning |
| --- | --- |
| `SEFY_AUTO_SYNC` | `on` or `off`, when `--auto-sync` is not given. |
| `SEFY_TRANSPORT` | The transport to use when several are installed. |
| `SEFY_REMOTE_NAME` | What the remote copy is called; `vault` when unset. |

A sync that fails after a change prints a warning and does not fail the command:
the change is already on disk. See
[Syncing after every change](/sefy/guides/syncing/#syncing-after-every-change).

## References

Wherever a command takes a `<REFERENCE>`, it accepts:

1. an **id** — `sefy get 7`;
2. an **exact title**, case-insensitive — `sefy get bank`;
3. **text to search for**, matched against titles, note bodies and a record's
   public fields — `sefy get grocer`.

An exact title always beats a substring. If more than one item still matches,
sefy lists the candidates rather than guessing:

```console
$ sefy get mail
error: 2 items match "mail":
     3  mail — personal                 login
     7  mail — work                     login
narrow the text, or use an id
```

## Exit status

`0` on success, `1` on any error, `2` when the command line itself is wrong.
A sync after a change that failed is a warning, not an error: the change
succeeded. [`doctor`](/sefy/reference/doctor/) ends with `1` when any check
failed, [`audit`](/sefy/reference/audit/) when it found anything, and
[`wipe`](/sefy/reference/wipe/) when a file it was to destroy is still on disk.
Errors go to stderr; a wrong password and a file that is not a vault produce
the same message, because an authenticated blob genuinely cannot tell the two
apart.

[`run`](/sefy/reference/run/) is the exception: it ends with the status of the
command it started, and uses `125`, `126` and `127` for the ways that command
can fail to start at all.
