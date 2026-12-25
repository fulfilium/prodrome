//! The stored form of a body.
//!
//! `#[derive(Literal)]` writes the impl of [`Stored`] for an enum with
//! `#[literal(key = "name")]`. A program whose events print in a form of its
//! own writes the impl by hand.

#![warn(clippy::pedantic)]

use super::Body;
use crate::literal::codec::{Constructor, Fields};
use crate::literal::{ProdromeError, Value};

/// How the events of a body print:
/// `Constructor(<key fields>, at, actor, <body fields>)`.
pub trait Stored: Sized + 'static {
    /// The name of the body's type, which a refusal of an unknown event
    /// constructor names ([`no_arm`](crate::literal::codec::no_arm)).
    const NAME: &'static str;

    /// Each event constructor, with the key's fields, `at`, `actor`, then the
    /// body's fields; no constructor may have an envelope's name
    /// ([`crate::event::ENVELOPE_SIGNATURES`]), because a parse looks up the
    /// envelopes first.
    const EVENTS: &'static [Constructor];

    /// The body's constructor, and the values of its fields after `actor`.
    fn fields(&self) -> (Constructor, Vec<Value>);

    /// The key and the body that `fields` print. The caller reads `at` and
    /// `actor`, and builds the event with [`Event::new`](super::Event::new),
    /// which refuses what [`Body::admits`] refuses.
    ///
    /// # Errors
    ///
    /// The call has no constructor of the body, or a field of the key or of
    /// the body is missing or does not read.
    fn parse(fields: &mut Fields) -> Result<(Self::Key, Self), ProdromeError>
    where
        Self: Body;
}
