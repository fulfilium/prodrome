//! The composition of a goal's own reading with the work of the todos that
//! link to it, over the writes of a store (SPEC §7.6, laws 244 to 250, 253,
//! 254 and 262).
//!
//! A history has the goal `ledger`, which its judgments write, and up to four
//! todos that link to the goal. The group `root` names the goal alone, so the
//! reading of the group is the level of the goal. Every event and every
//! deadline is before the instant of the reading, so the level is the same on
//! each day that the plan reads.
//!
//! The last tests are the laws of the parts that `work::link` is made of, and
//! of the two edits of effects that remove moves and a deadline.

use crate::common::{self, cases::cases, chain_of, effects::an_effects, terms::TODOS};
use prodrome::dag::Dag;
use prodrome::event::{
    mk_cancelled, mk_completed, mk_effects_revised, mk_outcome, mk_sealed, mk_spec_revised,
    mk_tended, seal_hash, Bound, Effects, Hash, Level, Likelihood, Move, Share, TodoEvent, TodoId,
};
use prodrome::fpl::weighted_power_mean;
use prodrome::fpl::{self, mk_decay, mk_flat, Prodrome, Stores};
use prodrome::group::{Edge, Group, Referent, ALL_OF};
use prodrome::groups::{Located, Moves, Plan};
use prodrome::literal::Datetime;
use prodrome::plan::{self, HORIZON, PLAN_EXPONENT};
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo as Payload};
use prodrome::registers::Node;
use prodrome::term::Term;
use prodrome::view::{entries, stores_with, Entry};
use prodrome::work::{self, Link, Refused};
use proptest::prelude::*;
use std::collections::BTreeSet;

type Event = TodoEvent<Payload>;

const GOAL: &str = "ledger";
/// A second goal, which stays open.
const OTHER: &str = "journal";
const ROOT: &str = "root";
/// The day of the first write of each todo, which is the first judgment.
const FIRST: u32 = 1;
/// The day of the reading.
const NOW: u32 = 28;

fn id(text: &str) -> TodoId {
    TodoId::new(text).expect("a valid id")
}

fn flat(level: f64) -> Term {
    mk_flat(level).expect("a level in [0, 1]")
}

fn authored(todo: &str, spec: Term) -> Event {
    let at = common::at(FIRST, 0, 0);
    let none = String::new;
    mk_authored(
        todo,
        at,
        "ada",
        "todo",
        at,
        "body",
        Some(spec),
        vec![],
        &none(),
        &none(),
        &none(),
        None,
        vec![],
        vec![],
        &none(),
    )
    .expect("valid")
}

fn group(members: &[&str], exponent: f64) -> Term {
    let edges = members
        .iter()
        .map(|member| Edge {
            member: Referent::Here(id(member)),
            weight: 1.0,
            offset: 0.0,
        })
        .collect();
    Group::new(exponent, edges).expect("valid").term().clone()
}

/// A judgment of the goal `goal` at `level`, at the hour 12 of `day`.
fn judgment(goal: &str, day: u32, level: f64) -> Event {
    mk_spec_revised(goal, common::at(day, 12, 0), "ada", flat(level), "").expect("valid")
}

/// How a todo is settled, and the day. A todo is settled at the hour 9.
#[derive(Debug, Clone, Copy)]
enum Fate {
    Open,
    Completed(u32),
    Cancelled(u32),
}

/// What a todo does to a goal once it is done: it closes a share of the
/// shortfall, raises the level to a floor, or holds it under a cap.
#[derive(Debug, Clone, Copy)]
enum Done {
    Closes(f64),
    Raises(f64),
    Lowers(f64),
}

impl Done {
    /// The share that takes a goal from the level `from` to the level `to`.
    fn from(from: f64, to: f64) -> Done {
        Done::Closes(plan::share(1.0 - from, 1.0 - to, 0.0).expect("no judgment counts it"))
    }

    fn bound(self) -> Bound {
        match self {
            Done::Closes(share) => Bound::Closes {
                share: Share::new(share).expect("a share in (0, 1]"),
            },
            Done::Raises(level) => Bound::AtLeast {
                level: a_level(level),
            },
            Done::Lowers(level) => Bound::AtMost {
                level: a_level(level),
            },
        }
    }
}

fn a_level(level: f64) -> Level {
    Level::new(level).expect("a level in [0, 1]")
}

/// The work of one todo: what it does once it is done, and the
/// deadline with the level once it is missed. A deadline is at the hour 18.
#[derive(Debug, Clone, Copy)]
struct Work {
    done: Done,
    due: Option<(u32, f64)>,
    /// The day of the write of the link, at the hour 1.
    linked: u32,
    fate: Fate,
}

impl Work {
    fn once(done: Done) -> Work {
        Work {
            done,
            due: None,
            linked: FIRST,
            fate: Fate::Open,
        }
    }

    /// The last day on which something of this work happens.
    fn last_day(&self) -> u32 {
        let settled = match self.fate {
            Fate::Open => self.linked,
            Fate::Completed(day) | Fate::Cancelled(day) => day,
        };
        settled.max(self.due.map_or(FIRST, |(day, _)| day))
    }

    /// The first day on which the todo is settled or its deadline passes.
    fn first_day(&self) -> Option<u32> {
        let settled = match self.fate {
            Fate::Open => None,
            Fate::Completed(day) | Fate::Cancelled(day) => Some(day),
        };
        settled
            .into_iter()
            .chain(self.due.map(|(day, _)| day))
            .min()
    }

    /// The effects that do this work on each of `goals`.
    fn effects(&self, goals: &[&str]) -> Effects {
        let goals: Vec<_> = goals.iter().map(|goal| (*goal, self.done)).collect();
        self.effects_of(&goals)
    }

    /// The effects of a todo with this deadline that does to each goal of
    /// `goals` what stands beside it.
    fn effects_of(&self, goals: &[(&str, Done)]) -> Effects {
        let goals = goals.iter().map(|(goal, done)| {
            let done = Move {
                bound: done.bound(),
                likelihood: Likelihood::CERTAIN,
            };
            (id(goal), done)
        });
        match self.due {
            None => Effects::Open {
                moves: goals.collect(),
            },
            Some((day, missed)) => Effects::Due {
                deadline: deadline(day),
                moves: goals
                    .map(|(goal, done)| {
                        let outcome = mk_outcome(done, a_level(missed));
                        (goal, outcome.expect("not above a floor"))
                    })
                    .collect(),
            },
        }
    }

