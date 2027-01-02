//! An open todo that no cost names reads, in a plan, the link of the todo over
//! the whole time axis (SPEC §7.6, law 268). How much of a todo that costs a
//! goal is fulfilled is the reading of its spec in force, where that spec is a
//! course (law 277).
//!
//! Law 268 draws two stores whose todos read each other, with loops and
//! unknown nodes that exist at some instants only. The todos of the first
//! store are written to one log, and a plan reads the log at an instant of the
//! grid of the knots. The last tests are small stores with exact numbers.

use crate::common::{self, cases::cases, chain_of};
use common::standing::{a_set_with_loops, half, Drawn};
use common::terms::{moment, ok};
use prodrome::event::{mk_cost_revised, mk_spec_revised, Left, TodoEvent, TodoId};
use prodrome::fpl::{self, Instant, Library, Prodrome, Standing, Stores};
use prodrome::group::{Edge, Group, Referent};
use prodrome::groups::{Located, Plan};
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, mk_subtodo, Todo as Payload};
use prodrome::schedule::Schedule;
use prodrome::term::{Closed, KernelF, Term, TermF};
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

/// The event that revises the spec of `key` to `term` at `at`.
fn revised(key: &str, at: Instant, term: &Term) -> Event {
    let at = fpl::datetime_of(at).expect("a printed instant");
    mk_spec_revised(key, at, "ada", term.clone(), "").expect("valid")
}

/// A log that writes each of `functions` a day before the grid.
fn log_of<'a>(functions: impl IntoIterator<Item = (&'a str, &'a Term)>) -> Vec<Event> {
    functions
        .into_iter()
        .map(|(key, term)| revised(key, moment(-24), term))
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

/// The term that the link of `row` holds at `at`, or `None` where the todo is
/// on a loop or does not link there.
fn held(row: &Entry<Event>, at: Instant) -> Option<Closed> {
    match row.linked().at(at) {
        Standing::Term(closed) => Some(if let KernelF::Piecewise(pieces) = closed.out() {
            pieces.at(at).clone()
        } else {
            closed.clone()
        }),
        Standing::OnLoop | Standing::Unknown(_) => None,
    }
}

/// The instants at which the term that the link of `row` holds can change.
fn knots(row: &Entry<Event>) -> BTreeSet<Instant> {
    let schedule = row.linked().schedule();
    let pieces = std::iter::once(schedule.head()).chain(schedule.knots().iter().map(|(_, s)| s));
    let inner = pieces.filter_map(|standing| {
        let Standing::Term(closed) = standing else {
            return None;
        };
        let KernelF::Piecewise(pieces) = closed.out() else {
            return None;
        };
        Some(pieces.knots().iter().map(|(at, _)| *at))
    });
    inner
        .flatten()
        .chain(schedule.knots().iter().map(|(at, _)| *at))
        .collect()
}

/// The level of `at` in the plan of `rows` at `now`, as its line gives it at
/// the later instant `to`, where nothing is done and each store reads `env`.
fn line(
    (rows, stores): (&[Entry<Event>], &Stores),
    at: &Located,
    (now, to): (Instant, Instant),
    env: &fpl::Env,
) -> Option<f64> {
    let none = BTreeSet::new();
    let env = |_: &Prodrome, _: Instant| env.clone();
    let series = Plan::level_series_with(rows, (at, &none), (to, to), now, stores, env);
    let knots = series.expect("reads").knots;
    knots.last().expect("a knot at the end").value
}

