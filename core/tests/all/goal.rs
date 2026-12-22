//! A goal is a pair (SPEC §7.6, laws 244 to 246): its own reading, a term,
//! and the work linked to it, a list of edges.
//!
//! The own readings are random open terms over the todos `TODOS`, which are
//! also the members that the goal can hold. Two kinds of term state an own
//! reading and are left out. `Absent` is the own reading of a goal that has
//! none. A term that is a group states both halves of the pair.

use std::collections::BTreeMap;

use crate::common::cases::cases;
use crate::common::terms::{an_open_term, hours, moment, ok, TODOS};
use crate::common::{self, chain_of, sealed_chain};
use prodrome::dag::Dag;
use prodrome::event::{
    mk_sealed, mk_spec_revised, seal_hash, Bound, Effects, Level, Likelihood, Move, TodoEvent,
    TodoId,
};
use prodrome::fpl::{
    instant_of, least_of, link_term, mk_absent, mk_flat, mk_mean, mk_offset, mk_ref, Env, Instant,
    Library, Links, Prodrome, Standing, Stores,
};
use prodrome::goal::{levels, revised, spec_of};
use prodrome::group::{Edge, Group, Referent, ALL_OF};
use prodrome::groups::{in_force, Located, Moves, Plan};
use prodrome::literal::Datetime;
use prodrome::plan::horizon;
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo};
use prodrome::registers::Node;
use prodrome::term::{Member, Term};
use prodrome::view::{entries, stores_with, Entry};
use proptest::prelude::*;
use proptest::test_runner::TestRunner;

type Event = TodoEvent<Todo>;

const GOAL: &str = "goal";

fn id(todo: &str) -> TodoId {
    TodoId::new(todo).expect("a valid id")
}

fn here(todo: &str) -> Referent {
    Referent::Here(id(todo))
}

/// The instant of the write number `n`.
fn write_at(n: u32) -> Datetime {
    common::at(2, 12, n)
}

/// The instant at which the tests read a store: after each write.
fn now() -> Datetime {
    common::at(9, 12, 0)
}

/// An own reading. The spec of the todo is one term, so an own reading whose
/// piece in force is a group is not told apart from a group.
fn an_own() -> impl Strategy<Value = Term> {
    an_open_term().prop_filter("states one half of a goal", |own| {
        let writes = [write_at(0), now()].map(|at| in_force(own, instant_of(at)));
        *own != mk_absent()
            && writes
                .iter()
                .all(|piece| **piece != mk_absent() && Group::of_term(piece).is_none())
            && writes[0] == writes[1]
    })
}

/// Edges to distinct todos of `TODOS`, at least `least` of them.
fn some_edges(least: usize) -> impl Strategy<Value = Vec<Edge>> {
    let edge = (0.25f64..4.0, 0.0f64..=1.0);
    prop::sample::subsequence(TODOS.to_vec(), least..=TODOS.len()).prop_flat_map(move |todos| {
        let count = todos.len();
        (Just(todos), prop::collection::vec(edge.clone(), count)).prop_map(|(todos, numbers)| {
            todos
                .into_iter()
                .zip(numbers)
                .map(|(todo, (weight, offset))| Edge {
                    member: here(todo),
                    weight,
                    offset,
                })
                .collect()
        })
    })
}

fn an_exponent() -> impl Strategy<Value = f64> {
    prop::sample::select(vec![ALL_OF, -2.0, -1.0, 0.0])
}

fn written(todo: &str, spec: Term) -> Event {
    let at = common::at(1, 12, 0);
    mk_authored(
        todo,
        at,
        "ada",
        "todo",
        at,
        "body",
        Some(spec),
        vec![],
        "",
        "",
        "",
        None,
        vec![],
        vec![],
        "",
    )
    .expect("a valid event")
}

/// The log of a store that holds the goal with the spec `spec`, and each todo
/// of `TODOS` at its level of `levels`.
fn log_of(spec: Term, levels: [f64; 4]) -> Vec<Event> {
    let mut log = vec![written(GOAL, spec)];
    log.extend(
        TODOS
            .iter()
            .zip(levels)
            .map(|(todo, level)| written(todo, ok(mk_flat(level)))),
    );
    log
}

/// The rows and the stores of the legacy chain `nodes`, read at `at`.
fn read(nodes: &[Node<Event>], at: Datetime) -> (Vec<Entry<Event>>, Stores) {
    let (library, policy) = (Library::new(), Untrusted::none());
    let rows = entries(nodes, &library, at, &policy).expect("folds");
    let stores = stores_with(nodes, &library, at, &policy, &Stores::new()).expect("reads");
    (rows, stores)
}

