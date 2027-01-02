//! The laws of a goal over the writes of a store (SPEC §7.6, laws 215, 244,
//! 246 to 248, 253, 254, 262, 266, 288 to 290 and 294).
//!
//! A story is a sequence of acts of a person on two goals and four todos. The
//! library writes each act (`prodrome::work`), one day after the act before
//! it. An act that the library refuses writes nothing. So the laws hold after
//! any history, with known lacks and new costs, deadlines, rhythms, cancels
//! and readings in it.

use crate::common::{self, cases::cases, chain_of};
use common::terms::{moment, ok, TODOS};
use prodrome::course::{courses, Course, FRESH};
use prodrome::dag::Dag;
use prodrome::event::{
    mk_cancelled, mk_completed, mk_cost_revised, mk_goal_read, mk_reopened, mk_sealed,
    mk_spec_revised, mk_tended, seal_hash, Hash, Left, Level, Over, TodoEvent, TodoId,
};
use prodrome::fpl::{
    self, mk_decay, mk_flat, mk_recur, weighted_power_mean, Instant, Prodrome, Stores,
};
use prodrome::group::{Edge, Group, ALL_OF};
use prodrome::groups::{Accounted, Located, Plan};
use prodrome::literal::Datetime;
use prodrome::plan::{Account, FLOOR, HORIZON, PLAN_EXPONENT};
use prodrome::policy::Untrusted;
use prodrome::reference::Todo as Payload;
use prodrome::registers::Node;
use prodrome::term::Term;
use prodrome::view::{entries, stores_with, Entry};
use prodrome::work::{self, Cancel, Hand, Link, Refused};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};

type Event = TodoEvent<Payload>;

const GOALS: [&str; 2] = ["ledger", "journal"];
const ROOT: &str = "root";

fn id(text: &str) -> TodoId {
    TodoId::new(text).expect("a valid id")
}

fn located(todo: &str) -> Located {
    (Prodrome::Legacy, id(todo))
}

fn flat(level: f64) -> Term {
    ok(mk_flat(level))
}

fn a_level(level: f64) -> Level {
    Level::new(level).expect("a level in [0, 1]")
}

fn day(day: usize) -> Instant {
    moment(24 * i64::try_from(day).expect("a small number"))
}

fn stamp(at: Instant) -> Datetime {
    fpl::datetime_of(at).expect("a printed instant")
}

/// What a person says of a goal and a todo. `now` is a share of `done`, and
/// `missed` is a share of `now`.
#[derive(Debug, Clone, Copy)]
struct Said {
    done: Option<f64>,
    now: Option<f64>,
    missed: Option<f64>,
}

/// One act on the todo or the goal of the number.
#[derive(Debug, Clone, Copy)]
enum Act {
    Link(usize, usize, Said),
    /// A new reading of the goal.
    Read(usize, f64),
    /// A deadline some days later, with the days of its fall.
    Date(usize, i64, i64),
    /// A rhythm of some days.
    Rhythm(usize, i64),
    /// No deadline and no rhythm.
    Plain(usize),
    Tend(usize),
    Finish(usize),
    Cancel(usize, Cancel),
    Reopen(usize),
}

fn a_todo() -> impl Strategy<Value = usize> {
    0..TODOS.len()
}

fn a_goal() -> impl Strategy<Value = usize> {
    0..GOALS.len()
}

/// A level that a person says of a goal.
fn a_reading() -> impl Strategy<Value = f64> {
    prop_oneof![1 => Just(1.0), 8 => 0.01f64..1.0]
}

fn a_share() -> impl Strategy<Value = f64> {
    prop_oneof![1 => Just(1.0), 8 => 0.1f64..1.0]
}

/// A sentence with no level for a missed deadline.
fn some_levels() -> impl Strategy<Value = Said> {
    (
        prop::option::weighted(0.8, a_reading()),
        prop::option::of(a_share()),
    )
        .prop_map(|(done, now)| Said {
            done,
            now,
            missed: None,
        })
}

fn a_said() -> impl Strategy<Value = Said> {
    (some_levels(), prop::option::of(a_share())).prop_map(|(said, missed)| Said { missed, ..said })
}

fn a_cancel() -> impl Strategy<Value = Cancel> {
    prop::sample::select(vec![Cancel::NoFault, Cancel::Nobody])
}

/// An act that gives no todo a deadline or a rhythm.
fn an_undated_act() -> impl Strategy<Value = Act> {
    prop_oneof![
        6 => (a_todo(), a_goal(), some_levels())
            .prop_map(|(todo, goal, said)| Act::Link(todo, goal, said)),
        2 => (a_goal(), a_reading()).prop_map(|(goal, level)| Act::Read(goal, level)),
        1 => a_todo().prop_map(Act::Finish),
        1 => (a_todo(), a_cancel()).prop_map(|(todo, why)| Act::Cancel(todo, why)),
        1 => a_todo().prop_map(Act::Reopen),
    ]
}

fn a_date() -> impl Strategy<Value = (i64, i64)> {
    (1i64..40, 1i64..40)
}

