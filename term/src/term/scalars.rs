//! The types of the fields of a layer that are not children
//! (`docs/design-kernel-definitions.md`, section 2, "The type of a body").

use std::fmt::Debug;

use crate::fpl::{Delta, Instant};

/// The type of each kind of field of a layer that is not a child: a number,
/// an instant, a span and the name of an entity. [`KernelF`](super::KernelF),
/// [`CurvePoint`](super::CurvePoint) and
/// [`Schedule`](crate::schedule::Schedule) take the types from one value of
/// this trait.
///
/// An instant is ordered where two instants can be compared, so that a
/// schedule can refuse two knots out of order.
pub trait Scalars: Clone + Debug + PartialEq {
    type Number: Clone + Debug + PartialEq;
    type At: Clone + Debug + PartialEq + PartialOrd;
    type Span: Clone + Debug + PartialEq;
    type Entity: Clone + Debug + PartialEq;
}

/// The fields of a term that a store holds: every field is a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Given;

impl Scalars for Given {
    type Number = f64;
    type At = Instant;
    type Span = Delta;
    type Entity = String;
}
