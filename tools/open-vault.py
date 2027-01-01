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
