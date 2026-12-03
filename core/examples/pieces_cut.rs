//! How a pull of 30,000 objects divides into pieces, cut between groups
//! by a schedule that grows (SPEC law 127), against pieces of one size cut
//! by bytes alone. Run BY HAND (`cargo run --release --example pieces_cut
//! -p prodrome-core`); nothing under `cargo test` runs it.
//!
//! The DAG is generated. Writers take turns on one shared chain. Each turn
//! writes one thread of messages: a burst of objects whose events have one
//! entity, the thread. The cut groups each object by the entity of its
//! event, so a piece never holds only the oldest messages of a thread.
//!
//! The program computes, for each way of cutting, the number of pieces, the
//! bytes of the first piece, the number of threads that a cut splits, and
//! the time until the first piece arrives over a simulated link. The link
//! is a model: `RATE` bits each second, and `TRIP` of delay for each piece.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::time::Duration;

use prodrome::dag::Dag;
use prodrome::event::{
    canonical_envelope, mk_created, mk_sealed, seal_hash, Envelope, Hash, TodoEvent,
};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::Schema;
use prodrome::store::frontier::{Frontiers, Since, KEPT};
use prodrome::store::pieces::{cut, Schedule};

type Event = TodoEvent<Todo>;
type Object<'a> = (&'a Hash, &'a Envelope<Event>);

const OBJECTS: usize = 30_000;
const LONGEST_THREAD: usize = 40;
const STORE: &str = "notes";
const RATE: f64 = 9_000_000.0;
const TRIP: Duration = Duration::from_millis(170);

fn size(bytes: usize) -> NonZeroUsize {
    NonZeroUsize::new(bytes).expect("a size above zero")
}

/// The generated objects: one chain, written in bursts of one thread each.
/// The length of a burst cycles from 1 to `LONGEST_THREAD`.
fn objects() -> BTreeMap<Hash, Envelope<Event>> {
    let mut objects = BTreeMap::new();
    let mut head: Option<Hash> = None;
    let (mut thread, mut left) = (0_usize, 1_usize);
    for n in 0..OBJECTS {
        if left == 0 {
            thread += 1;
            left = 1 + thread % LONGEST_THREAD;
        }
        left -= 1;
        let day = u32::try_from(1 + n % 28).expect("a day of the month");
        let at = Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant");
        let event: Event = mk_created(
            &format!("thread-{thread}"),
            at,
            "ada",
            &format!("message {n}"),
            "",
        )
        .expect("a valid event");
        let object = mk_sealed(head.clone(), event);
        let name = seal_hash(&object);
        head = Some(name.clone());
        objects.insert(name, object);
    }
    objects
}

fn bytes((_, envelope): &Object<'_>) -> usize {
    canonical_envelope(*envelope).len()
}

/// The thread of an object: the entity of its event.
fn thread<'a>((_, envelope): &Object<'a>) -> Option<&'a str> {
    envelope.event().map(|event| event.key().as_str())
}

/// The pieces, and the threads that have objects in more than one piece.
fn report(name: &str, pieces: &[&[Object<'_>]]) {
    let mut places: BTreeMap<Option<&str>, BTreeSet<usize>> = BTreeMap::new();
    for (k, piece) in pieces.iter().enumerate() {
        for object in *piece {
            places.entry(thread(object)).or_default().insert(k);
        }
    }
    let split = places.values().filter(|pieces| pieces.len() > 1).count();
    let first: usize = pieces
        .first()
        .map_or(0, |piece| piece.iter().map(bytes).sum());
    let arrives = TRIP + Duration::from_secs_f64(first as f64 * 8.0 / RATE);
    println!(
        "{name}: {} pieces, first piece {first} bytes, arrives after {arrives:?}, {split} threads split",
        pieces.len()
    );
}

fn main() {
    let dag: Dag<Event> = objects().into_iter().collect();
    let frontiers = Frontiers::remembered(KEPT);
    let lacking = frontiers
        .answer(STORE, &Since::Nothing, &dag)
        .expect("the DAG has a linear order");
    let listed = lacking.lacking();
    let total: usize = listed.iter().map(bytes).sum();
    println!("{OBJECTS} objects, {total} bytes, threads of 1 to {LONGEST_THREAD} messages");

    let even = Schedule::new(size(1 << 20), size(1), size(1 << 20)).expect("one size");
    let growing =
        Schedule::new(size(64 << 10), size(2), size(1 << 20)).expect("a ceiling above the first");
    report(
        "1 MiB pieces, cut by bytes",
        &cut(listed, &even, bytes, |object| object.0.clone()),
    );
    report(
        "1 MiB pieces, cut between threads",
        &cut(listed, &even, bytes, thread),
    );
    report(
        "64 KiB, doubling to 1 MiB, cut between threads",
        &cut(listed, &growing, bytes, thread),
    );
}
