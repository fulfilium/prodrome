//! A field of an event that names an event of its own schema (SPEC §3,
//! "`verify`").

use crate::event::Hash;

/// A field of an event that names, by its name (SPEC §3), an event of the
/// constructor `to` of the event's own schema.
///
/// The event is of the store's own history, so a name that the store does
/// not hold is a reference not yet met: `verify` reports it, and an append
/// takes it, because the named event may arrive later. A field that may
/// name an object of another store is no `Reference`: a schema gives no
/// `Reference` for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reference<'e> {
    /// The name of the field.
    pub field: &'e str,
    /// The name of the object that the field names.
    pub named: &'e Hash,
    /// The constructor of the event that the field must name. An append
    /// refuses a reference to a held object of any other kind.
    pub to: &'e str,
}
