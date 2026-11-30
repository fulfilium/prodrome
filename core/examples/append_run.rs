//! What a run of appends to one entity costs (issue 158). Run BY HAND, in
//! release (`cargo run --release --example append_run -p prodrome-core`);
//! nothing under `cargo test` runs it. An argument sets the largest run, for
//! example `... -- 2000`; the default is 10,000.
//!
//! Each row appends `n` events, on generated data, each dated a microsecond
//! after the one before, so that the twin check finds no candidate. The rows
//! are:
//!
//! - one writer and one entity, to a store in memory (one `append` for each
//!   event) and to a store on disk (one `append_all`);
//! - two writers and one entity, each with a store in memory: the writers
//!   take turns, each appends 5 events in a turn, and the two stores sync
//!   both ways after each turn;
//! - one writer and 2,000 entities, to a store in memory: the common case,
//!   with few writes to each entity.
//!
//! Each row runs once with a discrete register (the inbox schema, whose
//! proposals write texts) and once with an inflationary one (the review
//! schema, whose reviews move to a phase). The columns are the time of the
//! appends and the time of the syncs.

#[path = "../tests/schemas/inbox.rs"]
mod inbox;
#[path = "../tests/schemas/review.rs"]
#[allow(dead_code)]
mod review;

use std::fs;
use std::time::{Duration, Instant};

use prodrome::event::{canonical_envelope, seal_hash, Actor, Envelope};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::schema::Schema;
use prodrome::store::{sync, EventStore, MemoryStore, Replica, Sender};

use inbox::{Id, Inbox, Says};
use review::{moved, Phase, Review};

const SIZES: [usize; 5] = [1_000, 2_000, 4_000, 8_000, 10_000];

/// How many entities the common case writes to.
const ENTITIES: usize = 2_000;

/// How many events a writer appends in one turn of the run of two writers.
const TURN: usize = 5;

/// The instant of the `n`th event of a run: a microsecond after the one
/// before, from 12:00 on a fixed day.
fn instant(n: usize) -> Datetime {
    let second = u32::try_from(n / 1_000_000).expect("a small count");
    let micro = u32::try_from(n % 1_000_000).expect("a small count");
    Datetime::new(2026, 9, 1, 12, 0, second, micro).expect("an instant")
}

/// A schema of the measurement, and its `n`th event about the entity
/// `entity`, written by `actor`.
trait Measured: Schema<Vocabulary: Default> {
    const LABEL: &'static str;

    fn event(n: usize, entity: usize, actor: &str) -> Self;
}

impl Measured for Inbox {
    const LABEL: &'static str = "discrete";

    fn event(n: usize, entity: usize, actor: &str) -> Inbox {
        Inbox {
            proposal: Id(format!("p{entity}")),
            at: instant(n),
            actor: Actor::new(actor).expect("an actor"),
            says: Says::Proposed(format!("text {n}")),
        }
    }
}

impl Measured for Review {
    const LABEL: &'static str = "inflationary";

    /// A move to the phase `Review`, which stands on any reading of a run of
    /// such moves.
    fn event(n: usize, entity: usize, actor: &str) -> Review {
        moved(&format!("r{entity}"), instant(n), actor, Phase::Review)
    }
}

/// A store in memory that holds one genesis.
fn begun<E: Measured>() -> MemoryStore<E> {
    let genesis: Envelope<E> =
        Envelope::Genesis(mk_genesis("append-run", &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let print = canonical_envelope(&genesis).into_bytes();
    let store = MemoryStore::<E>::default();
    store
        .receive([name].into(), &|_| Some(print.clone()), Sender::Stranger)
        .expect("begins");
    store
}

/// Which run a row measures.
#[derive(Clone, Copy)]
enum Run {
    /// One writer and one entity, to a store on disk.
    Disk,
    /// One writer and one entity, to a store in memory.
    Memory,
    /// Two writers and one entity, each with a store in memory.
    Writers,
    /// One writer and [`ENTITIES`] entities, to a store in memory.
    Entities,
}

impl Run {
    fn label(self) -> &'static str {
        match self {
            Run::Disk => "one entity, disk",
            Run::Memory => "one entity, memory",
            Run::Writers => "two writers, memory",
            Run::Entities => "2,000 entities, memory",
        }
    }
}

/// The time of a run: of its appends, and of its syncs.
#[derive(Default)]
struct Took {
    appends: Duration,
    syncs: Duration,
}

/// The time of the run `run` of `size` events of the schema `E`.
fn time<E: Measured>(run: Run, size: usize) -> Took {
    let mut took = Took::default();
    match run {
        Run::Disk => {
            let root =
                std::env::temp_dir().join(format!("prodrome-append-run-{}", std::process::id()));
            let store = EventStore::<E>::new(&root, Untrusted::none());
            store.init("append-run").expect("begins");
            let events: Vec<E> = (0..size).map(|n| E::event(n, 0, "ada")).collect();
            let start = Instant::now();
            store.append_all(events).expect("appends");
            took.appends = start.elapsed();
            fs::remove_dir_all(&root).expect("removes the run's own directory");
        }
        Run::Memory => {
            let store = begun::<E>();
            let start = Instant::now();
            for n in 0..size {
                store.append(E::event(n, 0, "ada")).expect("appends");
            }
            took.appends = start.elapsed();
        }
        Run::Writers => {
            let ada = begun::<E>();
            let bea = begun::<E>();
            for n in 0..size {
                let (store, actor) = if (n / TURN) % 2 == 0 {
                    (&ada, "ada")
                } else {
                    (&bea, "bea")
                };
                let start = Instant::now();
                store.append(E::event(n, 0, actor)).expect("appends");
                took.appends += start.elapsed();
                if n % TURN == TURN - 1 {
                    let start = Instant::now();
                    sync(&ada, &bea, Sender::Stranger).expect("syncs");
                    sync(&bea, &ada, Sender::Stranger).expect("syncs");
                    took.syncs += start.elapsed();
                }
            }
        }
        Run::Entities => {
            let store = begun::<E>();
            let start = Instant::now();
            for n in 0..size {
                store
                    .append(E::event(n, n % ENTITIES, "ada"))
                    .expect("appends");
            }
            took.appends = start.elapsed();
        }
    }
    took
}

fn row<E: Measured>(run: Run, size: usize) {
    let took = time::<E>(run, size);
    println!(
        "{:<24} {:<13} {size:>7} {:>11.1} ms {:>11.1} ms",
        run.label(),
        E::LABEL,
        took.appends.as_secs_f64() * 1e3,
        took.syncs.as_secs_f64() * 1e3,
    );
}

fn main() {
    let largest: usize = std::env::args()
        .nth(1)
        .map_or(10_000, |text| text.parse().expect("a number of events"));
    println!(
        "{:<24} {:<13} {:>7} {:>14} {:>14}",
        "run", "register", "events", "appends", "syncs"
    );
    for run in [Run::Memory, Run::Disk, Run::Writers] {
        for size in SIZES.into_iter().filter(|size| *size <= largest) {
            row::<Inbox>(run, size);
            row::<Review>(run, size);
        }
    }
    row::<Inbox>(Run::Entities, largest.min(10_000));
    row::<Review>(Run::Entities, largest.min(10_000));
}
