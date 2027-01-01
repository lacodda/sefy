---
title: Cryptography
description: What seals a vault, to the number - where the code comes from, who has looked at it, what it does not promise, and how to open a vault without sefy.
---

Everything a cryptographer would ask about a vault, in one place. The layout of the
file is in [How the vault works](/sefy/concepts/vault-format/), and what all of this
does and does not protect against is in the [threat model](/sefy/concepts/threat-model/).

## In short

| | |
| --- | --- |
| Key derivation | Argon2id, version 1.3: 64 MiB, 3 passes, 4 lanes |
| Salt | 16 random bytes, new at every save |
| Key | 256 bits, so new at every save too |
| Encryption | XChaCha20-Poly1305 |
| Nonce | 24 random bytes, new at every save |
| Tag | 16 bytes, over everything that is sealed |
| Randomness | the operating system's: `ProcessPrng` on Windows, `getrandom` on Linux, `getentropy` on macOS |

The Argon2id numbers are the second option [RFC 9106](https://www.rfc-editor.org/rfc/rfc9106#section-4)
recommends, the one for a machine that cannot give 2 GiB to a password. They are the
same in every vault and every version of sefy. There is one password, no key file, no
recovery key and no second way in.

No step uses public-key cryptography, so nothing here rests on factoring or on
elliptic curves, which is what a quantum computer would be good at.

## What a guess costs

Whoever has a copy of the file can try passwords against it for as long as they like,
on their own hardware. Argon2id is there to make each try expensive: it has to fill
64 MiB three times over, and that moves about 400 MB between the processor and its
memory. A graphics card that moves a terabyte in a second cannot make more than about
2500 tries in that second, however many cores it has.

Against a **million** tries a second, which is 400 such cards doing nothing else, a
password picked at random is found on average in:

| Password | Bits | Time |
| --- | --- | --- |
| 2 words of `sefy gen --words` | 26 | 30 seconds |
| 3 words | 39 | 3 days |
| 8 random characters | 52 | 97 years |
| 4 words | 52 | 58 years |
| 5 words | 65 | 450 000 years |
| 6 words | 78 | 3.5 billion years |

A password a person made up has far fewer bits than its length suggests, because
people make them up alike. `sefy init` and `sefy change-password` say so when the one
you chose is easy to guess, and take it all the same: it is your vault.

## Where the code comes from

None of the cryptography is sefy's own. It comes from the
[RustCrypto](https://github.com/RustCrypto) project, and the exact versions are in
[`Cargo.lock`](https://github.com/lacodda/sefy/blob/main/Cargo.lock).

| Crate | What for | Reviewed by somebody else |
| --- | --- | --- |
| [`chacha20poly1305`](https://crates.io/crates/chacha20poly1305), [`chacha20`](https://crates.io/crates/chacha20), [`poly1305`](https://crates.io/crates/poly1305) | the cipher and the tag | once, by NCC Group in February 2020, with no significant findings. The code has changed since; the AVX2 half of `poly1305` was written after |
| [`argon2`](https://crates.io/crates/argon2), [`blake2`](https://crates.io/crates/blake2) | the key | not that their authors say. Held to the reference implementation's test vectors |
| [`getrandom`](https://crates.io/crates/getrandom) | asking the system for random bytes | not that its authors say |

**sefy itself has not been audited by anyone outside the project.** What is sefy's own
is the order things are done in, which is a few hundred lines:
[`crypto.rs`](https://github.com/lacodda/sefy/blob/main/crates/sefy-core/src/crypto.rs)
and [`format.rs`](https://github.com/lacodda/sefy/blob/main/crates/sefy-core/src/format.rs).
If you read them and find something, [this](https://github.com/lacodda/sefy/security/policy)
is how to say so.

## What holds it in place

- A vault written by the 0.5.0 binary is opened by the tests of every build. A new
  version of a crate that derived a different key would fail there.
- Every build passes a vault to the published release before it and takes it back.
- Every build's vault is opened by the script below, which shares no code with sefy.

## What the file still tells

To somebody without the password:

- **about how much is in it**, to within a page or two of 4096 bytes;
- **when it was last saved**, if the file system or the cloud keeps the time;
- **that it is random bytes**, which is unusual for a file, and is not a name.

Until 0.25 it told one more thing: its length was always 57 bytes more than a multiple
of 4096. The first save by 0.25 or later ends that for the file it writes, and not for
earlier copies of it in a backup or in a repository's history.

## What it does not promise

- **That it is the latest.** An older copy of your vault, put in the place of the newer
  one, opens: it is a genuine vault. Whoever can write to the file can do that, or
  delete it.
- **That a new password shuts out the old one everywhere.** It seals the vault and the
  copies beside it anew. A copy that has gone elsewhere stays under the password it had.
- **That a file opens under one password only.** Poly1305 does not rule out a file made
  on purpose to open under two. Making one takes knowing both, so it says nothing about
  yours; do not take a vault somebody hands you as proof of what they have shown others.

## Opening a vault without sefy

A vault is not a trap: the format is small enough to be read by thirty lines of Python
and two libraries that have nothing to do with sefy. This is
[`tools/open-vault.py`](https://github.com/lacodda/sefy/blob/main/tools/open-vault.py),
whole:

```python
"""Opens a sefy vault without sefy, and prints everything in it as SQL.

    pip install argon2-cffi pynacl
    python open-vault.py notes.bak

Needs Python 3.11. Nothing is written to the disk.
"""

import getpass
import sqlite3
import sys

from argon2.low_level import Type, hash_secret_raw
from nacl.bindings import crypto_aead_xchacha20poly1305_ietf_decrypt as unseal

with open(sys.argv[1], "rb") as file:
    vault = file.read()
salt, nonce, sealed = vault[:16], vault[16:40], vault[40:]
password = getpass.getpass("Master password: ") if sys.stdin.isatty() else sys.stdin.readline().rstrip("\r\n")

key = hash_secret_raw(
    password.encode(), salt, time_cost=3, memory_cost=64 * 1024, parallelism=4, hash_len=32, type=Type.ID
)
plain = unseal(sealed, None, nonce, key)
if plain[0] != 1:
    sys.exit(f"format version {plain[0]}, and this reads version 1")

database = sqlite3.connect(":memory:")
database.deserialize(plain[1:])
for line in database.iterdump():
    print(line)
```

It prints every secret in the vault, so mind where the output goes. To take the data to
another program, [`sefy export`](/sefy/reference/export/) is the better way.

## Related

- [How the vault works](/sefy/concepts/vault-format/) - the file, byte by byte
- [Threat model](/sefy/concepts/threat-model/) - what all this is for
- [`gen`](/sefy/reference/gen/) - a master password worth the trouble
