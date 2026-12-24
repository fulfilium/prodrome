//! The course of an open todo in a plan is the link of the todo over the
//! whole time axis (SPEC §7.6, law 268).
//!
//! The law draws two stores whose todos read each other, with loops and
//! unknown nodes that exist at some instants only. The todos of the first
//! store are written to one log, and a plan reads the log at an instant of the
//! grid of the knots. The last tests are small stores with exact numbers.

use crate::common::{self, cases::cases, chain_of};
use common::standing::{a_set_with_loops, half, Drawn};
use common::terms::{moment, ok};
use prodrome::event::{
    mk_effects_revised, mk_spec_revised, Bound, Effects, Likelihood, Move, Share, TodoEvent, TodoId,
};
use prodrome::fpl::{self, Instant, Library, Prodrome, Standing, Stores};
use prodrome::group::{Edge, Group, Referent};
use prodrome::groups::{Located, Moves, Plan};
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, mk_subtodo, Todo as Payload};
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

/// The deadline of `row` in a plan at `now`, by the text of SPEC §7.6: the end
/// of the `Decay` that the link holds at `now`, where the link holds it up to
/// and at that end, and the level that the decay reads there.
fn deadline(row: &Entry<Event>, now: Instant) -> Option<(Instant, Option<f64>)> {
    let decay = held(row, now)?;
    let KernelF::Decay { end_date, .. } = decay.out() else {
        return None;
    };
    let end = *end_date;
    let same = |at: &Instant| held(row, *at).as_ref() == Some(&decay);
    let holds = knots(row)
        .iter()
        .filter(|at| now < **at && **at <= end)
        .all(same);
    holds.then(|| (end, fpl::fulfillment(&decay, end, &fpl::Env::new())))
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

    /// Law 268, in a plan: the level that a plan gives an open todo at an
    /// instant, with nothing done, is the reading of the link of the todo at
    /// that instant, also where the todo is on a loop or does not link at some
    /// instants only. After a missed deadline it is the level of the decay at
    /// its end. A todo has a price where it links or is on a loop at the
    /// instant of the plan, and none where it does not link there.
    #[test]
    fn law_268_a_plan_reads_the_link_of_a_todo_at_every_instant(drawn in a_set_with_loops()) {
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
            let deadline = deadline(row, now);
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
                let link = match deadline {
                    Some((end, missed)) if end < to => missed,
                    Some(_) | None => {
                        held(row, to).and_then(|closed| fpl::fulfillment(&closed, to, env))
                    }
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

/// The rows and the stores at the first probe of `drawn`, where `alpha` is
/// revised by `revision`, with its first spec or with the second one alone.
fn revised_rows(
    drawn: &Drawn,
    revision: &Revised,
    first: Option<&Term>,
) -> (Vec<Entry<Event>>, Stores) {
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
    read(&log, drawn.probes[0], drawn.set())
}

/// Whether the plan of a revised todo takes the todo as missed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Deadline {
    /// The deadline passed before the plan.
    Missed,
    /// The deadline is at the plan or after it.
    Ahead,
    /// The todo has no deadline.
    Never,
}

fn deadline_of(row: &Entry<Event>, now: Instant) -> Deadline {
    match deadline(row, now) {
        Some((end, _)) if end < now => Deadline::Missed,
        Some(_) => Deadline::Ahead,
        None => Deadline::Never,
    }
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 277: a plan reads the deadline of the spec in force. A todo that is
    /// revised to `before` and then to `after` has the levels and the price of
    /// the todo that is revised to `after` alone, at each instant from the plan
    /// on. Where `after` is a `Decay` that ended before the plan, the todo is
    /// missed: it reads the end level, and its price is 1.
    #[test]
    fn law_277_a_plan_reads_the_deadline_of_the_spec_in_force(
        (drawn, revision) in a_revised_set(),
    ) {
        let now = drawn.probes[0];
        let env = &drawn.member(0).env;
        let at = located("alpha");
        let stores = [Some(&revision.before), None].map(|first| revised_rows(&drawn, &revision, first));
        let read = |(rows, stores): &(Vec<Entry<Event>>, Stores)| {
            let moves = Moves::of(rows);
            let price = Plan::read_with(rows, &at, now, &moves, stores).expect("reads").price(&at);
            let row = rows.iter().find(|row| prodrome::groups::located(row) == at).expect("a row");
            let levels: Vec<_> = drawn
                .probes
                .iter()
                .filter(|to| now <= **to)
                .chain([&half(END)])
                .map(|to| {
                    Plan::level_series_with(
                        rows,
                        (&at, &BTreeSet::new()),
                        (*to, *to),
                        now,
                        &moves,
                        stores,
                        |_, _| env.clone(),
                    )
                    .expect("reads")
                    .knots
                    .last()
                    .expect("a knot at the end")
                    .value
                })
                .collect();
            (price, levels, deadline(row, now))
        };
        let (twice, once) = (read(&stores[0]), read(&stores[1]));
        prop_assert_eq!(&twice, &once);
        if let Some(KernelF::Decay { end_date, end, .. }) = Closed::of(&revision.after).as_ref().map(Closed::out) {
            if *end_date < now {
                let (price, levels, _) = twice;
                prop_assert_eq!(price, Some(1.0));
                for level in levels {
                    prop_assert!(level.is_some_and(|level| (level - end).abs() < 1e-9), "{:?}, not {}", level, end);
                }
            }
        }
    }
}

/// The generator of law 277 draws revised todos that are missed, that have a
/// deadline ahead, and that have none. Over 256 draws from a fixed seed, each
/// occurs at least 40 times.
#[test]
fn the_generator_draws_revised_todos_that_are_missed() {
    use proptest::strategy::ValueTree;
    let mut runner = proptest::test_runner::TestRunner::deterministic();
    let mut counts = BTreeMap::new();
    for _ in 0..256 {
        let (drawn, revision) = a_revised_set()
            .new_tree(&mut runner)
            .expect("a draw")
            .current();
        let (rows, _) = revised_rows(&drawn, &revision, Some(&revision.before));
        let row = rows
            .iter()
            .find(|row| prodrome::groups::located(row) == located("alpha"))
            .expect("a row");
        *counts
            .entry(deadline_of(row, drawn.probes[0]))
            .or_insert(0usize) += 1;
    }
    for deadline in [Deadline::Missed, Deadline::Ahead, Deadline::Never] {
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
    let moves = Moves::of(&rows);
    Plan::read_with(&rows, &located("root"), moment(0), &moves, &stores).expect("reads")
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

/// Law 277: a todo that is revised to a `Recur` has no deadline and recurs, as
/// the todo whose only spec is that `Recur` does. A share link shows whether
/// its todo recurs: a pass closes a share that then opens again, and the
/// completion of a todo that is done once closes the share for good.
#[test]
fn a_todo_revised_to_a_recur_recurs() {
    let price = |alpha: Term| {
        let link = Move {
            bound: Bound::Closes {
                share: Share::new(0.5).expect("a share"),
            },
            likelihood: Likelihood::CERTAIN,
        };
        let effects = Effects::Open {
            moves: [(located("beta").1, link)].into(),
        };
        let at = fpl::datetime_of(moment(-24)).expect("a printed instant");
        let mut log = log_of([("alpha", &alpha), ("beta", &flat(0.3))]);
        log.push(mk_effects_revised("alpha", at, "ada", effects, "").expect("valid"));
        plan_of(log, &["beta"]).price(&located("alpha"))
    };
    let recurs = ok(fpl::mk_recur(
        "alpha".to_owned(),
        moment(0),
        decay(4),
        decay(3),
    ));
    let alone = price(recurs.clone());
    assert_ne!(alone, price(decay(3)));
    for first in [flat(0.5), decay(-1), decay(9)] {
        assert_eq!(price(until(first, -1, recurs.clone())), alone);
    }
}

/// Law 277: a todo that reads a missed todo by a `Ref` is missed with it, also
/// where a loop begins after the deadline. A todo that reads a `Recur` by a
/// `Ref` is not missed, and neither is a todo that reads an `OffsetBy`.
#[test]
fn a_reference_has_the_deadline_of_the_term_it_reads() {
    let recurs = ok(fpl::mk_recur(
        "beta".to_owned(),
        moment(-96),
        decay(0),
        decay(-1),
    ));
    let read = |beta: Term| plan(&[("alpha", to("beta")), ("beta", beta)], &["alpha"]);
    let alpha = located("alpha");
    assert_eq!(read(decay(-1)).price(&alpha), Some(1.0));
    assert_eq!(
        read(until(decay(-3), -2, decay(-1))).price(&alpha),
        Some(1.0)
    );
    assert_ne!(
        read(until(decay(-1), -2, flat(0.2))).price(&alpha),
        Some(1.0)
    );
    assert_ne!(read(recurs).price(&alpha), Some(1.0));
    assert_eq!(
        read(until(decay(-1), 1, to("alpha"))).price(&alpha),
        Some(1.0)
    );
    let over = ok(fpl::mk_offset_by(decay(-1), flat(0.4)));
    assert_ne!(read(over).price(&alpha), Some(1.0));
}

/// Law 277: a todo with sub-todos has no deadline, because its function is an
/// `OffsetBy` over them. The same todo without them is missed.
#[test]
fn a_todo_with_sub_todos_has_no_deadline() {
    let price = |items: &[&str]| {
        let at = fpl::datetime_of(moment(-24)).expect("a printed instant");
        let subtodos = items
            .iter()
            .map(|item| mk_subtodo(*item, false).expect("valid"));
        let alpha = mk_authored(
            "alpha",
            at.clone(),
            "ada",
            "todo",
            at,
            "Write the docs",
            Some(decay(-1)),
            vec![],
            "",
            "",
            "",
            None,
            subtodos.collect(),
            vec![],
            "",
        )
        .expect("valid");
        plan_of(vec![alpha], &["alpha"]).price(&located("alpha"))
    };
    assert_eq!(price(&[]), Some(1.0));
    assert!(price(&["Write the summary"]).is_some_and(|price| price < 1.0));
}
