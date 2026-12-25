//! The schema of definitions (SPEC §4, "The schema of definitions";
//! `docs/design-kernel-definitions.md`, section 2, "Where definitions
//! live"): one event, `Defined(name, at, actor, body, note)`, which gives the
//! name `name` the body `body`.
//!
//! The key of a `Defined` is its name, a [`Word`]: an identifier that does
//! not read as a hash. Each `Defined` writes the
//! one register of its name, whose order is discrete. So a later `Defined` of
//! a name replaces each earlier one that its writer saw, and two writers who
//! define one name without seeing each other give the register two
//! candidates: a conflict (SPEC laws 31 and 37). A policy reads a `Defined`
//! as it reads any event, so a `Defined` by an actor whom the policy does
//! not trust is a claim (SPEC §5).
//!
//! The parse of a `Defined` admits its body through [`mk_body`], so a print
//! whose body `mk_body` refuses is not an event of the schema, and a store
//! reads its file as unread (SPEC §3).
//!
//! A store holds definitions beside the events of another schema, such as
//! the todo schema, at the composed schema `Both<_, Definitions>`
//! (`prodrome_data::schema::both`).
//!
//! [`mk_body`]: crate::term::mk_body

use std::convert::Infallible;

use prodrome_data::event::Actor;
use prodrome_data::fold::sole::{One, Only, Whole};
use prodrome_data::literal::codec::{Constructor, Fields, Literal};
use prodrome_data::literal::{Datetime, ProdromeError, Signature, Value, Vocabulary};
use prodrome_data::schema::headed::{Body as Part, Constructors, Event, Stored};

use crate::term::schema::signatures;
use crate::term::Body;
use crate::word::Word;

/// The one event constructor of the schema, with its declared field order.
const DEFINED: Constructor = ("Defined", &["name", "at", "actor", "body", "note"]);

/// What a `Defined` gives its name: a body that [`mk_body`] admitted, and a
/// note for people, such as the names that its writer gives the parameters.
///
/// [`mk_body`]: crate::term::mk_body
#[derive(Debug, Clone, PartialEq)]
pub struct Definition {
    body: Body,
    note: String,
}

impl Definition {
    #[must_use]
    pub fn body(&self) -> &Body {
        &self.body
    }

    #[must_use]
    pub fn note(&self) -> &str {
        &self.note
    }
}

/// An event of the schema of definitions: `Defined(name, at, actor, body,
/// note)`.
pub type Definitions = Event<Definition>;

/// The vocabulary of the schema of definitions: `Defined`, and the terms of
/// SPEC §7 with the body language of §7.5 inside its body.
pub type DefinitionsVocabulary = Constructors<Definition>;

/// The event `Defined(name, at, actor, body, note)`.
#[must_use]
pub fn mk_defined(
    name: Word,
    at: Datetime,
    actor: Actor,
    body: Body,
    note: impl Into<String>,
) -> Definitions {
    Event::of(
        name,
        at,
        actor,
        Definition {
            body,
            note: note.into(),
        },
    )
}

impl Stored for Definition {
    const NAME: &'static str = "Definition";

    const EVENTS: &'static [Constructor] = &[DEFINED];

    fn fields(&self) -> (Constructor, Vec<Value>) {
        (DEFINED, vec![self.body.to_value(), self.note.to_value()])
    }

    fn parse(fields: &mut Fields) -> Result<(Word, Self), ProdromeError> {
        let definition = Definition {
            body: fields.get("body")?,
            note: fields.get("note")?,
        };
        Ok((fields.get("name")?, definition))
    }
}

impl Part for Definition {
    type Key = Word;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<Definitions>>;
    type Refusal = Infallible;

    /// The terms of SPEC §7, with `Arg` and `Call`.
    fn nested(name: &str) -> Option<Signature<'static>> {
        signatures().signature(name)
    }

    fn nested_names() -> Vec<&'static str> {
        signatures().names().collect()
    }

    /// A `Defined` writes the register of its name.
    fn writes(&self) -> impl Iterator<Item = Only> {
        std::iter::once(Only)
    }
}