fn goal_of(rows: &[Entry<Event>]) -> &Entry<Event> {
    rows.iter()
        .find(|entry| entry.key == id(GOAL))
        .expect("the store holds the goal")
}

/// The own reading and the members that the spec `spec` states.
fn halves(spec: &Term) -> (Term, Vec<Referent>) {
    match Group::of_term(spec) {
        Some(group) => (
            group.own().clone(),
            group.edges().iter().map(|e| e.member.clone()).collect(),
        ),
        None => (spec.clone(), Vec::new()),
    }
}

/// `term` read at `at` against `stores`.
fn reads(term: &Term, stores: &Stores, at: Instant) -> Standing<Option<f64>> {
    link_term(term, &Prodrome::Legacy, stores).fulfillment(at, &Env::default())
}

/// `goal` is what a `Mean` of the one member `own` reads: a `Mean` counts no
/// value below 0.001, and it reads `∅` where its one member reads `∅`.
fn is_the_reading_of(
    goal: &Standing<Option<f64>>,
    own: &Standing<Option<f64>>,
) -> Result<(), TestCaseError> {
    match (goal, own) {
        (Standing::Term(Some(goal)), Standing::Term(Some(own))) => {
            prop_assert!((goal - own.max(0.001)).abs() <= 1e-9, "{goal} {own}");
        }
        (Standing::Term(None), Standing::Term(None))
        | (Standing::OnLoop, Standing::OnLoop)
        | (Standing::Unknown(_), Standing::Unknown(_)) => {}
        (goal, own) => prop_assert!(false, "{goal:?} {own:?}"),
    }
    Ok(())
}

/// The effects of a todo that moves the goal to `level`.
fn raising(level: f64) -> Effects {
    let mv = Move {
        bound: Bound::AtLeast {
            level: Level::new(level).expect("a level"),
        },
        likelihood: Likelihood::new(1.0).expect("a likelihood"),
    };
    Effects::Open {
        moves: BTreeMap::from([(id(GOAL), mv)]),
    }
}

/// One write to a goal.
#[derive(Debug, Clone)]
enum Write {
    /// The goal gets this own reading.
    Own(Term),
    /// The todo of this index in `TODOS` is linked to the goal.
    Link(usize),
    /// The todo of this index leaves the goal, where the goal holds it.
    Drop(usize),
}

fn a_write() -> impl Strategy<Value = Write> {
    prop_oneof![
        an_own().prop_map(Write::Own),
        (0..TODOS.len()).prop_map(Write::Link),
        (0..TODOS.len()).prop_map(Write::Drop),
    ]
}

/// The events of `write` in the store of `log`, where each writer reads the
/// store first.
fn events_of(log: &[Event], write: &Write, at: Datetime) -> Vec<Event> {
    let (rows, stores) = read(&chain_of(log), at);
    let goal = goal_of(&rows);
    match write {
        Write::Own(own) => vec![revised(goal, own.clone(), at, "ada", "").expect("a revision")],
        Write::Link(member) => prodrome::link::write(
            &rows,
            &stores,
            at,
            "ada",
            "",
            id(TODOS[*member]),
            raising(1.0),
        )
        .expect("a link"),
        Write::Drop(member) => {
            let member = here(TODOS[*member]);
            let group = Group::of_term(&spec_of(goal, instant_of(at)).expect("a spec"));
            group
                .filter(|group| group.edges().iter().any(|edge| edge.member == member))
                .map(|group| {
                    let left = group.without(&[member]).expect("the goal keeps its own");
                    mk_spec_revised(GOAL, at, "ada", left.term().clone(), "").expect("valid")
                })
                .into_iter()
                .collect()
        }
    }
}

/// The first own reading of the goal, the levels of `TODOS`, and the writes.
type Script = (Term, [f64; 4], Vec<Write>);

fn a_script_of_writes() -> impl Strategy<Value = Script> {
    (
        an_own(),
        prop::array::uniform4(0.0f64..=1.0),
        prop::collection::vec(a_write(), 0..10),
    )
}

/// Law 245 for one sequence of writes, each made by a writer that read the
/// writes before it.
fn keeps_the_halves((first, levels, writes): &Script) -> Result<(), TestCaseError> {
    let mut own = first.clone();
    let mut members: Vec<Referent> = Vec::new();
    let mut log = log_of(first.clone(), *levels);
    for (n, write) in (0..).zip(writes) {
        log.extend(events_of(&log, write, write_at(n)));
        match write {
            Write::Own(set) => own = set.clone(),
            Write::Link(member) if members.contains(&here(TODOS[*member])) => {}
            Write::Link(member) => members.push(here(TODOS[*member])),
            Write::Drop(member) => members.retain(|held| *held != here(TODOS[*member])),
        }
    }
    let (rows, _) = read(&chain_of(&log), now());
    let spec = spec_of(goal_of(&rows), instant_of(now())).expect("a spec");
    prop_assert_eq!(halves(&spec), (own, members));
    Ok(())
}