/// The instants from `now` to the end of the grid at which the law reads
/// `row`: `now`, each half hour of the drawn probes, and each knot of the link
/// with the microsecond before it.
fn instants(drawn: &Drawn, row: &Entry<Event>, now: Instant) -> BTreeSet<Instant> {
    knots(row)
        .into_iter()
        .flat_map(|at| [at - chrono::Duration::microseconds(1), at])
        .chain(drawn.probes.iter().copied())
        .chain([now])
        .filter(|at| (now..=half(END)).contains(at))
        .collect()
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 268, in a plan: the level that a plan gives an open todo that no cost
    /// names, at an instant, is the reading of the link of the todo at that
    /// instant, also where the todo is on a loop or does not link at some
    /// instants only. The todo has a price where it links or is on a loop at
    /// the instant of the plan, and none where it does not link there.
    #[test]
    fn law_268_a_plan_reads_the_link_of_a_todo_at_every_instant(drawn in a_set_with_loops()) {
        let (now, rows, stores) = drawn_rows(&drawn);
        let env = &drawn.member(0).env;
        for row in &rows {
            let at = prodrome::groups::located(row);
            let plan = Plan::read_with(&rows, &at, now, &stores).expect("reads");
            if plan.group(&at).is_some() {
                continue;
            }
            let counted = !matches!(row.linked().at(now), Standing::Unknown(_));
            prop_assert_eq!(plan.price(&at).is_some(), counted, "{:?}", at);
            if !counted {
                continue;
            }
            for to in instants(&drawn, row, now) {
                let level = line((&rows, &stores), &at, (now, to), env);
                let link = held(row, to).and_then(|closed| fpl::fulfillment(&closed, to, env));
                let same = match (level, link) {
                    (Some(level), Some(link)) => (level - link).abs() < 1e-9,
                    (level, link) => level == link,
                };
                prop_assert!(same, "{:?} at {}: {:?}, and the link reads {:?}", at, to, level, link);
            }
        }
    }
}

/// A todo that is revised twice: to `before`, and then to `after` at the
/// instant `at`.
#[derive(Debug, Clone)]
struct Revised {
    before: Term,
    after: Term,
    at: Instant,
}

/// A decay that ends on the grid, or up to 20 hours before it.
fn a_decay() -> impl Strategy<Value = Term> {
    (0u32..=4, 5u32..=9, -40i64..END, 1i64..40).prop_map(|(low, high, end, days)| {
        ok(fpl::mk_decay(
            f64::from(high) / 10.0,
            f64::from(low) / 10.0,
            half(end),
            chrono::Duration::hours(days),
            None,
        ))
    })
}

/// A revision of the todo `alpha` of a drawn set. A `Decay` reads no other
/// instant, so it is written at an instant up to the first probe, before or
/// after its end. A drawn function can read the todo at an earlier instant,
/// through a shift or a window, so it is written long before the grid.
fn a_revision(drawn: &Drawn) -> impl Strategy<Value = Revised> {
    let function = drawn.member(0).specs["alpha"].clone();
    let latest = (drawn.probes[0] - half(0)).num_minutes() / 30;
    let before = prop_oneof![3 => a_decay(), 1 => Just(function.clone())];
    let after = prop_oneof![
        3 => (a_decay(), -47..=latest).prop_map(|(decay, at)| (decay, half(at))),
        1 => Just((function, moment(-100_000))),
        1 => Just((to("beta"), moment(-100_000))),
    ];
    (before, after).prop_map(|(before, (after, at))| Revised { before, after, at })
}

/// A set, and a revision of `alpha` in its first store.
fn a_revised_set() -> impl Strategy<Value = (Drawn, Revised)> {
    a_set_with_loops().prop_flat_map(|drawn| {
        let revision = a_revision(&drawn);
        (Just(drawn), revision)
    })
}

/// The log of the first store of `drawn`, where `alpha` is revised by
/// `revision`, with its first spec or with the second one alone.
fn revised_log(drawn: &Drawn, revision: &Revised, first: Option<&Term>) -> Vec<Event> {
    let others = drawn
        .member(0)
        .specs
        .iter()
        .filter(|(key, _)| *key != "alpha");
    let mut log: Vec<Event> = first
        .map(|term| revised("alpha", revision.at - chrono::Duration::hours(1), term))
        .into_iter()
        .chain([revised("alpha", revision.at, &revision.after)])
        .collect();
    log.extend(others.map(|(key, term)| revised(key, moment(-200_000), term)));
    log
}

/// Where the deadline of a revised todo is, seen from the plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Deadline {
    /// The deadline passed before the plan.
    Passed,
    /// The deadline is at the plan or after it.
    Ahead,
    /// The todo has no deadline.
    Never,
}

fn deadline_of(revision: &Revised, now: Instant) -> Deadline {
    match revision.after.out() {
        TermF::Kernel(KernelF::Decay { end_date, .. }) if *end_date < now => Deadline::Passed,
        TermF::Kernel(KernelF::Decay { .. }) => Deadline::Ahead,
        TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => Deadline::Never,
    }
}