    /// The write of the effects of `todo`, and the write that settles it.
    fn writes(&self, todo: &str, goals: &[&str]) -> Vec<Event> {
        let linked = common::at(self.linked, 1, 0);
        let settled = |day| common::at(day, 9, 0);
        let mut out =
            vec![mk_effects_revised(todo, linked, "ada", self.effects(goals), "").expect("valid")];
        match self.fate {
            Fate::Open => {}
            Fate::Completed(day) => {
                out.push(mk_completed(todo, settled(day), "ada", "").expect("valid"));
            }
            Fate::Cancelled(day) => {
                out.push(mk_cancelled(todo, settled(day), "ada", "").expect("valid"));
            }
        }
        out
    }
}

fn deadline(day: u32) -> Datetime {
    common::at(day, 18, 0)
}

/// One todo that raises the goal. It is settled on the day of its link or
/// later.
fn a_work() -> impl Strategy<Value = Work> {
    let day = 2..NOW;
    let fate = prop_oneof![
        Just(Fate::Open),
        day.clone().prop_map(Fate::Completed),
        day.clone().prop_map(Fate::Cancelled),
    ];
    let due = prop::option::of((day, 0.0f64..=1.0));
    let done = prop_oneof![
        3 => a_share().prop_map(Done::Closes),
        1 => (0.0f64..=1.0).prop_map(Done::Raises),
    ];
    (done, due, FIRST..NOW, fate).prop_map(|(done, due, linked, fate)| Work {
        done,
        due: due.map(|(day, missed)| match done {
            Done::Raises(level) => (day, missed * level),
            Done::Closes(_) | Done::Lowers(_) => (day, missed),
        }),
        linked,
        fate: match fate {
            Fate::Open => Fate::Open,
            Fate::Completed(day) => Fate::Completed(day.max(linked)),
            Fate::Cancelled(day) => Fate::Cancelled(day.max(linked)),
        },
    })
}

/// One todo that raises the goal or lowers it.
fn a_work_of_any_pull() -> impl Strategy<Value = Work> {
    let cap = prop::option::of(0.0f64..=1.0);
    (a_work(), cap).prop_map(|(work, cap)| Work {
        done: cap.map_or(work.done, Done::Lowers),
        ..work
    })
}

fn a_share() -> impl Strategy<Value = f64> {
    prop_oneof![1 => Just(1.0), 5 => 0.001f64..=1.0]
}

/// The first level of the goal, its judgments and up to three todos, where
/// everything happens before the day of [`a_past`].
type Past = (f64, Vec<(u32, f64)>, Vec<Work>);

/// A day, and a history of the goal before that day.
fn a_past() -> impl Strategy<Value = (u32, Past)> {
    let works = prop::collection::vec(a_work_of_any_pull(), 0..=3);
    (12..NOW - 2, 0.0f64..0.99, some_judgments(), works).prop_map(
        |(today, first, mut judgments, mut works)| {
            judgments.retain(|(day, _)| *day < today);
            works.retain(|work| work.last_day() < today);
            (today, (first, judgments, works))
        },
    )
}

/// The writes of the history `past` and of the todo `work`.
fn log_with((first, judgments, works): &Past, work: Work) -> Vec<Event> {
    let works: Vec<Work> = works.iter().copied().chain([work]).collect();
    let mut log = opening(*first, &TODOS[..works.len()]);
    log.extend(later(judgments, &works).into_iter().flatten());
    log
}

/// The nodes of the store with the history `past` and the todo `work`.
fn with_work(past: &Past, work: Work) -> Vec<Node<Event>> {
    chain_of(&log_with(past, work))
}

/// The log `log` with the link that the library writes on `day` for the todo
/// `todo`: the goal reads `to` with the todo done, and `missed` once its
/// deadline passed.
fn link_on(
    day: u32,
    log: &[Event],
    todo: &str,
    to: f64,
    missed: Option<f64>,
) -> Result<Vec<Event>, Refused> {
    let link = Link {
        goal: id(GOAL),
        done: a_level(to),
        missed: missed.map(a_level),
    };
    let when = common::at(day, 12, 0);
    let written = reading_on(day, &chain_of(log), |rows, stores| {
        work::link(rows, stores, when, "ada", "", &id(todo), link)
    })?;
    Ok(log.iter().cloned().chain(written).collect())
}

fn some_work() -> impl Strategy<Value = Vec<Work>> {
    prop::collection::vec(a_work(), 0..=TODOS.len())
}

/// The judgments of the goal after its first write, each with its day.
fn some_judgments() -> impl Strategy<Value = Vec<(u32, f64)>> {
    prop::collection::btree_map(2..NOW, 0.0f64..0.99, 0..=3)
        .prop_map(|judged| judged.into_iter().collect())
}

/// The first writes of a store: the goal at `level`, the group and the todos.
fn opening(level: f64, todos: &[&str]) -> Vec<Event> {
    let mut log = vec![
        authored(GOAL, flat(level)),
        authored(ROOT, group(&[GOAL], ALL_OF)),
    ];
    log.extend(todos.iter().map(|todo| authored(todo, flat(0.0))));
    log
}

/// The writes of each todo after the opening, each list in causal order.
fn later(judgments: &[(u32, f64)], works: &[Work]) -> Vec<Vec<Event>> {
    let judged = judgments
        .iter()
        .map(|(day, level)| judgment(GOAL, *day, *level))
        .collect();
    let worked = works
        .iter()
        .zip(TODOS)
        .map(|(work, todo)| work.writes(todo, &[GOAL]));
    std::iter::once(judged).chain(worked).collect()
}

fn located(todo: &str) -> Located {
    (Prodrome::Legacy, id(todo))
}

/// The plan of the store that holds `nodes`, under the group `root`.
fn plan_of(nodes: &[Node<Event>]) -> Plan {
    plan_on(NOW, nodes)
}

/// The plan of [`plan_of`], read on `day`.
fn plan_on(day: u32, nodes: &[Node<Event>]) -> Plan {
    let now = fpl::instant_of(common::at(day, 12, 0));
    reading_on(day, nodes, |rows, stores| {
        Plan::read_with(rows, &located(ROOT), now, &Moves::of(rows), stores).expect("builds")
    })
}

