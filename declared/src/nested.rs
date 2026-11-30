//! The constructors that the fields of a declared schema's events hold,
//! beside the schema's events.

use prodrome_data::literal::{Signature, Vocabulary};
use prodrome_term::term::schema::signatures;

use super::admit::leaf;
use super::language::{Form, Type};

/// The constructors that a field of a declared event may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Nested {
    /// No field is a term, so no field holds a constructor.
    Nothing,
    /// A field is a term, in a list or not, so a field holds the
    /// constructors of the terms of SPEC §7.
    Terms,
}

impl Nested {
    /// The constructors that the fields of `form` hold.
    pub(crate) fn of(form: &Form) -> Nested {
        let term = form
            .events
            .iter()
            .flat_map(|event| &event.fields)
            .any(|field| *leaf(&field.ty) == Type::Term);
        if term {
            Nested::Terms
        } else {
            Nested::Nothing
        }
    }

    /// The signature of the constructor `name`, where a field may hold it.
    pub(crate) fn signature(self, name: &str) -> Option<Signature<'static>> {
        match self {
            Nested::Nothing => None,
            Nested::Terms => signatures().signature(name),
        }
    }

    /// Every constructor that a field may hold.
    pub(crate) fn names(self) -> Vec<&'static str> {
        match self {
            Nested::Nothing => Vec::new(),
            Nested::Terms => signatures().names().collect(),
        }
    }
}
