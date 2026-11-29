//! The types of the fields of a layer that are not children
//! (`docs/design-kernel-definitions.md`, section 2, "The type of a body").

use std::convert::Infallible;
use std::fmt::{self, Debug};

use super::schema::Slot;
use crate::fpl::{Delta, Instant};

/// The type of each kind of field of a layer that is not a child: a number,
/// an instant, a span and the name of an entity. [`KernelF`](super::KernelF),
/// [`CurvePoint`](super::CurvePoint) and
/// [`Schedule`](crate::schedule::Schedule) take the types from one value of
/// this trait.
///
/// The trait also gives each field as one [`Slot`] of the listing of a
/// layer's fields, so that one listing serves every stage.
pub trait Scalars: Clone + Debug + PartialEq {
    type Number: Clone + Debug + PartialEq;
    type At: Clone + Debug + PartialEq;
    type Span: Clone + Debug + PartialEq;
    type Entity: Clone + Debug + PartialEq;
    /// What the listing shows where a field holds a parameter. For
    /// [`Given`], no field holds one, and the type has no value.
    type Hole: Clone + Debug + PartialEq;

    fn number_slot<A>(number: &Self::Number) -> Slot<A, Self::Hole>;
    fn at_slot<A>(at: &Self::At) -> Slot<A, Self::Hole>;
    fn span_slot<A>(span: &Self::Span) -> Slot<A, Self::Hole>;
    fn entity_slot<A>(entity: &Self::Entity) -> Slot<A, Self::Hole>;

    /// A literal number: the value of a number field that a literal leaves
    /// out.
    fn literal_number(number: f64) -> Self::Number;
    /// A literal span: the value of a span field that a literal leaves out.
    fn literal_span(span: Delta) -> Self::Span;
}

/// The fields of a term that a store holds: every field is a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Given;

impl Scalars for Given {
    type Number = f64;
    type At = Instant;
    type Span = Delta;
    type Entity = String;
    type Hole = Infallible;

    fn number_slot<A>(number: &f64) -> Slot<A, Infallible> {
        Slot::Real(*number)
    }

    fn at_slot<A>(at: &Instant) -> Slot<A, Infallible> {
        Slot::At(*at)
    }

    fn span_slot<A>(span: &Delta) -> Slot<A, Infallible> {
        Slot::Span(*span)
    }

    fn entity_slot<A>(entity: &String) -> Slot<A, Infallible> {
        Slot::Text(entity.clone())
    }

    fn literal_number(number: f64) -> f64 {
        number
    }

    fn literal_span(span: Delta) -> Delta {
        span
    }
}

/// The fields of a body (`docs/design-kernel-definitions.md`, section 2):
/// each field a literal or a parameter of the field's sort. An entity field
/// always holds a parameter, so a body names no todo of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Holed;

/// The index of a parameter of a body, from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Param(pub u16);

/// A number field of a body: a literal, or a parameter of sort `unit` or
/// `real`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Number {
    Lit(f64),
    Unit(Param),
    Real(Param),
}

/// An instant field of a body: a literal, or a parameter of sort `instant`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum At {
    Lit(Instant),
    Arg(Param),
}

/// A span field of a body: a literal, or a parameter of sort `span`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Span {
    Lit(Delta),
    Arg(Param),
}

/// The kind of value that a parameter takes (`docs/design-kernel-definitions.md`,
/// section 2, "The sorts").
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Sort {
    /// A term, at a child.
    Term,
    /// A finite number in `[0, 1]`, at a number field.
    Unit,
    /// A finite number, at a number field.
    Real,
    /// An instant of the years 1 to 9999, at an instant field.
    Instant,
    /// A span of at most 64 bits of microseconds, at a span field.
    Span,
    /// A todo id, at an entity field.
    Entity,
}

impl Sort {
    pub const ALL: [Sort; 6] = [
        Sort::Term,
        Sort::Unit,
        Sort::Real,
        Sort::Instant,
        Sort::Span,
        Sort::Entity,
    ];

    /// The sort's name, as `Arg(index=…, sort=…)` prints it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Sort::Term => "term",
            Sort::Unit => "unit",
            Sort::Real => "real",
            Sort::Instant => "instant",
            Sort::Span => "span",
            Sort::Entity => "entity",
        }
    }

    /// The sort that `name` names.
    #[must_use]
    pub fn named(name: &str) -> Option<Sort> {
        Sort::ALL.into_iter().find(|sort| sort.name() == name)
    }

    /// The byte of the sort in the hash of a body (SPEC §7.4): the first
    /// letter of its name, which differs for each sort.
    #[must_use]
    pub fn byte(self) -> u8 {
        self.name().as_bytes()[0]
    }
}

impl fmt::Display for Sort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A parameter as the listing of a body's fields shows it: its index and
/// its sort.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hole {
    pub index: Param,
    pub sort: Sort,
}

impl Scalars for Holed {
    type Number = Number;
    type At = At;
    type Span = Span;
    type Entity = Param;
    type Hole = Hole;

    fn number_slot<A>(number: &Number) -> Slot<A, Hole> {
        match *number {
            Number::Lit(value) => Slot::Real(value),
            Number::Unit(index) => Slot::Arg(Hole {
                index,
                sort: Sort::Unit,
            }),
            Number::Real(index) => Slot::Arg(Hole {
                index,
                sort: Sort::Real,
            }),
        }
    }

    fn at_slot<A>(at: &At) -> Slot<A, Hole> {
        match *at {
            At::Lit(at) => Slot::At(at),
            At::Arg(index) => Slot::Arg(Hole {
                index,
                sort: Sort::Instant,
            }),
        }
    }

    fn span_slot<A>(span: &Span) -> Slot<A, Hole> {
        match *span {
            Span::Lit(span) => Slot::Span(span),
            Span::Arg(index) => Slot::Arg(Hole {
                index,
                sort: Sort::Span,
            }),
        }
    }

    fn entity_slot<A>(entity: &Param) -> Slot<A, Hole> {
        Slot::Arg(Hole {
            index: *entity,
            sort: Sort::Entity,
        })
    }

    fn literal_number(number: f64) -> Number {
        Number::Lit(number)
    }

    fn literal_span(span: Delta) -> Span {
        Span::Lit(span)
    }
}
