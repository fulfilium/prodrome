//! The map over the fields of a layer, `KernelF::map_fields`, checked on
//! the two instances of `Scalars` of the library: a term with each field of
//! each layer replaced by a parameter of the field's sort, called with the
//! values that the parameters replaced, expands to the term.
//!
//! Law 100 states the substitution law over generated bodies in SPEC §9; this
//! module checks that the fill of `expand` reads each field of each
//! construct from its own argument.

use std::convert::Infallible;

use chrono::{Duration, NaiveDate};
use proptest::prelude::*;

use super::fields_map::FieldsMap;
use super::fix::infallible;
use super::scalars::{At, Number, Param, Span};
use super::{
    expand, mk_body, Argument, Bodies, BodyF, CurvePoint, Draft, Expanded, ExpandedF, Given, Holed,
    KernelF, Member, Term, TermF, Unexpanded, Unfit,
};
use crate::cases::cases;
use crate::fpl::{made, Delta, Instant};
use crate::schedule::Schedule;

/// Each field as a parameter of its sort, its value pushed onto the
/// arguments of the call.
#[derive(Default)]
struct Holes(Vec<Argument<Term>>);

impl Holes {
    fn param(&mut self, argument: Argument<Term>) -> Param {
        self.0.push(argument);
        Param(u16::try_from(self.0.len() - 1).expect("a generated term has few fields"))
    }
}

impl FieldsMap<Given, Holed> for Holes {
    type Error = Infallible;

    fn number(&mut self, number: f64) -> Result<Number, Infallible> {
        let param = self.param(Argument::Number(number));
        Ok(if (0.0..=1.0).contains(&number) {
            Number::Unit(param)
        } else {
            Number::Real(param)
        })
    }

    fn at(&mut self, at: Instant) -> Result<At, Infallible> {
        Ok(At::Arg(self.param(Argument::At(at))))
    }

    fn span(&mut self, span: Delta) -> Result<Span, Infallible> {
        Ok(Span::Arg(self.param(Argument::Span(span))))
    }

    fn entity(&mut self, entity: String) -> Result<Param, Infallible> {
        Ok(self.param(Argument::Entity(entity)))
    }

    fn schedule<A>(
        &mut self,
        head: A,
        knots: Vec<(At, A)>,
    ) -> Result<Schedule<A, Holed>, Infallible> {
        Ok(Schedule::unchecked(head, knots))
    }
}

/// `term` as a draft whose every field is a parameter. A reference into
/// another store cannot stand in a body, so each `RefIn` is a parameter of
/// sort `term`, and so is each `Ref`, one time in two.
fn holed(term: &Term, holes: &mut Holes) -> Draft {
    match term.out() {
        TermF::Kernel(layer) => {
            let layer = layer.map(|child| holed(child, holes));
            Draft::new(BodyF::Kernel(infallible(layer.map_fields(holes))))
        }
        TermF::Ref {
            store: None,
            entity,
        } if entity.len() % 2 == 0 => Draft::new(BodyF::Ref {
            todo: holes.param(Argument::Entity(entity.clone())),
        }),
        TermF::Ref { .. } | TermF::Call { .. } => {
            Draft::new(BodyF::Arg(holes.param(Argument::Term(term.clone()))))
        }
    }
}

/// `term` rebuilt through the smart constructors, with each reference kept,
/// as an expanded term; `None` where a smart constructor refuses a layer.
fn checked(term: &Term) -> Option<Expanded> {
    term.try_cata(|layer| match layer {
        TermF::Kernel(layer) => made(layer).ok().ok_or(()),
        TermF::Ref { store, entity } => Ok(Expanded::new(ExpandedF::Ref { store, entity })),
        TermF::Call { .. } => Err(()),
    })
    .ok()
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
            (
                prop::collection::vec((a_number(), inner.clone()), 1..3),
                a_number()
            )
                .prop_map(move |(members, p)| kernel(KernelF::Mean {
                    members: members
                        .into_iter()
                        .map(|(weight, term)| Member { weight, term })
                        .collect(),
                    p,
                })),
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

    /// Every field a parameter: a term with each field of each layer of the
    /// kernel replaced by a parameter, called with the values that the
    /// parameters replaced, expands to the term rebuilt by the smart
    /// constructors. Each parameter has its own index, so the law fails
    /// where any field of any construct is filled from another field's
    /// value. Where a smart constructor refuses the term, the call does not
    /// fit.
    #[test]
    fn a_term_whose_every_field_is_a_parameter_fills_back(term in a_term()) {
        let mut holes = Holes::default();
        let draft = holed(&term, &mut holes);
        let body = mk_body(draft).expect("each parameter has its own index and sort");
        let call = Term::new(TermF::Call {
            definition: *body.hash(),
            args: holes.0,
        });
        let hash = *body.hash();
        let expanded = expand(&call, &Bodies::new().with(body), u128::MAX);
        match checked(&term) {
            Some(term) => prop_assert_eq!(expanded, term),
            None => prop_assert!(
                matches!(
                    expanded.finding(),
                    Some(Unexpanded::Unfit(found, Unfit::Bound(_) | Unfit::Value { .. })) if found == hash
                ),
                "{:?}",
                expanded
            ),
        }
    }
}
