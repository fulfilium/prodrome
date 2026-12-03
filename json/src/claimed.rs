//! The keys of an object that other reads take, and how a read through
//! [`FromMembers`](crate::FromMembers) sees the members of an object.

/// The keys of an object that other reads take. A read through
/// [`FromMembers`](crate::FromMembers) passes over a member whose key is
/// claimed, as serde's read passes over a member that another read took: the
/// fields of the struct that holds a flattened field, the tag of an enum
/// that serde tags inside its object, and the keys of an earlier flattened
/// field.
#[derive(Clone, Copy, Debug)]
pub enum Claimed<'c> {
    /// No key.
    Empty,
    /// The keys in the list, and the keys that the second value claims.
    Also(&'static [&'static str], &'c Claimed<'c>),
}

impl Claimed<'_> {
    /// Whether `key` is claimed.
    #[must_use]
    pub fn holds(self, key: &str) -> bool {
        let mut claimed = self;
        loop {
            match claimed {
                Claimed::Empty => return false,
                Claimed::Also(names, rest) => {
                    if names.contains(&key) {
                        return true;
                    }
                    claimed = *rest;
                }
            }
        }
    }
}

/// How a read through [`FromMembers`](crate::FromMembers) sees the members
/// of an object. In both views the read passes over the claimed keys.
#[derive(Clone, Copy, Debug)]
pub enum View<'c> {
    /// The read sees every member whose key is not claimed, as serde's read
    /// of an object or of the content of an enum does. A key that the type
    /// does not declare is refused under `#[serde(deny_unknown_fields)]`.
    Whole(Claimed<'c>),
    /// The read is of a field marked `#[serde(flatten)]`. A struct, and an
    /// enum that serde tags beside its content, see only the members whose
    /// keys they declare, as serde gives a flattened struct only its own
    /// members: the read passes over every other key. An enum that serde
    /// tags inside its object sees every member whose key is not claimed.
    Flattened(Claimed<'c>),
}

impl<'c> View<'c> {
    /// The keys that other reads take.
    #[must_use]
    pub fn claimed(self) -> Claimed<'c> {
        match self {
            View::Whole(claimed) | View::Flattened(claimed) => claimed,
        }
    }
}
