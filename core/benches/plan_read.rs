//! The time of `Plan::read_with` over a store of open actions that move
//! eight situations. Run it in a release build:
//!
//! ```console
//! $ cargo bench -p prodrome-core --bench plan_read
//! ```
//!
//! The store is generated: eight situations under one group, and `n` open
//! actions. Action `i` raises the situation `i mod 8` with the likelihood 1,
//! and every third action also raises the next situation with the likelihood
//! 0.5. Every fifth action lowers a situation instead. The bench prints the
//! best of five reads for each `n`.

use std::time::{Duration, Instant};

use prodrome::event::{
    mk_effects_revised, mk_sealed, seal_hash, Bound, Effects, Hash, Level, Likelihood, Move,
    TodoEvent, TodoId,
};
use prodrome::fpl::{self, mk_flat, Prodrome, Stores};
use prodrome::group::{Edge, Group, Referent, ALL_OF};
use prodrome::groups::{Groups, Moves, Plan, Root};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo};
use prodrome::term::Term;
use prodrome::view::{entries, stores_with};

type Event = TodoEvent<Todo>;

const SITUATIONS: usize = 8;
const OPEN_ACTIONS: [usize; 3] = [150, 600, 1000];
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

fn move_of(bound: Bound, likelihood: f64) -> Move {
    Move {
        bound,
        likelihood: Likelihood::new(likelihood).expect("a likelihood in (0, 1]"),
    }
}

/// The effects of the action `i`.
fn effects_of(i: usize) -> Effects {
    let level = Level::new(1.0).expect("a level");
    let low = Level::new(0.3).expect("a level");
    let first = (id(&format!("s{}", i % SITUATIONS)), {
        let bound = if i % 5 == 4 {
            Bound::AtMost { level: low }
        } else {
            Bound::AtLeast { level }
        };
        move_of(bound, 1.0)
    });
    let mut moves = vec![first];
    if i % 3 == 0 {
        let next = id(&format!("s{}", (i + 1) % SITUATIONS));
        moves.push((next, move_of(Bound::AtLeast { level }, 0.5)));
    }
    Effects::Open {
        moves: moves.into_iter().collect(),
    }
}

/// The log of a store with `actions` open actions: the situations, the group
/// that names them, and the actions.
fn log(actions: usize) -> Vec<Event> {
    let mut log: Vec<Event> = (0..SITUATIONS)
        .map(|s| {
            let level = 0.2 + 0.1 * s as f64;
            written(&format!("s{s}"), mk_flat(level).expect("valid"))
        })
        .collect();
    let edges = (0..SITUATIONS)
        .map(|s| Edge {
            member: Referent::Here(id(&format!("s{s}"))),
            weight: 1.0,
            offset: 0.0,
        })
        .collect();
    let group = Group::new(ALL_OF, edges).expect("valid");
    log.push(written("root", group.term().clone()));
    for i in 0..actions {
        let todo = format!("a{i}");
        log.push(written(&todo, mk_flat(0.5).expect("valid")));
        log.push(mk_effects_revised(&todo, at(2), "ada", effects_of(i), "").expect("valid"));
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
    let moves: Moves = (0..SITUATIONS)
        .map(|s| (Prodrome::Legacy, id(&format!("s{s}"))))
        .collect();
    let Root::One(root) = Groups::read(&rows, now, &stores).root(&Prodrome::Legacy) else {
        panic!("the store has one root");
    };
    let started = Instant::now();
    let plan = Plan::read_with(&rows, &(Prodrome::Legacy, root), now, &moves, &stores)
        .expect("the plan builds");
    let elapsed = started.elapsed();
    assert!(plan.price(&(Prodrome::Legacy, id("a0"))).is_some());
    elapsed
}

fn main() {
    for actions in OPEN_ACTIONS {
        let log = log(actions);
        let best = (0..READS).map(|_| time_of(&log)).min().expect("one read");
        println!("{actions:>5} open actions on {SITUATIONS} situations: {best:?}");
    }
}
