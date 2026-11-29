//! The readers of a link (`docs/design-loops-heal.md`, section 3, "Every
//! function that takes `&Closed` today"): each reads the standing of each
//! stretch, and calls the reader of a closed term on a `Term` stretch. These
//! tests settle the third and the second points of the note's "Known gaps":
//! a next change that a view can see (law 38), the knots of a series up to a
//! jump to `∅` and the spans that do not link, and a compiled link that keeps
//! the links of each stretch (SPEC §7.1).

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use chrono::{Duration, NaiveDate};
use prodrome::breaks::{linked_series_knots, Knot, Unlinked};
use prodrome::chain::{compile_linked, compile_linked_chain, ChainError};
use prodrome::fpl::{self, Closed, Env, Instant, Linked, Node, Outcome, Prodrome, Standing};
use prodrome::observe::{
    linked_next_change, linked_observed, NextChange, Observation, Rounding, Seen,
};
use prodrome::schedule::Schedule;
use prodrome::term::Term;

fn day(n: u32) -> Instant {
    NaiveDate::from_ymd_opt(2026, 9, n)
        .and_then(|d| d.and_hms_opt(12, 0, 0))
        .expect("a day of September 2026")
}

fn closed(term: Result<Term, fpl::FplError>) -> Closed {
    Closed::of(&term.expect("a term")).expect("no reference")
}

fn flat(value: f64) -> Standing {
    Standing::Term(closed(fpl::mk_flat(value)))
}

fn absent() -> Standing {
    Standing::Term(closed(Ok(fpl::mk_absent())))
}

fn unknown() -> Standing {
    Standing::Unknown(fpl::Unknown::node(Node::new(Prodrome::Legacy, "zeta")))
}

fn percent() -> Observation {
    Observation::new(NonZeroU32::new(100).expect("100"), Rounding::Nearest)
}

/// A link that reads `∅` before `d5`, is on a loop from `d5`, reads 0.5 from
/// `d7`, and does not link from `d9`.
fn stretches() -> Linked {
    Linked::new(Schedule::of(
        absent(),
        BTreeMap::from([
            (day(5), Standing::OnLoop),
            (day(7), flat(0.5)),
            (day(9), unknown()),
        ]),
    ))
}

/// Law 38 over a link: a next change is never late, and a knot of the
/// schedule at which the standing changes but the seen value does not is no
/// change. `∅` and a loop are seen alike, so the first change after `d1` is
/// `d7`, and the next one is `d9`, where the link stops linking.
#[test]
fn a_link_changes_where_a_view_sees_a_change() {
    let linked = stretches();
    let env = Env::new();
    assert_eq!(
        linked_next_change(&linked, day(1), &env, percent()),
        NextChange {
            at: Some(day(7)),
            exact: true
        }
    );
    assert_eq!(
        linked_next_change(&linked, day(7), &env, percent()),
        NextChange {
            at: Some(day(9)),
            exact: true
        }
    );
    assert_eq!(
        linked_next_change(&linked, day(10), &env, percent()),
        NextChange {
            at: None,
            exact: true
        }
    );
    // A closed term links to itself, and its next change is the term's.
    let decay = closed(fpl::mk_decay(0.9, 0.1, day(20), Duration::days(4), None));
    assert_eq!(
        linked_next_change(&Linked::from(decay.clone()), day(1), &env, percent()),
        prodrome::observe::next_change(&decay, day(1), &env, percent())
    );
}

/// What a view sees of a link, as a step function: the stretches joined,
/// with no knot where the seen value does not change.
#[test]
fn a_link_is_seen_as_one_step_function() {
    let seen = linked_observed(&stretches(), day(1), &Env::new(), percent()).expect("exact");
    assert_eq!(
        seen,
        Schedule::of(
            Seen::Value(None),
            BTreeMap::from([
                (day(7), Seen::Value(Some(50))),
                (
                    day(9),
                    Seen::Unknown(fpl::Unknown::node(Node::new(Prodrome::Legacy, "zeta")))
                ),
            ])
        )
    );
}

