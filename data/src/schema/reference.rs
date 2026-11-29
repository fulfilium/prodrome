//! A field of an event that names an object (SPEC §3, "`verify`").

use crate::event::Hash;

/// A field of an event that names an object by its name (SPEC §3), and
/// what the named object must be.
///
/// A reference may name an object that the store does not hold, for
/// example an object of another store. `verify` reports such a reference,
/// and an append takes it, because the store cannot tell what the object
/// is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reference<'e> {
    /// The name of the field.
    pub field: &'e str,
    /// The name of the object that the field names.
    pub named: &'e Hash,
    pub to: Target<'e>,
}

/// What the object that a [`Reference`] names must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target<'e> {
    /// Any object.
    Object,
    /// An event of the constructor with this name. An append refuses a
    /// reference to a held object of any other kind.
    Event(&'e str),
}
