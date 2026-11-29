//! A second instance of `Scalars`, in this test only: fields that are a
//! literal or a hole.
//!
//! In the library, `Scalars` has one instance, `Given`, whose fields are
//! values. A type parameter with one instance can hide a design that works
//! only for that instance. This module writes a second instance, `Open`,
//! and three maps over the fields of a layer, each a few lines over
//! `KernelF::map_fields`: `Literal` makes each field a literal, `Holes`
//! makes each field a hole and collects its value, and `Fill` puts the
//! arguments in the holes. Stage 3 of `docs/design-kernel-definitions.md`
//! expands a call by such a fill.
//!
//! The laws of this module are stated here and not in SPEC §9, because no
//! program can observe `Open`. Stage 3 states their form for the library as
//! law 100.

use std::convert::Infallible;

use chrono::{Duration, NaiveDate};
use proptest::prelude::*;

use super::fields_map::FieldsMap;
use super::{CurvePoint, Given, KernelF, Scalars, Term, TermF};
use crate::cases::cases;
use crate::fpl::{Delta, Instant};
use crate::schedule::{Schedule, Unordered};

/// The fields of a layer of a body: each field a literal or a hole, the
/// index of an argument. A hole has no order.
#[derive(Debug, Clone, PartialEq)]
struct Open;

#[derive(Debug, Clone, PartialEq)]
enum Field<T> {
    Lit(T),
    Hole(usize),
}

impl Scalars for Open {
    type Number = Field<f64>;
    type At = Field<Instant>;
    type Span = Field<Delta>;
    type Entity = Field<String>;
}

/// A term whose layers of the kernel have fields of `Open`. A reference is
/// kept as the term that holds it.
#[derive(Debug, Clone, PartialEq)]
enum OpenTerm {
    Kernel(Box<KernelF<OpenTerm, Open>>),
    Ref(Term),
}

/// The values that fill the holes, one list for each kind of field.
#[derive(Debug, Clone, Default, PartialEq)]
struct Arguments {
    numbers: Vec<f64>,
    ats: Vec<Instant>,
    spans: Vec<Delta>,
    entities: Vec<String>,
}

/// Why a layer cannot be filled.
#[derive(Debug, Clone, PartialEq)]
enum Unfilled {
    /// A hole whose index the arguments do not hold.
    Missing(&'static str, usize),
    /// The filled instants of a `Piecewise` do not strictly increase.
    Unordered(Unordered),
}

fn never<T>(result: Result<T, Infallible>) -> T {
    match result {
        Ok(value) => value,
        Err(never) => match never {},
    }
}

/// Each field as a literal.
struct Literal;

impl FieldsMap<Given, Open> for Literal {
    type Error = Infallible;

    fn number(&mut self, number: f64) -> Result<Field<f64>, Infallible> {
        Ok(Field::Lit(number))
    }

    fn at(&mut self, at: Instant) -> Result<Field<Instant>, Infallible> {
        Ok(Field::Lit(at))
    }

    fn span(&mut self, span: Delta) -> Result<Field<Delta>, Infallible> {
        Ok(Field::Lit(span))
    }

    fn entity(&mut self, entity: String) -> Result<Field<String>, Infallible> {
        Ok(Field::Lit(entity))
    }

    fn schedule<A>(
        &mut self,
        head: A,
        knots: Vec<(Field<Instant>, A)>,
    ) -> Result<Schedule<A, Open>, Infallible> {
        Ok(Schedule::unchecked(head, knots))
    }
}

/// Each field as a hole, its value pushed onto the arguments of its kind.
#[derive(Default)]
struct Holes(Arguments);

fn hole<T>(values: &mut Vec<T>, value: T) -> Field<T> {
    values.push(value);
    Field::Hole(values.len() - 1)
}

impl FieldsMap<Given, Open> for Holes {
    type Error = Infallible;

    fn number(&mut self, number: f64) -> Result<Field<f64>, Infallible> {
        Ok(hole(&mut self.0.numbers, number))
    }

    fn at(&mut self, at: Instant) -> Result<Field<Instant>, Infallible> {
        Ok(hole(&mut self.0.ats, at))
    }

    fn span(&mut self, span: Delta) -> Result<Field<Delta>, Infallible> {
        Ok(hole(&mut self.0.spans, span))
    }

    fn entity(&mut self, entity: String) -> Result<Field<String>, Infallible> {
        Ok(hole(&mut self.0.entities, entity))
    }

