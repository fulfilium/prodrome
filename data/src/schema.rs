//! A schema: the type of a store's events, and what each event writes
//! (SPEC §4, `docs/design-register-types.md` §5).

pub mod both;
pub mod headed;
pub mod reference;
pub mod side;

use std::fmt::Debug;

use crate::event::Actor;
use crate::fold::Product;
#[cfg(doc)]
use crate::husk::Husking;
use crate::husk::{HuskObject, Other};
use crate::literal::{Datetime, ProdromeError, Value, Vocabulary};
use reference::Reference;

/// A store's event type: its stored shape, its key, and the registers each
/// event writes (SPEC §8).
///
/// No name in the vocabulary may be an envelope's name
/// ([`crate::event::ENVELOPE_SIGNATURES`]), because a parse looks up the
/// envelopes first. [`Schema::at`] is data, never an order (SPEC §1).
pub trait Schema: Clone + PartialEq + Debug + Send + Sync + 'static {
    /// The whitelist of SPEC §2 for this schema's events, as a value.
    type Vocabulary: Vocabulary + Clone + Debug + Send + Sync;

    /// The entity that an event is about.
    type Key: Clone + Ord + Debug + Send + Sync;

    /// The name of a register that a write supersedes in.
    type Register: Clone + Ord + Debug + Send + Sync + 'static;

    /// The registers that every entity of the vocabulary has, in the order
    /// that a reading lists them. [`Product::registers`] lists the registers
    /// of one entity, which can have more, such as the todo's entry
    /// registers.
    ///
    /// [`Product::registers`]: crate::fold::Product::registers
    fn registers(vocabulary: &Self::Vocabulary) -> Vec<Self::Register>;

    /// The registers of one entity (SPEC §6, "A schema's registers").
    type Registers<'a>: Product<'a, Schema = Self>;

    /// The event as a literal, with every field in declared order.
    fn to_value(&self) -> Value;

    /// Parses a literal into an event through every smart constructor. The
    /// event takes the strings of the literal without a copy.
    ///
    /// # Errors
    ///
    /// The vocabulary does not name the constructor, or a smart constructor
    /// refuses a field.
    fn from_value(vocabulary: &Self::Vocabulary, value: Value) -> Result<Self, ProdromeError>;

    fn key(&self) -> &Self::Key;

    fn at(&self) -> Datetime;

    fn actor(&self) -> &Actor;

    /// The registers whose writes this event supersedes, each once; a
    /// register that only accumulates is not among them (SPEC §6).
    fn writes(&self) -> impl Iterator<Item = Self::Register>;

    /// The fields of this event that name an event of this schema, each with
    /// the constructor that the named event must have (SPEC §3, "`verify`").
    /// A field that may name any object, also of another store, is not
    /// among them. The default names none.
    fn references(&self) -> Vec<Reference<'_>> {
        Vec::new()
    }

    /// Whether this event is about standing (SPEC §5): whether a policy such
    /// as `Untrusted` can make it a claim. The default is `true` for every
    /// event.
    fn asks(&self) -> bool {
        true
    }

    /// The husk that `print` holds, where `print` does not hash to its name
    /// (SPEC §3, "A husk").
    ///
    /// The default reads no husk, so such a print is tampered. A schema with
    /// husks implements [`Husking`] and answers
    /// `HuskObject::of_other(print).ok()`.
    fn husk(_print: &Other<'_>) -> Option<HuskObject<Self>> {
        None
    }

    /// The event with a part of filler in each part that a husk dropped, under
    /// the same key name (SPEC §3, "A husk", and "Rewrite"). The answer holds
    /// no dropped part, and a husk drops its filler again to this event.
    ///
    /// The default has no dropped part, so it answers the event itself. A
    /// schema that implements [`Husking`] must answer it, as it must answer
    /// [`Schema::husk`].
    #[must_use]
    fn filled(&self) -> Self {
        self.clone()
    }
}
