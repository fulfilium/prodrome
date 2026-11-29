//! The vocabulary of a composed schema: the names of two vocabularies, which
//! only [`Union::new`] puts together, after it checks that no event's name is
//! a name of the other vocabulary (SPEC §4, "A composed schema").

use std::collections::BTreeMap;

use crate::literal::{Signature, Vocabulary};
use crate::schema::side::Side;

/// A vocabulary that lists the names that it admits, so that [`Union::new`]
/// can compare two vocabularies.
///
/// Every name in either list must have a signature in the vocabulary, and the
/// vocabulary must admit no other name.
pub trait Listed: Vocabulary {
    /// The constructors of the schema's events.
    fn events(&self) -> Vec<&str>;

    /// The other constructors that the vocabulary admits: those inside the
    /// fields of an event. A name that the vocabulary hides behind another
    /// table of its own (SPEC §2) may be listed; [`Union::new`] reads the
    /// signature that [`Vocabulary::signature`] gives for it.
    fn nested(&self) -> Vec<&str>;
}

/// Why two vocabularies do not compose: a name that both of them admit.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Collision {
    /// One vocabulary names an event with the name, so a parse could not
    /// tell which schema the event is of.
    #[error("both schemas admit the constructor {0:?}, and one of them names an event with it")]
    Event(String),
    /// Both vocabularies nest a constructor with the name, with different
    /// fields, so one print would read differently at each schema.
    #[error("both schemas admit the constructor {0:?}, with different fields")]
    Fields(String),
}

/// The vocabulary of a composed schema: every name of `left` and of `right`.
///
/// Only [`Union::new`] makes one, so no event's name is a name of the other
/// vocabulary, and a constructor that both vocabularies nest has one field
/// order. A parse finds the schema of an event by the event's name alone.
#[derive(Debug, Clone)]
pub struct Union<L, R> {
    left: L,
    right: R,
    /// The schema whose event each event constructor names.
    events: BTreeMap<String, Side<(), ()>>,
}

impl<L: Listed, R: Listed> Union<L, R> {
    /// The union of `left` and `right`.
    ///
    /// # Errors
    ///
    /// The first name, in the order of `left`'s lists and then `right`'s,
    /// that keeps the two vocabularies from composing.
    pub fn new(left: L, right: R) -> Result<Union<L, R>, Collision> {
        for event in left.events() {
            if right.signature(event).is_some() {
                return Err(Collision::Event(event.to_owned()));
            }
        }
        for event in right.events() {
            if left.signature(event).is_some() {
                return Err(Collision::Event(event.to_owned()));
            }
        }
        for name in left.nested() {
            if let (Some(mine), Some(theirs)) = (left.signature(name), right.signature(name)) {
                if fields(mine) != fields(theirs) {
                    return Err(Collision::Fields(name.to_owned()));
                }
            }
        }
        let events = left
            .events()
            .into_iter()
            .map(|event| (event.to_owned(), Side::Left(())))
            .chain(
                right
                    .events()
                    .into_iter()
                    .map(|event| (event.to_owned(), Side::Right(()))),
            )
            .collect();
        Ok(Union {
            left,
            right,
            events,
        })
    }
}

impl<L, R> Union<L, R> {
    #[must_use]
    pub fn left(&self) -> &L {
        &self.left
    }

    #[must_use]
    pub fn right(&self) -> &R {
        &self.right
    }

    /// The schema whose event `name` names, or `None` where neither names an
    /// event with it.
    #[must_use]
    pub fn side(&self, name: &str) -> Option<Side<(), ()>> {
        self.events.get(name).copied()
    }
}

/// A name that both vocabularies admit has one signature, so the order in
/// which the union asks them changes no answer.
impl<L: Vocabulary, R: Vocabulary> Vocabulary for Union<L, R> {
    fn signature(&self, name: &str) -> Option<Signature<'_>> {
        self.left
            .signature(name)
            .or_else(|| self.right.signature(name))
    }
}

/// A union lists the names of both vocabularies, so a composed schema
/// composes again.
impl<L: Listed, R: Listed> Listed for Union<L, R> {
    fn events(&self) -> Vec<&str> {
        let mut events = self.left.events();
        events.extend(self.right.events());
        events
    }

    fn nested(&self) -> Vec<&str> {
        let mut nested = self.left.nested();
        nested.extend(self.right.nested());
        nested
    }
}

/// The field names of a signature in their order, or `None` for a signature
/// that admits any keyword.
fn fields<'s>(signature: Signature<'s>) -> Option<Vec<&'s str>> {
    match signature {
        Signature::Fields(fields) => Some(fields.to_vec()),
        Signature::Owned(fields) => Some(fields.iter().map(String::as_str).collect()),
        Signature::AnyKeywords => None,
    }
}