/// What `read` gives for the rows of the store that holds `nodes`, at the
/// hour 12 of `day`.
fn reading_on<T>(
    day: u32,
    nodes: &[Node<Event>],
    read: impl FnOnce(&[Entry<Event>], &Stores) -> T,
) -> T {
    let (when, policy) = (common::at(day, 12, 0), Untrusted::none());
    let library = fpl::Library::new();
    let rows = entries(nodes, &library, when, &policy).expect("folds");
    let stores = stores_with(nodes, &library, when, &policy, &Stores::new()).expect("reads");
    read(&rows, &stores)
}

/// The level of the goal in the store that holds `nodes`. The mean of a group
/// reads each member at 0.001 or above.
fn level(nodes: &[Node<Event>]) -> f64 {
    plan_of(nodes)
        .reading(&located(ROOT))
        .expect("the goal counts")
}

/// The level of the goal at the hour 12 of `day`. The reading of the group
/// counts the days after `day` too, with the deadlines that pass in them.
fn level_on(day: u32, nodes: &[Node<Event>]) -> f64 {
    plan_on(day, nodes)
        .level(&located(GOAL))
        .expect("the goal counts")
}

/// The level of the goal judged at `judged`, with the work `works`.
fn level_of(judged: f64, judgments: &[(u32, f64)], works: &[Work]) -> f64 {
    let mut log = opening(judged, &TODOS[..works.len()]);
    log.extend(later(judgments, works).into_iter().flatten());
    level(&chain_of(&log))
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

/// The function of a todo that has the deadline `day`: a fall at that instant.
fn falling(day: u32) -> Term {
    let end = fpl::instant_of(deadline(day));
    mk_decay(0.98, 0.0, end, chrono::Duration::days(3), None).expect("a decay")
}

/// The writes of a store with the goals [`GOAL`] and [`OTHER`], the group
/// [`ROOT`] and the todo `alpha` with the function `spec`.
fn two_goals(levels: (f64, f64), spec: Term) -> Vec<Event> {
    vec![
        authored(GOAL, flat(levels.0)),
        authored(OTHER, flat(levels.1)),
        authored(ROOT, group(&[GOAL, OTHER], ALL_OF)),
        authored(TODOS[0], spec),
    ]
}

/// The events that [`work::link`] is to give: the step, then
/// [`work::linked`], then the check of the deadline, then the events.
/// `function` is the deadline that the function of the todo states.
fn composed(
    rows: &[Entry<Event>],
    stores: &Stores,
    when: Datetime,
    todo: &TodoId,
    link: Link<Level>,
    function: Option<Datetime>,
) -> Result<Vec<Event>, Refused> {
    let now = fpl::instant_of(when);
    let link = work::checked_share(rows, stores, now, todo, link)?;
    let (entry, effects) = work::open_todo(rows, now, todo)?;
    let spent = work::spent(rows, entry, now);
    let deadline = match effects {
        Effects::Open { .. } => function,
        Effects::Due { .. } => function.filter(|_| spent),
    };
    let effects = work::linked(todo, effects.clone(), deadline, vec![link])?;
    if let Effects::Due { deadline, .. } = &effects {
        if fpl::instant_of(*deadline) < now {
            return Err(Refused::Passed(todo.clone()));
        }
    }
    let mut events = vec![mk_effects_revised(todo.as_str(), when, "ada", effects, "")?];
    if spent {
        events.extend(work::ended(entry, when, "ada", "")?);
    }
    Ok(events)
}

/// A second candidate for the effects of a todo: its work, the goals that it
/// names, and whether the register holds it first.
fn a_rival() -> impl Strategy<Value = (Work, &'static [&'static str], bool)> {
    let goals = prop::sample::select(vec![&[GOAL][..], &[]]);
    (a_work_of_any_pull(), goals, any::<bool>())
}

/// Some of the situations of [`an_effects`].
fn some_goals() -> impl Strategy<Value = Vec<TodoId>> {
    prop::sample::subsequence(common::TODOS.to_vec(), 0..=common::TODOS.len())
        .prop_map(|goals| goals.into_iter().map(id).collect())
}

