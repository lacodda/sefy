//! Password-based authenticated encryption for the vault blob.
//!
//! A master password is stretched with Argon2id into a 256-bit key, which
//! XChaCha20-Poly1305 uses to seal the serialized database. Nothing here is
//! home-grown: the primitives come from the RustCrypto crates, and every salt and
//! nonce is freshly sampled from the operating system. What has been reviewed by
//! whom is on the docs' page about cryptography.

use crate::error::{Error, Result};
use argon2::{Algorithm, Argon2, Block, Params, Version};
use chacha20poly1305::aead::Aead;
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use zeroize::{Zeroize, Zeroizing, zeroize_stack};

/// Length of the Argon2id salt stored in front of the ciphertext.
pub const SALT_LEN: usize = 16;
/// Length of the XChaCha20-Poly1305 nonce stored after the salt.
pub const NONCE_LEN: usize = 24;
/// Length of the Poly1305 authentication tag appended to the ciphertext.
pub const TAG_LEN: usize = 16;
/// Length of the derived symmetric key.
pub const KEY_LEN: usize = 32;

/// Argon2id cost parameters for format version 1.
///
/// They are compiled in rather than stored in the file: a parameter block in
/// the clear would be exactly the kind of recognizable header the format exists
/// to avoid. Changing these means minting a new format version.
///
/// Crate-visible so that [`crate::format::SEALING`] describes these numbers
/// rather than a copy of them.
pub(crate) const ARGON2_MEMORY_KIB: u32 = 64 * 1024; // 64 MiB
pub(crate) const ARGON2_ITERATIONS: u32 = 3;
pub(crate) const ARGON2_PARALLELISM: u32 = 4;
/// The Argon2 variant the key is derived with, for the same reason.
pub(crate) const ARGON2_ALGORITHM: Algorithm = Algorithm::Argon2id;

/// How much of the stack is overwritten after the key has been worked with:
/// more than the derivation or the cipher reaches down to, where each leaves
/// the key and what it was made from in frames nobody owns any more.
const STACK_REACHED: usize = 64 * 1024;

/// A derived encryption key, wiped from memory when dropped.
///
/// Behind a pointer: a value kept in place is copied by every move, and what it
/// moved out of is wiped by nobody.
pub struct DerivedKey(Box<Zeroizing<[u8; KEY_LEN]>>);

impl DerivedKey {
    /// Stretches `password` into a key using the salt of an existing vault.
    pub fn derive(password: &[u8], salt: &[u8; SALT_LEN]) -> Result<Self> {
        let mut key = Self(Box::default());
        let stretched = key.stretch(password, salt);
        zeroize_stack::<STACK_REACHED>();
        stretched.map(|()| key)
    }

    // Never inlined, here and for the two below: its frame has to be gone for
    // the stack it used to be overwritten.
    #[inline(never)]
    fn stretch(&mut self, password: &[u8], salt: &[u8; SALT_LEN]) -> Result<()> {
        let params = Params::new(ARGON2_MEMORY_KIB, ARGON2_ITERATIONS, ARGON2_PARALLELISM, Some(KEY_LEN))
            .map_err(|_| Error::KeyDerivation)?;
        // Argon2 works in memory it is given rather than in its own, which it
        // would free as it stands: the last blocks are one hash away from the
        // key, and the first ones from the password.
        let mut memory = Zeroizing::new(vec![Block::new(); params.block_count()]);
        let argon2 = Argon2::new(ARGON2_ALGORITHM, Version::V0x13, params);
        argon2
            .hash_password_into_with_memory(password, salt, self.0.as_mut_slice(), memory.as_mut_slice())
            .map_err(|_| Error::KeyDerivation)
    }