fn an_act() -> impl Strategy<Value = Act> {
    prop_oneof![
        3 => an_undated_act(),
        2 => (a_todo(), a_goal(), a_said())
            .prop_map(|(todo, goal, said)| Act::Link(todo, goal, said)),
        2 => (a_todo(), a_date()).prop_map(|(todo, (days, lead))| Act::Date(todo, days, lead)),
        1 => (a_todo(), 1i64..20).prop_map(|(todo, days)| Act::Rhythm(todo, days)),
        1 => a_todo().prop_map(Act::Plain),
        1 => a_todo().prop_map(Act::Tend),
    ]
}

fn acts<A: Strategy<Value = Act>>(act: A) -> impl Strategy<Value = Vec<Act>> {
    prop::collection::vec(act, 0..8)
}

/// What `read` gives for the rows of the store that holds `nodes`, at `now`.
fn reading<T>(
    nodes: &[Node<Event>],
    now: Instant,
    read: impl FnOnce(&[Entry<Event>], &Stores) -> T,
) -> T {
    let (when, policy) = (stamp(now), Untrusted::none());
    let library = fpl::Library::new();
    let rows = entries(nodes, &library, when, &policy).expect("folds");
    let stores = stores_with(nodes, &library, when, &policy, &Stores::new()).expect("reads");
    read(&rows, &stores)
}

/// The level of each goal in the store that holds `nodes`, at `now`.
fn levels(nodes: &[Node<Event>], now: Instant) -> [f64; 2] {
    reading(nodes, now, |rows, stores| {
        let plan = Plan::read_unpriced(rows, now, stores).expect("builds");
        GOALS.map(|goal| plan.level(&located(goal)).expect("the goal counts"))
    })
}

fn level(log: &[Event], goal: usize, now: Instant) -> f64 {
    levels(&chain_of(log), now)[goal]
}

/// The levels of `log` at `now`, with each todo of `done` done at `now`.
fn levels_with(log: &[Event], done: &[usize], now: Instant) -> [f64; 2] {
    let finished = done.iter().map(|todo| completed(*todo, now));
    let log: Vec<Event> = log.iter().cloned().chain(finished).collect();
    levels(&chain_of(&log), now)
}

fn completed(todo: usize, now: Instant) -> Event {
    mk_completed(TODOS[todo], stamp(now), "ada", "").expect("valid")
}

/// The part of the level of `goal` that no todo explains, and what each open
/// todo leaves of it.
fn account(log: &[Event], goal: usize, now: Instant) -> Account<Located> {
    let account = reading(&chain_of(log), now, |rows, stores| {
        Plan::account_with(rows, &located(GOALS[goal]), now, stores).expect("reads")
    });
    match account {
        Some(Accounted::Todo(account)) => account,
        account => panic!("the goal counts: {account:?}"),
    }
}

/// Whether a todo costs `goal` something, or cost it something at the
/// instant of the reading in force.
fn costed(log: &[Event], goal: usize, now: Instant) -> bool {
    let goal = id(GOALS[goal]);
    reading(&chain_of(log), now, |rows, _| {
        rows.iter().any(|row| {
            row.reading.holds_down().any(|(named, _)| *named == goal)
                || row.key == goal && row.reading.seen.iter().any(|seen| !seen.over.is_empty())
        })
    })
}

/// Whether `todo` costs `goal` something.
fn holds(log: &[Event], todo: usize, goal: usize, now: Instant) -> bool {
    reading(&chain_of(log), now, |rows, _| {
        let row = rows.iter().find(|row| row.key == id(TODOS[todo]));
        let mut goals = row.expect("a row").reading.holds_down();
        goals.any(|(named, _)| *named == id(GOALS[goal]))
    })
}

/// Whether `todo` has a deadline or a rhythm.
fn moves(log: &[Event], todo: usize, now: Instant) -> bool {
    reading(&chain_of(log), now, |rows, stores| {
        let row = rows.iter().find(|row| row.key == id(TODOS[todo]));
        !courses(row.expect("a row"), stores).is_empty()
    })
}

/// The deadline of each course of `todo`.
fn deadlines(log: &[Event], todo: usize, now: Instant) -> Vec<Instant> {
    let due = |course| match course {
        Course::Due(due) => Some(due.end),
        Course::Recurs { .. } => None,
    };
    reading(&chain_of(log), now, |rows, stores| {
        let row = rows.iter().find(|row| row.key == id(TODOS[todo]));
        let courses = courses(row.expect("a row"), stores);
        courses.into_iter().filter_map(due).collect()
    })
}

/// The events that the library writes for `act` at `now` in the store `log`.
fn write(log: &[Event], now: Instant, act: Act) -> Result<Vec<Event>, Refused> {
    let hand = Hand {
        store: &Prodrome::Legacy,
        at: stamp(now),
        actor: "ada",
        note: "",
    };
    let fall = |days: i64, lead: i64| {
        let (end, lead) = (
            now + chrono::Duration::days(days),
            chrono::Duration::days(lead),
        );
        ok(mk_decay(0.98, 0.0, end, lead, None))
    };
    reading(&chain_of(log), now, |rows, stores| {
        let revise = |todo: &str, spec: Term| work::revise(rows, stores, hand, &id(todo), spec);
        match act {
            Act::Link(todo, goal, said) => {
                let free = said
                    .done
                    .unwrap_or_else(|| levels_with(log, &[todo], now)[goal]);
                let present = said.now.map(|share| share * free);
                let felt = present.unwrap_or_else(|| level(log, goal, now));
                let link = Link {
                    goal: id(GOALS[goal]),
                    now: present.map(a_level),
                    done: said.done.map(a_level),
                    missed: said.missed.map(|share| a_level(share * felt)),
                };
                work::link(rows, stores, hand, &id(TODOS[todo]), &link)
            }
            Act::Read(goal, level) => revise(GOALS[goal], flat(level)),
            Act::Date(todo, days, lead) => revise(TODOS[todo], fall(days, lead)),
            Act::Rhythm(todo, days) => {
                let fall = fall(days, days);
                let recur = mk_recur(TODOS[todo].to_owned(), now, fall.clone(), fall);
                revise(TODOS[todo], ok(recur))
            }
            Act::Plain(todo) => revise(TODOS[todo], flat(0.0)),
            Act::Cancel(todo, why) => work::cancel(rows, hand, &id(TODOS[todo]), why),
            Act::Finish(todo) => Ok(vec![completed(todo, now)]),
            Act::Tend(todo) => Ok(vec![mk_tended(TODOS[todo], stamp(now), "ada", "")?]),
            Act::Reopen(todo) => Ok(vec![mk_reopened(TODOS[todo], stamp(now), "ada", "")?]),
        }
    })
}