/// A goal that reads 1 with each todo done. While `todo` is not done, it
/// leaves `left` of the goal.
fn held_down(goal: &str, todo: &str, left: f64) -> [Event; 2] {
    let at = fpl::datetime_of(moment(-24)).expect("a printed instant");
    let left = Left::new(left).expect("in (0, 1]");
    [
        revised(goal, moment(-24), &flat(1.0)),
        mk_cost_revised(todo, at, "ada", located(goal).1, left, "").expect("valid"),
    ]
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 277: a plan reads the spec in force of a todo. A todo that is
    /// revised to `before` and then to `after` has the levels and the price of
    /// the todo that is revised to `after` alone, at each instant from the plan
    /// on. So has a goal that the todo costs. Where `after` is a `Decay`, as
    /// much of the todo is fulfilled as the decay reads, also after its end.
    #[test]
    fn law_277_a_plan_reads_the_spec_in_force_of_a_todo(
        (drawn, revision) in a_revised_set(),
    ) {
        let now = drawn.probes[0];
        let env = &drawn.member(0).env;
        let (at, goal) = (located("alpha"), located("goal"));
        let probes: BTreeSet<Instant> =
            drawn.probes.iter().copied().filter(|to| now <= *to).chain([half(END)]).collect();
        let read = |first: Option<&Term>| {
            let mut log = revised_log(&drawn, &revision, first);
            let alone = self::read(&log, now, drawn.set());
            log.extend(held_down("goal", "alpha", 0.5));
            let costing = self::read(&log, now, drawn.set());
            let levels = |(rows, stores): &(Vec<Entry<Event>>, Stores), at: &Located| {
                probes
                    .iter()
                    .map(|to| line((rows, stores), at, (now, *to), env))
                    .collect::<Vec<_>>()
            };
            let (rows, stores) = &alone;
            let price = Plan::read_with(rows, &at, now, stores).expect("reads").price(&at);
            (price, levels(&alone, &at), levels(&costing, &goal))
        };
        let twice = read(Some(&revision.before));
        prop_assert_eq!(&twice, &read(None));
        if let Deadline::Passed | Deadline::Ahead = deadline_of(&revision, now) {
            let closed = Closed::of(&revision.after).expect("a decay reads no todo");
            for (to, level) in probes.iter().zip(twice.2) {
                let felt = fpl::fulfillment(&closed, *to, env).expect("a decay reads a number");
                let level = level.expect("the goal counts");
                prop_assert!((level - (0.5 + 0.5 * felt)).abs() < 1e-9, "{} at {}", level, felt);
            }
        }
    }
}

