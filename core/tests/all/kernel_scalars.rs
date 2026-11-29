//! A second instance of `Scalars`: fields that are a literal or a hole.
//!
//! In the library, `Scalars` has one instance, `Given`, whose fields are
//! values. A type parameter with one instance can hide a design that only
//! works for that instance. This module writes a second instance, `Open`,
//! and the function that stage 3 of `docs/design-kernel-definitions.md`
//! needs from the parameter: `fill`, which maps a layer whose fields hold
//! holes to a layer of `Given` with the arguments in the holes. `fill` is
//! total over the 16 constructs of `KernelF`.
//!
//! The law of `fill` is stated here and not in SPEC §9, because no program
//! can observe `Open`: it exists in this test only. Stage 3 states its form
//! for the library as law 100 ("for a term `t` with no call, `expand(t) ==
//! t`").

use chrono::Duration;
use prodrome::fpl::{Delta, Instant};
use prodrome::schedule::{Schedule, Unordered};
use prodrome::term::{CurvePoint, Given, KernelF, Scalars, Term, TermF};
use proptest::prelude::*;

use crate::common::cases::cases;
use crate::common::terms::{an_open_term, moment, ok};

/// The fields of a layer of a body: each field a literal or a hole, the
/// index of an argument.
#[derive(Debug, Clone, PartialEq)]
struct Open;

#[derive(Debug, Clone, PartialEq)]
enum Field<T> {
    Lit(T),
    Hole(usize),
}

/// Two literals compare as their values. A hole is not ordered against
/// anything, so a schedule refuses no pair that holds a hole, and the
/// order of its instants is checked when `fill` builds the schedule.
impl<T: PartialOrd> PartialOrd for Field<T> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        match (self, other) {
            (Field::Lit(a), Field::Lit(b)) => a.partial_cmp(b),
            (Field::Lit(_) | Field::Hole(_), Field::Hole(_)) | (Field::Hole(_), Field::Lit(_)) => {
                None
            }
        }
    }
}

impl Scalars for Open {
    type Number = Field<f64>;
    type At = Field<Instant>;
    type Span = Field<Delta>;
    type Entity = Field<String>;
}

/// The values that fill the holes, one list for each kind of field.
#[derive(Debug, Clone, Default)]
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

fn filled<T: Clone>(field: Field<T>, values: &[T], kind: &'static str) -> Result<T, Unfilled> {
    match field {
        Field::Lit(value) => Ok(value),
        Field::Hole(index) => values
            .get(index)
            .cloned()
            .ok_or(Unfilled::Missing(kind, index)),
    }
}

impl Arguments {
    fn number(&self, field: Field<f64>) -> Result<f64, Unfilled> {
        filled(field, &self.numbers, "number")
    }

    fn at(&self, field: Field<Instant>) -> Result<Instant, Unfilled> {
        filled(field, &self.ats, "instant")
    }

    fn span(&self, field: Field<Delta>) -> Result<Delta, Unfilled> {
        filled(field, &self.spans, "span")
    }

    fn entity(&self, field: Field<String>) -> Result<String, Unfilled> {
        filled(field, &self.entities, "entity")
    }
}

