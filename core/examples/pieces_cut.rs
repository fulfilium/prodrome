//! How a pull of 30,000 objects divides into pieces, cut between groups
//! by a schedule that grows (SPEC law 127), against pieces of one size cut
//! by bytes alone. Run BY HAND (`cargo run --release --example pieces_cut
//! -p prodrome-core`); nothing under `cargo test` runs it.
//!
//! The DAG is generated. Each thread of messages is one line of changes on
//! the genesis: each message stands on the one before it in its thread. The
//! writers of `OPEN` threads take turns, so the threads overlap in time. The
//! cut groups each object by the entity of its event, the thread, so a piece
//! never holds only the oldest messages of a thread.
//!
//! The program cuts the list in the linear order (`Lacking::lacking`), where
//! overlapping threads leave few places to cut, and in the wanted order with
//! the newest thread first (`Lacking::wanted_first`). For each way of
//! cutting, it prints the number of pieces, the bytes of the first piece,
//! the number of threads that a cut splits, and the time until the first
//! piece arrives over a simulated link. The link is a model: `RATE` bits each
//! second, and `TRIP` of delay for each piece.
//!
//! It also times `wanted_first` on one history of `HISTORY` objects, with
//! every object wanted, the newest first.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::time::{Duration, Instant};

use prodrome::change::mk_change;
use prodrome::dag::Dag;
use prodrome::event::{canonical_envelope, mk_created, seal_hash, Envelope, Hash, TodoEvent};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::schema::Schema;
use prodrome::store::frontier::{Frontiers, Since, KEPT};
use prodrome::store::pieces::{cut, Schedule};

type Event = TodoEvent<Todo>;
type Object<'a> = (&'a Hash, &'a Envelope<Event>);

const OBJECTS: usize = 30_000;
const LONGEST_THREAD: usize = 40;
const OPEN: usize = 8;
const HISTORY: usize = 50_000;
const STORE: &str = "notes";
const RATE: f64 = 9_000_000.0;
const TRIP: Duration = Duration::from_millis(170);

fn size(bytes: usize) -> NonZeroUsize {
    NonZeroUsize::new(bytes).expect("a size above zero")
}

/// A genesis, and `count` messages on it. `OPEN` threads are open at a time,
/// and they take turns. The length of a thread cycles from 1 to `longest`.
/// Returns the objects, and the last message of each thread, oldest first.
fn objects(count: usize, open: usize, longest: usize) -> (Dag<Event>, Vec<Hash>) {
    let genesis: Envelope<Event> =
        Envelope::Genesis(mk_genesis(STORE, &"0".repeat(32)).expect("a genesis"));
    let root = seal_hash(&genesis);
    let mut objects = BTreeMap::from([(root, genesis)]);
    // Each open thread: its number, the messages it still gets, and its tip.
    let mut threads: Vec<(usize, usize, Option<Hash>)> =
        (0..open).map(|k| (k, 1 + k % longest, None)).collect();
    let mut tips: BTreeMap<usize, (usize, Hash)> = BTreeMap::new();
    let mut started = open;
    for n in 0..count {
        let turn = n % open;
        let (thread, left, tip) = &mut threads[turn];
        let day = u32::try_from(1 + n * 28 / count).expect("a day of the month");
        let second = u32::try_from(n % 60).expect("a second");
        let at = Datetime::new(2026, 9, day, 12, 0, second, 0).expect("a real instant");
        let event: Event = mk_created(
            &format!("thread-{thread}"),
            at,
            "ada",
            &format!("message {n}"),
            "",
        )
        .expect("a valid event");
        let deps = tip.iter().copied().collect();
        let object = Envelope::Change(mk_change(root, deps, event).expect("a change"));
        let name = seal_hash(&object);
        objects.insert(name, object);
        tips.insert(*thread, (n, name));
        *tip = Some(name);
        *left -= 1;
        if *left == 0 {
            threads[turn] = (started, 1 + started % longest, None);
            started += 1;
        }
    }
    let mut tips: Vec<(usize, Hash)> = tips.into_values().collect();
    tips.sort_unstable();
    (
        objects.into_iter().collect(),
        tips.into_iter().map(|(_, tip)| tip).collect(),
    )
}

/// Times the wanted order of one history, with every object wanted, the
/// newest first.
fn one_history() {
    let (dag, _) = objects(HISTORY, 1, HISTORY);
    let frontiers = Frontiers::remembered(KEPT);
    let lacking = frontiers
        .answer(STORE, &Since::Nothing, &dag)
        .expect("the DAG has a linear order");
    let wanted: Vec<Hash> = lacking.lacking().iter().rev().map(|(n, _)| **n).collect();
    let start = Instant::now();
    let ordered = lacking.wanted_first(wanted);
    let time = start.elapsed();
    println!(
        "one history of {HISTORY} objects, every object wanted, newest first: {} objects \
         ordered in {time:?}",
        ordered.len()
    );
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
    let (dag, tips) = objects(OBJECTS, OPEN, LONGEST_THREAD);
    let frontiers = Frontiers::remembered(KEPT);
    let lacking = frontiers
        .answer(STORE, &Since::Nothing, &dag)
        .expect("the DAG has a linear order");
    let listed = lacking.lacking();
    let newest = lacking.wanted_first(tips.into_iter().rev());
    let total: usize = listed.iter().map(bytes).sum();
    println!(
        "{OBJECTS} messages, {total} bytes, threads of 1 to {LONGEST_THREAD} messages, \
         {OPEN} at a time"
    );

    let even = Schedule::new(size(1 << 20), size(1), size(1 << 20)).expect("one size");
    let growing =
        Schedule::new(size(64 << 10), size(2), size(1 << 20)).expect("a ceiling above the first");
    report(
        "linear order, 1 MiB pieces, cut by bytes",
        &cut(listed, &even, bytes, |object| *object.0),
    );
    report(
        "linear order, 1 MiB pieces, cut between threads",
        &cut(listed, &even, bytes, thread),
    );
    report(
        "linear order, 64 KiB, doubling to 1 MiB, cut between threads",
        &cut(listed, &growing, bytes, thread),
    );
    report(
        "newest thread first, 64 KiB, doubling to 1 MiB, cut between threads",
        &cut(&newest, &growing, bytes, thread),
    );

    one_history();
}
