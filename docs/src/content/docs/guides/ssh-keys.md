---
title: Keeping ssh keys in a vault
description: Store private keys and their passphrases, put a key back on a new machine, and know where this approach stops.
---

An ssh private key is a file that must not leak and must survive losing a
machine. A vault handles both: the key travels as one opaque blob, and the
passphrase that unlocks it can live beside it.

This guide covers putting keys in, getting them back onto a machine, and the
part worth being clear about — what happens between `sefy extract` and `ssh`.

sefy has a dedicated **`ssh-key`** kind, which stores the private key as a
field rather than a file — so it can be piped straight into `ssh-add` without
ever touching disk:

```console
$ sefy add ssh-key "deploy key" --private-key ~/.ssh/id_ed25519 --tag keys
Passphrase for the key (empty if it has none):
added "deploy key" as 6

$ sefy get "deploy key" --field private-key --stdout | ssh-add -
Identity added: (stdin) ((stdin))
```

Storing the key as a `file` item, below, is still the right call when you want
the key back on disk with its own path — restoring `~/.ssh` on a new machine,
or handing the file to a tool that only accepts a path. Use `ssh-key` when the
only thing you ever need is the value, piped into something that reads it from
stdin.

## Storing a key as a file

Add the private key as a file and the passphrase as a login, tagged so they
come back together:

```console
$ sefy add file ~/.ssh/id_ed25519 --tag keys
added "id_ed25519" as 3

$ sefy add login "id_ed25519 passphrase" --login you --tag keys
Password for this item:
added "id_ed25519 passphrase" as 4
```

Contents are stored byte for byte, so a key comes back exactly as it went in —
no re-encoding, no trailing-newline surprises, nothing that would make `ssh`
reject it.

The **public** key is worth storing too. It is not a secret, but regenerating it
on a new machine means having the private key already unlocked, and you may want
to paste it into a service before you have a working key on that machine:

```sh
sefy add file ~/.ssh/id_ed25519.pub --tag keys
```

With several keys, give them titles that say where they belong rather than
leaving the filename to do it:

```console
$ sefy add file ~/.ssh/id_ed25519 -T "work key" --tag keys,work
added "work key" as 5
```

Then the set comes back as a set:

```console
$ sefy ls --tag keys
5  work key               file        [keys, work]
4  id_ed25519 passphrase  login       [keys]
3  id_ed25519             file        [keys]
```

## Putting a key back on a machine

```console
$ sefy extract id_ed25519 -o ~/.ssh/id_ed25519
wrote /home/you/.ssh/id_ed25519 (464 bytes)
```

An existing file is never overwritten silently:

```console
$ sefy extract id_ed25519 -o ~/.ssh/id_ed25519
error: /home/you/.ssh/id_ed25519 already exists; pass --force to overwrite
```

ssh refuses a private key that is readable by anyone else. On Linux and macOS
`extract` writes the file readable and writable by you alone (`0600`), so it is
ready as it lands; on Windows it takes the permissions of the folder it lands
in, and `~/.ssh` is yours alone already.

Then the one step sefy does not do for you.

**Get the passphrase.** It goes to the clipboard, so it does not land in your
scrollback:

```console
$ sefy get "id_ed25519 passphrase"
copied password of "id_ed25519 passphrase" to the clipboard; clearing in 45s
```

Paste it when `ssh-add` asks. If the agent prompt is slower than the timer,
`--clear-after 120` gives you longer.

## The gap this leaves

Once `sefy extract` has run, the key is a plaintext file on disk, and it stays
one — that is what ssh needs it to be. A vault protects a key
*at rest, elsewhere*; it does not protect the working copy on a machine you are
using.

So the useful framing is: the vault is where the key survives losing the laptop,
not a way to run ssh without a key on disk. If a machine is untrusted, extracting
a key onto it hands the key over.

There is one place this is sharper than it looks. `sefy get` will not print a
stored file at all, not even with `--stdout`:

```console
$ sefy get id_ed25519 --stdout
error: "id_ed25519" is a file; write it to disk with: sefy extract 3
```

That is deliberate — a private key dumped into a terminal is a private key in
the scrollback — but it also means you cannot pipe a key straight into
`ssh-add -` from the vault. The key goes to disk first.

## A short-lived key on a machine you do not keep

If you must use a key somewhere temporary, extract it, load it into the agent,
and remove the file immediately — the agent keeps the decrypted key in memory
and no longer needs the file:

```sh
sefy extract id_ed25519 -o /tmp/k
ssh-add -t 3600 /tmp/k     # forget it again after an hour
rm /tmp/k
```

`rm` unlinks the file; it does not scrub the blocks it occupied, and on a
copy-on-write or flash-backed filesystem there is no reliable way to. Treat this
as reducing exposure, not eliminating it — and on a machine you truly do not
trust, use a key that machine is allowed to have, not this one.

## Restoring a whole machine

The point of storing keys this way shows up when a machine is gone. With the
vault file and the password:

```sh
export SEFY_VAULT=~/backups/notes.bak
mkdir -p ~/.ssh && chmod 700 ~/.ssh

sefy extract id_ed25519     -o ~/.ssh/id_ed25519
sefy extract id_ed25519.pub -o ~/.ssh/id_ed25519.pub
chmod 644 ~/.ssh/id_ed25519.pub    # the public half may be read by anyone
```

`~/.ssh/config` is not a secret, but it is tedious to rebuild from memory, and
it names the hosts you connect to. Keeping it in the vault is reasonable if you
would rather that list not sit in a public dotfiles repository:

```sh
sefy add file ~/.ssh/config --tag keys
```

## Rotating a key

Storing a key does not extend its life. When you replace one, add the new key
under a new title rather than editing the old item — an item's kind and contents
are replaced wholesale, and you want the old key retrievable until every server
has accepted the new one:

```sh
sefy add file ~/.ssh/id_ed25519_new -T "work key 2026" --tag keys,work
```

Remove the retired one once nothing depends on it:

```console
$ sefy rm "work key"
remove "work key" (5)? [y/N] y
removed 5
```

Remember that older **backups of the vault** still contain the retired key. That
is fine — a rotated key is only dangerous while it is still authorized — but it
is the reason rotation means removing the key from `authorized_keys`, not just
from the vault.