/// `layer` with each hole filled from `arguments`. The children are moved
/// as they are. A `Piecewise` is rebuilt by `Schedule::new`, which refuses
/// filled instants that do not strictly increase.
fn fill<A>(layer: KernelF<A, Open>, arguments: &Arguments) -> Result<KernelF<A>, Unfilled> {
    let a = arguments;
    Ok(match layer {
        KernelF::Flat { value } => KernelF::Flat {
            value: a.number(value)?,
        },
        KernelF::Decay {
            start,
            end,
            end_date,
            lead_up,
            start_date,
        } => KernelF::Decay {
            start: a.number(start)?,
            end: a.number(end)?,
            end_date: a.at(end_date)?,
            lead_up: a.span(lead_up)?,
            start_date: start_date.map(|at| a.at(at)).transpose()?,
        },
        KernelF::Curve { points } => KernelF::Curve {
            points: points
                .into_iter()
                .map(|point| {
                    Ok(CurvePoint {
                        at: a.at(point.at)?,
                        value: a.number(point.value)?,
                        label: point.label,
                    })
                })
                .collect::<Result<_, Unfilled>>()?,
        },
        KernelF::Conj { terms, p } => KernelF::Conj {
            terms,
            p: a.number(p)?,
        },
        KernelF::Least { terms } => KernelF::Least { terms },
        KernelF::Offset { delta, term } => KernelF::Offset {
            delta: a.number(delta)?,
            term,
        },
        KernelF::Gate { gate, body } => KernelF::Gate { gate, body },
        KernelF::Shift { delta, term } => KernelF::Shift {
            delta: a.span(delta)?,
            term,
        },
        KernelF::Within { window, p, term } => KernelF::Within {
            window: a.span(window)?,
            p: a.number(p)?,
            term,
        },
        KernelF::Importance { w, term } => KernelF::Importance {
            w: a.number(w)?,
            term,
        },
        KernelF::After {
            event,
            anchor,
            term,
            pending,
            needs,
        } => KernelF::After {
            event: a.entity(event)?,
            anchor: a.at(anchor)?,
            term,
            pending,
            needs: needs.map(|span| a.span(span)).transpose()?,
        },
        KernelF::Recur {
            todo,
            anchor,
            term,
            pending,
        } => KernelF::Recur {
            todo: a.entity(todo)?,
            anchor: a.at(anchor)?,
            term,
            pending,
        },
        KernelF::Periodic {
            period,
            anchor,
            term,
        } => KernelF::Periodic {
            period: a.span(period)?,
            anchor: a.at(anchor)?,
            term,
        },
        KernelF::Piecewise(schedule) => {
            let (head, knots) = schedule.into_parts();
            let knots = knots
                .into_iter()
                .map(|(at, piece)| Ok((a.at(at)?, piece)))
                .collect::<Result<_, Unfilled>>()?;
            KernelF::Piecewise(Schedule::new(head, knots).map_err(Unfilled::Unordered)?)
        }
        KernelF::OffsetBy { delta, term } => KernelF::OffsetBy { delta, term },
        KernelF::Absent => KernelF::Absent,
    })
}

/// `layer` with each field a literal: a layer with no hole.
fn literal<A>(layer: KernelF<A, Given>) -> KernelF<A, Open> {
    use Field::Lit;
    match layer {
        KernelF::Flat { value } => KernelF::Flat { value: Lit(value) },
        KernelF::Decay {
            start,
            end,
            end_date,
            lead_up,
            start_date,
        } => KernelF::Decay {
            start: Lit(start),
            end: Lit(end),
            end_date: Lit(end_date),
            lead_up: Lit(lead_up),
            start_date: start_date.map(Lit),
        },
        KernelF::Curve { points } => KernelF::Curve {
            points: points
                .into_iter()
                .map(|point| CurvePoint {
                    at: Lit(point.at),
                    value: Lit(point.value),
                    label: point.label,
                })
                .collect(),
        },
        KernelF::Conj { terms, p } => KernelF::Conj { terms, p: Lit(p) },
        KernelF::Least { terms } => KernelF::Least { terms },
        KernelF::Offset { delta, term } => KernelF::Offset {
            delta: Lit(delta),
            term,
        },
        KernelF::Gate { gate, body } => KernelF::Gate { gate, body },
        KernelF::Shift { delta, term } => KernelF::Shift {
            delta: Lit(delta),
            term,
        },
        KernelF::Within { window, p, term } => KernelF::Within {
            window: Lit(window),
            p: Lit(p),
            term,
        },
        KernelF::Importance { w, term } => KernelF::Importance { w: Lit(w), term },
        KernelF::After {
            event,
            anchor,
            term,
            pending,
            needs,
        } => KernelF::After {
            event: Lit(event),
            anchor: Lit(anchor),
            term,
            pending,
            needs: needs.map(Lit),
        },
        KernelF::Recur {
            todo,
            anchor,
            term,
            pending,
        } => KernelF::Recur {
            todo: Lit(todo),
            anchor: Lit(anchor),
            term,
            pending,
        },
        KernelF::Periodic {
            period,
            anchor,
            term,
        } => KernelF::Periodic {
            period: Lit(period),
            anchor: Lit(anchor),
            term,
        },
        KernelF::Piecewise(schedule) => {
            let (head, knots) = schedule.into_parts();
            let knots = knots
                .into_iter()
                .map(|(at, piece)| (Lit(at), piece))
                .collect();
            KernelF::Piecewise(
                Schedule::ordered(head, knots).expect("the knots of a schedule strictly increase"),
            )
        }
        KernelF::OffsetBy { delta, term } => KernelF::OffsetBy { delta, term },
        KernelF::Absent => KernelF::Absent,
    }
}

