//! A write at its place in its entity's linear order.

use std::any::Any;
use std::fmt;
use std::sync::{Arc, OnceLock};

use crate::bitset::BitSet;
use crate::event::Hash;
use crate::schema::Schema;

/// One object that carries an event, where its entity's registers can see it.
#[derive(Debug, Clone, PartialEq)]
pub struct Stamp<E: Schema> {
    pub name: Hash,
    pub event: Arc<E>,
    place: Place<E::Key>,
    lent: Lent,
}

/// The write as a write of another schema, made on the first [`Stamp::lend`]
/// and kept as long as the stamp's place and event stay. The cell is empty
/// and allocates nothing until that first call, so a stamp of a schema that
/// composes nothing pays only the empty cell. A clone of a stamp that has
/// lent shares the copy, because the two have one place and one event until
/// one of them moves.
///
/// The copy is type-erased (`dyn Any`), because a stamp cannot name the
/// schema of its side: `Stamp<E>` knows only `E`, and the schema of a side is
/// a type parameter of the composed schema `E`, which `Stamp` cannot reach
/// without a new associated type on every schema.
#[derive(Clone, Default)]
struct Lent(OnceLock<Arc<dyn Any + Send + Sync>>);

/// A lent write is a copy of the stamp, so it changes no comparison.
impl PartialEq for Lent {
    fn eq(&self, _: &Lent) -> bool {
        true
    }
}

impl fmt::Debug for Lent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Lent")
    }
}

impl<E: Schema> Stamp<E> {
    /// Whether this write descends from `earlier`, which must be a write to the
    /// same entity, because positions are compared within one scope.
    pub fn descends(&self, earlier: &Stamp<E>) -> bool {
        self.place.ancestry.contains(earlier.place.position)
    }

    /// For this library's own code; no promise. The position in the scope's linear order.
    #[doc(hidden)]
    pub fn position(&self) -> usize {
        self.place.position
    }

    /// For this library's own code; no promise. The positions in its scope that the write rests on.
    #[doc(hidden)]
    pub fn ancestry(&self) -> &BitSet {
        &self.place.ancestry
    }

    /// For this library's own code; no promise. Only the fold of the DAG places a write.
    #[doc(hidden)]
    pub fn placed(name: Hash, event: Arc<E>, place: Place<E::Key>) -> Stamp<E> {
        Stamp {
            name,
            event,
            place,
            lent: Lent::default(),
        }
    }

    /// This write as a write of the schema `F`, whose event `event` gives: the
    /// same name and place, in the scope of the event's entity. The first call
    /// makes the write and the stamp keeps it, so a write is copied once while
    /// it stays in its place. A composed schema's product joins its side's
    /// product with the lent write.
    ///
    /// The answer is an `Option` because the copy is type-erased ([`Lent`]):
    /// a call at a schema `F` after a first call at another schema finds a
    /// copy of the other type, and answers `None`. A composed schema lends
    /// each stamp at the schema of its own side alone, so it never meets
    /// `None`.
    pub(crate) fn lend<F: Schema>(&self, event: impl FnOnce() -> F) -> Option<&Stamp<F>> {
        self.lent
            .0
            .get_or_init(|| Arc::new(self.project(event())))
            .downcast_ref()
    }

    fn project<F: Schema>(&self, event: F) -> Stamp<F> {
        let place = Place {
            position: self.place.position,
            ancestry: self.place.ancestry.clone(),
            scope: self
                .place
                .scope
                .as_ref()
                .map(|(genesis, _)| (genesis.clone(), event.key().clone())),
        };
        Stamp {
            name: self.name.clone(),
            event: Arc::new(event),
            place,
            lent: Lent::default(),
        }
    }

    /// For this library's own code; no promise. Makes room at `slot` of the write's scope.
    #[doc(hidden)]
    pub fn open(&mut self, slot: usize) {
        if self.place.position >= slot {
            self.place.open(slot);
            self.lent = Lent::default();
        }
    }

    /// For this library's own code; no promise. The write with `event` in place of its event.
    #[doc(hidden)]
    pub fn rewrite(&mut self, event: Arc<E>) {
        self.event = event;
        self.lent = Lent::default();
    }
}

/// For this library's own code; no promise. A position in an index, and its ancestors' positions.
#[derive(Debug, Clone, PartialEq)]
#[doc(hidden)]
pub struct Place<K> {
    pub position: usize,
    pub ancestry: BitSet,
    pub scope: Scope<K>,
}

impl<K> Place<K> {
    /// Makes room at `slot`: this place, if at or after it, moves up one.
    pub fn open(&mut self, slot: usize) {
        if self.position >= slot {
            self.position += 1;
            self.ancestry.open(slot);
        }
    }
}

/// For this library's own code; no promise. The legacy scope (`None`), or one prodrome's entity.
#[doc(hidden)]
pub type Scope<K> = Option<(Hash, K)>;
