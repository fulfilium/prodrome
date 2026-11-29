//! What a run of appends costs when its events share one key. Run BY HAND,
//! in release (`cargo run --release --example twin_run -p prodrome-core`);
//! nothing under `cargo test` runs it. An argument sets the largest run, for
//! example `... -- 1000`; the default is 10,000.
//!
//! Each row appends `n` events to an empty store, on generated data. A store
//! on disk takes the run with one `append_all`. A store in memory, which
//! syncs no file, takes one `append` for each event. In the first form of
//! the events they share one key and one instant, so every earlier event of
//! the run is a candidate for the twin check of the next. In the second form
//! the events are dated a microsecond apart, so the check finds no
//! candidate. The columns are the time of the run and the number of prints
//! that the run made: the count of `Schema::to_value` calls, which every
//! print of an event makes first.

#[path = "../tests/schemas/inbox.rs"]
mod inbox;

use std::fs;
use std::time::Instant;

use prodrome::event::{canonical_envelope, seal_hash, Actor, Envelope};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::store::{EventStore, MemoryStore, Replica, Sender};

use inbox::{prints_made, Id, Inbox, Says};

const SIZES: [usize; 3] = [100, 1_000, 10_000];

/// The `n`th event of a run: one key, and an instant that is the same for
/// every event or one microsecond after the one before.
fn event(n: usize, spread: bool) -> Inbox {
    let micro = if spread {
        u32::try_from(n).expect("a small count")
    } else {
        0
    };
    Inbox {
        proposal: Id("p".to_owned()),
        at: Datetime::new(2026, 9, 1, 12, 0, 0, micro).expect("an instant"),
        actor: Actor::new("ada").expect("an actor"),
        says: Says::Proposed(format!("text {n}")),
    }
}

/// Which store a row appends to.
#[derive(Clone, Copy)]
enum Kind {
    Disk,
    Memory,
}

/// A store in memory that holds one genesis.
fn begun() -> MemoryStore<Inbox> {
    let genesis: Envelope<Inbox> =
        Envelope::Genesis(mk_genesis("twin-run", &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let print = canonical_envelope(&genesis).into_bytes();
    let store = MemoryStore::<Inbox>::default();
    store
        .receive([name].into(), &|_| Some(print.clone()), Sender::Stranger)
        .expect("begins");
    store
}

/// The time of the run of `events` appended to a new store of kind `kind`.
fn run(kind: Kind, events: Vec<Inbox>) -> std::time::Duration {
    match kind {
        Kind::Disk => {
            let root =
                std::env::temp_dir().join(format!("prodrome-twin-run-{}", std::process::id()));
            let store = EventStore::<Inbox>::new(&root, Untrusted::none());
            store.init("twin-run").expect("begins");
            let start = Instant::now();
            store.append_all(events).expect("appends");
            let took = start.elapsed();
            fs::remove_dir_all(&root).expect("removes the run's own directory");
            took
        }
        Kind::Memory => {
            let store = begun();
            let start = Instant::now();
            for event in events {
                store.append(event).expect("appends");
            }
            start.elapsed()
        }
    }
}

fn row(kind: Kind, size: usize, spread: bool) {
    let events: Vec<Inbox> = (0..size).map(|n| event(n, spread)).collect();
    let before = prints_made();
    let took = run(kind, events);
    println!(
        "{:<6} {size:>7} {:<22} {:>9.1} ms {:>12}",
        match kind {
            Kind::Disk => "disk",
            Kind::Memory => "memory",
        },
        if spread {
            "a microsecond apart"
        } else {
            "one instant"
        },
        took.as_secs_f64() * 1e3,
        prints_made() - before
    );
}

fn main() {
    let largest: usize = std::env::args()
        .nth(1)
        .map_or(10_000, |text| text.parse().expect("a number of events"));
    println!(
        "{:<6} {:>7} {:<22} {:>12} {:>12}",
        "store", "events", "dated", "time", "prints"
    );
    for kind in [Kind::Disk, Kind::Memory] {
        for size in SIZES.into_iter().filter(|size| *size <= largest) {
            row(kind, size, false);
            row(kind, size, true);
        }
    }
}