/// The log `log` with the events of `act` at `now`, or `None` where the
/// library refuses the act.
fn after(log: &[Event], now: Instant, act: Act) -> Option<Vec<Event>> {
    let events = write(log, now, act).ok()?;
    Some(log.iter().cloned().chain(events).collect())
}

/// The root: the group of the goals under `exponent`.
fn root(exponent: f64) -> (&'static str, Term) {
    let edges = GOALS.iter().map(|goal| Edge::to(id(goal))).collect();
    let group = Group::new(exponent, edges).expect("valid");
    (ROOT, group.term().clone())
}

/// A store with the two goals, the four todos and the group of the goals.
fn opening() -> Vec<Event> {
    let goals = GOALS.iter().map(|goal| (*goal, flat(0.5)));
    let todos = TODOS.iter().map(|todo| (*todo, flat(0.0)));
    goals
        .chain(todos)
        .chain([root(ALL_OF)])
        .map(|(todo, spec)| mk_spec_revised(todo, stamp(day(0)), "ada", spec, "").expect("valid"))
        .collect()
}

/// The log of a story, and the instant of the day after its last act.
fn told(acts: &[Act]) -> (Vec<Event>, Instant) {
    told_from(opening(), 1, acts)
}

/// The log of `log` and of a story that begins on the day `first`, and the
/// instant of the day after its last act.
fn told_from(log: Vec<Event>, first: usize, acts: &[Act]) -> (Vec<Event>, Instant) {
    let log = acts.iter().enumerate().fold(log, |log, (step, act)| {
        after(&log, day(first + step), *act).unwrap_or(log)
    });
    (log, day(first + acts.len()))
}

/// A story in which `todo` is open at its end.
fn told_open(acts: &[Act], todo: usize) -> (Vec<Event>, Instant) {
    let (mut log, now) = told(acts);
    log.extend(write(&log, now, Act::Reopen(todo)).expect("no refusal"));
    (log, now)
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9
}

/// The history in which each list of `lists` is the chain of one replica. The
/// replicas share the chain `opening`, and none of them reads another one.
fn apart(opening: &[Event], lists: Vec<Vec<Event>>) -> Vec<Node<Event>> {
    let chain = |from: Option<Hash>, events: Vec<Event>| {
        events
            .into_iter()
            .scan(from, |prev, event| {
                let object = mk_sealed(*prev, event);
                let name = seal_hash(&object);
                *prev = Some(name);
                Some((name, object))
            })
            .collect::<Vec<_>>()
    };
    let shared = chain(None, opening.to_vec());
    let tip = shared.last().map(|(name, _)| *name);
    let written = lists.into_iter().flat_map(|list| chain(tip, list));
    let dag: Dag<Event> = shared.iter().cloned().chain(written).collect();
    dag.nodes().expect("closed under parents")
}

/// One list of the writes of `lists` that keeps the order of each list. The
/// numbers `picks` choose the list that gives the next write.
fn interleaved(lists: Vec<Vec<Event>>, picks: &[prop::sample::Index]) -> Vec<Event> {
    let mut lists: Vec<_> = lists
        .into_iter()
        .map(|list| list.into_iter().peekable())
        .collect();
    let mut out = Vec::new();
    for pick in picks.iter().cycle() {
        lists.retain_mut(|list| list.peek().is_some());
        if lists.is_empty() {
            break;
        }
        let chosen = pick.index(lists.len());
        out.extend(lists[chosen].next());
    }
    out
}

