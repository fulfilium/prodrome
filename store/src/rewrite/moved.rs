//! What a rewrite did to each object.

use std::collections::BTreeMap;

use prodrome_data::event::Hash;

/// What a rewrite did to one object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The object keeps its bytes, its name and its signatures.
    Stays,
    /// The object is written again under this name, which differs from its
    /// old name.
    Renamed(Hash),
    /// The object is not in the store after the rewrite.
    Left,
}

/// What a rewrite did to each object that the store held, by its old name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moved(BTreeMap<Hash, Outcome>);

impl Moved {
    /// What the rewrite did to the object that was held under `old`.
    #[must_use]
    pub fn get(&self, old: &Hash) -> Option<&Outcome> {
        self.0.get(old)
    }

    /// Each object that the store held, in name order.
    pub fn iter(&self) -> impl Iterator<Item = (&Hash, &Outcome)> {
        self.0.iter()
    }
}

impl FromIterator<(Hash, Outcome)> for Moved {
    fn from_iter<I: IntoIterator<Item = (Hash, Outcome)>>(outcomes: I) -> Moved {
        Moved(outcomes.into_iter().collect())
    }
}
