---
title: Getting Started
description: Install sefy, create a vault and put your first secrets in it.
---

## Install

One line on Windows (PowerShell):

```powershell
irm https://raw.githubusercontent.com/lacodda/sefy/main/tools/install.ps1 | iex
```

One line on macOS / Linux:

```sh
curl -fsSL https://raw.githubusercontent.com/lacodda/sefy/main/tools/install.sh | sh
```

Via npm:

```sh
npm install -g sefy-cli
```

Via cargo:

```sh
cargo install sefy
```

Or take a prebuilt archive from [Releases](https://github.com/lacodda/sefy/releases/latest)
(Windows x86_64, Linux x86_64, macOS arm64), unpack it and put `sefy` on your
`PATH`.

Both one-line installers also place any transport the archive carries into
sefy's plugins directory, so [`sefy sync`](/sefy/reference/sync/) has something
to call, and install the [desktop app](/sefy/guides/desktop-app/) - the same
vault in a window, with a quick search line one shortcut away. npm brings the
transports too, kept inside the package and found there. Installing through
cargo gets the CLI alone; add a transport with
`cargo install sefy-plugin-github` (a git repository) or
`cargo install sefy-plugin-sftp` (your own server), and see
[Syncing through a transport](/sefy/guides/syncing/) or
[Syncing to your own server](/sefy/guides/syncing-over-ssh/).

:::caution[On Windows, use the PowerShell line]
`install.sh` carries the macOS and Linux builds only. Running it from Git Bash,
MSYS2 or Cygwin stops with a pointer to `install.ps1` rather than installing
anything.
:::

To update, run [`sefy self-update`](/sefy/reference/self-update/), or press
**Check for updates** in the desktop app's Settings. sefy never looks for a newer
version by itself.

Shell completions:

```sh
sefy completions bash > /etc/bash_completion.d/sefy
sefy completions zsh  > ~/.zfunc/_sefy
```

`fish`, `powershell` and `elvish` work the same way.

## Point sefy at a file

sefy has **no default vault location**. A file at a predictable path would undo
the point of one that looks like nothing, so you say where it lives:

```sh
export SEFY_VAULT=~/backups/notes.bak
```

Every command also takes `--vault <FILE>` if you would rather be explicit, or
keep several vaults.

The name is yours. `notes.bak`, `archive-2019.dat`, anything at all — there is
no extension sefy expects and none it writes.

## Create the vault

```console
$ sefy init
New master password:
Repeat it:
created /home/you/backups/notes.bak
```

The password is asked for twice, because a typo here would lock you out of the
vault forever. It is never echoed, and it cannot be passed as an argument: that
would put it in your shell history and in every process listing.

The master password is the one secret sefy cannot keep for you, and it is typed
by hand. A passphrase of random words is the kind that is both strong and
typeable — [`gen`](/sefy/reference/gen/) makes one, no vault needed:

```console
$ sefy gen --words 6 --stdout
generated 6 words: 78 bits of entropy, strength 4/4
agreeably-cape-valid-unwary-widget-prozac
```

## Put things in

```console
$ sefy add note "bank card" --text "PIN 4815" --tag money
added "bank card" as 1

$ sefy add login mail --login someone@example.com --url https://mail.example.com --tag mail
Password for this item:
added "mail" as 2

$ sefy add file ~/.ssh/id_ed25519 --tag keys
added "id_ed25519" as 3
```

For a new account, let sefy make the password and keep it in one step — it is
stored as a login and then copied, ready for the sign-up form:

```console
$ sefy gen --save forum --login someone@example.com --url https://forum.example.com
added "forum" as 4
generated 20 characters: 130 bits of entropy, strength 4/4
copied it to the clipboard; clearing in 45s
clipboard cleared
```

A long note is easier in your editor:

```sh
sefy add note "journal" --editor
```

Coming from another password manager or a browser, bring everything at once:
`sefy import` reads what 1Password, Bitwarden, Proton Pass, KeePass, Chrome,
Firefox and Safari export, and [Moving between password managers](/sefy/guides/password-managers/)
walks through each.

## Get things out

```console
$ sefy ls
3  id_ed25519  file        [keys]
2  mail        login       [mail]
1  bank card   note        [money]

$ sefy get mail
copied password of "mail" to the clipboard; clearing in 45s
clipboard cleared
```

For pipes and scripts, print it instead — knowing that the secret then lives in
your terminal scrollback:

```console
$ sefy get "bank card" --stdout
PIN 4815
```

Files come back exactly as they went in:

```sh
sefy extract id_ed25519 -o ~/.ssh/id_ed25519
```

## Naming what you want

Commands take an item's **title**, an **id**, or **text to search for**. An
exact title always wins; when several items still match, sefy shows them rather
than picking one:

```console
$ sefy get ma
error: 2 items match "ma":
     4  mailing list                    note
     2  mail                            login
narrow the text, or use an id
```

## Not typing it every time

[`sefy agent`](/sefy/reference/agent/) asks for the password once and keeps it in
memory. Commands stop asking until nobody has used the vault for 15 minutes, or
until [`sefy lock`](/sefy/reference/lock/):

```console
$ sefy agent
Master password:
unlocked for 15m of nobody using it, 12h at most (agent pid 18792)
`sefy lock` locks it now
$ sefy get mail
copied password of "mail" to the clipboard; clearing in 45s
```

## In scripts

Passwords come from environment variables you name yourself:

```sh
export VAULT_PW='…'
sefy --password-env VAULT_PW ls
```

Without a terminal, sefy refuses to prompt rather than hanging — and `sefy rm`
refuses to assume "yes" unless you pass `--yes`.

A script that needs a token does not have to fetch it and export it: `sefy run`
puts it in the environment of one command, and nowhere else.

```sh
sefy run -e GITHUB_TOKEN=github -- ./release.sh
```

## Where next

- [The desktop app](/sefy/guides/desktop-app/) - the same vault in a window,
  and quick search from anywhere on the screen.
- [Moving between password managers](/sefy/guides/password-managers/) —
  arriving from another manager or a browser, and leaving again.
- [Moving a vault between machines](/sefy/guides/moving-a-vault/) — copying it,
  syncing services, and what to do when two copies drifted apart.
- [Keeping ssh keys in a vault](/sefy/guides/ssh-keys/) — keys and passphrases
  together, and putting them back on a new machine.
- [Commands](/sefy/reference/commands/) — every command, one page each.
- [How the vault works](/sefy/concepts/vault-format/) — the file format and the
  cryptography behind it.
- [Threat model](/sefy/concepts/threat-model/) — what sefy protects against,
  and what it does not.
