//! The course of an open todo in a plan is the link of the todo over the
//! whole time axis (SPEC §7.6, law 263).
//!
//! The law draws two stores whose todos read each other, with loops and
//! unknown nodes that exist at some instants only. The todos of the first
//! store are written to one log, and a plan reads the log at an instant of the
//! grid of the knots. The last tests are small stores with exact numbers.

use crate::common::{self, cases::cases, chain_of};
use common::standing::{a_set_with_loops, half, once, Drawn};
use common::terms::{moment, ok};
use prodrome::event::{mk_spec_revised, TodoEvent, TodoId};
use prodrome::fpl::{self, Instant, Library, Prodrome, Standing, Stores};
use prodrome::group::{Edge, Group, Referent};
use prodrome::groups::{Located, Moves, Plan};
use prodrome::policy::Untrusted;
use prodrome::reference::Todo as Payload;
use prodrome::schedule::Schedule;
use prodrome::term::{Closed, KernelF, Term};
use prodrome::view::{entries_with, stores_with, Entry};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

type Event = TodoEvent<Payload>;

/// The end of the grid of the knots, in half hours after its origin.
const END: i64 = 40;

fn located(key: &str) -> Located {
    let id = TodoId::new(key).expect("a valid id");
    (Prodrome::Legacy, id)
}

/// A log that writes each of `functions` a day before the grid.
fn log_of<'a>(functions: impl IntoIterator<Item = (&'a str, &'a Term)>) -> Vec<Event> {
    let at = fpl::datetime_of(moment(-24)).expect("a printed instant");
    functions
        .into_iter()
        .map(|(key, term)| mk_spec_revised(key, at, "ada", term.clone(), "").expect("valid"))
        .collect()
}

/// The rows of `log` at `now` and the stores that they read, beside `others`.
fn read(log: &[Event], now: Instant, others: &Stores) -> (Vec<Entry<Event>>, Stores) {
    let (nodes, policy) = (chain_of(log), Untrusted::none());
    let when = fpl::datetime_of(now).expect("a printed instant");
    let bodies = common::calls::library().without_shift();
    let library = Library::from([(Prodrome::Legacy, bodies)]);
    let stores = stores_with(&nodes, &library, when, &policy, others).expect("reads");
    let rows = entries_with(&nodes, &library, when, &policy, others).expect("folds");
    (rows, stores)
}

/// The rows of the first store of `drawn` at its first probe.
fn drawn_rows(drawn: &Drawn) -> (Instant, Vec<Entry<Event>>, Stores) {
    let functions = &drawn.member(0).specs;
    let log = log_of(functions.iter().map(|(key, term)| (key.as_str(), term)));
    let now = drawn.probes[0];
    let (rows, stores) = read(&log, now, drawn.set());
    (now, rows, stores)
}

/// The last instant at which the level of `row` still moves: the end date of
/// a function that is a `Decay`, and the end of the grid for any other one. A
/// plan reads a deadline that was missed at the instant of the deadline.
fn deadline(row: &Entry<Event>) -> Instant {
    match once(row.linked()).as_ref().map(Closed::out) {
        Some(KernelF::Decay { end_date, .. }) => *end_date,
        Some(_) | None => half(END),
    }
}

/// The instants from `now` to the end of the grid at which the law reads
/// `row`: `now`, each half hour of the drawn probes, and each knot of the link
/// with the microsecond before it.
fn instants(drawn: &Drawn, row: &Entry<Event>, now: Instant) -> BTreeSet<Instant> {
    let knots = row.linked().schedule().knots().iter().map(|(at, _)| *at);
    knots
        .flat_map(|at| [at - chrono::Duration::microseconds(1), at])
        .chain(drawn.probes.iter().copied())
        .chain([now])
        .filter(|at| (now..=half(END)).contains(at))
        .collect()
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 263, in a plan: the level that a plan gives an open todo at an
    /// instant, with nothing done, is the reading of the link of the todo at
    /// that instant, also where the todo is on a loop or does not link at some
    /// instants only. A todo has a price where it links or is on a loop at the
    /// instant of the plan, and none where it does not link there.
    #[test]
    fn law_263_a_plan_reads_the_link_of_a_todo_at_every_instant(drawn in a_set_with_loops()) {
        let (now, rows, stores) = drawn_rows(&drawn);
        let env = &drawn.member(0).env;
        let moves = Moves::of(&rows);
        for row in &rows {
            let at = prodrome::groups::located(row);
            let plan = Plan::read_with(&rows, &at, now, &moves, &stores).expect("reads");
            if plan.group(&at).is_some() {
                continue;
            }
            let counted = !matches!(row.linked().at(now), Standing::Unknown(_));
            prop_assert_eq!(plan.price(&at).is_some(), counted, "{:?}", at);
            if !counted {
                continue;
            }
            let deadline = deadline(row);
            for to in instants(&drawn, row, now) {
                let series = Plan::level_series_with(
                    &rows,
                    (&at, &BTreeSet::new()),
                    (to, to),
                    now,
                    &moves,
                    &stores,
                    |_, _| env.clone(),
                )
                .expect("reads");
                let level = series.knots.last().expect("a knot at the end").value;
                let link = match row.linked().at(to.min(deadline)) {
                    Standing::Term(closed) => fpl::fulfillment(closed, to.min(deadline), env),
                    Standing::OnLoop | Standing::Unknown(_) => None,
                };
                let same = match (level, link) {
                    (Some(level), Some(link)) => (level - link).abs() < 1e-9,
                    (level, link) => level == link,
                };
                prop_assert!(same, "{:?} at {}: {:?}, and the link reads {:?}", at, to, level, link);
            }
        }
    }
}

/// What a row of the law shows between the instant of the plan and the end of
/// the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Shape {
    LoopNowThatEnds,
    LoopThatStarts,
    UnknownThatStarts,
}

