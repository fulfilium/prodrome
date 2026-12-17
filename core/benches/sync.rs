//! The time of a sync between two replicas, on generated stores. Run it in a
//! release build:
//!
//! ```console
//! $ cargo bench -p prodrome-core --bench sync
//! ```
//!
//! The objects are the DAG of `support/pull_dag.rs`, which the
//! `frontier_pull` example also pulls. The bench lays out two stores in a
//! temporary directory for each size: `full` holds `n + 1` objects, and
//! `behind` holds the first `n`, so `full` has one object that `behind`
//! lacks. Each case runs `RUNS` times on each size, and the bench prints the
//! least and the greatest time in milliseconds. Setup is not timed.

mod support {
    pub mod pull_dag;
}

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use prodrome::event::{canonical_envelope, Hash};
use prodrome::policy::Untrusted;
use prodrome::store::frontier::{Frontiers, Since, KEPT};
use prodrome::store::{sync, Doors, EventStore, MemoryStore, Replica, Sender};
use support::pull_dag::{objects, Event};

type Store = EventStore<Event>;

/// The sizes: the objects of `behind`. `full` holds one more.
const SIZES: [usize; 2] = [3_500, 30_000];
const RUNS: usize = 3;
const PIECE: usize = 1_000;
const NAME: &str = "notes";

/// The directories of one size.
struct Fixture {
    full: PathBuf,
    behind: PathBuf,
    scratch: PathBuf,
}

fn open(dir: &Path) -> Store {
    Store::new(dir, Untrusted::none())
}

/// A store at `dir` that holds `prefix` objects of the DAG of `n + 1`.
fn lay_out(dir: &Path, n: usize, prefix: usize) {
    let files = dir.join("objects");
    fs::create_dir_all(&files).expect("makes objects/");
    for (name, object, _) in objects(n + 1).into_iter().take(prefix) {
        fs::write(
            files.join(format!("{}.py", name.to_hex())),
            canonical_envelope(&object),
        )
        .expect("writes an object");
    }
    open(dir).record_heads().expect("records the heads");
}

/// A new directory under the scratch directory of `fixture`.
fn fresh(fixture: &Fixture, what: &str) -> PathBuf {
    let dir = fixture.scratch.join(format!(
        "{what}-{}",
        fs::read_dir(&fixture.scratch).expect("lists").count()
    ));
    fs::create_dir_all(&dir).expect("makes a directory");
    dir
}

/// A directory that holds `behind`'s files, linked, as a store that has
/// synced with nothing newer.
fn linked(fixture: &Fixture) -> PathBuf {
    let dir = fresh(fixture, "linked");
    for from in [&fixture.behind, &fixture.behind.join("objects")] {
        let to = dir.join(from.strip_prefix(&fixture.behind).expect("inside behind"));
        fs::create_dir_all(&to).expect("makes a directory");
        for file in fs::read_dir(from).expect("lists") {
            let file = file.expect("reads an entry");
            if file.file_type().expect("reads a type").is_file() {
                fs::hard_link(file.path(), to.join(file.file_name())).expect("links");
            }
        }
    }
    dir
}

fn timed<T>(run: impl FnOnce() -> T) -> Duration {
    let start = Instant::now();
    let _ = run();
    start.elapsed()
}

fn synced(from: &impl Replica<Event>, to: &impl Replica<Event>) -> Vec<Hash> {
    sync(from, to, Sender::Stranger).expect("syncs")
}

fn first_to_disk(fixture: &Fixture) -> Duration {
    let to = open(&fresh(fixture, "empty"));
    timed(|| synced(&open(&fixture.full), &to))
}

fn first_to_memory(fixture: &Fixture) -> Duration {
    let to = MemoryStore::<Event>::default();
    timed(|| synced(&open(&fixture.full), &to))
}

fn source_first_read(fixture: &Fixture) -> Duration {
    let from = open(&fixture.full);
    timed(|| from.held().expect("reads"))
}

fn nothing_to_take(fixture: &Fixture, doors: Doors) -> Duration {
    let (from, to) = (
        open(&fixture.full),
        open(&fresh(fixture, "all")).with_doors(doors),
    );
    synced(&from, &to);
    timed(|| synced(&from, &to))
}

fn nothing_to_take_shared(fixture: &Fixture) -> Duration {
    nothing_to_take(fixture, Doors::Shared)
}

fn nothing_to_take_alone(fixture: &Fixture) -> Duration {
    nothing_to_take(fixture, Doors::Alone)
}

fn one_new_object(fixture: &Fixture) -> Duration {
    let to = linked(fixture);
    timed(|| {
        let taken = synced(&open(&fixture.full), &open(&to));
        assert_eq!(taken.len(), 1, "the sync takes the one new object");
    })
}

/// The first piece of a pull in pieces, as the `frontier_pull` example
/// pulls: the answer for a replica that holds nothing, and the record of
/// the first `PIECE` objects that it lacks.
fn first_piece(fixture: &Fixture) -> Duration {
    let held = open(&fixture.full).held().expect("reads");
    let frontiers = Frontiers::remembered(KEPT);
    timed(|| {
        frontiers
            .answer(NAME, &Since::Nothing, &held.dag)
            .expect("the DAG has a linear order")
            .record(PIECE)
            .expect("records")
    })
}

/// One run of a case on a fixture, and its time.
type Case = fn(&Fixture) -> Duration;

const CASES: [(&str, Case); 7] = [
    ("first sync, disk to empty disk", first_to_disk),
    ("first sync, disk to memory", first_to_memory),
    ("first read of the source", source_first_read),
    ("nothing to take, shared doors", nothing_to_take_shared),
    ("nothing to take, receiver alone", nothing_to_take_alone),
    ("one new object, new handles", one_new_object),
    ("first piece of a pull in pieces", first_piece),
];

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

fn main() {
    let root = std::env::temp_dir().join(format!("prodrome-sync-bench-{}", std::process::id()));
    let fixtures: Vec<Fixture> = SIZES
        .iter()
        .map(|&n| {
            let dir = root.join(n.to_string());
            let fixture = Fixture {
                full: dir.join("full"),
                behind: dir.join("behind"),
                scratch: dir.join("scratch"),
            };
            lay_out(&fixture.full, n, n + 1);
            lay_out(&fixture.behind, n, n);
            fs::create_dir_all(&fixture.scratch).expect("makes the scratch directory");
            fixture
        })
        .collect();
    println!(
        "{:<34}{}",
        "milliseconds, least to greatest",
        SIZES
            .map(|n| format!("{:>22}", format!("{} objects", n + 1)))
            .concat()
    );
    for (what, case) in CASES {
        let cells: String = fixtures
            .iter()
            .map(|fixture| {
                let times: Vec<f64> = (0..RUNS).map(|_| ms(case(fixture))).collect();
                let least = times.iter().copied().fold(f64::INFINITY, f64::min);
                let greatest = times.iter().copied().fold(0.0, f64::max);
                format!("{:>22}", format!("{least:.1} to {greatest:.1}"))
            })
            .collect();
        println!("{what:<34}{cells}");
    }
    fs::remove_dir_all(&root).expect("removes the temporary directory");
}