/// The writes of each register: a list for each pair of a todo and a goal, one
/// for the state of each todo, and one for the readings of each goal.
fn some_registers() -> impl Strategy<Value = Vec<Vec<Event>>> {
    let left = || (0.05f64..=1.0).prop_map(|left| Left::new(left).expect("in (0, 1]"));
    let when = || (0usize..10).prop_map(|step| stamp(day(step)));
    let costs = prop::collection::vec(
        prop::collection::vec((left(), when()), 0..3),
        TODOS.len() * GOALS.len(),
    )
    .prop_map(|lists| {
        let pair = |(place, writes): (usize, Vec<(Left, Datetime)>)| {
            let (todo, goal) = (TODOS[place % TODOS.len()], GOALS[place / TODOS.len()]);
            writes
                .into_iter()
                .map(|(left, at)| {
                    mk_cost_revised(todo, at, "ada", id(goal), left, "").expect("valid")
                })
                .collect::<Vec<Event>>()
        };
        lists.into_iter().enumerate().map(pair).collect::<Vec<_>>()
    });
    let states = prop::collection::vec(prop::collection::vec((0..3, when()), 0..3), TODOS.len())
        .prop_map(|lists| {
            let state = |(todo, writes): (&str, Vec<(i32, Datetime)>)| {
                writes
                    .into_iter()
                    .map(|(roll, at)| match roll {
                        0 => mk_completed(todo, at, "ada", "").expect("valid"),
                        1 => mk_cancelled(todo, at, "ada", "").expect("valid"),
                        _ => mk_reopened(todo, at, "ada", "").expect("valid"),
                    })
                    .collect::<Vec<Event>>()
            };
            TODOS.into_iter().zip(lists).map(state).collect::<Vec<_>>()
        });
    let over = prop::collection::btree_map(
        prop::sample::select(TODOS.to_vec()).prop_map(id),
        left(),
        1..=TODOS.len(),
    );
    let readings = prop::collection::vec(
        prop::collection::vec((a_reading(), over, when()), 0..3),
        GOALS.len(),
    )
    .prop_map(|lists| {
        let mut lines = Vec::new();
        for (goal, writes) in GOALS.into_iter().zip(lists) {
            let mut line = Vec::new();
            for (level, over, at) in writes {
                let over = Over::new(over).expect("at least one todo");
                line.push(mk_goal_read(goal, at, "ada", flat(level), over, "").expect("valid"));
            }
            lines.push(line);
        }
        lines
    });
    (costs, states, readings)
        .prop_map(|(costs, states, readings)| [costs, states, readings].concat())
}

