//! A composed schema (SPEC §4, "A composed schema"): [`Both<A, B>`], whose
//! events are the events of `A` or of `B`, over one DAG.
//!
//! - Its key is `Side<A::Key, B::Key>`, so an entity of one schema is never
//!   an entity of the other.
//! - Its vocabulary is a [`Union`] of the two vocabularies, which refuses two
//!   vocabularies that would read one print as an event of both.
//! - An event prints as the event of its own schema, and the print holds no
//!   side: the parse finds the schema by the event constructor's name. So an
//!   object of `A` has one name in a store of `A` and in a store of `Both<A,
//!   B>`.
//! - Its registers are each schema's registers ([`Registers`]), and a policy
//!   reads each event as its own schema's.
//! - It reads no husk ([`Schema::husk`]), so a store at it reads a print that
//!   does not hash to its name as tampered, whichever schema the print is of.
//!
//! A reader of one schema reads the nodes of that side alone, through
//! `Node::left` or `Node::right` of `prodrome-dag`, at the types of that
//! schema.

mod registers;
mod union;

pub use registers::Registers;
pub use union::{Collision, Listed, Union};

use crate::event::Actor;
use crate::literal::{Datetime, ProdromeError, Value};
use crate::schema::reference::Reference;
use crate::schema::side::Side;
use crate::schema::Schema;

/// An event of the schema `A` or of the schema `B`, with its key on its side.
///
/// Only [`Both::of`] makes one, so the key is always the key of the event.
#[derive(Debug, Clone, PartialEq)]
pub struct Both<A: Schema, B: Schema> {
    key: Side<A::Key, B::Key>,
    event: Side<A, B>,
}

impl<A: Schema, B: Schema> Both<A, B> {
    /// The event `event`, of its side's schema.
    #[must_use]
    pub fn of(event: Side<A, B>) -> Both<A, B> {
        let key = match &event {
            Side::Left(event) => Side::Left(event.key().clone()),
            Side::Right(event) => Side::Right(event.key().clone()),
        };
        Both { key, event }
    }

    /// The event, on its side.
    #[must_use]
    pub fn side(&self) -> &Side<A, B> {
        &self.event
    }

    #[must_use]
    pub fn into_side(self) -> Side<A, B> {
        self.event
    }
}

impl<A, B> Schema for Both<A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    type Vocabulary = Union<A::Vocabulary, B::Vocabulary>;
    type Key = Side<A::Key, B::Key>;
    type Register = Side<A::Register, B::Register>;

    /// The registers of `A`, then those of `B`.
    fn registers(vocabulary: &Self::Vocabulary) -> Vec<Self::Register> {
        A::registers(vocabulary.left())
            .into_iter()
            .map(Side::Left)
            .chain(
                B::registers(vocabulary.right())
                    .into_iter()
                    .map(Side::Right),
            )
            .collect()
    }

    type Registers<'a> = Registers<'a, A, B>;

    fn to_value(&self) -> Value {
        match &self.event {
            Side::Left(event) => event.to_value(),
            Side::Right(event) => event.to_value(),
        }
    }

    /// The schema whose event constructor names the value parses it.
    fn from_value(vocabulary: &Self::Vocabulary, value: Value) -> Result<Self, ProdromeError> {
        match vocabulary.side(constructor_name(&value)) {
            Some(Side::Left(())) => A::from_value(vocabulary.left(), value).map(Side::Left),
            Some(Side::Right(())) => B::from_value(vocabulary.right(), value).map(Side::Right),
            None => Err(ProdromeError::invalid(format!(
                "neither schema of a composed schema names the event {:?}",
                constructor_name(&value)
            ))),
        }
        .map(Both::of)
    }

    fn key(&self) -> &Self::Key {
        &self.key
    }

    fn at(&self) -> Datetime {
        match &self.event {
            Side::Left(event) => event.at(),
            Side::Right(event) => event.at(),
        }
    }

    fn actor(&self) -> &Actor {
        match &self.event {
            Side::Left(event) => event.actor(),
            Side::Right(event) => event.actor(),
        }
    }

    fn writes(&self) -> impl Iterator<Item = Self::Register> {
        match &self.event {
            Side::Left(event) => Side::Left(event.writes()),
            Side::Right(event) => Side::Right(event.writes()),
        }
    }

    /// The references of the event's own schema. A reference requires an
    /// event of one constructor of that schema. Its field can still hold the
    /// name of an object of the other schema: a composed store holds that
    /// object, and so an append refuses the event as a reference to an object
    /// of another kind, where a store of the schema alone takes it as a
    /// reference to an object that it does not hold (SPEC §9, law 108).
    fn references(&self) -> Vec<Reference<'_>> {
        match &self.event {
            Side::Left(event) => event.references(),
            Side::Right(event) => event.references(),
        }
    }

    fn asks(&self) -> bool {
        match &self.event {
            Side::Left(event) => event.asks(),
            Side::Right(event) => event.asks(),
        }
    }
}

/// The constructor name of `value`, or `""` where `value` is no call.
fn constructor_name(value: &Value) -> &str {
    value.as_call().map_or("", |call| call.name.as_str())
}
