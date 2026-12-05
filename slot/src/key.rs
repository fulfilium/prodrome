//! A slot key: 32 bytes that the host draws, the two values that the crate derives from them,
//! and the cipher that seals and opens a slot under them (SPEC §3, "A sealed slot").

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use prodrome_data::event::Hash;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::slot::{Sealed, Slot};

/// The prefix of the bytes that the name of a key is the SHA-256 of.
const NAME: &[u8] = b"prodrome slot name ";
/// The prefix of the bytes that the cipher key is the SHA-256 of.
const CIPHER: &[u8] = b"prodrome slot cipher ";
/// The prefix of the associated data of a box, before the name of its key.
const BOUND: &[u8] = b"prodrome slot ";

/// A key that seals slots: a secret of 32 bytes, and the name derived from it.
///
/// The host draws the secret from its random source, and the crate draws no random bits. The
/// secret is overwritten with zeros when the key is dropped. A key has no `Clone`, so that each
/// copy of the secret is one that its holder made and can destroy.
pub struct SlotKey {
    secret: Zeroizing<[u8; 32]>,
    name: Hash,
}

impl SlotKey {
    /// The key whose secret is `secret`. Its name is `sha256("prodrome slot name " || secret)`.
    ///
    /// The key takes its own copy of `secret`. The caller overwrites its copy when it no longer
    /// needs it.
    #[must_use]
    pub fn from_bytes(secret: [u8; 32]) -> SlotKey {
        let secret = Zeroizing::new(secret);
        let named = Zeroizing::new([NAME, secret.as_slice()].concat());
        SlotKey {
            name: Hash::of_bytes(&named),
            secret,
        }
    }

    /// The name that every slot sealed under this key prints.
    #[must_use]
    pub fn name(&self) -> &Hash {
        &self.name
    }

    /// The cipher, keyed with `sha256("prodrome slot cipher " || secret)`.
    fn cipher(&self) -> XChaCha20Poly1305 {
        let key: Zeroizing<[u8; 32]> = Zeroizing::new(
            Sha256::new()
                .chain_update(CIPHER)
                .chain_update(self.secret.as_slice())
                .finalize()
                .into(),
        );
        XChaCha20Poly1305::new(Key::from_slice(key.as_slice()))
    }

    /// The associated data of every box of this key: the prefix and the key's name.
    fn bound(&self) -> Vec<u8> {
        [BOUND, self.name.as_str().as_bytes()].concat()
    }

    pub(crate) fn seal(&self, nonce: [u8; 24], content: &[u8]) -> Result<Slot, TooLong> {
        let sealed = self
            .cipher()
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: content,
                    aad: &self.bound(),
                },
            )
            .map_err(|_| TooLong)?;
        Ok(Slot::Sealed(Sealed::new(self.name.clone(), nonce, sealed)))
    }

    pub(crate) fn open(&self, sealed: &Sealed) -> Result<Vec<u8>, NotOpened> {
        if sealed.key() != &self.name {
            return Err(NotOpened::OtherKey {
                slot: sealed.key().clone(),
                key: self.name.clone(),
            });
        }
        self.cipher()
            .decrypt(
                XNonce::from_slice(sealed.nonce()),
                Payload {
                    msg: sealed.sealed(),
                    aad: &self.bound(),
                },
            )
            .map_err(|_| NotOpened::Forged(self.name.clone()))
    }
}

/// The name only: a key's secret is never printed.
impl std::fmt::Debug for SlotKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlotKey")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

/// The content is longer than the cipher seals under one nonce, which is 256 GiB.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the content is longer than one slot seals")]
pub struct TooLong;

/// Why a key did not open a sealed slot.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotOpened {
    /// The slot is sealed under another key.
    #[error("the slot is sealed under the key {}, not under {}", slot.as_str(), key.as_str())]
    OtherKey { slot: Hash, key: Hash },
    /// The box does not authenticate under the key: a party changed it, or the key did not make
    /// it.
    #[error("the box under the key {} does not authenticate", .0.as_str())]
    Forged(Hash),
}
