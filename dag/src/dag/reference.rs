//! The objects that an event's fields name (SPEC §3, "`verify`"): which
//! references the history does not meet, for `verify` and for the append.

use super::{Dag, Finding};
use prodrome_data::event::Hash;
use prodrome_data::schema::reference::{Reference, Target};
use prodrome_data::schema::Schema;

/// Why the history does not meet a [`Reference`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unmet {
    /// The history holds no object of the name. The object may be of
    /// another store, or not yet received.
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
                "the field {field} names {named}, which the store does not hold: an object of \
                 another store, or one not yet received"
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
        let Some(held) = self.get(reference.named) else {
            return Some(Unmet::Unheld);
        };
        match reference.to {
            Target::Object => None,
            Target::Event(to) => {
                let of_to = held.event().is_some_and(|event| {
                    event
                        .to_value()
                        .as_call()
                        .is_some_and(|call| call.name == to)
                });
                (!of_to).then(|| Unmet::Mistyped { to: to.to_owned() })
            }
        }
    }

    /// Every reference of an event of the history that the history does not
    /// meet, as a finding.
    pub(super) fn reference_findings(&self) -> Vec<Finding> {
        let mut findings = Vec::new();
        for (name, object) in self.objects() {
            let Some(event) = object.event() else {
                continue;
            };
            for reference in event.references() {
                if let Some(why) = self.unmet(&reference) {
                    findings.push(Finding::Unmet {
                        object: name.clone(),
                        field: reference.field.to_owned(),
                        named: reference.named.clone(),
                        why,
                    });
                }
            }
        }
        findings
    }
}
