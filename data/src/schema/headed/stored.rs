//! The stored form of a body, which `#[derive(Literal)]` writes from the
//! body's enum.
//!
//! A body is an enum of the event kinds of one schema. Its derived [`Sum`]
//! gives each kind's constructor and fields. [`Stored`] adds the head that
//! every event has: the key, `at` and `actor`. The host's impl of [`Body`]
//! gives the three items that follow from the head to this trait, and keeps
//! the rest:
//!
//! ```text
//! impl Body for Said {
//!     const EVENTS: &'static [Constructor] = <Self as Stored>::HEADED;
//!
//!     fn fields(&self) -> (Constructor, Vec<Value>) {
//!         self.headed_arm()
//!     }
//!
//!     fn parse(fields: &Fields<'_>) -> Result<Event<Self>, ProdromeError> {
//!         <Self as Stored>::parse_event(fields)
//!     }
//!     // The key, the registers, `writes`, `asks` and `admits` are the host's.
//! }
//! ```

#![warn(clippy::pedantic)]

use super::{Body, Event};
use crate::literal::codec::{Constructor, Fields, Literal, Sum};
use crate::literal::{ProdromeError, Value};

/// A body whose events print as `Constructor(<key>, at, actor, <fields>)`,
/// where each constructor and its fields come from the body's [`Sum`].
///
/// `#[literal(key = "name")]` on the enum writes the impl. The key is one
/// field of a type that is a [`Literal`].
pub trait Stored: Body + Sum {
    /// The stored name of the key's field.
    const KEY: &'static str;

    /// The constructors of the sum, each with the fields `KEY`, `at` and
    /// `actor` first: the value of [`Body::EVENTS`].
    const HEADED: &'static [Constructor];

    /// The constructor of `self` from [`Stored::HEADED`], with the head's
    /// fields first, and the values of the variant's fields: the value of
    /// [`Body::fields`].
    fn headed_arm(&self) -> (Constructor, Vec<Value>) {
        let (_, values) = self.arm();
        (Self::HEADED[self.position()], values)
    }

    /// Reads the event that `fields` print: the body, then the key, `at` and
    /// `actor`, and builds it with [`Event::new`], so that the read refuses
    /// what [`Body::admits`] refuses.
    ///
    /// # Errors
    ///
    /// The call has no variant of the body, a field is missing or does not
    /// read, or [`Body::admits`] refuses.
    fn parse_event(fields: &Fields<'_>) -> Result<Event<Self>, ProdromeError>
    where
        Self::Key: Literal,
    {
        let body = Self::from_arm(fields.call())?;
        Event::new(
            fields.get(Self::KEY)?,
            fields.get("at")?,
            fields.get("actor")?,
            body,
        )
        .map_err(|refused| ProdromeError::invalid(refused.to_string()))
    }
}
