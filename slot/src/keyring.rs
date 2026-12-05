//! The keys that one holder keeps, and the state of each key at an instant (SPEC §3, "A sealed
//! slot").

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::dag::Dag;
use prodrome_data::event::Hash;
use prodrome_data::husk::Husking;
use prodrome_data::literal::Datetime;

use crate::key::{NotOpened, SlotKey, TooLong};
use crate::slot::{Sealed, Slot};

/// The keys that one holder keeps, and the names of the keys that it destroyed.
///
/// The keyring is a value in memory and reads no clock. The host keeps the secrets where it can
/// destroy them, and builds the keyring from them.
#[derive(Debug, Default)]
pub struct Keyring {
    keys: BTreeMap<Hash, Held>,
}

#[derive(Debug)]
enum Held {
    Kept { key: SlotKey, until: Datetime },
    Destroyed,
}

/// The state of a key that a keyring holds or destroyed, at an instant.
#[derive(Debug, Clone, Copy)]
pub enum KeyState<'k> {
    /// Before the key's end: it seals and opens.
    Live(Live<'k>),
    /// At or after the key's end: it opens, and seals nothing.
    Expired(Opener<'k>),
    /// The secret is gone: nothing opens what the key sealed.
    Destroyed,
}

/// A kept key, which opens what it sealed. Only [`Keyring::state`] makes one.
#[derive(Debug, Clone, Copy)]
pub struct Opener<'k>(&'k SlotKey);

/// A live key, which seals and opens. Only [`Keyring::state`] makes one.
#[derive(Debug, Clone, Copy)]
pub struct Live<'k>(Opener<'k>);

/// What a holder reads of a slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Read<'s> {
    /// The content, opened with a kept key.
    Open(Vec<u8>),
    /// The name of the key: the key is destroyed, the holder never kept it, or the slot is
    /// dropped.
    Closed(&'s Hash),
}

/// The keyring holds the key's name already, kept or destroyed.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the keyring holds the key {} already, kept or destroyed", .0.as_str())]
pub struct AlreadyHeld(pub Hash);

/// Why a reseal made no slot.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NotResealed {
    #[error(transparent)]
    NotOpened(#[from] NotOpened),
    #[error(transparent)]
    TooLong(#[from] TooLong),
}

impl Keyring {
    #[must_use]
    pub fn new() -> Keyring {
        Keyring::default()
    }

    /// Keep `key`, live before `until`, and answer its name.
    ///
    /// # Errors
    ///
    /// The keyring holds the name already. So a destroyed key never comes back.
    pub fn keep(&mut self, key: SlotKey, until: Datetime) -> Result<Hash, AlreadyHeld> {
        let name = key.name().clone();
        match self.keys.entry(name.clone()) {
            std::collections::btree_map::Entry::Occupied(_) => Err(AlreadyHeld(name)),
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(Held::Kept { key, until });
                Ok(name)
            }
        }
    }

    /// The state of the key `name` at `at`, where the keyring holds or destroyed it.
    #[must_use]
    pub fn state(&self, name: &Hash, at: Datetime) -> Option<KeyState<'_>> {
        Some(match self.keys.get(name)? {
            Held::Kept { key, until } if at < *until => KeyState::Live(Live(Opener(key))),
            Held::Kept { key, .. } => KeyState::Expired(Opener(key)),
            Held::Destroyed => KeyState::Destroyed,
        })
    }

    /// Destroy the key `name`: its secret is overwritten with zeros and dropped, and the keyring
    /// keeps the name as destroyed. A name that the keyring never held is destroyed too, so that
    /// it is never kept later.
    pub fn destroy(&mut self, name: &Hash) {
        self.keys.insert(name.clone(), Held::Destroyed);
    }

    /// What this holder reads of `slot`. The state of the key at an instant does not matter: a
    /// live key and an expired key both open.
    ///
    /// # Errors
    ///
    /// The keyring keeps the slot's key, and the box does not authenticate under it.
    pub fn read<'s>(&self, slot: &'s Slot) -> Result<Read<'s>, NotOpened> {
        match slot {
            Slot::Sealed(sealed) => match self.keys.get(sealed.key()) {
                Some(Held::Kept { key, .. }) => Ok(Read::Open(key.open(sealed)?)),
                Some(Held::Destroyed) | None => Ok(Read::Closed(sealed.key())),
            },
            Slot::Dropped(key) => Ok(Read::Closed(key)),
        }
    }

    /// The names of the objects of `dag` that an erasure of the key `name` husks: each object
    /// held whole whose event holds a slot sealed under `name`, and whose every slot is sealed
    /// under a key that this keyring does not keep. A husk drops every sealed part, so an object
    /// with a slot under a kept key stays whole.
    #[must_use]
    pub fn erasable<E: Husking<Seal = Hash>>(&self, dag: &Dag<E>, name: &Hash) -> BTreeSet<Hash> {
        dag.objects()
            .iter()
            .filter(|(object, _)| !dag.husks().contains(*object))
            .filter_map(|(object, envelope)| Some((object, envelope.event()?)))
            .filter(|(_, event)| {
                event.sealed_under().any(|key| key == name)
                    && event.sealed_under().all(|key| !self.keeps(key))
            })
            .map(|(object, _)| object.clone())
            .collect()
    }

    fn keeps(&self, name: &Hash) -> bool {
        matches!(self.keys.get(name), Some(Held::Kept { .. }))
    }
}

impl Opener<'_> {
    /// The name of the key.
    #[must_use]
    pub fn name(&self) -> &Hash {
        self.0.name()
    }

    /// The content of `sealed`.
    ///
    /// # Errors
    ///
    /// The slot is sealed under another key, or its box does not authenticate.
    pub fn open(&self, sealed: &Sealed) -> Result<Vec<u8>, NotOpened> {
        self.0.open(sealed)
    }
}

impl<'k> Live<'k> {
    /// The key as an opener.
    #[must_use]
    pub fn opener(&self) -> Opener<'k> {
        self.0
    }

    /// `content` sealed under this key, with the nonce `nonce`, which the host draws at random
    /// for each seal.
    ///
    /// # Errors
    ///
    /// The content is longer than 256 GiB.
    pub fn seal(&self, nonce: [u8; 24], content: &[u8]) -> Result<Slot, TooLong> {
        self.0 .0.seal(nonce, content)
    }

    /// The content of `sealed`, opened with `from`, sealed under this key with `nonce`.
    ///
    /// # Errors
    ///
    /// `from` does not open `sealed`.
    pub fn reseal(
        &self,
        from: Opener<'_>,
        nonce: [u8; 24],
        sealed: &Sealed,
    ) -> Result<Slot, NotResealed> {
        let content = zeroize::Zeroizing::new(from.open(sealed)?);
        Ok(self.seal(nonce, &content)?)
    }
}