/// Whether two levels of a goal are equal, up to the rounding of the mean.
fn close(read: f64, level: f64) -> bool {
    (read - level.max(0.001)).abs() < 1e-9
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 244: a person says the level of a goal with a todo done, and the
    /// goal reads that level with the todo done at that instant, whatever was
    /// done, missed or judged before. The link changes no level while the
    /// todo is open. The library refuses a level that is not above the
    /// present one.
    #[test]
    fn law_244_a_goal_reads_what_its_link_says(
        (today, past) in a_past(),
        to in 0.0f64..=1.0,
        due in prop::option::of((1..3u32, 0.0f64..=1.0)),
    ) {
        let todo = TODOS[past.2.len()];
        let mut log = log_with(&past, Work::once(Done::Closes(1.0)));
        // The todo has its deadline, and no goal, before the link.
        let effects = due.map_or(Effects::Open { moves: [].into() }, |(days, _)| Effects::Due {
            deadline: deadline(today + days),
            moves: [].into(),
        });
        let at = common::at(FIRST, 2, 0);
        log.push(mk_effects_revised(todo, at, "ada", effects, "").expect("valid"));
        let before = level_on(today, &chain_of(&log));
        let mut linked = match link_on(today, &log, todo, to, due.map(|(_, share)| share * to)) {
            Ok(linked) => linked,
            Err(Refused::NotAbove { now, .. }) => {
                prop_assert!((now - before).abs() < 1e-12, "{now} != {before}");
                prop_assert!(to <= now);
                return Ok(());
            }
            Err(refused) => return Err(TestCaseError::fail(refused.to_string())),
        };
        prop_assert!(to > before - 1e-12);
        prop_assert_eq!(level_on(today, &chain_of(&linked)), before);
        let now = common::at(today, 12, 0);
        let moved = reading_on(today, &chain_of(&linked), |rows, stores| {
            let entry = rows.iter().find(|row| row.key == id(todo)).expect("a row");
            let now = fpl::instant_of(now);
            Plan::moved_with(rows, [entry], now, &Moves::of(rows), stores)
        })
        .expect("reads")[&located(todo)][0][&id(GOAL)];
        linked.push(mk_completed(todo, now, "ada", "").expect("valid"));
        let read = level_on(today, &chain_of(&linked));
        prop_assert!((read - to).abs() < 1e-9, "{read}: from {before} to {to}");
        prop_assert_eq!((moved.now, moved.done), (Some(before), Some(read)));
        prop_assert_eq!(moved.missed, due.map(|(_, share)| a_level(share * to)));
    }

    /// Law 262: the lines of a level give the numbers that a reader shows. At
    /// the instant of the reading, the line with the todo done and the line
    /// with nothing done are the two levels of [`Plan::moved_with`]. The mean
    /// of the root's line with nothing done over the days of the plan,
    /// divided by the mean of its line with the todo done, is the price.
    #[test]
    fn law_262_the_lines_of_a_level_give_the_price(
        (today, past) in a_past(),
        share in a_share(),
        due in prop::option::of((1..6u32, 0.0f64..=1.0)),
        other in 0.0f64..0.99,
    ) {
        let todo = TODOS[past.2.len()];
        let due = due.map(|(days, missed)| (today + days, missed));
        let mut log = log_with(&past, Work { due, ..Work::once(Done::Closes(share)) });
        log.push(authored(OTHER, flat(other)));
        let both = group(&[GOAL, OTHER], -4.0);
        log.push(mk_spec_revised(ROOT, common::at(FIRST, 1, 0), "ada", both, "").expect("valid"));
        let now = fpl::instant_of(common::at(today, 12, 0));
        reading_on(today, &chain_of(&log), |rows, stores| {
            let moves = Moves::of(rows);
            let line = |at: &str, done: &BTreeSet<Located>, day: u32| {
                let to = now + chrono::Duration::days(i64::from(day));
                let series = Plan::level_series_with(
                    rows,
                    (&located(at), done),
                    (now, to),
                    now,
                    &moves,
                    stores,
                    |_, _| fpl::Env::new(),
                );
                series.expect("reads").knots.last().and_then(|knot| knot.value)
            };
            let (left, done) = (BTreeSet::new(), BTreeSet::from([located(todo)]));
            let entry = rows.iter().find(|row| row.key == id(todo)).expect("a row");
            let moved = &Plan::moved_with(rows, [entry], now, &moves, stores).expect("reads")
                [&located(todo)][0][&id(GOAL)];
            prop_assert_eq!((moved.now, moved.done), (line(GOAL, &left, 0), line(GOAL, &done, 0)));
            let mean = |done: &BTreeSet<Located>| {
                let days = HORIZON.iter().filter_map(|&day| {
                    Some((0.1f64.powf(f64::from(day) / 32.0), line(ROOT, done, day)?))
                });
                weighted_power_mean(days, PLAN_EXPONENT).expect("the root counts")
            };
            let plan = Plan::read_with(rows, &located(ROOT), now, &moves, stores).expect("builds");
            let price = plan.price(&located(todo)).expect("an open todo");
            prop_assert!((price - mean(&left) / mean(&done)).abs() < 1e-9);
            Ok(())
        })?;
    }

    /// Law 266: what many todos do for their goals, read at once, is what each
    /// candidate of each todo does where the todo holds that candidate alone.
    /// The level just after a deadline is the one that the line of the goal
    /// has there.
    #[test]
    fn law_266_todos_read_at_once_are_the_todos_read_alone(
        first in 0.0f64..0.99,
        judgments in some_judgments(),
        works in prop::collection::vec(a_work_of_any_pull(), 1..=TODOS.len()),
        rivals in prop::collection::vec(a_rival(), TODOS.len()),
        day in 2..=NOW,
    ) {
        let mut log = opening(first, &TODOS[..works.len()]);
        log.extend(later(&judgments, &works).into_iter().flatten());
        let log: Vec<Event> = log.into_iter().filter(|event| event.header.at <= common::at(day, 12, 0)).collect();
        reading_on(day, &chain_of(&log), |rows, stores| {
            let now = fpl::instant_of(common::at(day, 12, 0));
            let mut rows = rows.to_vec();
            for (todo, (work, goals, first)) in TODOS.iter().zip(&rivals) {
                if let Some(row) = rows.iter_mut().find(|row| row.key == id(todo)) {
                    let rival = work.effects(goals);
                    let place = if *first { 0 } else { row.reading.effects.len() };
                    row.reading.effects.insert(place, rival);
                }
            }
            let moves = Moves::of(&rows);
            let read = |rows: &[Entry<Event>], todos: &[Entry<Event>]| {
                Plan::moved_with(rows, todos, now, &moves, stores).expect("reads")
            };
            let at_once = read(&rows, &rows);
            for (place, row) in rows.iter().enumerate().filter(|(_, row)| row.is_open()) {
                let each = &at_once[&located(row.key.as_str())];
                prop_assert_eq!(each.len(), row.reading.effects.len());
                for (moved, effects) in each.iter().zip(&row.reading.effects) {
                    let mut alone = rows.clone();
                    alone[place].reading.effects = vec![effects.clone()];
                    let one = read(&alone, &alone[place..=place]);
                    prop_assert_eq!(&one[&located(row.key.as_str())], &vec![moved.clone()]);
                    let Effects::Due { deadline, .. } = effects else { continue };
                    let after = fpl::instant_of(*deadline) + chrono::Duration::microseconds(1);
                    for (goal, moved) in moved {
                        let goal = located(goal.as_str());
                        let line = (after > now).then(|| {
                            Plan::level_series_with(
                                &alone,
                                (&goal, &BTreeSet::new()),
                                (after, after),
                                now,
                                &moves,
                                stores,
                                |_, _| fpl::Env::new(),
                            )
                        });
                        let line = line.transpose().expect("reads");
                        let line = line.and_then(|line| line.knots.last()?.value);
                        prop_assert_eq!(moved.left, line);
                    }
                }
            }
            Ok(())
        })?;
    }

    /// Law 267: for an open todo past its deadline, the level with the todo
    /// done is the level of the goal in the store that also holds the doing at
    /// the deadline: a completion, or a pass where the todo recurs. A
    /// judgment after the deadline leaves a todo that is done once nothing to
    /// add.
    #[test]
    fn law_267_a_missed_todo_reads_as_done_at_its_deadline(
        (today, past) in a_past(),
        work in a_work_of_any_pull(),
        (late, share) in (1..NOW, 0.0f64..=1.0),
        recurring in prop::option::of(1i64..30),
    ) {
        let index = past.2.len();
        let todo = TODOS[index];
        let due = 3 + late % (today - 3);
        let missed = match work.done {
            Done::Raises(level) => share * level,
            Done::Closes(_) | Done::Lowers(_) => share,
        };
        let work = Work {
            due: Some((due, missed)),
            linked: FIRST,
            fate: Fate::Open,
            ..work
        };
        let mut log = log_with(&past, work);
        if let Some(days) = recurring {
            let anchor = common::at(FIRST, 0, 0);
            let end = fpl::instant_of(anchor) + chrono::Duration::days(days);
            let fall = mk_decay(0.98, 0.0, end, chrono::Duration::days(3), None).expect("a decay");
            let term = fpl::mk_recur(todo.to_owned(), fpl::instant_of(anchor), fall, flat(0.0));
            // The opening writes the goal, the group and then each todo.
            log[2 + index] = authored(todo, term.expect("a recur"));
        }
        let now = fpl::instant_of(common::at(today, 12, 0));
        let moved = reading_on(today, &chain_of(&log), |rows, stores| {
            let entry = rows.iter().find(|row| row.key == id(todo)).expect("a row");
            Plan::moved_with(rows, [entry], now, &Moves::of(rows), stores)
        })
        .expect("reads")[&located(todo)][0][&id(GOAL)];
        prop_assert_eq!(moved.now, Some(level_on(today, &chain_of(&log))));
        log.push(match recurring {
            None => mk_completed(todo, deadline(due), "ada", "").expect("valid"),
            Some(_) => mk_tended(todo, deadline(due), "ada", "").expect("valid"),
        });
        let done = level_on(today, &chain_of(&log));
        prop_assert!((moved.done.expect("counts") - done).abs() < 1e-9, "{:?} != {done}", moved.done);
        if recurring.is_none() && past.1.iter().any(|(day, _)| *day > due) {
            prop_assert_eq!(moved.done, moved.now);
        }
    }

    /// Law 245: a judgment ends the effect of all the work that was finished
    /// or missed before it, whatever the history, also where the judgment
    /// writes the level that was in force.
    #[test]
    fn law_245_a_judgment_ends_the_work_before_it(
        first in 0.0f64..0.99,
        judgments in some_judgments(),
        works in some_work(),
        level in prop::option::of(0.0f64..=1.0),
    ) {
        let in_force = judgments.last().map_or(first, |(_, level)| *level);
        let judged = level.unwrap_or(in_force);
        let mut judgments = judgments;
        judgments.push((NOW - 1, judged));
        let works: Vec<Work> = works
            .into_iter()
            .filter(|work| work.last_day() < NOW - 1)
            .collect();
        let read = level_of(first, &judgments, &works);
        prop_assert!(close(read, judged), "{read} != {judged}");
    }

    /// Law 246: the level of a goal does not depend on the order in which a
    /// store receives the writes of different todos, and replicas that write
    /// them apart and then join read the same level. So a judgment and a link
    /// commute, and the order of the links and of the completions does not
    /// matter.
    #[test]
    fn law_246_writes_of_different_todos_commute(
        first in 0.0f64..0.99,
        judgments in some_judgments(),
        works in some_work(),
        one in prop::collection::vec(any::<prop::sample::Index>(), 1..12),
        two in prop::collection::vec(any::<prop::sample::Index>(), 1..12),
    ) {
        let read = |picks: &[prop::sample::Index]| {
            let mut log = opening(first, &TODOS[..works.len()]);
            log.extend(interleaved(later(&judgments, &works), picks));
            level(&chain_of(&log))
        };
        prop_assert_eq!(read(&one), read(&two));
        let apart = apart(&opening(first, &TODOS[..works.len()]), later(&judgments, &works));
        prop_assert_eq!(read(&one), level(&apart));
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
        let (lower, higher) = prices([(low, low + rise), (high, high + rise)], exponent);
        prop_assert!(lower <= higher + 1e-9, "{lower} above {higher}");
    }

    /// Law 248: a goal that is completed or cancelled reads 1, whatever work
    /// was finished or missed, or lowered it, before or after, and no action
    /// gains through it. The levels and the prices are those of the store
    /// whose todos do not name the settled goal, and a todo that moves
    /// settled goals only has the price 1.
    #[test]
    fn law_248_a_settled_goal_reads_1_and_no_action_moves_it(
        first in 0.0f64..0.99,
        judgments in some_judgments(),
        works in prop::collection::vec(a_work_of_any_pull(), 1..=TODOS.len()),
        settle in prop::sample::select(vec![mk_completed::<Payload>, mk_cancelled::<Payload>]),
        settled in 2..NOW,
        wait in 0..NOW,
    ) {
        let settling = settle(GOAL, common::at(settled, 9, 0), "ada", "").expect("valid");
        let day = (settled + wait).min(NOW);
        let todos = &TODOS[..works.len()];
        let plan = |goals: &[&str]| {
            let mut log = vec![
                authored(GOAL, flat(first)),
                authored(OTHER, flat(first)),
                authored(ROOT, group(&[GOAL, OTHER], ALL_OF)),
            ];
            log.extend(todos.iter().map(|todo| authored(todo, flat(0.0))));
            log.extend(judgments.iter().map(|(day, level)| judgment(GOAL, *day, *level)));
            log.push(settling.clone());
            log.extend(works.iter().zip(todos).flat_map(|(work, todo)| work.writes(todo, goals)));
            plan_on(day, &chain_of(&log))
        };
        let (both, open, only) = (plan(&[GOAL, OTHER]), plan(&[OTHER]), plan(&[GOAL]));
        prop_assert_eq!(both.level(&located(GOAL)), Some(1.0));
        prop_assert_eq!(only.level(&located(GOAL)), Some(1.0));
        for at in [OTHER, ROOT] {
            prop_assert_eq!(both.reading(&located(at)), open.reading(&located(at)));
        }
        prop_assert_eq!(both.level(&located(OTHER)), open.level(&located(OTHER)));
        for todo in todos {
            let at = located(todo);
            prop_assert_eq!(both.price(&at), open.price(&at));
            prop_assert!(only.price(&at).is_none_or(|price| price == 1.0));
        }
    }

    /// Law 249: right after a deadline that passed undone, the goal reads the
    /// lesser of its level before and the missed level, whatever its history,
    /// also where the todo is closed afterwards. A todo that is cancelled by
    /// its deadline changes nothing.
    #[test]
    fn law_249_a_missed_deadline_takes_the_goal_to_the_missed_level(
        (due, past) in a_past(),
        share in a_share(),
        missed in 0.0f64..=1.0,
        linked in FIRST..12,
        closed in prop::option::of(prop::sample::select(vec![
            Fate::Completed as fn(u32) -> Fate,
            Fate::Cancelled,
        ])),
    ) {
        let open = Work { linked, due: Some((due, missed)), ..Work::once(Done::Closes(share)) };
        let late = Work { fate: closed.map_or(Fate::Open, |closed| closed(due + 1)), ..open };
        let nodes = with_work(&past, late);
        // The deadline is at a later hour of its day than the reading.
        let (before, after) = (level_on(due, &nodes), level(&nodes));
        prop_assert!(close(after, before.min(missed)), "{after}: from {before} to {missed}");

        let cancelled = Work { fate: Fate::Cancelled(due), ..open };
        let read = level(&with_work(&past, cancelled));
        prop_assert!(close(read, before), "{read} != {before}");
    }

    /// Law 250: work that is done after a miss gains from the missed level: it
    /// closes the share of its link of the shortfall that the miss left, on
    /// whatever day the link was written.
    #[test]
    fn law_250_work_after_a_miss_gains(
        judged in 0.01f64..0.99,
        missed in 0.0f64..=1.0,
        (other, share) in (a_share(), a_share()),
        due in 3..NOW - 2,
        after in any::<bool>(),
    ) {
        let missed = judged * missed;
        let late = Work { due: Some((due, missed)), ..Work::once(Done::Closes(other)) };
        let repair = Work {
            linked: if after { due + 1 } else { FIRST },
            fate: Fate::Completed(due + 1),
            ..Work::once(Done::Closes(share))
        };
        let read = level_of(judged, &[], &[late, repair]);
        let level = 1.0 - (1.0 - missed) * (1.0 - share);
        prop_assert!(close(read, level), "{read}, not {level}, from {missed}");
    }

    /// Law 253: a write of the effects of a todo is local. The effects of the
    /// todo again as they are, and a link of the todo to a second goal that the
    /// tree does not hold, leave the level of the first goal and the prices as
    /// they are, on every day and whatever the history. A new deadline leaves
    /// the level as it is until the earlier of the two deadlines.
    #[test]
    fn law_253_a_write_of_the_effects_of_a_todo_is_local(
        (first, judgments) in (0.0f64..0.99, some_judgments()),
        works in prop::collection::vec(a_work_of_any_pull(), 1..=TODOS.len()),
        (second, wrote, wait, moved) in (a_share(), 2..NOW, 0..NOW, 0..NOW),
    ) {
        let work = works[0];
        // The write comes after the link that the todo has.
        let wrote = wrote.max(work.linked);
        let day = (wrote + wait).min(NOW);
        let plan = |goals: Vec<Effects>| {
            let mut log = opening(first, &TODOS[..works.len()]);
            log.push(authored(OTHER, flat(first)));
            log.extend(later(&judgments, &works).into_iter().flatten());
            log.extend(goals.into_iter().map(|effects| {
                let at = common::at(wrote, 11, 0);
                mk_effects_revised(TODOS[0], at, "ada", effects, "").expect("valid")
            }));
            plan_on(day, &chain_of(&log))
        };
        let same = |plan: &Plan, other: &Plan| {
            prop_assert_eq!(plan.level(&located(GOAL)), other.level(&located(GOAL)));
            for todo in &TODOS[..works.len()] {
                prop_assert_eq!(plan.price(&located(todo)), other.price(&located(todo)));
            }
            Ok(())
        };
        let before = plan(vec![]);
        same(&plan(vec![work.effects(&[GOAL])]), &before)?;
        let both = work.effects_of(&[(GOAL, work.done), (OTHER, Done::Closes(second))]);
        same(&plan(vec![both]), &before)?;
        if let Some((due, missed)) = work.due.filter(|(due, _)| day <= *due) {
            let later = Work { due: Some(((due + moved).min(NOW).max(day), missed)), ..work };
            let read = plan(vec![later.effects(&[GOAL])]);
            prop_assert_eq!(read.level(&located(GOAL)), before.level(&located(GOAL)));
        }
    }

    /// Law 254: a judgment at the level that the goal has at that instant
    /// changes no level and no price from then on, whatever was done or
    /// missed before it and whatever is done or missed after it. The judgment
    /// knows each fact from before it: no link that is written later is of a
    /// todo that was done, or whose deadline passed, before the judgment.
    #[test]
    fn law_254_a_judgment_at_the_present_level_changes_nothing(
        (first, judgments) in (0.0f64..0.99, some_judgments()),
        works in prop::collection::vec(a_work_of_any_pull(), 0..=TODOS.len()),
        (today, wait) in (2..NOW, 0..NOW),
    ) {
        let works: Vec<_> = works
            .into_iter()
            .map(|work| {
                let past = work.first_day().is_some_and(|day| day <= today);
                let linked = if past { work.linked.min(today) } else { work.linked };
                Work { linked, ..work }
            })
            .collect();
        let judgments: Vec<_> = judgments.into_iter().filter(|(day, _)| *day < today).collect();
        let mut log = opening(first, &TODOS[..works.len()]);
        log.extend(later(&judgments, &works).into_iter().flatten());
        log.retain(|event| event.header.at <= common::at(today, 12, 0));
        let now = level_on(today, &chain_of(&log));
        let mut log = opening(first, &TODOS[..works.len()]);
        log.extend(later(&judgments, &works).into_iter().flatten());
        let judged = log.iter().cloned().chain([judgment(GOAL, today, now)]).collect::<Vec<_>>();
        let day = (today + wait).min(NOW);
        let (before, after) = (plan_on(day, &chain_of(&log)), plan_on(day, &chain_of(&judged)));
        let near = |one: Option<f64>, two: Option<f64>| match (one, two) {
            (Some(one), Some(two)) => (one - two).abs() < 1e-9,
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        let levels = [&before, &after].map(|plan| plan.level(&located(GOAL)));
        prop_assert!(near(levels[0], levels[1]), "{levels:?}, judged {now}");
        for todo in &TODOS[..works.len()] {
            let prices = [&before, &after].map(|plan| plan.price(&located(todo)));
            prop_assert!(near(prices[0], prices[1]), "{todo}: {prices:?}, judged {now}");
        }
    }

    /// `work::link` is the step from a level to a share, then `linked`, then
    /// the check of the deadline, then the events, and it gives each refusal
    /// of these parts.
    #[test]
    fn a_link_is_its_step_then_linked_then_the_events(
        (first, second) in (0.0f64..0.99, 0.0f64..0.99),
        rise in prop_oneof![8 => a_share(), 1 => -1.0f64..=0.0],
        missed in prop::option::of(0.0f64..=1.1),
        function in prop::option::of(2..NOW),
        stated in prop::option::of((2..NOW, any::<bool>())),
        done in prop::option::weighted(0.1, 2..10u32),
        read_by_root in any::<bool>(),
        today in 10..NOW,
        todo in prop_oneof![14 => Just(TODOS[0]), 1 => Just(ROOT), 1 => Just("nobody")],
        goal in prop_oneof![
            10 => Just(GOAL),
            2 => Just(OTHER),
            1 => Just(ROOT),
            1 => Just(TODOS[0]),
            1 => Just("nobody"),
        ],
    ) {
        let mut log = two_goals((first, second), function.map_or(flat(0.0), falling));
        // A todo that the function of the group reads keeps its own function.
        if read_by_root {
            log.push(authored(ROOT, group(&[GOAL, OTHER, TODOS[0]], ALL_OF)));
        }
        if let Some((day, moving)) = stated {
            let other = Work { due: Some((day, 0.0)), ..Work::once(Done::Closes(0.5)) };
            let goals: &[&str] = if moving { &[OTHER] } else { &[] };
            let effects = other.effects(goals);
            let at = common::at(FIRST, 1, 0);
            log.push(mk_effects_revised(TODOS[0], at, "ada", effects, "").expect("valid"));
        }
        if let Some(day) = done {
            let at = common::at(day, 9, 0);
            log.push(mk_completed(TODOS[0], at, "ada", "").expect("valid"));
        }
        let to = (first + rise * (1.0 - first)).clamp(0.0, 1.0);
        let link = Link {
            goal: id(goal),
            done: a_level(to),
            missed: missed.map(|share| a_level((share * to).min(1.0))),
        };
        let when = common::at(today, 12, 0);
        let (written, parts) = reading_on(today, &chain_of(&log), |rows, stores| {
            let written = work::link(rows, stores, when, "ada", "", &id(todo), link.clone());
            let function = function.map(deadline);
            (written, composed(rows, stores, when, &id(todo), link.clone(), function))
        });
        prop_assert_eq!(written, parts);
    }

    /// The share of a link does not depend on the other links of its todo: a
    /// writer takes the shares of two goals from the same rows, writes both in
    /// one event, and each goal reads its level with the todo done.
    #[test]
    fn links_that_are_written_in_one_event_reach_their_levels(
        (first, second) in (0.0f64..0.99, 0.0f64..0.99),
        (one, two) in (0.001f64..=1.0, 0.001f64..=1.0),
        today in 2..NOW,
    ) {
        let goals = [(GOAL, first, one), (OTHER, second, two)];
        let todo = id(TODOS[0]);
        let mut log = two_goals((first, second), flat(0.0));
        let when = common::at(today, 12, 0);
        let levels: Vec<f64> = goals
            .iter()
            .map(|(_, from, rise)| from + (1.0 - from) * rise)
            .collect();
        let effects = reading_on(today, &chain_of(&log), |rows, stores| {
            let now = fpl::instant_of(when);
            let (_, effects) = work::open_todo(rows, now, &todo)?;
            let links = goals
                .iter()
                .zip(&levels)
                .map(|((goal, ..), level)| {
                    let link = Link { goal: id(goal), done: a_level(*level), missed: None };
                    work::checked_share(rows, stores, now, &todo, link)
                })
                .collect::<Result<_, _>>()?;
            work::linked(&todo, effects.clone(), None, links)
        });
        let effects = effects.map_err(|refused| TestCaseError::fail(refused.to_string()))?;
        log.push(mk_effects_revised(TODOS[0], when, "ada", effects, "").expect("valid"));
        log.push(mk_completed(TODOS[0], when, "ada", "").expect("valid"));
        let plan = plan_on(today, &chain_of(&log));
        for ((goal, ..), level) in goals.iter().zip(levels) {
            let read = plan.level(&located(goal)).expect("the goal counts");
            prop_assert!((read - level).abs() < 1e-9, "{goal}: {read} != {level}");
        }
    }

    /// The removal of the moves of some goals commutes with a link of another
    /// goal. Where the effects with all their moves refuse the link because a
    /// removed goal has no missed level, the two sides can differ.
    #[test]
    fn removing_goals_commutes_with_a_link_of_another_goal(
        effects in an_effects(),
        removed in some_goals(),
        share in a_share(),
        missed in prop::option::of(0.0f64..=1.0),
        stated in prop::option::of(1..NOW),
    ) {
        // No generator of effects moves `ledger`, so it is never removed.
        let link = Link {
            goal: id(GOAL),
            done: Share::new(share).expect("a share in (0, 1]"),
            missed: missed.map(a_level),
        };
        let todo = id("todo");
        let link_into = |effects| {
            work::linked(&todo, effects, stated.map(deadline), vec![link.clone()])
        };
        let linked_first = link_into(effects.clone()).map(|linked| linked.without_goals(&removed));
        let removed_first = link_into(effects.without_goals(&removed));
        match linked_first {
            Err(Refused::NoMissed { goal, .. }) if removed.contains(&goal) => {}
            linked_first => prop_assert_eq!(removed_first, linked_first),
        }
    }

    /// The effects without their moves of some goals move the other goals as
    /// before, and they keep their deadline.
    #[test]
    fn effects_without_goals_move_the_other_goals(
        effects in an_effects(),
        removed in some_goals(),
    ) {
        let without = effects.clone().without_goals(&removed);
        let kept: Vec<&TodoId> = effects
            .situations()
            .into_iter()
            .filter(|goal| !removed.contains(goal))
            .collect();
        prop_assert_eq!(without.situations(), kept);
        match (&effects, &without) {
            (Effects::Open { moves }, Effects::Open { moves: left }) => {
                prop_assert!(left.iter().all(|(goal, kept)| moves.get(goal) == Some(kept)));
            }
            (
                Effects::Due { deadline, moves },
                Effects::Due { deadline: kept, moves: left },
            ) => {
                prop_assert_eq!(deadline, kept);
                prop_assert!(left.iter().all(|(goal, kept)| moves.get(goal) == Some(kept)));
            }
            (Effects::Open { .. }, Effects::Due { .. })
            | (Effects::Due { .. }, Effects::Open { .. }) => {
                prop_assert!(false, "{effects:?} became {without:?}");
            }
        }
    }

    /// The effects without a deadline keep, for each goal, what the todo does
    /// for it once it is done. Effects that have no deadline do not change,
    /// so the edit twice is the edit once.
    #[test]
    fn effects_without_a_deadline_keep_what_the_todo_does_once_done(effects in an_effects()) {
        let without = effects.clone().without_deadline();
        prop_assert_eq!(without.situations(), effects.situations());
        prop_assert_eq!(&without.clone().without_deadline(), &without);
        match (effects, without) {
            (effects @ Effects::Open { .. }, without) => prop_assert_eq!(effects, without),
            (Effects::Due { moves, .. }, Effects::Open { moves: left }) => {
                for (goal, outcome) in moves {
                    prop_assert_eq!(left.get(&goal), Some(&outcome.done()));
                }
            }
            (Effects::Due { .. }, without @ Effects::Due { .. }) => {
                prop_assert!(false, "{without:?} has a deadline");
            }
        }
    }
}

/// The prices of the todos of two goals in one mean. Each goal has its
/// judged level and the level with its todo done.
fn prices(goals: [(f64, f64); 2], exponent: f64) -> (f64, f64) {
    let names = [("ledger", "alpha"), ("journal", "beta")];
    let mut log = vec![authored(ROOT, group(&["ledger", "journal"], exponent))];
    for ((goal, todo), (judged, done)) in names.into_iter().zip(goals) {
        log.push(authored(goal, flat(judged)));
        log.push(authored(todo, flat(0.0)));
        log.extend(Work::once(Done::from(judged, done.min(1.0))).writes(todo, &[goal]));
    }
    let plan = plan_of(&chain_of(&log));
    let price = |todo: &str| plan.price(&located(todo)).expect("an open action");
    (price("alpha"), price("beta"))
}

/// The todo that takes a goal from 0.10 to 0.90 comes before the todo that
/// takes a goal from 0.95 to 1.00.
#[test]
fn the_work_on_a_goal_far_from_done_comes_first() {
    let (far, near) = prices([(0.10, 0.90), (0.95, 1.00)], ALL_OF);
    assert!(far < near, "{far} is not below {near}");
}

/// A goal judged 0.5 whose todo then takes it to 0.8 reads 0.5 after a new
/// judgment at 0.5, and a todo that is settled has no price.
#[test]
fn a_judgment_at_the_same_level_is_a_judgment() {
    let done = Work {
        fate: Fate::Completed(5),
        ..Work::once(Done::from(0.5, 0.8))
    };
    assert!(close(level_of(0.5, &[], &[done]), 0.8));
    assert!(close(level_of(0.5, &[(9, 0.5)], &[done]), 0.5));

    // Two replicas judge the goal, before and after the completion.
    let judged = |day| vec![judgment(GOAL, day, 0.5)];
    let lists = vec![judged(3), judged(9), done.writes(TODOS[0], &[GOAL])];
    assert!(close(level(&apart(&opening(0.5, &TODOS[..1]), lists)), 0.5));

    let mut log = opening(0.5, &TODOS[..1]);
    log.extend(done.writes(TODOS[0], &[GOAL]));
    assert_eq!(plan_of(&chain_of(&log)).price(&located(TODOS[0])), None);
}

/// A goal judged 0.60 falls to 0.10 when a deadline passes. A todo that is
/// linked afterwards takes it to the level that its link says, and a todo that
/// was linked before closes its share of the shortfall that the miss left.
#[test]
fn a_goal_is_repaired_from_its_missed_level() {
    let late = Work {
        due: Some((5, 0.10)),
        ..Work::once(Done::Closes(1.0))
    };
    let log = log_with(&(0.60, vec![], vec![late]), Work::once(Done::Closes(1.0)));
    assert!(close(level(&chain_of(&log)), 0.10));
    let repaired = |day, to| {
        let mut log = link_on(day, &log, TODOS[1], to, None).expect("links");
        log.push(mk_completed(TODOS[1], common::at(9, 9, 0), "ada", "").expect("valid"));
        level(&chain_of(&log))
    };
    assert!(close(repaired(7, 0.80), 0.80));
    let read = repaired(2, 0.65);
    assert!(close(read, 0.2125), "{read}");
}

/// The log of a goal judged 0.50 and three todos, after each step of `steps`.
/// Each step is on a day of its own, from the day 2.
fn story(steps: &[Step]) -> Vec<Event> {
    let mut log = opening(0.50, &TODOS[..3]);
    for (day, step) in (2..).zip(steps) {
        match *step {
            Step::Link(todo, to) => {
                log = link_on(day, &log, TODOS[todo], to, None).expect("links");
            }
            Step::Done(todo) => {
                let at = common::at(day, 9, 0);
                log.push(mk_completed(TODOS[todo], at, "ada", "").expect("valid"));
            }
            Step::Judged(level) => log.push(judgment(GOAL, day, level)),
            Step::Again(todo) => {
                let effects = reading_on(day, &chain_of(&log), |rows, _| {
                    let row = rows.iter().find(|row| row.key == id(TODOS[todo]));
                    row.expect("a row").reading.effects[0].clone()
                });
                let at = common::at(day, 9, 0);
                log.push(mk_effects_revised(TODOS[todo], at, "ada", effects, "").expect("valid"));
            }
        }
    }
    log
}

/// One write of a [`story`], with the number of its todo.
#[derive(Debug, Clone, Copy)]
enum Step {
    /// A link that says the level of the goal with the todo done.
    Link(usize, f64),
    Done(usize),
    Judged(f64),
    /// The effects of the todo again, as they are.
    Again(usize),
}

/// A goal judged 0.50 reads 0.80 with its first todo done. A link that is
/// written then and says 0.90 takes the goal to 0.90.
#[test]
fn a_link_says_a_level_against_the_level_at_its_write() {
    use Step::{Done, Link};
    let log = story(&[Link(0, 0.80), Done(0), Link(1, 0.90), Done(1)]);
    assert!(close(level(&chain_of(&log)), 0.90));
}

/// A link keeps its share when a person confirms the level that the goal
/// has, and when the effects of its todo are written again.
#[test]
fn a_link_keeps_its_gain_when_something_else_is_written() {
    use Step::{Again, Done, Judged, Link};
    let confirmed = [Link(0, 0.70), Link(1, 0.80), Done(1), Judged(0.80), Done(0)];
    assert!(close(level(&chain_of(&story(&confirmed))), 0.88));
    let again = [Link(0, 0.80), Link(1, 0.85), Done(1), Again(0), Done(0)];
    assert!(close(level(&chain_of(&story(&again))), 0.94));
}
