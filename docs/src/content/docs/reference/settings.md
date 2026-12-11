---
title: "settings"
description: Show or change how long the vault stays unlocked and how long a copy stays on the clipboard.
---

Two settings, kept inside the vault: how long it stays unlocked with nobody
using it, and how long a copied secret stays on the clipboard. They are the
[desktop app's Settings](/sefy/guides/desktop-app/#settings), and either side
can set them.

## Usage

```sh
sefy settings [OPTIONS]
```

| Option | Meaning |
| --- | --- |
| `--lock-after <TIME>` | How long the vault stays unlocked with nobody using it: `1m`, `5m`, `15m`, `30m`, `1h` or `4h`. |
| `--clear-after <TIME>` | How long a copied secret stays on the clipboard: `15s`, `30s`, `45s`, `90s` or `3m`. |

A time is written `90s`, `15m` or `2h`; bare digits are seconds.

Without options it prints what the vault holds, and what each can be set to:

```console
$ sefy settings
lock-after   15m   on offer: 1m 5m 15m 30m 1h 4h
clear-after  45s   on offer: 15s 30s 45s 90s 3m
```

An option sets that one and prints both:

```console
$ sefy settings --lock-after 1h
lock-after   1h    on offer: 1m 5m 15m 30m 1h 4h
clear-after  45s   on offer: 15s 30s 45s 90s 3m
```

A new vault holds 15 minutes and 45 seconds.

## The same choices as the desktop app

A time that is not on offer is refused, and nothing given alongside it is set:

```console
$ sefy settings --clear-after 60
error: --clear-after 1m is not on offer; it takes one of 15s, 30s, 45s, 90s, 3m
```

A vault set from here to a time the app does not list would show a setting the
app could not display and could only put back to something else. One list, on
both sides, keeps every value either of them sets one the other can show and
choose again.

## Who goes by them

The settings travel with the vault, not with the machine: every machine that
opens it and every front end goes by the same two values.

- **`--lock-after`**: the [agent](/sefy/reference/agent/) locks after it unless
  started with `--ttl`, and so does the desktop app. An agent already running
  keeps the time it was started with; the desktop app takes the new one as soon
  as it sees the file change. Either way, a vault locks 12 hours after the
  password was given, however busy it is.
- **`--clear-after`**: [`get`](/sefy/reference/get/),
  [`otp`](/sefy/reference/otp/), [`open`](/sefy/reference/open/),
  [`fill`](/sefy/reference/fill/) and [`gen --save`](/sefy/reference/gen/) wait
  that long before clearing the clipboard unless given `--clear-after`, and the
  desktop app's Copy holds for it.

Setting one is a change to the vault like any other: it is sealed back to disk,
and with [`--auto-sync on`](/sefy/reference/commands/#syncing-after-a-change)
it reaches the remote.

## Related

- [`status`](/sefy/reference/status/) — shows them on its `policy` line
- [`agent`](/sefy/reference/agent/) — what `--lock-after` locks
- [`get`](/sefy/reference/get/) — what `--clear-after` clears
- [The desktop app](/sefy/guides/desktop-app/#settings) — the same two settings in the window