/// `term` with each layer of the kernel made literal and filled again.
fn refilled(term: &Term) -> Result<Term, Unfilled> {
    term.try_cata(|layer| {
        Ok(Term::new(match layer {
            TermF::Kernel(layer) => TermF::Kernel(fill(literal(layer), &Arguments::default())?),
            reference @ TermF::Ref { .. } => reference,
        }))
    })
}

proptest! {
    #![proptest_config(cases(256))]

    /// The law of `fill`: filling a term with no hole gives the term. The
    /// generator draws terms with every construct of the kernel and with
    /// references, which `fill` does not read.
    #[test]
    fn filling_a_term_with_no_hole_gives_the_term(term in an_open_term()) {
        prop_assert_eq!(refilled(&term), Ok(term));
    }
}

/// A hole of each kind takes its argument, and a missing argument or filled
/// instants out of order are refused.
#[test]
fn a_hole_takes_its_argument() {
    let arguments = Arguments {
        numbers: vec![0.25],
        ats: vec![moment(2), moment(1)],
        spans: vec![Duration::hours(3)],
        entities: vec!["ada".to_owned()],
    };
    let child = ok(prodrome::fpl::mk_flat(0.5));
    let offset = KernelF::<Term, Open>::Offset {
        delta: Field::Hole(0),
        term: child.clone(),
    };
    assert_eq!(
        fill(offset, &arguments),
        Ok(KernelF::Offset {
            delta: 0.25,
            term: child.clone()
        })
    );
    let after = KernelF::<Term, Open>::After {
        event: Field::Hole(0),
        anchor: Field::Hole(1),
        term: child.clone(),
        pending: child.clone(),
        needs: Some(Field::Hole(0)),
    };
    assert_eq!(
        fill(after, &arguments),
        Ok(KernelF::After {
            event: "ada".to_owned(),
            anchor: moment(1),
            term: child.clone(),
            pending: child.clone(),
            needs: Some(Duration::hours(3)),
        })
    );
    let missing = KernelF::<Term, Open>::Flat {
        value: Field::Hole(1),
    };
    assert_eq!(
        fill(missing, &arguments),
        Err(Unfilled::Missing("number", 1))
    );
    // `Hole(0)` then `Hole(1)` are not ordered, so the schedule admits them;
    // filled, they are 2 h then 1 h, which `Schedule::new` refuses.
    let pieces = Schedule::<Term, Open>::ordered(
        child.clone(),
        vec![
            (Field::Hole(0), child.clone()),
            (Field::Hole(1), child.clone()),
        ],
    )
    .expect("holes are not ordered");
    assert_eq!(
        fill(KernelF::Piecewise(pieces), &arguments),
        Err(Unfilled::Unordered(Unordered {
            before: moment(2),
            after: moment(1),
        }))
    );
    let literal_order = Schedule::<Term, Open>::ordered(
        child.clone(),
        vec![
            (Field::Lit(moment(2)), child.clone()),
            (Field::Lit(moment(1)), child),
        ],
    );
    assert!(literal_order.is_err(), "two literals out of order");
}
