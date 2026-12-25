//! The todo schema as data (SPEC §4, §6). This crate reads no history and
//! evaluates no term.
//!
//! - Build: the constructors of [`event`] return a [`event::TodoEvent`].
//! - Print and parse: a [`event::TodoEvent`] is a
//!   [`schema::Schema`](prodrome_data::schema::Schema) with the vocabulary
//!   [`todo::TodoVocabulary`].
//! - Payload: a host defines its record's fields with a
//!   [`payload::Payload`]. `reference` is the payload of the conformance
//!   vectors.
//!
//! - Open: a host opens a store of todos at [`composed::Composed`], the
//!   todo schema composed with the schema of definitions.
//! - Group: a group of todos is a todo whose spec is a weighted mean over
//!   references to its members. [`group::Group`] builds the term, reads it
//!   back, and writes the group's rule as words.
//!
//! `prodrome-core` re-exports [`composed`], [`event`], [`group`], [`payload`] and
//! `reference` at the same paths, and the items of [`todo`](mod@todo) at `prodrome::todo` and
//! `prodrome::fold`.

pub mod composed;
mod effects;
mod entry;
pub mod event;
pub mod group;
mod header;
pub mod markup;
pub mod payload;
/// The reference payload, with which `conformance/*.py` was taken. A host
/// defines its own payload and can turn off this default feature.
#[cfg(feature = "reference")]
pub mod reference;
pub mod todo;
mod word;
