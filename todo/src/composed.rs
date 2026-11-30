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
//! reads each `Defined` as a print that does not parse, and leaves out each
//! `Defined` and what rests on one: its signatures, each later snapshot, and
//! each todo change whose deps name it. Its store on disk refuses every
//! append while it holds such a print (SPEC §4, "A store of todos with
//! definitions").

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
/// [`Collision::Event`], where a name of one schema's events is a name that
/// the other admits: the payload `P` names its record kind `Defined`, or
/// after a constructor of the terms of SPEC §7, such as `Flat`, or its
/// vocabulary nests a constructor named `Defined`. Both schemas nest the
/// terms with one signature each, because the todo schema's vocabulary
/// gives a term's name the term's signature before the payload's, so
/// [`Collision::Fields`] does not occur.
pub fn vocabulary<P: Payload>() -> Result<ComposedVocabulary<P>, Collision> {
    Union::new(TodoVocabulary::default(), DefinitionsVocabulary::default())
}
