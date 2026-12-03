//! What the check of arriving objects (`Dag::would_find`) costs, against
//! the check that it replaces: a second DAG of the arriving object and of
//! everything that it rests on, verified whole. Run BY HAND, in release
//! (`cargo run --release --example arriving_cost -p prodrome-core`); nothing
//! under `cargo test` runs it.
//!
//! The program generates histories in memory, of 1,000 and of 10,000
//! changes after one genesis, in three shapes:
//!
//! - MANY entities: chains of 10 changes, each chain to its own todo. The
//!   arriving change is the next write to one todo, so it rests on 10
//!   changes and the genesis.
//! - ONE entity: one chain of changes to one todo. The arriving change is
//!   the next write, so it rests on the whole history.
//! - ONE entity at a declared schema whose register is inflationary, so
//!   that both checks fold the entity to find a write below what it rests
//!   on.
//!
//! The policy confirms no event, so that both checks compare the dates of
//! the arriving change with everything beneath it. The DAG has derived its
//! linear order before the first run, as a store's DAG keeps it. For each
//! history, the program prints the median time of each check over `ROUNDS`
//! runs, and the number of findings of each, which must be equal.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use prodrome::change::mk_change;
use prodrome::dag::{Dag, Finding};
use prodrome::declared::{Declaration, Declared};
use prodrome::event::{mk_created, parse_event, seal_hash, Actor, Envelope, Hash, TodoEvent};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::policy::{Policy, Untrusted};
use prodrome::reference::Todo;
use prodrome::schema::Schema;

const SIZES: [usize; 2] = [1_000, 10_000];
const ROUNDS: usize = 11;

/// Levels that never fall.
const LEVELS: &str = "Schema(key='probe', events=(\
Event(name='Measured', fields=(Field(name='probe', type=Text()), Field(name='at', type=Instant()), \
Field(name='actor', type=Text()), Field(name='level', type=Integer()))),), \
registers=(Register(name='level', order=Total(least=0), inflationary=True, \
writes=(Write(event='Measured', field='level'),)),))";

/// The shape of a generated history.
#[derive(Debug, Clone, Copy)]
enum Shape {
    Many,
    One,
    Inflationary,
}

/// The `n`th change's instant: one second after the change before it.
fn instant(n: usize) -> (u32, u32, u32) {
    let second = u32::try_from(n).expect("a size under a day of seconds");
    (second / 3600, second / 60 % 60, second % 60)
}

fn todo(n: usize, entity: usize) -> TodoEvent<Todo> {
    let (hour, minute, second) = instant(n);
    let at = Datetime::new(2026, 9, 1, hour, minute, second, 0).expect("a real instant");
    mk_created(&format!("t{entity}"), at, "ada", &format!("t{n}"), "").expect("a valid event")
}

fn level(schema: &Declaration, n: usize) -> Declared {
    let (hour, minute, second) = instant(n);
    parse_event::<Declared>(
        schema,
        &format!(
            "Measured(probe='p', at=datetime(2026, 9, 1, {hour}, {minute}, {second}), \
             actor='ada', level={n})"
        ),
    )
    .expect("a measurement parses")
}

/// A history of `size` changes after one genesis, and one arriving change.
/// `event(n, entity)` gives the event of the `n`th change, to the entity
/// numbered `entity`.
fn generate<E: Schema>(
    size: usize,
    chain: usize,
    event: impl Fn(usize, usize) -> E,
) -> (Dag<E>, BTreeMap<Hash, Envelope<E>>) {
    let genesis = Envelope::Genesis(mk_genesis("home", &"0".repeat(32)).expect("a valid nonce"));
    let root = seal_hash(&genesis);
    let mut objects = vec![(root.clone(), genesis)];
    let mut last: BTreeMap<usize, Hash> = BTreeMap::new();
    let mut change = |n: usize| {
        let entity = n / chain;
        let deps: Vec<Hash> = last.get(&entity).cloned().into_iter().collect();
        let change = Envelope::Change(
            mk_change(root.clone(), deps, event(n, entity)).expect("distinct deps"),
        );
        let name = seal_hash(&change);
        last.insert(entity, name.clone());
        (name, change)
    };
    for n in 0..size {
        objects.push(change(n));
    }
    // The next write to the first entity.
    let arriving = [change(chain - 1)].into();
    (objects.into_iter().collect(), arriving)
}

/// The check that `would_find` replaces: a second DAG of the arriving
/// objects and of everything that they rest on, verified whole, and its
/// findings about the arriving objects.
fn by_second_dag<E: Schema>(
    dag: &Dag<E>,
    arriving: &BTreeMap<Hash, Envelope<E>>,
    policy: &impl Policy<E>,
) -> Vec<Finding> {
    let closure = dag.closure(arriving.values().flat_map(prodrome::event::parents_of));
    let second: Dag<E> = closure
        .iter()
        .filter_map(|name| dag.get(name).map(|object| (name.clone(), object.clone())))
        .chain(
            arriving
                .iter()
                .map(|(name, object)| (name.clone(), object.clone())),
        )
        .collect();
    second
        .verify(policy)
        .into_iter()
        .filter(|finding| {
            finding
                .object()
                .is_some_and(|name| arriving.contains_key(name))
        })
        .collect()
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

fn time<T>(mut run: impl FnMut() -> T) -> (Duration, T) {
    let mut out = None;
    let times = (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            out = Some(run());
            start.elapsed()
        })
        .collect();
    (median(times), out.expect("at least one round"))
}

fn measure<E: Schema>(
    shape: Shape,
    size: usize,
    dag: &Dag<E>,
    arriving: &BTreeMap<Hash, Envelope<E>>,
) {
    let policy = Untrusted::of([Actor::new("ada").expect("an actor")]);
    dag.linearise().expect("a history");
    let (check, found) = time(|| dag.would_find(arriving, &policy).expect("a history").len());
    let (second, expected) = time(|| by_second_dag(dag, arriving, &policy).len());
    println!(
        "{shape:?} of {size}: would_find {:.3} ms ({found} findings), second DAG {:.3} ms \
         ({expected} findings)",
        check.as_secs_f64() * 1000.0,
        second.as_secs_f64() * 1000.0
    );
}

fn main() {
    let schema = Declaration::admit(LEVELS).expect("the schema of levels is lawful");
    for size in SIZES {
        let (dag, arriving) = generate(size, 10, todo);
        measure(Shape::Many, size, &dag, &arriving);
        let (dag, arriving) = generate(size, size + 1, todo);
        measure(Shape::One, size, &dag, &arriving);
        let (dag, arriving) = generate(size, size + 1, |n, _| level(&schema, n));
        measure(Shape::Inflationary, size, &dag, &arriving);
    }
}