/// The generator of law 277 draws revised todos with a deadline that passed,
/// with a deadline ahead, and with none. Over 256 draws from a fixed seed, each
/// occurs at least 40 times.
#[test]
fn the_generator_draws_each_kind_of_deadline() {
    use proptest::strategy::ValueTree;
    let mut runner = proptest::test_runner::TestRunner::deterministic();
    let mut counts = BTreeMap::new();
    for _ in 0..256 {
        let (drawn, revision) = a_revised_set()
            .new_tree(&mut runner)
            .expect("a draw")
            .current();
        let deadline = deadline_of(&revision, drawn.probes[0]);
        *counts.entry(deadline).or_insert(0usize) += 1;
    }
    for deadline in [Deadline::Passed, Deadline::Ahead, Deadline::Never] {
        let count = counts.get(&deadline).copied().unwrap_or(0);
        assert!(count >= 40, "{deadline:?} occurs {count} times: {counts:?}");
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

/// The generator of law 268 draws plans in which a todo is on a loop at the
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
    let written = functions.iter().map(|(key, term)| (*key, term));
    plan_of(log_of(written), members)
}

/// The plan at the origin of the store that `log` writes, against the group
/// `root` over `members`.
fn plan_of(mut log: Vec<Event>, members: &[&str]) -> Plan {
    let edges = members.iter().map(|member| Edge {
        member: Referent::Here(located(member).1),
        weight: 1.0,
        offset: 0.0,
    });
    let root = Group::new(-4.0, edges.collect()).expect("valid");
    log.extend(log_of([("root", root.term())]));
    let (rows, stores) = read(&log, moment(0), &Stores::new());
    Plan::read_with(&rows, &located("root"), moment(0), &stores).expect("reads")
}

/// The price of `key` in [`plan`].
fn price(functions: &[(&str, Term)], members: &[&str], key: &str) -> Option<f64> {
    plan(functions, members).price(&located(key))
}

/// Law 268: a loop that starts tomorrow reads `∅` from tomorrow on, so the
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

/// Law 268: a todo on a loop at the instant of the plan stays in the plan and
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

/// Law 268, for a todo that recurs: the term that a pass renews is the link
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

/// A decay from 0.9 to 0.2 over four days that ends `days` days after the
/// origin.
fn decay(days: i64) -> Term {
    ok(fpl::mk_decay(
        0.9,
        0.2,
        moment(24 * days),
        chrono::Duration::days(4),
        None,
    ))
}

/// The level at the origin of a goal that the todo `alpha` of `log` costs half
/// of, where the goal reads 1 with `alpha` done.
fn felt(mut log: Vec<Event>) -> f64 {
    log.extend(held_down("goal", "alpha", 0.5));
    let level = plan_of(log, &["goal"]).level(&located("goal"));
    (level.expect("the goal counts") - 0.5) / 0.5
}

/// Law 277: a todo that is revised to a `Recur` recurs, as the todo whose only
/// spec is that `Recur` does. The price of a todo that costs a goal shows
/// whether the todo recurs: a pass fulfills it for some days, and the
/// completion of a todo that is done once fulfills it for good.
#[test]
fn a_todo_revised_to_a_recur_recurs() {
    let price = |specs: &[&Term]| {
        let mut log: Vec<Event> = specs
            .iter()
            .zip(-48..)
            .map(|(term, hour)| revised("alpha", moment(hour), term))
            .collect();
        log.extend(held_down("goal", "alpha", 0.5));
        plan_of(log, &["goal"]).price(&located("alpha"))
    };
    let recurs = ok(fpl::mk_recur(
        "alpha".to_owned(),
        moment(0),
        decay(4),
        decay(3),
    ));
    let alone = price(&[&recurs]);
    assert_ne!(alone, price(&[&decay(3)]));
    for first in [flat(0.5), decay(-1), decay(9)] {
        assert_eq!(price(&[&first, &recurs]), alone);
    }
}

/// Law 277: a spec that is no course says nothing about how much of a todo is
/// fulfilled, so the todo costs its goal all that somebody said.
#[test]
fn a_todo_whose_spec_is_no_course_is_not_fulfilled() {
    let beta = decay(2);
    let read = |alpha: Term| felt(log_of([("alpha", &alpha), ("beta", &beta)]));
    assert!((read(decay(2)) - 0.55).abs() < 1e-9);
    let least = ok(fpl::mk_least(vec![flat(0.4), decay(2)]));
    assert!((read(least) - 0.4).abs() < 1e-9);
    let over = ok(fpl::mk_offset_by(decay(2), flat(0.4)));
    for spec in [flat(0.7), to("beta"), over, until(decay(2), 1, flat(0.2))] {
        assert!(read(spec).abs() < 1e-9);
    }
}

/// The record of the todo `alpha` with a spec and the sub-todos `items`.
fn authored(spec: Option<Term>, items: &[&str]) -> Event {
    let at = fpl::datetime_of(moment(-24)).expect("a printed instant");
    let subtodos = items
        .iter()
        .map(|item| mk_subtodo(*item, false).expect("valid"));
    mk_authored(
        "alpha",
        at,
        "ada",
        "todo",
        at,
        "Write the docs",
        spec,
        vec![],
        "",
        "",
        "",
        None,
        subtodos.collect(),
        vec![],
        "",
    )
    .expect("valid")
}

/// Law 277: the sub-todos of a todo with a deadline change what the todo reads
/// by itself, and they do not change how much of it is fulfilled.
#[test]
fn a_todo_with_sub_todos_keeps_its_deadline() {
    let alpha = |items: &[&str]| vec![authored(Some(decay(2)), items)];
    let own = |items: &[&str]| plan_of(alpha(items), &["alpha"]).level(&located("alpha"));
    assert_ne!(own(&[]), own(&["Write the summary"]));
    assert_eq!(felt(alpha(&[])), felt(alpha(&["Write the summary"])));
}

/// A goal that has sub-todos and no spec reads its sub-todos, and a cost takes
/// its part of that (SPEC §7.6).
#[test]
fn a_goal_with_sub_todos_alone_is_held_down() {
    let goal = || authored(None, &["Write the summary"]);
    let level = |log| plan_of(log, &["alpha"]).level(&located("alpha"));
    let alone = level(vec![goal()]).expect("a level");
    let [_, cost] = held_down("alpha", "beta", 0.5);
    let held = vec![goal(), cost];
    assert!((alone - 0.5).abs() < 1e-9);
    assert!((level(held).expect("a level") - 0.25).abs() < 1e-9);
}
