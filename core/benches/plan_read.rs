//! The time of `Plan::read_with` over a store of open todos that hold down
//! eight goals. Run it in a release build:
//!
//! ```console
//! $ cargo bench -p prodrome-core --bench plan_read
//! ```
//!
//! The store is generated: eight goals under one group, and `n` open todos.
//! Todo `i` leaves a part of the goal `i mod 8`, and every third todo also
//! leaves a part of the next goal. The bench prints the best of five reads for
//! each `n`.

use std::time::{Duration, Instant};

use prodrome::event::{mk_cost_revised, mk_sealed, seal_hash, Hash, Left, TodoEvent, TodoId};
use prodrome::fpl::{self, mk_flat, Prodrome, Stores};
use prodrome::group::{Edge, Group, Referent, ALL_OF};
use prodrome::groups::{Groups, Plan, Root};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo};
use prodrome::term::Term;
use prodrome::view::{entries, stores_with};

type Event = TodoEvent<Todo>;

const GOALS: usize = 8;
const OPEN_TODOS: [usize; 3] = [150, 600, 1000];
const READS: usize = 5;

fn id(text: &str) -> TodoId {
    TodoId::new(text).expect("a valid id")
}

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 12, 30, 15, 0).expect("a real instant")
}

fn written(todo: &str, spec: Term) -> Event {
    mk_authored(
        todo,
        at(1),
        "ada",
        "todo",
        at(1),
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
    .expect("valid")
}

/// The costs of the todo `i`.
fn costs_of(i: usize) -> Vec<Event> {
    let cost = |s: usize, left: f64| {
        let (todo, goal) = (format!("a{i}"), id(&format!("s{}", s % GOALS)));
        let left = Left::new(left).expect("a number in (0, 1]");
        mk_cost_revised(&todo, at(2), "ada", goal, left, "").expect("valid")
    };
    let next = (i % 3 == 0).then(|| cost(i + 1, 0.95));
    std::iter::once(cost(i, 0.9)).chain(next).collect()
}

/// The log of a store with `todos` open todos: the goals, the group that
/// names them, and the todos.
fn log(todos: usize) -> Vec<Event> {
    let mut log: Vec<Event> = (0..GOALS)
        .map(|s| {
            let level = 0.2 + 0.1 * s as f64;
            written(&format!("s{s}"), mk_flat(level).expect("valid"))
        })
        .collect();
    let edges = (0..GOALS)
        .map(|s| Edge {
            member: Referent::Here(id(&format!("s{s}"))),
            weight: 1.0,
            offset: 0.0,
        })
        .collect();
    let group = Group::new(ALL_OF, edges).expect("valid");
    log.push(written("root", group.term().clone()));
    for i in 0..todos {
        let todo = format!("a{i}");
        log.push(written(&todo, mk_flat(0.5).expect("valid")));
        log.extend(costs_of(i));
    }
    log
}

/// The log as the chain of a single writer.
fn chain_of(log: &[Event]) -> Vec<prodrome::registers::Node<Event>> {
    let mut prev: Option<Hash> = None;
    let mut objects = Vec::with_capacity(log.len());
    for event in log {
        let envelope = mk_sealed(prev, event.clone());
        let name = seal_hash(&envelope);
        prev = Some(name);
        objects.push((name, envelope));
    }
    objects
        .into_iter()
        .collect::<prodrome::dag::Dag<Event>>()
        .nodes()
        .expect("a chain")
}

/// The time of one read of the plan of the log.
fn time_of(log: &[Event]) -> Duration {
    let nodes = chain_of(log);
    let (when, policy) = (at(9), Untrusted::none());
    let library = fpl::Library::new();
    let rows = entries(&nodes, &library, when, &policy).expect("folds");
    let stores = stores_with(&nodes, &library, when, &policy, &Stores::new()).expect("reads");
    let now = fpl::instant_of(when);
    let Root::One(root) = Groups::read(&rows, now, &stores).root(&Prodrome::Legacy) else {
        panic!("the store has one root");
    };
    let started = Instant::now();
    let plan =
        Plan::read_with(&rows, &(Prodrome::Legacy, root), now, &stores).expect("the plan builds");
    let elapsed = started.elapsed();
    assert!(plan.price(&(Prodrome::Legacy, id("a0"))).is_some());
    elapsed
}

fn main() {
    for todos in OPEN_TODOS {
        let log = log(todos);
        let best = (0..READS).map(|_| time_of(&log)).min().expect("one read");
        println!("{todos:>5} open todos on {GOALS} goals: {best:?}");
    }
}