/// The first own reading of the goal, the own reading that one writer sets,
/// the levels of `TODOS`, and the todo that the other writer links.
type Fork = (Term, Term, [f64; 4], usize);

fn a_fork() -> impl Strategy<Value = Fork> {
    (
        an_own(),
        an_own(),
        prop::array::uniform4(0.0f64..=1.0),
        0..TODOS.len(),
    )
}

/// Law 245 for two writers that read the same store and do not see each other.
fn joins_the_halves((first, second, levels, member): &Fork) -> Result<(), TestCaseError> {
    let log = log_of(first.clone(), *levels);
    let mut objects = sealed_chain(&log);
    let tip = objects.last().map(|(name, _)| *name);
    for write in [Write::Own(second.clone()), Write::Link(*member)] {
        for event in events_of(&log, &write, write_at(0)) {
            let sealed = mk_sealed(tip, event);
            objects.push((seal_hash(&sealed), sealed));
        }
    }
    let dag: Dag<Event> = objects.into_iter().collect();
    let (rows, _) = read(&dag.nodes().expect("a fork"), now());
    let spec = spec_of(goal_of(&rows), instant_of(now())).expect("a spec");
    let (own, members) = halves(&spec);
    prop_assert_eq!(members, vec![here(TODOS[*member])]);
    // The names of the objects decide the order of the two candidates.
    let both = [[first, second], [second, first]];
    prop_assert!(both
        .into_iter()
        .any(|both| ok(least_of(both.into_iter().cloned().collect())) == own));
    Ok(())
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 244: a goal that gets links and loses them has the own reading that
    /// it had, and reads as that term at each instant.
    #[test]
    fn law_244_a_goal_that_loses_its_links_reads_as_its_own_reading(
        own in an_own(),
        exponent in an_exponent(),
        edges in some_edges(1),
        levels in prop::array::uniform4(0.0f64..=1.0),
        at in prop::collection::vec(hours(), 1..6),
    ) {
        let goal = Group::of_own(exponent, own.clone()).expect("a goal");
        let members: Vec<Referent> = edges.iter().map(|edge| edge.member.clone()).collect();
        let linked = goal.with(edges.clone()).expect("links");
        prop_assert_eq!(linked.own(), &own);
        prop_assert_eq!(linked.edges(), &edges[..]);
        let left = linked.without(&members).expect("drops");
        prop_assert_eq!(&left, &goal);
        prop_assert_eq!(Group::of_term(left.term()), Some(goal));

        let (_, stores) = read(&chain_of(&log_of(own.clone(), levels)), now());
        for at in at.into_iter().map(moment) {
            is_the_reading_of(&reads(left.term(), &stores, at), &reads(&own, &stores, at))?;
        }
    }

    /// Law 245: to set the own reading and to link work commute, and each one
    /// leaves the other half as it is.
    #[test]
    fn law_245_setting_the_own_reading_and_linking_commute(
        (first, second) in (an_own(), an_own()),
        exponent in an_exponent(),
        edges in some_edges(1),
        more in some_edges(0),
    ) {
        let goal = Group::of_own(exponent, first).expect("a goal").with(edges).expect("links");
        let own_then_link = goal.with_own(second.clone()).and_then(|g| g.with(more.clone()));
        let link_then_own = goal.with(more).and_then(|g| g.with_own(second.clone()));
        let (left, right) = (own_then_link.expect("a goal"), link_then_own.expect("a goal"));
        prop_assert_eq!(&left, &right);
        prop_assert_eq!(left.own(), &second);
        prop_assert_eq!(Group::of_term(left.term()), Some(left));
    }

    /// Law 245: a term that is a group states both halves, so it becomes the
    /// whole spec of the goal, and no group stands inside a group.
    #[test]
    fn law_245_a_term_that_is_a_group_states_both_halves(
        (first, second) in (an_own(), an_own()),
        exponent in an_exponent(),
        (edges, more) in (some_edges(1), some_edges(0)),
    ) {
        let goal = Group::of_own(ALL_OF, first).and_then(|g| g.with(edges)).expect("a goal");
        let stated = Group::of_own(exponent, second).and_then(|g| g.with(more)).expect("a goal");
        let mut log = log_of(goal.term().clone(), [0.5; 4]);
        let (rows, _) = read(&chain_of(&log), write_at(0));
        let whole = stated.term().clone();
        log.push(revised(goal_of(&rows), whole, write_at(0), "ada", "").expect("a revision"));
        let (rows, _) = read(&chain_of(&log), now());
        let spec = spec_of(goal_of(&rows), instant_of(now())).expect("a spec");
        prop_assert_eq!(&spec, stated.term());
    }

    /// Law 246: a goal whose own reading is a constant is stored as one `Flat`
    /// row beside one nested `Mean` of its links, and that term is read back
    /// as the goal.
    #[test]
    fn law_246_a_constant_own_reading_is_the_flat_row_of_the_group(
        judged in 0.0f64..=1.0,
        exponent in an_exponent(),
        edges in some_edges(1),
    ) {
        let row = |weight, term| Member { weight, term };
        let links = edges
            .iter()
            .map(|edge| {
                let member = ok(mk_ref(edge.member.todo().as_str().to_owned()));
                match edge.offset {
                    0.0 => row(edge.weight, member),
                    offset => row(edge.weight, ok(mk_offset(offset, member))),
                }
            })
            .collect();
        let stored = ok(mk_mean(
            vec![row(1.0, ok(mk_flat(judged))), row(1.0, ok(mk_mean(links, exponent)))],
            exponent,
        ));
        let goal = Group::of_own(exponent, ok(mk_flat(judged))).and_then(|g| g.with(edges));
        let goal = goal.expect("a goal");
        prop_assert_eq!(goal.term(), &stored);
        prop_assert_eq!(Group::of_term(&stored), Some(goal));
    }

    /// Law 246: the plan reads a goal between the least and the greatest of
    /// what it reads for the constants that the own reading has at the
    /// instants of the horizon. So an own reading that has one level at each
    /// of them is read as the `Flat` of that level.
    #[test]
    fn law_246_the_plan_reads_the_own_reading_as_its_level_at_each_day(
        own in an_own(),
        exponent in an_exponent(),
        edges in some_edges(1),
        members in prop::array::uniform4(0.0f64..=1.0),
    ) {
        let now = instant_of(now());
        let reading = |own: Term| {
            let goal = Group::new(exponent, edges.clone())
                .and_then(|goal| goal.with_own(own))
                .expect("a goal");
            let nodes = chain_of(&log_of(goal.term().clone(), members));
            let (rows, stores) = read(&nodes, common::at(9, 12, 0));
            let plan = Plan::read_unpriced(&rows, now, &Moves::of(&rows), &stores).expect("a plan");
            let goal: Located = (Prodrome::Legacy, id(GOAL));
            plan.reading(&goal).expect("the links are counted")
        };
        let (_, stores) = read(&chain_of(&log_of(own.clone(), members)), common::at(9, 12, 0));
        let level = levels(&mut Links::new(&stores), &own, &Prodrome::Legacy);
        let constant: Vec<f64> = horizon(now)
            .into_iter()
            .map(|day| reading(level(day).map_or_else(mk_absent, |level| ok(mk_flat(level)))))
            .collect();
        let least = constant.iter().copied().fold(f64::INFINITY, f64::min);
        let greatest = constant.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let read = reading(own);
        prop_assert!(least - 1e-9 <= read && read <= greatest + 1e-9, "{least} {read} {greatest}");
    }

    /// Law 245 over the events of a store: after any sequence of writes, the
    /// own reading of the goal is the last one that a writer set, and its
    /// members are those that the links and the drops alone leave.
    #[test]
    fn law_245_each_half_of_a_goal_depends_only_on_its_own_writes(
        script in a_script_of_writes(),
    ) {
        keeps_the_halves(&script)?;
    }

    /// Law 245 where the two writers do not see each other: the todo is in
    /// conflict, and the next write keeps the link of the one writer and the
    /// `Least` of the two own readings.
    #[test]
    fn law_245_two_writers_at_once_lose_neither_half(fork in a_fork()) {
        joins_the_halves(&fork)?;
    }
}

/// Law 245 over 20,000 scripts, run once before a change to a writer of goals
/// is ready: `cargo test -p prodrome-core --test all goal:: -- --ignored`.
#[test]
#[ignore = "run once before a change to a writer of goals is ready"]
fn a_long_run_of_writes_to_a_goal() {
    let mut runner = TestRunner::new(cases(20_000));
    if let Err(failure) = runner.run(&a_script_of_writes(), |script| keeps_the_halves(&script)) {
        panic!("{failure}");
    }
}

/// Law 245 over 20,000 forks, run once before a change to a writer of goals is
/// ready: `cargo test -p prodrome-core --test all goal:: -- --ignored`.
#[test]
#[ignore = "run once before a change to a writer of goals is ready"]
fn a_long_run_of_forks_of_a_goal() {
    let mut runner = TestRunner::new(cases(20_000));
    if let Err(failure) = runner.run(&a_fork(), |fork| joins_the_halves(&fork)) {
        panic!("{failure}");
    }
}
