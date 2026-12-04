//! The frontier of an entity: its heads, or the names that keep it from having
//! heads.

use std::collections::BTreeSet;

use prodrome_data::event::Hash;

/// What an entity's held objects say of where the entity ends (SPEC §3,
/// "The frontier of an entity").
///
/// An entity has heads only where every name that its held objects rest on
/// is held. Where a name is missing, the entity has no heads, and the
/// frontier is the missing names. A program that matches on a `Frontier`
/// handles each case, and cannot read heads that stand on a missing name.
///
/// An entity with no held object has `Heads` with no name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frontier {
    /// The held objects of the entity that no held object rests on.
    Heads(BTreeSet<Hash>),
    /// The names, not held, that a held object of the entity rests on.
    Lacks(BTreeSet<Hash>),
}