proptest! {
    #![proptest_config(cases(64))]

    /// Law 215: just after a reading at `r`, the goal reads `max(0.001, r)`.
    /// A goal that no todo costs reads `r`.
    #[test]
    fn law_215_a_goal_reads_what_somebody_saw(
        story in acts(an_undated_act()),
        goal in a_goal(),
        seen in prop_oneof![Just(0.0), 0.0f64..0.01, a_reading()],
    ) {
        let (log, now) = told(&story);
        let log = after(&log, now, Act::Read(goal, seen)).expect("no refusal");
        let read = level(&log, goal, now);
        let least = if costed(&log, goal, now) { FLOOR } else { 0.0 };
        prop_assert!(close(read, seen.max(least)), "{read} != {seen}");
    }

    /// Law 215, where a todo recurs or has a deadline: the goal reads at most
    /// `max(0.001, r)`, because what is felt of a todo limits how small its
    /// cost can be made.
    #[test]
    fn law_215_a_goal_with_a_date_reads_at_most_what_somebody_saw(
        story in acts(an_act()),
        goal in a_goal(),
        seen in a_reading(),
    ) {
        let (log, now) = told(&story);
        let log = after(&log, now, Act::Read(goal, seen)).expect("no refusal");
        let read = level(&log, goal, now);
        prop_assert!(read <= seen.max(FLOOR) + 1e-9, "{read} > {seen}");
    }

    /// Law 288: too big is made smaller, together. After any reading, the part
    /// that no todo explains is at most 1, and each open todo leaves at least
    /// what it left before. Where no todo has a deadline or recurs, each cost
    /// becomes the same power of itself.
    #[test]
    fn law_288_costs_that_are_too_big_are_made_smaller_together(
        story in prop_oneof![
            acts(an_undated_act()).prop_map(|story| (story, true)),
            acts(an_act()).prop_map(|story| (story, false)),
        ],
        goal in a_goal(),
        seen in a_reading(),
    ) {
        let (story, undated) = story;
        let (log, now) = told(&story);
        let before = account(&log, goal, now);
        let log = after(&log, now, Act::Read(goal, seen)).expect("no refusal");
        let after = account(&log, goal, now);
        prop_assert!(after.full <= 1.0);
        let after: BTreeMap<_, _> = after.factors.into_iter().collect();
        let mut powers = Vec::new();
        for (todo, left) in before.factors {
            let now = after.get(&todo).copied().unwrap_or(1.0);
            prop_assert!(now >= left - 1e-12, "{todo:?}: {now} < {left}");
            powers.push(now.ln() / left.ln());
        }
        if undated {
            for power in &powers {
                prop_assert!((power - powers[0]).abs() <= 1e-6, "{powers:?}");
            }
        }
    }

    /// Law 244: after a person says what a todo costs a goal, the goal reads
    /// the first level now and the second level with the todo done. A level
    /// that the person leaves out is the one that the goal has. Once the
    /// deadline has passed, the goal reads the level that the person says for
    /// it. The todo keeps its deadline. A todo with a deadline is never more than
    /// `FRESH` fulfilled, so where nothing of it is felt now, the goal reads a
    /// little more with the todo done than the person says. Where the course of another todo limits
    /// how little that todo costs, the three levels are less by one factor.
    #[test]
    fn law_244_a_goal_reads_what_its_link_says(
        story in acts(an_act()),
        todo in a_todo(),
        goal in a_goal(),
        said in a_said(),
    ) {
        let (log, now) = told_open(&story, todo);
        let present = level(&log, goal, now);
        let free = levels_with(&log, &[todo], now)[goal];
        let Some(linked) = after(&log, now, Act::Link(todo, goal, said)) else {
            return Ok(());
        };
        let done = said.done.unwrap_or(free);
        let first = said.now.map(|share| share * done).unwrap_or(present);
        let missed = said.missed.map(|share| share * first);
        let dated = !deadlines(&log, todo, now).is_empty();
        let (first, done, missed) = match missed.filter(|_| dated) {
            Some(missed) => {
                let left = missed / done;
                let fresh = left + (1.0 - left) * FRESH;
                let leaves = (first / done).min(fresh);
                let done = if leaves < fresh { done } else { (first / leaves).min(1.0) };
                (done * leaves, done, Some(done * left))
            }
            None => (first, done, missed),
        };
        let (read, with) = (level(&linked, goal, now), levels_with(&linked, &[todo], now)[goal]);
        let limited = (0..TODOS.len())
            .any(|other| other != todo && moves(&log, other, now) && holds(&log, other, goal, now));
        let limit = with / done;
        prop_assert!(with <= done + 1e-9);
        prop_assert!(limited || close(with, done), "done: {with} != {done}");
        prop_assert_eq!(deadlines(&linked, todo, now), deadlines(&log, todo, now));
        prop_assert!(read <= done + 1e-9);
        // Where a todo recurs, its rhythm says what is felt of it now.
        if missed.is_none() || dated {
            prop_assert!(close(read, first * limit), "now: {read} != {first} * {limit}");
        }
        if let Some(missed) = missed {
            let moved = reading(&chain_of(&linked), now, |rows, stores| {
                let entry = rows.iter().find(|row| row.key == id(TODOS[todo])).expect("a row");
                Plan::moved_with(rows, [entry], now, stores).expect("reads")
            });
            // A todo that costs the goal nothing leaves it where it is.
            let read = moved
                .get(&located(TODOS[todo]))
                .and_then(|goals| goals.get(&id(GOALS[goal])))
                .map_or(with, |moved| moved.missed.expect("a deadline or a rhythm"));
            prop_assert!(close(read, missed * limit), "missed: {read} != {missed} * {limit}");
        }
    }

    /// Law 246: the level of a goal depends on the registers alone, so writes
    /// of different registers commute. Each list of writes keeps its own order.
    #[test]
    fn law_246_writes_of_different_registers_commute(
        lists in some_registers(),
        (one, two) in (
            prop::collection::vec(any::<prop::sample::Index>(), 24),
            prop::collection::vec(any::<prop::sample::Index>(), 24),
        ),
    ) {
        let read = |picks: &[prop::sample::Index]| {
            let log: Vec<Event> = opening()
                .into_iter()
                .chain(interleaved(lists.clone(), picks))
                .collect();
            levels(&chain_of(&log), day(10))
        };
        let apart = levels(&apart(&opening(), lists.clone()), day(10));
        prop_assert_eq!(read(&one), read(&two));
        prop_assert_eq!(read(&one), apart);
    }

    /// Law 247: of two goals in one mean, each with a todo that raises it by
    /// the same amount, the todo of the lower goal gains at least as much.
    #[test]
    fn law_247_equal_work_on_the_lower_goal_gains_at_least_as_much(
        (low, high) in (0.001f64..0.999, 0.001f64..0.999),
        share in 0.001f64..=1.0,
        exponent in prop::sample::select(vec![-32.0, -8.0, ALL_OF, -1.0, -0.5, 0.0]),
    ) {
        let (low, high) = if low <= high { (low, high) } else { (high, low) };
        let rise = (1.0 - high) * share;
        let [lower, higher] = prices([(low, low + rise), (high, high + rise)], exponent);
        prop_assert!(lower <= higher + 1e-9, "{lower} above {higher}");
    }

    /// Law 248: a goal that is completed or cancelled reads 1, whatever acts
    /// come before or after its settlement, and no todo gains through it. The
    /// levels and the prices are those of the store in which no todo costs the
    /// settled goal, and a todo that costs settled goals only has the price 1.
    #[test]
    fn law_248_a_settled_goal_reads_1_and_no_action_moves_it(
        (before, later) in (acts(an_act()), acts(an_act())),
        goal in a_goal(),
        settle in prop::sample::select(vec![mk_completed::<Payload>, mk_cancelled::<Payload>]),
    ) {
        let (mut log, settled) = told(&before);
        log.push(settle(GOALS[goal], stamp(settled), "ada", "").expect("valid"));
        let (log, now) = told_from(log, before.len() + 2, &later);
        let free = |log: &[Event], goal: usize| -> Vec<Event> {
            let costs = TODOS.iter().map(|todo| {
                let cost = Left::new(1.0).expect("in (0, 1]");
                mk_cost_revised(todo, stamp(now), "ada", id(GOALS[goal]), cost, "").expect("valid")
            });
            log.iter().cloned().chain(costs).collect()
        };
        let plan = |log: &[Event]| reading(&chain_of(log), now, |rows, stores| {
            Plan::read_with(rows, &located(ROOT), now, stores).expect("builds")
        });
        let other = 1 - goal;
        let (both, open, only) = (plan(&log), plan(&free(&log, goal)), plan(&free(&log, other)));
        prop_assert_eq!(both.level(&located(GOALS[goal])), Some(1.0));
        prop_assert_eq!(only.level(&located(GOALS[goal])), Some(1.0));
        prop_assert_eq!(both.reading(&located(ROOT)), open.reading(&located(ROOT)));
        prop_assert_eq!(both.level(&located(GOALS[other])), open.level(&located(GOALS[other])));
        for todo in TODOS.map(located) {
            prop_assert_eq!(both.price(&todo), open.price(&todo));
            prop_assert!(only.price(&todo).is_none_or(|price| price == 1.0));
        }
    }

    /// Law 253: a cost of one pair changes no other goal. A link that says no
    /// level for a missed deadline changes the level of the other goal at no
    /// instant, also with the todo done.
    #[test]
    fn law_253_a_cost_of_one_pair_changes_no_other_goal(
        story in acts(an_act()),
        todo in a_todo(),
        goal in a_goal(),
        said in some_levels(),
        days in 0i64..60,
    ) {
        // To make the costs of a goal smaller can move what is felt of a todo
        // with a deadline, and only where the todo costs no other goal.
        let (log, now) = told_open(&story, todo);
        let Some(linked) = after(&log, now, Act::Link(todo, goal, said)) else {
            return Ok(());
        };
        let (other, later) = (1 - goal, now + chrono::Duration::days(days));
        for done in [&[][..], &[todo]] {
            let (before, after) =
                (levels_with(&log, done, later)[other], levels_with(&linked, done, later)[other]);
            prop_assert!((before - after).abs() <= 1e-12, "{before} != {after}");
        }
    }

    /// Law 254: a reading at the present level changes no level and no price,
    /// at any later instant.
    #[test]
    fn law_254_a_reading_at_the_present_level_changes_nothing(
        story in acts(an_act()),
        goal in a_goal(),
        days in 0i64..60,
    ) {
        let (log, now) = told(&story);
        let present = level(&log, goal, now);
        if present < FLOOR {
            return Ok(());
        }
        let read = after(&log, now, Act::Read(goal, present)).expect("no refusal");
        let later = now + chrono::Duration::days(days);
        let plan = |log: &[Event]| reading(&chain_of(log), later, |rows, stores| {
            Plan::read_with(rows, &located(ROOT), later, stores).expect("builds")
        });
        let (before, after) = (plan(&log), plan(&read));
        for goal in GOALS {
            let (before, after) = (before.level(&located(goal)), after.level(&located(goal)));
            prop_assert!(close(before.expect("counted"), after.expect("counted")), "{goal}");
        }
        for todo in TODOS {
            match (before.price(&located(todo)), after.price(&located(todo))) {
                (Some(before), Some(after)) => prop_assert!(close(before, after), "{todo}"),
                (before, after) => prop_assert_eq!(before, after),
            }
        }
    }

    /// Law 262: the lines of a level give the numbers that a reader shows. At
    /// the instant of the reading, the line with the todo done and the line
    /// with nothing done are the two levels of [`Plan::moved_with`]. The mean
    /// of the root's line with nothing done over the days of the plan, divided
    /// by the mean of its line with the todo done, is the price.
    #[test]
    fn law_262_the_lines_of_a_level_give_the_price(
        story in acts(an_act()),
        todo in a_todo(),
    ) {
        let (log, now) = told_open(&story, todo);
        reading(&chain_of(&log), now, |rows, stores| {
            let env = |store: &Prodrome, _: Instant| {
                let mut members = stores.members();
                let (_, member) = members.find(|(name, _)| *name == store).expect("a store");
                member.env.clone()
            };
            let line = |at: &str, done: &BTreeSet<Located>, day: u32| {
                let to = now + chrono::Duration::days(i64::from(day));
                Plan::level_series_with(rows, (&located(at), done), (now, to), now, stores, env)
                    .expect("reads")
                    .knots
                    .last()
                    .and_then(|knot| knot.value)
            };
            let (none, done) = (BTreeSet::new(), BTreeSet::from([located(TODOS[todo])]));
            let moved = Plan::moved_with(rows, rows, now, stores).expect("reads");
            for (goal, moved) in moved.get(&located(TODOS[todo])).into_iter().flatten() {
                let goal = goal.as_str();
                prop_assert_eq!((moved.now, moved.done), (line(goal, &none, 0), line(goal, &done, 0)));
            }
            let mean = |done: &BTreeSet<Located>| {
                let days = HORIZON.iter().filter_map(|&day| {
                    Some((0.1f64.powf(f64::from(day) / 32.0), line(ROOT, done, day)?))
                });
                weighted_power_mean(days, PLAN_EXPONENT).expect("the root counts")
            };
            let plan = Plan::read_with(rows, &located(ROOT), now, stores).expect("builds");
            if let Some(price) = plan.price(&located(TODOS[todo])) {
                prop_assert!(close(price, mean(&none) / mean(&done)));
            }
            Ok(())
        })?;
    }

    /// Law 266: what many todos do for their goals, read at once, is what each
    /// of them does alone.
    #[test]
    fn law_266_todos_read_at_once_are_the_todos_read_alone(story in acts(an_act())) {
        let (log, now) = told(&story);
        reading(&chain_of(&log), now, |rows, stores| {
            let read = |todos: &[Entry<Event>]| {
                Plan::moved_with(rows, todos, now, stores).expect("reads")
            };
            let at_once = read(rows);
            let alone: BTreeMap<_, _> = rows.chunks(1).flat_map(read).collect();
            prop_assert_eq!(at_once, alone);
            Ok(())
        })?;
    }

    /// Law 289, for two lacks: two replicas each add a known lack to one goal
    /// that reads `r`. After the join, the goal reads `r`, or the product of
    /// the two costs where that is less.
    #[test]
    fn law_289_two_known_lacks_join(
        seen in a_reading(),
        (one, two) in (0.0f64..=1.0, 0.0f64..=1.0),
    ) {
        let now = day(2);
        let log = after(&opening(), day(1), Act::Read(0, seen)).expect("no refusal");
        let lack = |todo: usize, rise: f64| {
            let done = seen + (1.0 - seen) * rise;
            let said = Said { done: Some(done), now: Some(seen / done), missed: None };
            (seen / done, write(&log, now, Act::Link(todo, 0, said)).expect("no refusal"))
        };
        let ((first, mine), (second, theirs)) = (lack(0, one), lack(1, two));
        let joined = levels(&apart(&log, vec![mine, theirs]), now)[0];
        prop_assert!(close(joined, seen.min(first * second)), "{joined}");
    }

    /// Law 289, for two finished todos: two replicas each finish one todo and
    /// confirm the goal. After the join, the goal reads what it reads with both
    /// done.
    #[test]
    fn law_289_two_finished_todos_join(
        story in acts(an_act()),
        goal in a_goal(),
        (one, other) in (a_todo(), 1..TODOS.len()),
    ) {
        let (log, now) = told(&story);
        let two = (one + other) % TODOS.len();
        let finish = |todo: usize| {
            let finished = after(&log, now, Act::Finish(todo)).expect("no refusal");
            let seen = level(&finished, goal, now);
            let read = after(&finished, now, Act::Read(goal, seen.min(1.0))).expect("no refusal");
            (seen, read[log.len()..].to_vec())
        };
        let ((first, mine), (second, theirs)) = (finish(one), finish(two));
        if first.min(second) < FLOOR {
            return Ok(());
        }
        let joined = levels(&apart(&log, vec![mine, theirs]), now)[goal];
        let both = levels_with(&log, &[one, two], now)[goal];
        prop_assert!(close(joined, both), "{joined} != {both}");
    }

    /// Law 289, for two readings: two replicas read one goal with the same
    /// todos open. After the join, the goal lies between the two readings.
    #[test]
    fn law_289_two_readings_join_between(
        story in acts(an_undated_act()),
        goal in a_goal(),
        (one, two) in (a_reading(), a_reading()),
    ) {
        let (log, now) = told(&story);
        let read = |seen: f64| write(&log, now, Act::Read(goal, seen)).expect("no refusal");
        let joined = levels(&apart(&log, vec![read(one), read(two)]), now)[goal];
        prop_assert!(joined >= one.min(two) - 1e-9, "{joined}");
        prop_assert!(joined <= one.max(two) + 1e-9, "{joined}");
    }

    /// Law 290: a cancel leaves each level as it is, because nobody will do the
    /// todo. Where a goal reads 1 with every todo done, what is believed of it
    /// can be cut at 1, and the cancel can then raise the goal and never lower
    /// it. A reopening restores each level. Where the cancel also takes the
    /// costs away, each goal reads what it reads with the todo done.
    #[test]
    fn law_290_a_cancel_leaves_the_level(story in acts(an_act()), todo in a_todo()) {
        let (log, now) = told_open(&story, todo);
        let act = |log: &[Event], act: Act| after(log, now, act).expect("no refusal");
        let before = levels(&chain_of(&log), now);
        let nobody = act(&log, Act::Cancel(todo, Cancel::Nobody));
        let reopened = act(&nobody, Act::Reopen(todo));
        for (level, before) in levels(&chain_of(&reopened), now).iter().zip(before) {
            prop_assert!((level - before).abs() <= 1e-12, "{level} != {before}");
        }
        let believed = levels_with(&log, &Vec::from_iter(0..TODOS.len()), now);
        for ((level, before), believed) in levels(&chain_of(&nobody), now).iter().zip(before).zip(believed) {
            prop_assert!(*level >= before - 1e-12, "{level} < {before}");
            prop_assert!(believed >= 1.0 || (level - before).abs() <= 1e-12, "{level} != {before}");
        }
        let no_fault = levels(&chain_of(&act(&log, Act::Cancel(todo, Cancel::NoFault))), now);
        for (level, done) in no_fault.iter().zip(levels_with(&log, &[todo], now)) {
            prop_assert!((level - done).abs() <= 1e-12, "{level} != {done}");
        }
    }

    /// Law 294: a date is not news about today. The first deadline of a todo,
    /// a move of its deadline, and the act that takes the deadline away change
    /// the level of no goal at that instant, and they keep each level with the
    /// todo done. The todo then has the deadline that the person says.
    #[test]
    fn law_294_a_date_is_not_news_about_today(
        story in acts(an_act()),
        todo in a_todo(),
        dates in prop::collection::vec(prop::option::weighted(0.8, a_date()), 1..4),
    ) {
        let (mut log, mut now) = told_open(&story, todo);
        for date in dates {
            let act = date.map_or(Act::Plain(todo), |(days, lead)| Act::Date(todo, days, lead));
            let dated = after(&log, now, act).expect("no refusal");
            let said = date.map(|(days, _)| now + chrono::Duration::days(days));
            prop_assert_eq!(deadlines(&dated, todo, now), Vec::from_iter(said));
            for done in [&[][..], &[todo]] {
                let (before, after) = (levels_with(&log, done, now), levels_with(&dated, done, now));
                for (before, after) in before.iter().zip(after) {
                    prop_assert!(close(*before, after), "{act:?}: {before} != {after}");
                }
            }
            (log, now) = (dated, now + chrono::Duration::days(3));
        }
    }
}

