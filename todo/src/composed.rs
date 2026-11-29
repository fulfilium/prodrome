//! The store of todos with definitions (SPEC §4, "A composed schema", and
//! §7.5): the todo schema composed with the schema of definitions, so that
//! one store holds the todos and the bodies that their calls call.
//!
//! A host opens every store of todos at [`Composed`], with the vocabulary of
//! [`vocabulary`], whatever the directory holds. A directory that holds no
//! `Defined` reads at `Composed` as it reads at the todo schema alone: every
//! object has its own bytes and its own name, and the todo side lists the
//! same rows (SPEC law 110).
//!
//! A program that opens the directory at the todo schema alone reads it as
//! before until the first `Defined` is written. From then, that program
//! reads the `Defined` as a print that does not parse, and its store refuses
//! every write to the directory (SPEC §4, "The composition goes one way").

use prodrome_data::schema::both::{Both, Collision, Union};
use prodrome_term::definitions::{Definitions, DefinitionsVocabulary};

use crate::event::TodoEvent;
use crate::payload::Payload;
use crate::todo::TodoVocabulary;

/// The schema of a store of todos with definitions: an event of the todo
/// schema, on the left, or a `Defined`, on the right.
pub type Composed<P> = Both<TodoEvent<P>, Definitions>;

/// The vocabulary of [`Composed`].
pub type ComposedVocabulary<P> = Union<TodoVocabulary<P>, DefinitionsVocabulary>;

/// The vocabulary at which a host opens a store of todos.
///
/// # Errors
///
/// The payload `P` names its record kind `Defined`, or it nests a
/// constructor that the terms of SPEC §7 also name, with other fields: the
/// two schemas then do not compose ([`Collision`]).
pub fn vocabulary<P: Payload>() -> Result<ComposedVocabulary<P>, Collision> {
    Union::new(TodoVocabulary::default(), DefinitionsVocabulary::default())
}
