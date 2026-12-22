//! The composition of a goal's own reading with the work of the todos that
//! link to it, over the writes of a store (SPEC §7.6, laws 244 to 248).
//!
//! A history has the goal `ledger`, which its judgments write, and up to four
//! todos that link to the goal. The group `root` names the goal alone, so the
//! reading of the group is the level of the goal. Every event and every
//! deadline is before the instant of the reading, so the level is the same on
//! each day that the plan reads.

use crate::common::{self, cases::cases, chain_of, terms::TODOS};
use prodrome::dag::Dag;
use prodrome::event::{
    mk_cancelled, mk_completed, mk_effects_revised, mk_outcome, mk_sealed, mk_spec_revised,
    seal_hash, Bound, Effects, Hash, Level, Likelihood, Move, TodoEvent, TodoId,
};
use prodrome::fpl::{self, mk_flat, Prodrome, Stores};
use prodrome::group::{Edge, Group, Referent, ALL_OF};
use prodrome::groups::{Located, Moves, Plan};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo as Payload};
use prodrome::registers::Node;
use prodrome::term::Term;
use prodrome::view::{entries, stores_with};
use proptest::prelude::*;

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

/// Whether a todo raises a goal to its done level, or holds it at or below.
#[derive(Debug, Clone, Copy)]
enum Pull {
    Gain,
    Cost,
}

/// The work of one todo: the level of the goal with the todo done, and the
/// deadline with the level once it is missed. A deadline is at the hour 18.
#[derive(Debug, Clone, Copy)]
struct Work {
    pull: Pull,
    done: f64,
    due: Option<(u32, f64)>,
    fate: Fate,
}

impl Work {
    fn once(done: f64) -> Work {
        Work {
            pull: Pull::Gain,
            done,
            due: None,
            fate: Fate::Open,
        }
    }

    /// The effects that do this work on each of `goals`.
    fn effects(&self, goals: &[&str]) -> Effects {
        let level = |level| Level::new(level).expect("a level in [0, 1]");
        let done = level(self.done);
        let done = Move {
            bound: match self.pull {
                Pull::Gain => Bound::AtLeast { level: done },
                Pull::Cost => Bound::AtMost { level: done },
            },
            likelihood: Likelihood::CERTAIN,
        };
        match self.due {
            None => Effects::Open {
                moves: goals.iter().map(|goal| (id(goal), done)).collect(),
            },
            Some((day, missed)) => {
                let outcome = mk_outcome(done, level(missed)).expect("not above the done level");
                Effects::Due {
                    deadline: deadline(day),
                    moves: goals.iter().map(|goal| (id(goal), outcome)).collect(),
                }
            }
        }
    }

    /// The write of the effects of `todo`, and the write that settles it.
    fn writes(&self, todo: &str, goals: &[&str]) -> Vec<Event> {
        let linked = common::at(FIRST, 1, 0);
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

fn a_work() -> impl Strategy<Value = Work> {
    let day = 2..NOW;
    let fate = prop_oneof![
        Just(Fate::Open),
        day.clone().prop_map(Fate::Completed),
        day.clone().prop_map(Fate::Cancelled),
    ];
    (0.0f64..=1.0, prop::option::of((day, 0.0f64..=1.0)), fate).prop_map(|(done, due, fate)| Work {
        pull: Pull::Gain,
        done,
        due: due.map(|(day, share)| (day, share * done)),
        fate,
    })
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
    let (when, policy) = (common::at(day, 12, 0), Untrusted::none());
    let library = fpl::Library::new();
    let rows = entries(nodes, &library, when, &policy).expect("folds");
    let stores = stores_with(nodes, &library, when, &policy, &Stores::new()).expect("reads");
    let now = fpl::instant_of(when);
    Plan::read_with(&rows, &located(ROOT), now, &Moves::of(&rows), &stores).expect("builds")
}

/// The level of the goal in the store that holds `nodes`. The mean of a group
/// reads each member at 0.001 or above.
fn level(nodes: &[Node<Event>]) -> f64 {
    plan_of(nodes)
        .reading(&located(ROOT))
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

/// Whether two levels of a goal are equal, up to the rounding of the mean.
fn close(read: f64, level: f64) -> bool {
    (read - level.max(0.001)).abs() < 1e-9
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 244: a todo that was completed since the judgment takes the goal
    /// to its done level, a todo whose deadline passed undone since takes it
    /// to its missed level, also where the todo is closed afterwards, and an
    /// open or a cancelled todo changes nothing.
    #[test]
    fn law_244_a_goal_reads_the_work_finished_or_missed_since_its_judgment(
        b in 0.0f64..0.99,
        share in 0.0f64..=1.0,
        missed in 0.0f64..=1.0,
        due in 3u32..NOW,
        closed in prop::option::of((any::<bool>(), 1u32..5)),
        others in prop::collection::vec((0.0f64..=1.0, prop::option::of(2..NOW)), 0..=3),
    ) {
        let others: Vec<Work> = others
            .into_iter()
            .map(|(done, cancelled)| Work {
                fate: cancelled.map_or(Fate::Open, Fate::Cancelled),
                ..Work::once(done)
            })
            .collect();
        let of = |work: Work| {
            let mut works = others.clone();
            works.push(work);
            level_of(b, &[], &works)
        };
        let done = b + (1.0 - b) * share;
        let finished = Work { fate: Fate::Completed(due), ..Work::once(done) };
        prop_assert!(close(of(finished), done));
        // The deadline is at a later hour of the day of the completion.
        let in_time = Work { due: Some((due, done * missed)), ..finished };
        prop_assert!(close(of(in_time), done));

        let fate = match closed {
            Some((completed, late)) if due + late < NOW => {
                if completed { Fate::Completed(due + late) } else { Fate::Cancelled(due + late) }
            }
            Some(_) | None => Fate::Open,
        };
        let missed = b * missed;
        let late = Work { pull: Pull::Gain, done, due: Some((due, missed)), fate };
        prop_assert!(close(of(late), missed));

        let cancelled = Work { fate: Fate::Cancelled(due), ..late };
        prop_assert!(close(of(cancelled), b));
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
            .filter(|work| {
                let settled = match work.fate {
                    Fate::Open => FIRST,
                    Fate::Completed(day) | Fate::Cancelled(day) => day,
                };
                settled.max(work.due.map_or(FIRST, |(day, _)| day)) < NOW - 1
            })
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
        (low, high) in (0.001f64..=1.0, 0.001f64..=1.0),
        share in 0.0f64..=1.0,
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
        works in prop::collection::vec(
            (a_work(), prop::sample::select(vec![Pull::Gain, Pull::Cost]))
                .prop_map(|(work, pull)| Work { pull, ..work }),
            1..=TODOS.len(),
        ),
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
}

/// The prices of the todos of two goals in one mean. Each goal has its
/// judged level and the level with its todo done.
fn prices(goals: [(f64, f64); 2], exponent: f64) -> (f64, f64) {
    let names = [("ledger", "alpha"), ("journal", "beta")];
    let mut log = vec![authored(ROOT, group(&["ledger", "journal"], exponent))];
    for ((goal, todo), (judged, done)) in names.into_iter().zip(goals) {
        log.push(authored(goal, flat(judged)));
        log.push(authored(todo, flat(0.0)));
        log.extend(Work::once(done.min(1.0)).writes(todo, &[goal]));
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
        ..Work::once(0.8)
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
