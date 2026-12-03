//! The events that an event's fields name (SPEC §3, "`verify`"): which
//! references the history does not meet, for `verify` and for the append.

use super::{Dag, Finding};
use prodrome_data::event::Hash;
use prodrome_data::schema::reference::Reference;
use prodrome_data::schema::Schema;

/// Why the history does not meet a [`Reference`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unmet {
    /// The history holds no object of the name: the event has not arrived
    /// yet.
    Unheld,
    /// The history holds an object of the name, and the object is no event
    /// of the constructor `to` that the reference requires.
    Mistyped { to: String },
}

impl Unmet {
    /// The sentence that says why `field` naming `named` is not met.
    pub fn explain(&self, field: &str, named: &Hash) -> String {
        match self {
            Unmet::Unheld => format!(
                "the field {field} names {named}, which the store does not hold: an event \
                 not yet received"
            ),
            Unmet::Mistyped { to } => format!(
                "the field {field} names {named}, which the store holds as an object that is no \
                 {to} event, and the field requires a {to} event"
            ),
        }
    }
}

impl<E: Schema> Dag<E> {
    /// Why the history does not meet `reference`, if it does not.
    #[must_use]
    pub fn unmet(&self, reference: &Reference<'_>) -> Option<Unmet> {
        self.known().unmet(reference)
    }

    /// Every reference of an event of the history that the history does not
    /// meet, as a finding.
    pub(super) fn reference_findings(&self) -> Vec<Finding> {
        let known = self.known();
        self.objects()
            .iter()
            .flat_map(|(name, object)| known.unmet_findings(name, object))
            .collect()
    }
}