/// The price of each of the first two todos, where the todo `n` takes the goal
/// `n` from the first level to the second, and `exponent` is that of the root.
fn prices(goals: [(f64, f64); 2], exponent: f64) -> [f64; 2] {
    let now = day(2);
    let (group, mean) = root(exponent);
    let mut log = opening();
    log.push(mk_spec_revised(group, stamp(day(0)), "ada", mean, "").expect("valid"));
    let log = goals
        .into_iter()
        .enumerate()
        .fold(log, |log, (place, (from, to))| {
            let said = Said {
                done: Some(to),
                now: Some(from / to),
                missed: None,
            };
            after(&log, day(1), Act::Link(place, place, said)).expect("no refusal")
        });
    reading(&chain_of(&log), now, |rows, stores| {
        let plan = Plan::read_with(rows, &located(ROOT), now, stores).expect("builds");
        [0, 1].map(|todo| plan.price(&located(TODOS[todo])).expect("an open todo"))
    })
}

/// The todo that takes a goal from 0.10 to 0.90 comes before the todo that
/// takes a goal from 0.95 to 1.00.
#[test]
fn the_work_on_a_goal_far_from_done_comes_first() {
    let [far, near] = prices([(0.10, 0.90), (0.95, 1.00)], ALL_OF);
    assert!(far < near, "{far} >= {near}");
}