    /// A key that arrived whole from whoever derived it: an agent, over its
    /// socket. Nothing, when it is not as long as a key.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut key = Self(Box::default());
        (bytes.len() == KEY_LEN).then(|| {
            key.0.copy_from_slice(bytes);
            key
        })
    }

    /// The key's bytes, to hand to a client of an agent.
    pub fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }

    /// A second copy, wiped on its own when dropped.
    pub fn duplicate(&self) -> Self {
        Self(self.0.clone())
    }

    /// Whether this is the same key.
    ///
    /// Compares two keys this process already holds, so nothing about the
    /// timing is worth anything to anyone able to measure it.
    pub fn same_as(&self, other: &Self) -> bool {
        self.as_bytes() == other.as_bytes()
    }

    /// The cipher under this key. It holds the key itself, and wipes it when
    /// dropped: the `zeroize` feature the crate is built with.
    fn cipher(&self) -> Result<XChaCha20Poly1305> {
        XChaCha20Poly1305::new_from_slice(self.as_bytes()).map_err(|_| Error::KeyDerivation)
    }

    /// Seals `plaintext` under a freshly sampled nonce.
    ///
    /// Returns the nonce alongside the ciphertext; the caller stores both.
    pub fn seal(&self, plaintext: &[u8]) -> Result<([u8; NONCE_LEN], Vec<u8>)> {
        let nonce_bytes = random_bytes::<NONCE_LEN>()?;
        let sealed = self.encrypt(&nonce_bytes, plaintext);
        zeroize_stack::<STACK_REACHED>();
        Ok((nonce_bytes, sealed?))
    }

    #[inline(never)]
    fn encrypt(&self, nonce_bytes: &[u8; NONCE_LEN], plaintext: &[u8]) -> Result<Vec<u8>> {
        let nonce = XNonce::try_from(&nonce_bytes[..]).map_err(|_| Error::KeyDerivation)?;
        self.cipher()?.encrypt(&nonce, plaintext).map_err(|_| Error::KeyDerivation)
    }

    /// Opens a sealed blob, verifying its authentication tag.
    ///
    /// A wrong password and a corrupted or unrelated file both fail here, and
    /// both surface as [`Error::WrongPasswordOrNotAVault`] — the tag check
    /// cannot tell them apart, and neither should the error.
    pub fn open(&self, nonce_bytes: &[u8; NONCE_LEN], ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let opened = self.decrypt(nonce_bytes, ciphertext);
        zeroize_stack::<STACK_REACHED>();
        opened
    }

    #[inline(never)]
    fn decrypt(&self, nonce_bytes: &[u8; NONCE_LEN], ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let nonce = XNonce::try_from(&nonce_bytes[..]).map_err(|_| Error::KeyDerivation)?;
        let plaintext = self.cipher()?.decrypt(&nonce, ciphertext).map_err(|_| Error::WrongPasswordOrNotAVault)?;
        Ok(Zeroizing::new(plaintext))
    }
}

impl std::fmt::Debug for DerivedKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DerivedKey(<redacted>)")
    }
}

/// Samples `N` bytes from the operating system random source.
pub fn random_bytes<const N: usize>() -> Result<[u8; N]> {
    let mut buf = [0u8; N];
    if getrandom::fill(&mut buf).is_err() {
        buf.zeroize();
        return Err(Error::Random);
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn salt() -> [u8; SALT_LEN] {
        [9u8; SALT_LEN]
    }

    #[test]
    fn seal_open_roundtrip() {
        let key = DerivedKey::derive(b"correct horse", &salt()).unwrap();
        let (nonce, ciphertext) = key.seal(b"attack at dawn").unwrap();
        let opened = key.open(&nonce, &ciphertext).unwrap();
        assert_eq!(opened.as_slice(), b"attack at dawn");
    }

    #[test]
    fn wrong_password_fails_to_open() {
        let key = DerivedKey::derive(b"correct horse", &salt()).unwrap();
        let (nonce, ciphertext) = key.seal(b"attack at dawn").unwrap();

        let other = DerivedKey::derive(b"wrong horse", &salt()).unwrap();
        assert!(matches!(other.open(&nonce, &ciphertext), Err(Error::WrongPasswordOrNotAVault)));
    }

    #[test]
    fn tampered_ciphertext_fails_to_open() {
        let key = DerivedKey::derive(b"pw", &salt()).unwrap();
        let (nonce, mut ciphertext) = key.seal(b"payload").unwrap();
        ciphertext[0] ^= 0x01;
        assert!(matches!(key.open(&nonce, &ciphertext), Err(Error::WrongPasswordOrNotAVault)));
    }

    #[test]
    fn same_plaintext_seals_to_different_ciphertexts() {
        let key = DerivedKey::derive(b"pw", &salt()).unwrap();
        let (first_nonce, first) = key.seal(b"payload").unwrap();
        let (second_nonce, second) = key.seal(b"payload").unwrap();
        assert_ne!(first_nonce, second_nonce);
        assert_ne!(first, second);
    }

    #[test]
    fn ciphertext_carries_the_authentication_tag() {
        let key = DerivedKey::derive(b"pw", &salt()).unwrap();
        let (_, ciphertext) = key.seal(b"payload").unwrap();
        assert_eq!(ciphertext.len(), b"payload".len() + TAG_LEN);
    }
}