/// The generator of law 263 draws plans in which a todo is on a loop at the
/// instant of the plan only, is on a loop at a later instant only, and does
/// not link at a later instant only. Over 256 draws from a fixed seed, each
/// occurs at least 20 times.
#[test]
fn the_generator_draws_loops_at_some_instants_of_a_plan() {
    use proptest::strategy::ValueTree;
    let mut runner = proptest::test_runner::TestRunner::deterministic();
    let mut counts = BTreeMap::new();
    for _ in 0..256 {
        let drawn = a_set_with_loops()
            .new_tree(&mut runner)
            .expect("a draw")
            .current();
        let (now, rows, _) = drawn_rows(&drawn);
        for row in &rows {
            let later: Vec<_> = instants(&drawn, row, now)
                .into_iter()
                .map(|at| row.linked().at(at))
                .collect();
            let some = |test: fn(&Standing) -> bool| later.iter().any(|standing| test(standing));
            let links = some(|standing| matches!(standing, Standing::Term(_)));
            let shape = match row.linked().at(now) {
                Standing::OnLoop if links => Some(Shape::LoopNowThatEnds),
                Standing::Term(_) if some(|standing| matches!(standing, Standing::OnLoop)) => {
                    Some(Shape::LoopThatStarts)
                }
                Standing::Term(_) if some(|standing| matches!(standing, Standing::Unknown(_))) => {
                    Some(Shape::UnknownThatStarts)
                }
                Standing::OnLoop | Standing::Term(_) | Standing::Unknown(_) => None,
            };
            if let Some(shape) = shape {
                *counts.entry(shape).or_insert(0usize) += 1;
            }
        }
    }
    for shape in [
        Shape::LoopNowThatEnds,
        Shape::LoopThatStarts,
        Shape::UnknownThatStarts,
    ] {
        let count = counts.get(&shape).copied().unwrap_or(0);
        assert!(count >= 20, "{shape:?} occurs {count} times: {counts:?}");
    }
}

fn flat(value: f64) -> Term {
    ok(fpl::mk_flat(value))
}

fn to(key: &str) -> Term {
    ok(fpl::mk_ref(key.to_owned()))
}

/// The function `head`, and `then` from `days` days after the origin on.
fn until(head: Term, days: i64, then: Term) -> Term {
    fpl::piecewise(Schedule::of(head, [(moment(24 * days), then)].into()))
}

/// The plan at the origin of a store with `functions`, against the group
/// `root` over `members`.
fn plan(functions: &[(&str, Term)], members: &[&str]) -> Plan {
    let edges = members.iter().map(|member| Edge {
        member: Referent::Here(located(member).1),
        weight: 1.0,
        offset: 0.0,
    });
    let root = Group::new(-4.0, edges.collect()).expect("valid");
    let written = functions.iter().map(|(key, term)| (*key, term));
    let log = log_of(written.chain([("root", root.term())]));
    let (rows, stores) = read(&log, moment(0), &Stores::new());
    let moves = Moves::of(&rows);
    Plan::read_with(&rows, &located("root"), moment(0), &moves, &stores).expect("reads")
}

/// The price of `key` in [`plan`].
fn price(functions: &[(&str, Term)], members: &[&str], key: &str) -> Option<f64> {
    plan(functions, members).price(&located(key))
}

/// Law 263: a loop that starts tomorrow reads `∅` from tomorrow on, so the
/// prices are those of the store that writes `Absent` in its place.
#[test]
fn a_loop_that_starts_tomorrow_reads_no_value_from_tomorrow_on() {
    let store = |later: Term| [("alpha", until(flat(0.5), 1, later)), ("beta", flat(0.25))];
    let members = ["alpha", "beta"];
    let (looped, absent) = (store(to("alpha")), store(fpl::mk_absent()));
    for key in members {
        assert_eq!(price(&looped, &members, key), price(&absent, &members, key));
    }
    assert_ne!(
        price(&looped, &members, "beta"),
        price(&store(flat(0.5)), &members, "beta")
    );
}

/// Law 263: a todo on a loop at the instant of the plan stays in the plan and
/// has a price. Once the loop ends, the plan reads its function.
#[test]
fn a_todo_on_a_loop_now_has_a_price() {
    assert_eq!(
        price(&[("alpha", to("alpha"))], &["alpha"], "alpha"),
        Some(1.0)
    );
    let ends = [("alpha", until(to("alpha"), 1, flat(0.25)))];
    let read = plan(&ends, &["alpha"]);
    assert_eq!(read.level(&located("alpha")), None);
    let price = read.price(&located("alpha")).expect("a price");
    assert!(price < 0.5, "the days after the loop count: {price}");
}

/// Law 263, for a todo that recurs: the term that a pass renews is the link
/// over the whole time axis, so a loop that starts tomorrow and `Absent` from
/// tomorrow on give the same prices.
#[test]
fn a_todo_that_recurs_reads_a_later_loop_as_no_value() {
    let store = |later: Term| {
        let term = ok(fpl::mk_decay(
            0.9,
            0.2,
            moment(24 * 4),
            chrono::Duration::days(4),
            None,
        ));
        let recurs = ok(fpl::mk_recur(
            "alpha".to_owned(),
            moment(0),
            term,
            to("beta"),
        ));
        [("alpha", recurs), ("beta", until(flat(0.5), 1, later))]
    };
    let members = ["alpha", "beta"];
    let (looped, absent) = (store(to("beta")), store(fpl::mk_absent()));
    for key in members {
        assert_eq!(price(&looped, &members, key), price(&absent, &members, key));
    }
    assert_ne!(
        price(&looped, &members, "alpha"),
        price(&store(flat(0.5)), &members, "alpha")
    );
}
