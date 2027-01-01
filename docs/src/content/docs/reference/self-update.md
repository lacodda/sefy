---
title: "self-update"
description: Look for a newer sefy, and put it in this one's place.
---

Asks the releases for the newest version, says what it found, and after a yes
replaces what the [installer](/sefy/getting-started/#install) put on this
machine: the command line, its transports and the
[desktop app](/sefy/guides/desktop-app/).

## Usage

```console
$ sefy self-update
sefy X.Y.Z is out, and this is A.B.C
what it brings: https://github.com/lacodda/sefy/releases/tag/vX.Y.Z
it replaces:
  /home/you/.local/bin/sefy
  /home/you/.local/share/sefy/sefy-gui.AppImage
  the transports that came with it, in /home/you/.local/share/sefy/plugins
replace them now? [y/N] y
downloading sefy-vX.Y.Z-x86_64-unknown-linux-musl.tar.gz
downloading sefy_X.Y.Z_amd64.AppImage
updated to sefy X.Y.Z
a desktop app that is open goes on as it was until you start it again
```

| Option | |
| --- | --- |
| `--check` | Only say whether there is a newer one. Nothing is asked and nothing changes. |
| `--yes`, `-y` | Do not ask. For a script; without a terminal to ask on, the command stops unless this is given. |
| `--channel stable\|alpha` | Which releases to look among: see [Early builds](#early-builds). |

A [transport](/sefy/reference/plugin/) that did not come with sefy is left alone.

It takes no password and no vault. An [agent](/sefy/reference/agent/) is the
program being replaced, holding a password, so the vault is locked on the way.

## sefy never looks by itself

This command, and **Check for updates** in the desktop app, are the only things
that ask. There is no check at the start and no check once a day: a question sent
every morning would say on your network what the vault's file takes care not to say
on your disk. To hear of releases without asking, watch the
[repository](https://github.com/lacodda/sefy) on GitHub for releases, or put
`sefy self-update --check` wherever you would like to be reminded.

## How it is done

sefy has no network code of its own. The release is brought by the system's `curl`
and unpacked by its `tar`, over HTTPS and nothing else, and every file is held to
the `SHA256SUMS` of the release.

Each new program is then started once, beside the one it will replace. If one does
not start on this machine, or cannot be put in place, everything stays as it was
and the command says why. There is one exception: when it is the new desktop app that does not
start, it is left at its old version, with a warning, and the rest is updated.

What is trusted in all this is GitHub and the account the releases come from,
exactly as when you ran the installer: see the
[threat model](/sefy/concepts/threat-model/#where-sefy-itself-comes-from).

## Installed another way

npm and cargo keep their own record of what is installed, and a file replaced
behind their back would leave them sure of the old version. A sefy that came from
one of them prints the command that updates it instead:

```console
$ sefy self-update
sefy X.Y.Z is out, and this is A.B.C
what it brings: https://github.com/lacodda/sefy/releases/tag/vX.Y.Z
npm put this one here, and keeps its own record of it
update it with: npm install -g sefy-cli@latest
```

## Early builds

While a major version is being built, its early builds go out as
`X.0.0-alpha.N`. They are rough in places, and no one is given one without asking:

```console
$ sefy self-update --channel alpha
```

From then on an early build goes on with the early builds, and with the finished
version once that is the newer one. `--channel stable` is the way back: it offers
the latest finished version, whose number is the lower one.

Nothing about the choice is written down. The build you have is the answer.

The first time a newer sefy changes the layout inside a vault, it
[keeps the file as it was](/sefy/concepts/versions/#the-vault-as-it-was) beside it.
Early builds are not made for macOS and go to no registry.

## A mirror

`SEFY_RELEASES_URL` names another place that answers as GitHub's page of releases
does. The installers read it too. What a mirror offers is held to the mirror's own
`SHA256SUMS`.

## Related

- [Install](/sefy/getting-started/#install) - and what the installer puts where
- [Versions and compatibility](/sefy/concepts/versions/) - what two different versions make of one vault
