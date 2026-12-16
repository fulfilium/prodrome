//! What a caller says of the objects of a store.

use std::collections::BTreeMap;

use prodrome_data::event::Hash;

/// What a plan says of one object that it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Leave the object out. An object that rests on it rests on what it
    /// rested on.
    Leave,
    /// Write the event of the object again, as the caller's map gives it. An
    /// object that holds no event is kept, and is written again only where
    /// something it rests on changed its name.
    Again,
}

/// What a caller says of the objects of a store: each object that the plan
/// names is left out or written again, and each other object is kept. A name
/// that the store does not hold has no effect.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan(BTreeMap<Hash, Act>);

impl Plan {
    /// What the plan says of `name`, where it names it.
    #[must_use]
    pub fn act(&self, name: &Hash) -> Option<Act> {
        self.0.get(name).copied()
    }
}

/// The plan that gives each name its act. A name given twice has its last act.
impl FromIterator<(Hash, Act)> for Plan {
    fn from_iter<I: IntoIterator<Item = (Hash, Act)>>(acts: I) -> Plan {
        Plan(acts.into_iter().collect())
    }
}
