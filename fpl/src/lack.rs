//! A qualified reference that the set of stores does not hold (SPEC §7.2,
//! law 41): it names no node, the walk does not step to it, and it reads
//! `∅`. A reader names it, so that a person learns which store to give.

use crate::node::Node;

/// Why a `RefIn(store, entity)` names no node of a set of stores.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Lack {
    /// The set holds no member that `store` names: no declared name, and no
    /// genesis of a member. `store` is the qualifier as the term holds it.
    Store { store: String, entity: String },
    /// The set holds the member, and the member holds no entity of this
    /// key: the node that the reference would name.
    Entity(Node),
}