/// The series of a link draws each `Term` stretch up to one second before
/// the next stretch, a knot `∅` at each end of a loop, and marks the span
/// that does not link, over which a reader draws no line.
#[test]
fn a_series_of_a_link_marks_what_does_not_link() {
    let linked = Linked::new(Schedule::of(
        flat(0.5),
        BTreeMap::from([(day(5), Standing::OnLoop), (day(7), unknown())]),
    ));
    let series = linked_series_knots(&linked, day(1), day(10), |_| Env::new());
    let second = Duration::seconds(1);
    assert_eq!(
        series.knots,
        vec![
            Knot {
                at: day(1),
                value: Some(0.5)
            },
            Knot {
                at: day(5) - second,
                value: Some(0.5)
            },
            Knot {
                at: day(5),
                value: None
            },
            Knot {
                at: day(7) - second,
                value: None
            },
        ]
    );
    assert_eq!(
        series.unlinked,
        vec![Unlinked {
            from: day(7),
            to: day(10),
            nodes: fpl::Unknown::node(Node::new(Prodrome::Legacy, "zeta")),
        }]
    );
    assert!(series.exact);
}

/// A compiled link keeps the links of each stretch: a cancelled upstream on
/// each `Term` stretch is a moot link that a reader reports (SPEC §7.1).
/// The chain of links orders the links of every stretch, and refuses a loop
/// of waits that only two stretches together close.
#[test]
fn a_compiled_link_keeps_the_links_of_each_stretch() {
    let after = |event: &str, pending: f64| {
        closed(fpl::mk_after(
            event.to_owned(),
            day(1),
            fpl::mk_flat(0.9).expect("a flat"),
            fpl::mk_flat(pending).expect("a flat"),
            None,
        ))
    };
    let env = Env {
        outcomes: BTreeMap::from([
            (
                "e".to_owned(),
                BTreeSet::from([Some(Outcome::Cancelled(day(2)))]),
            ),
            (
                "f".to_owned(),
                BTreeSet::from([Some(Outcome::Cancelled(day(6)))]),
            ),
        ]),
        ..Env::new()
    };
    let linked = Linked::new(Schedule::of(
        Standing::Term(after("e", 0.2)),
        BTreeMap::from([
            (day(5), Standing::OnLoop),
            (day(7), Standing::Term(after("f", 0.3))),
        ]),
    ));
    let compiled = compile_linked(&linked, &env);
    let moot = |standing: &Standing<prodrome::chain::Compiled>| match standing {
        Standing::Term(compiled) => compiled
            .moot()
            .map(|link| link.event().to_owned())
            .collect(),
        Standing::OnLoop | Standing::Unknown(_) => Vec::new(),
    };
    assert_eq!(moot(compiled.at(day(3))), ["e"]);
    assert_eq!(compiled.at(day(6)), &Standing::OnLoop);
    assert_eq!(moot(compiled.at(day(8))), ["f"]);

    // `e` waits on `f` in its head, and `f` on `e` in a later stretch.
    let functions = BTreeMap::from([
        ("e".to_owned(), Linked::from(after("f", 0.2))),
        (
            "f".to_owned(),
            Linked::new(Schedule::of(
                flat(0.4),
                BTreeMap::from([(day(5), Standing::Term(after("e", 0.2)))]),
            )),
        ),
    ]);
    assert!(matches!(
        compile_linked_chain(&functions, &env),
        Err(ChainError::Cycle(_))
    ));
}

/// Every knot of a series is in its window, and every knot of a stretch is
/// in that stretch. A term that jumps half a second after its stretch
/// starts has no knot a second before the jump, which would fall in the
/// stretch before it, where the link is on a loop and reads `∅`. The same
/// bound holds for a closed term over a window that starts half a second
/// before a jump.
#[test]
fn every_knot_of_a_series_is_in_its_stretch() {
    let start = day(5);
    let jump = start + Duration::milliseconds(500);
    let term = closed(fpl::mk_piecewise(
        fpl::mk_flat(0.2).expect("a flat"),
        vec![(jump, fpl::mk_flat(0.8).expect("a flat"))],
    ));
    let linked = Linked::new(Schedule::of(
        Standing::OnLoop,
        BTreeMap::from([(start, Standing::Term(term.clone()))]),
    ));
    let series = linked_series_knots(&linked, day(4), day(6), |_| Env::new());
    for knot in &series.knots {
        if knot.at < start {
            assert_eq!(knot.value, None, "{knot:?}: on the loop, before {start}");
        }
    }
    let closed_series = prodrome::breaks::series_knots(&term, start, day(6), |_| Env::new());
    assert!(
        closed_series
            .knots
            .iter()
            .all(|knot| (start..=day(6)).contains(&knot.at)),
        "{:?}",
        closed_series.knots
    );
}