/// A kitchen reads 0.60. A leak is a known lack: with the leak fixed the
/// kitchen reads 0.80, and it stays at 0.60. Then a broken oven is new: the
/// kitchen falls to 0.30, and with the oven replaced it reads 0.60 again. The
/// leak is fixed, so the kitchen reads 0.40. Nobody will replace the oven, so
/// the kitchen stays there.
#[test]
fn a_goal_goes_through_a_known_lack_a_new_cost_and_a_cancel() {
    let said = |done: Option<f64>, now: Option<f64>| Said {
        done,
        now,
        missed: None,
    };
    let mut log = opening();
    for (step, (act, expected)) in [
        (Act::Read(0, 0.6), 0.6),
        (Act::Link(0, 0, said(Some(0.8), None)), 0.6),
        (Act::Link(1, 0, said(None, Some(0.5))), 0.3),
        (Act::Finish(0), 0.4),
        (Act::Cancel(1, Cancel::Nobody), 0.4),
    ]
    .into_iter()
    .enumerate()
    {
        log = after(&log, day(step + 1), act).expect("no refusal");
        let read = level(&log, 0, day(step + 1));
        assert!(close(read, expected), "{act:?}: {read} != {expected}");
    }
}

/// A writer reads the rows of its own store alone. A todo of another prodrome
/// of the directory with the same key changes nothing that it writes.
#[test]
fn a_writer_reads_its_own_store_alone() {
    let now = day(3);
    let known = Said {
        done: Some(0.9),
        now: Some(0.5),
        missed: None,
    };
    let story = [Act::Link(0, 0, known), Act::Link(1, 0, known)];
    let (log, _) = told(&story);
    let events = |double: bool| {
        reading(&chain_of(&log), now, |rows, stores| {
            let mut copies = if double { rows.to_vec() } else { Vec::new() };
            for copy in &mut copies {
                copy.genesis = Some(Hash::of_bytes(b"another store"));
            }
            let rows = [&copies, rows].concat();
            let hand = Hand {
                store: &Prodrome::Legacy,
                at: stamp(now),
                actor: "ada",
                note: "",
            };
            let goal = id(GOALS[0]);
            [
                work::revise(&rows, stores, hand, &goal, flat(0.8)).expect("no refusal"),
                work::cancel(&rows, hand, &id(TODOS[0]), Cancel::NoFault).expect("no refusal"),
            ]
        })
    };
    assert_eq!(events(true), events(false));
}

/// A todo holds a goal down only where the goal is open. Where its one goal is
/// done, a todo that another todo holds down is a goal alone, and the other
/// todo has the price.
#[test]
fn a_todo_whose_goal_is_done_has_no_price() {
    let now = day(3);
    let cost = |todo: &str, goal: &str| {
        let left = Left::new(0.5).expect("a number above 0");
        mk_cost_revised(todo, stamp(day(1)), "ada", id(goal), left, "").expect("valid")
    };
    let mut log = opening();
    log.extend([cost(TODOS[0], GOALS[0]), cost(TODOS[1], TODOS[0])]);
    let priced = |log: &[Event]| {
        reading(&chain_of(log), now, |rows, stores| {
            let plan = Plan::read_with(rows, &located(ROOT), now, stores).expect("builds");
            [TODOS[0], TODOS[1]].map(|todo| plan.price(&located(todo)).is_some())
        })
    };
    assert_eq!(priced(&log), [true, true]);
    log.push(mk_completed(GOALS[0], stamp(day(2)), "ada", "").expect("valid"));
    assert_eq!(priced(&log), [false, true]);
}
