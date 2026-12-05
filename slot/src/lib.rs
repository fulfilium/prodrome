//! Sealed slots (SPEC §3, "A sealed slot"): content sealed under a key of its own, the key's
//! lifetime, a reseal under a new key, and an erasure that destroys the key and husks what only
//! it opened. `docs/design-sealed-slots.md` gives the reasons.
//!
//! A schema puts a [`Slot`] in its events where it wants sealed content, names [`SEALED`] in
//! its vocabulary for wholes and [`DROPPED`] in its vocabulary for husks, and implements
//! [`Husking`](prodrome_data::husk::Husking) with the key's name, a
//! [`Hash`](prodrome_data::event::Hash), as its `Seal`. A register reads [`Slot::key`] or
//! [`Slot::dropped`], so that a whole and its husk fold to the same state. The crate names no
//! schema of its own.
//!
//! The cipher is XChaCha20-Poly1305. The host draws each key's 32 bytes and each seal's 24
//! bytes of nonce, and the crate draws no random bits.

mod erase;
mod key;
mod keyring;
mod slot;

pub use erase::erase;
pub use key::{NotOpened, SlotKey, TooLong};
pub use keyring::{AlreadyHeld, KeyState, Keyring, Live, NotResealed, Opener, Read};
pub use slot::{Sealed, Slot, DROPPED, SEALED};
