//! What a run of appends costs when its events share one key. Run BY HAND,
//! in release (`cargo run --release --example twin_run -p prodrome-core`);
//! nothing under `cargo test` runs it.
//!
//! Each row appends `n` events to an empty store with one `append_all`, on
//! generated data. In the first form the events share one key and one
//! instant, so every earlier event of the run is a candidate for the twin
//! check of the next. In the second form the events are dated a microsecond
//! apart, so the check finds no candidate. The columns are the time of the
//! run and the number of prints that the run made: the count of
//! `Schema::to_value` calls, which every print of an event makes first.

#[path = "../tests/schemas/inbox.rs"]
mod inbox;

use std::fs;
use std::time::Instant;

use prodrome::event::Actor;
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::store::EventStore;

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

fn row(size: usize, spread: bool) {
    let root = std::env::temp_dir().join(format!(
        "prodrome-twin-run-{}-{size}-{spread}",
        std::process::id()
    ));
    let store = EventStore::<Inbox>::new(&root, Untrusted::none());
    store.init("twin-run").expect("begins");
    let events: Vec<Inbox> = (0..size).map(|n| event(n, spread)).collect();
    let before = prints_made();
    let start = Instant::now();
    store.append_all(events).expect("appends");
    let took = start.elapsed();
    println!(
        "{size:>7} {:<22} {took:>12.3?} {:>12}",
        if spread {
            "a microsecond apart"
        } else {
            "one instant"
        },
        prints_made() - before
    );
    fs::remove_dir_all(&root).expect("removes the run's own directory");
}

fn main() {
    println!(
        "{:>7} {:<22} {:>12} {:>12}",
        "events", "dated", "time", "prints"
    );
    for size in SIZES {
        row(size, false);
        row(size, true);
    }
}