    fn schedule<A>(
        &mut self,
        head: A,
        knots: Vec<(Field<Instant>, A)>,
    ) -> Result<Schedule<A, Open>, Infallible> {
        Ok(Schedule::unchecked(head, knots))
    }
}

/// Each hole filled from the arguments, and each schedule checked by
/// `Schedule::new`.
struct Fill<'a>(&'a Arguments);

fn filled<T: Clone>(field: Field<T>, values: &[T], kind: &'static str) -> Result<T, Unfilled> {
    match field {
        Field::Lit(value) => Ok(value),
        Field::Hole(index) => values
            .get(index)
            .cloned()
            .ok_or(Unfilled::Missing(kind, index)),
    }
}

impl FieldsMap<Open, Given> for Fill<'_> {
    type Error = Unfilled;

    fn number(&mut self, number: Field<f64>) -> Result<f64, Unfilled> {
        filled(number, &self.0.numbers, "number")
    }

    fn at(&mut self, at: Field<Instant>) -> Result<Instant, Unfilled> {
        filled(at, &self.0.ats, "instant")
    }

    fn span(&mut self, span: Field<Delta>) -> Result<Delta, Unfilled> {
        filled(span, &self.0.spans, "span")
    }

    fn entity(&mut self, entity: Field<String>) -> Result<String, Unfilled> {
        filled(entity, &self.0.entities, "entity")
    }

    fn schedule<A>(&mut self, head: A, knots: Vec<(Instant, A)>) -> Result<Schedule<A>, Unfilled> {
        Schedule::new(head, knots).map_err(Unfilled::Unordered)
    }
}

/// `term` with each layer of the kernel mapped by `map`.
fn opened(term: &Term, map: &mut impl FieldsMap<Given, Open, Error = Infallible>) -> OpenTerm {
    match term.out() {
        TermF::Kernel(layer) => {
            let layer = layer.map(|child| opened(child, map));
            OpenTerm::Kernel(Box::new(never(layer.map_fields(map))))
        }
        TermF::Ref { .. } => OpenTerm::Ref(term.clone()),
    }
}

/// `term` with each hole filled from `arguments`.
fn fill(term: &OpenTerm, arguments: &Arguments) -> Result<Term, Unfilled> {
    match term {
        OpenTerm::Kernel(layer) => {
            let layer = layer.traverse(|child| fill(child, arguments))?;
            Ok(Term::new(TermF::Kernel(
                layer.map_fields(&mut Fill(arguments))?,
            )))
        }
        OpenTerm::Ref(term) => Ok(term.clone()),
    }
}

fn instant(hours: i64) -> Instant {
    NaiveDate::from_ymd_opt(2026, 9, 1)
        .and_then(|day| day.and_hms_opt(0, 0, 0))
        .expect("an instant")
        + Duration::hours(hours)
}

fn a_number() -> impl Strategy<Value = f64> {
    -2.0f64..2.0
}

fn an_instant() -> impl Strategy<Value = Instant> {
    (-400i64..400).prop_map(instant)
}

fn a_span() -> impl Strategy<Value = Delta> {
    (-400i64..400).prop_map(Duration::hours)
}

fn a_name() -> impl Strategy<Value = String> {
    "[a-z]{0,3}"
}

