# ADR-0020: Updating sefy, and why it is done without network code

- **Status:** accepted
- **Date:** 2026-12-31
- **Amends:** ADR-0010 (how the desktop app is installed on Windows)

## Context

A sefy is updated by running its installer again. Nobody does that often, and the
window gives no sign that there is anything to run: a fix for a fault in what
opens vaults reaches the people who read release pages.

The other programs of the line look for a newer version once a day and put it in
at a press. Two things about sefy stand in the way of copying them.

**It has no network code.** Transports carry a vault by running `git` and `sftp`.
Neither `sefy` nor the window links an HTTP client or a TLS library, so what holds
a master password is a program that cannot talk to anybody. An updater that
brought one in would end that for a download twice a year.

**It is inconspicuous.** A vault's file says nothing about what made it, and sefy
keeps no list of vaults and no settings of its own on disk. A request to
`github.com/lacodda/sefy` every morning says it on the network instead.

On Windows there was a third. The window came as an NSIS installer, and Microsoft
Defender has called two of them a trojan by its machine-learned heuristics
(`Bearfoos.A!ml`): the wrapper, never the program inside, which it leaves alone.

## Decision

### sefy never looks by itself

`sefy self-update` and the **Check for updates** button are the only ways a
question reaches the releases. There is no daily check and no setting that turns
one on.

### The system's curl brings the release

`sefy_core::update` runs `curl` and `tar`, as a transport runs `git`. Both are part
of Windows since 10 1803 and of macOS, and the installer on Linux is run through
`curl` already. Every request to the releases is held to HTTPS, redirects
included. `deny.toml` refuses HTTP clients and TLS libraries in the tree, so the
claim is checked on every push and not only made.

### What is trusted

A release carries `SHA256SUMS`, and every file is held to it. Both come from the
same place, so this answers for a download that was cut short or altered on the
way and not for a release page somebody took over. An update is trusted exactly
as far as the one-line installer is, and the threat model says so. A signature
made with a key kept outside GitHub would say more; it needs such a key first.

### Everything the installer put there, or nothing

The command line, its transports and the window are of one version, since they
speak to each other, and are replaced together. Each new program is started once,
in a directory beside the one it will replace, before any old one is touched; then
they are renamed into place, and a rename that fails undoes the ones before it. A
program that is running is moved aside, which Windows allows where it does not
allow writing, and cleared away at the next start.

One exception. If the command line asked and the new *window* does not start here,
the window stays as it was and the rest is updated: a security program that holds
back one file few machines have seen is no reason to keep the command line old.

A sefy that npm, cargo or the system's packages put here is theirs to replace. The
command they do it with is printed instead.

### Two channels, and nowhere to write the choice

Early builds of a next major version, `X.0.0-alpha.N`, are offered to whoever asks
for them, and `channels.json` on the page of the latest release says which there
is. A build goes on with the channel it came from: an early one with the early
ones, a finished one with the finished ones. Crossing over is asked for each time,
so there is no file to hold the answer.

### The vault as it was

The first time a newer sefy writes a vault whose schema it has moved on from, the
file as it was is kept beside it, in the same three places a merge keeps one. Going
back to the sefy before, from an early build above all, is replacing the vault
with that copy.

### The window on Windows is a program in an archive

`sefy-gui.exe` comes in a zip and lies beside `sefy.exe`. The one-line installer
copies it there, makes the shortcut in the Start menu, and takes away what the NSIS
installer left. There is no entry in the list of installed apps; the documentation
says what to delete.

## Alternatives

**An updater plugin.** Tauri's brings an HTTP client, a TLS library and their trees
into the process that holds the vault, replaces the window alone, and on Windows
works through an NSIS or MSI installer - the wrapper this is leaving behind.

**Running the installer script again.** It is the same few steps in a shell: a
`powershell` started by a password manager to run a script off the network is what
security programs are there to stop, and a failure half way has nobody to undo it.

**A daily check that can be turned off.** Whoever needs it off is the last to know
that it is on.
