//! What a reader of todos pays for a composed schema: a generated store of
//! 2,000 todos, read at the todo schema alone and at `Both<todo, Note>`,
//! where the store holds no event of the note schema. Run BY HAND, in
//! release (`cargo run --release --example both_cost -p prodrome-core`);
//! nothing under `cargo test` runs it.
//!
//! Each todo has a record with a spec, a repricing, and for one todo in
//! three a completion. Four numbers for each schema, each the median of
//! `ROUNDS`:
//!
//! - OPEN: every print parsed into a DAG (`Dag::from_prints`);
//! - NODES: the DAG's nodes, and at the composed schema the todo side's;
//! - FOLD: `registers::fold` of those nodes;
//! - ENTRIES: `view::entries` of those nodes at one instant.

use std::time::{Duration, Instant};

use prodrome::change::mk_change;
use prodrome::dag::Dag;
use prodrome::event::{
    canonical_envelope, mk_completed, mk_spec_revised, seal_hash, Envelope, Hash, TodoEvent,
};
use prodrome::fpl::mk_flat;
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo};
use prodrome::registers::{fold, Node};
use prodrome::schema::both::{Both, Union};
use prodrome::schema::headed::Constructors;
use prodrome::store::Sender;
use prodrome::todo::TodoVocabulary;
use prodrome::view;

// The example reads the note schema's types, and not its helper `by_ada`.
#[allow(dead_code)]
#[path = "../../data/src/schema/headed/example.rs"]
mod note;

type Event = TodoEvent<Todo>;
type Kept = Both<Event, note::Note>;

const TODOS: usize = 2_000;
const ROUNDS: usize = 15;

fn day(n: usize) -> Datetime {
    let day = u32::try_from(1 + n % 28).expect("a day of the month");
    Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
}

/// Each todo's events, in the order its writer wrote them.
fn events(todo: usize) -> Vec<Event> {
    let id = format!("todo-{todo}");
    let spec = mk_flat(0.1 + 0.8 * (todo % 10) as f64 / 10.0).expect("in [0, 1]");
    let mut events = vec![
        mk_authored(
            &id,
            day(todo),
            "ada",
            "todo",
            day(todo),
            "a generated todo",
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
        .expect("valid"),
        mk_spec_revised(
            &id,
            day(todo + 1),
            "ada",
            mk_flat(0.5).expect("in [0, 1]"),
            "",
        )
        .expect("valid"),
    ];
    if todo % 3 == 0 {
        events.push(mk_completed(&id, day(todo + 2), "ada", "").expect("valid"));
    }
    events
}

/// Every print of the store: a genesis, and each todo's changes in a chain.
fn prints() -> Vec<(Hash, Vec<u8>)> {
    let genesis: Envelope<Event> =
        Envelope::Genesis(mk_genesis("cost", &"0".repeat(32)).expect("a genesis"));
    let root = seal_hash(&genesis);
    let mut prints = vec![(root.clone(), canonical_envelope(&genesis).into_bytes())];
    for todo in 0..TODOS {
        let mut deps = Vec::new();
        for event in events(todo) {
            let change = Envelope::Change(mk_change(root.clone(), deps, event).expect("a change"));
            let name = seal_hash(&change);
            prints.push((name.clone(), canonical_envelope(&change).into_bytes()));
            deps = vec![name];
        }
    }
    prints
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

/// The medians of the four steps, at the schema `E`, with `side` giving the
/// todo nodes of `E`'s nodes.
fn measure<E: prodrome::schema::Schema>(
    vocabulary: &E::Vocabulary,
    prints: &[(Hash, Vec<u8>)],
    side: impl Fn(Vec<Node<E>>) -> Vec<Node<Event>>,
) -> [Duration; 4] {
    let policy = Untrusted::none();
    let at = day(27);
    let mut times: [Vec<Duration>; 4] = Default::default();
    for _ in 0..ROUNDS {
        let start = Instant::now();
        let dag: Dag<E> = Dag::from_prints(
            vocabulary,
            prints
                .iter()
                .map(|(name, bytes)| (name.clone(), Ok(bytes.clone()))),
            Sender::Stranger,
        );
        times[0].push(start.elapsed());
        let start = Instant::now();
        let nodes = side(dag.nodes().expect("a history"));
        times[1].push(start.elapsed());
        let start = Instant::now();
        let folded = fold(&nodes);
        times[2].push(start.elapsed());
        assert_eq!(folded.entities().count(), TODOS);
        let start = Instant::now();
        let entries = view::entries(&nodes, at, &policy).expect("folds");
        times[3].push(start.elapsed());
        assert_eq!(entries.len(), TODOS);
    }
    times.map(median)
}

fn main() {
    let prints = prints();
    println!("{} objects, {} todos", prints.len(), TODOS);
    let alone = measure::<Event>(&TodoVocabulary::default(), &prints, |nodes| nodes);
    let composed = measure::<Kept>(
        &Union::new(TodoVocabulary::default(), Constructors::default()).expect("disjoint"),
        &prints,
        |nodes| nodes.into_iter().filter_map(Node::left).collect(),
    );
    println!("step     todo alone  Both<todo, Note>");
    for (step, (alone, composed)) in ["open", "nodes", "fold", "entries"]
        .iter()
        .zip(alone.iter().zip(&composed))
    {
        println!("{step:<8} {alone:>10.2?}  {composed:>10.2?}");
    }
}