/// A term of any shape, with every construct of the kernel and references,
/// built without the checks of the smart constructors: the maps of this
/// module read syntax, and a value out of a constructor's bounds is syntax
/// too. It draws an unset and a set `start_date` and `needs`, and curve
/// points with and without a label.
fn a_term() -> impl Strategy<Value = Term> {
    let kernel = |layer| Term::new(TermF::Kernel(layer));
    let leaf = prop_oneof![
        a_number().prop_map(move |value| kernel(KernelF::Flat { value })),
        (
            a_number(),
            a_number(),
            an_instant(),
            a_span(),
            prop::option::of(an_instant())
        )
            .prop_map(move |(start, end, end_date, lead_up, start_date)| {
                kernel(KernelF::Decay {
                    start,
                    end,
                    end_date,
                    lead_up,
                    start_date,
                })
            }),
        prop::collection::vec((an_instant(), a_number(), a_name()), 1..4).prop_map(move |points| {
            kernel(KernelF::Curve {
                points: points
                    .into_iter()
                    .map(|(at, value, label)| CurvePoint { at, value, label })
                    .collect(),
            })
        }),
        Just(kernel(KernelF::Absent)),
        (prop::option::of(a_name()), "[a-z]{1,3}")
            .prop_map(|(store, entity)| Term::new(TermF::Ref { store, entity })),
    ];
    leaf.prop_recursive(3, 24, 3, move |inner| {
        let two = (inner.clone(), inner.clone());
        prop_oneof![
            (prop::collection::vec(inner.clone(), 0..3), a_number())
                .prop_map(move |(terms, p)| kernel(KernelF::Conj { terms, p })),
            prop::collection::vec(inner.clone(), 1..3)
                .prop_map(move |terms| kernel(KernelF::Least { terms })),
            (a_number(), inner.clone())
                .prop_map(move |(delta, term)| kernel(KernelF::Offset { delta, term })),
            two.clone()
                .prop_map(move |(gate, body)| kernel(KernelF::Gate { gate, body })),
            (a_span(), inner.clone())
                .prop_map(move |(delta, term)| kernel(KernelF::Shift { delta, term })),
            (a_span(), a_number(), inner.clone())
                .prop_map(move |(window, p, term)| kernel(KernelF::Within { window, p, term })),
            (a_number(), inner.clone())
                .prop_map(move |(w, term)| kernel(KernelF::Importance { w, term })),
            (
                a_name(),
                an_instant(),
                two.clone(),
                prop::option::of(a_span())
            )
                .prop_map(move |(event, anchor, (term, pending), needs)| kernel(
                    KernelF::After {
                        event,
                        anchor,
                        term,
                        pending,
                        needs,
                    }
                )),
            (a_name(), an_instant(), two.clone()).prop_map(
                move |(todo, anchor, (term, pending))| kernel(KernelF::Recur {
                    todo,
                    anchor,
                    term,
                    pending,
                })
            ),
            (a_span(), an_instant(), inner.clone()).prop_map(move |(period, anchor, term)| {
                kernel(KernelF::Periodic {
                    period,
                    anchor,
                    term,
                })
            }),
            (
                inner.clone(),
                prop::collection::btree_map(-400i64..400, inner.clone(), 0..3)
            )
                .prop_map(move |(head, knots)| kernel(KernelF::Piecewise(
                    Schedule::of(
                        head,
                        knots
                            .into_iter()
                            .map(|(at, piece)| (instant(at), piece))
                            .collect(),
                    )
                ))),
            two.prop_map(move |(delta, term)| kernel(KernelF::OffsetBy { delta, term })),
        ]
    })
}

proptest! {
    #![proptest_config(cases(256))]

    /// Every field a hole: a term with each field of each layer of the
    /// kernel replaced by a hole, filled with the values that the holes
    /// replaced, is the term. Each hole has its own index, so the law fails
    /// where any field of any construct is filled from another field's
    /// value.
    #[test]
    fn a_term_whose_every_field_is_a_hole_fills_back(term in a_term()) {
        let mut holes = Holes::default();
        let open = opened(&term, &mut holes);
        prop_assert_eq!(fill(&open, &holes.0), Ok(term));
    }

    /// No hole: a term with each field a literal, filled with no argument,
    /// is the term.
    #[test]
    fn a_term_with_no_hole_fills_to_itself(term in a_term()) {
        let open = opened(&term, &mut Literal);
        prop_assert_eq!(fill(&open, &Arguments::default()), Ok(term));
    }
}

/// A hole whose argument is missing is refused, and so are filled instants
/// of a `Piecewise` that do not strictly increase.
#[test]
fn a_fill_refuses_a_missing_argument_and_unordered_instants() {
    let arguments = Arguments {
        numbers: vec![0.25],
        ats: vec![instant(2), instant(1)],
        ..Arguments::default()
    };
    let leaf = || OpenTerm::Kernel(Box::new(KernelF::Absent));
    let missing = OpenTerm::Kernel(Box::new(KernelF::Flat {
        value: Field::Hole(1),
    }));
    assert_eq!(
        fill(&missing, &arguments),
        Err(Unfilled::Missing("number", 1))
    );
    let pieces = Schedule::unchecked(
        leaf(),
        vec![(Field::Hole(0), leaf()), (Field::Hole(1), leaf())],
    );
    assert_eq!(
        fill(
            &OpenTerm::Kernel(Box::new(KernelF::Piecewise(pieces))),
            &arguments
        ),
        Err(Unfilled::Unordered(Unordered {
            before: instant(2),
            after: instant(1),
        }))
    );
}
