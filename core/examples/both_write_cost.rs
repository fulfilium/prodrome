//! What a writer pays for a composed schema: one entity of `n` writes, held
//! by a store in memory at its schema alone and at `Both<Mark, Peak>`. Run
//! BY HAND, in release (`cargo run --release --example both_write_cost -p
//! prodrome-core`); nothing under `cargo test` runs it.
//!
//! The entity is a chain of `n` writes to one key: marks on the side whose
//! register may go back, and rising heights on the inflationary side. A
//! store receives the chain, appends one write, and then the program
//! measures, each the median of `ROUNDS` fresh stores:
//!
//! - APPEND: the next append, which reads the entity's registers to check
//!   the write (law 70);
//! - VERIFY: `verify` of the store's DAG, and the most heap that it held
//!   above what was held before it began.

use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use prodrome::change::mk_change;
use prodrome::event::{canonical_envelope, seal_hash, Envelope, Hash};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::policy::Everything;
use prodrome::schema::both::Both;
use prodrome::schema::headed::Constructors;
use prodrome::schema::side::Side;
use prodrome::schema::Schema;
use prodrome::store::{MemoryStore, Replica, Sender};

#[allow(dead_code)]
#[path = "../tests/schemas/sides.rs"]
mod sides;

use sides::{marked, pair, raised, Mark, Pair, Peak};

/// The system allocator, which also counts the bytes held and the most held
/// since the last [`reset`].
struct Counting;

static HELD: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// SAFETY: every call goes to `System` with the caller's arguments; the
// counters only add and subtract the sizes of the blocks.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let held = HELD.fetch_add(layout.size(), Ordering::Relaxed) + layout.size();
        PEAK.fetch_max(held, Ordering::Relaxed);
        // SAFETY: the caller's layout, passed on.
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        HELD.fetch_sub(layout.size(), Ordering::Relaxed);
        // SAFETY: the caller's block, which `System` gave.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Starts a new peak at what is held now, and answers what is held.
fn reset() -> usize {
    let held = HELD.load(Ordering::Relaxed);
    PEAK.store(held, Ordering::Relaxed);
    held
}

const SIZES: [usize; 4] = [10, 100, 1_000, 10_000];
const ROUNDS: usize = 5;

fn at(n: usize) -> Datetime {
    let n = u32::try_from(n).expect("a small count");
    Datetime::new(
        2026,
        9,
        1 + n / 86_400 % 28,
        0,
        n % 86_400 / 3_600,
        n % 3_600 / 60,
        0,
    )
    .expect("a real instant")
}

/// The genesis and a chain of the events, each resting on the one before.
fn chain<E: Schema>(events: impl Iterator<Item = E>) -> Vec<(Hash, Vec<u8>)> {
    let genesis: Envelope<E> =
        Envelope::Genesis(mk_genesis("cost", &"0".repeat(32)).expect("a genesis"));
    let root = seal_hash(&genesis);
    let mut prints = vec![(root.clone(), canonical_envelope(&genesis).into_bytes())];
    let mut deps = Vec::new();
    for event in events {
        let change = Envelope::Change(mk_change(root.clone(), deps, event).expect("a change"));
        let name = seal_hash(&change);
        prints.push((name.clone(), canonical_envelope(&change).into_bytes()));
        deps = vec![name];
    }
    prints
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

/// The append's median time, `verify`'s median time, and `verify`'s largest
/// peak of heap, for a store at `vocabulary` that holds `prints` and then
/// appends `event(n)` and `event(n + 1)`.
fn measure<E: Schema>(
    vocabulary: &E::Vocabulary,
    prints: &[(Hash, Vec<u8>)],
    n: usize,
    event: impl Fn(usize) -> E,
) -> (Duration, Duration, usize) {
    let (mut appends, mut verifies, mut peak) = (Vec::new(), Vec::new(), 0);
    let by_name: BTreeMap<&Hash, &Vec<u8>> =
        prints.iter().map(|(name, print)| (name, print)).collect();
    let print_of = |name: &Hash| by_name.get(name).map(|print| (*print).clone());
    for _ in 0..ROUNDS {
        let store = MemoryStore::at(vocabulary.clone());
        let tips = [prints.last().expect("a chain").0.clone()].into();
        store
            .receive(tips, &print_of, Sender::Stranger)
            .expect("receives");
        // The first append reads the registers once; the next is timed.
        store.append(event(n)).expect("appends");
        let start = Instant::now();
        store.append(event(n + 1)).expect("appends");
        appends.push(start.elapsed());
        let dag = store.held().expect("reads").dag;
        let before = reset();
        let start = Instant::now();
        let findings = dag.verify(&Everything);
        verifies.push(start.elapsed());
        peak = peak.max(PEAK.load(Ordering::Relaxed) - before);
        assert!(findings.is_empty(), "{findings:?}");
    }
    (median(appends), median(verifies), peak)
}

fn row(
    side: &str,
    n: usize,
    alone: (Duration, Duration, usize),
    both: (Duration, Duration, usize),
) {
    println!(
        "{side:<12} {n:>6}  {:>10.2?} {:>10.2?}  {:>10.2?} {:>10.2?}  {:>9} {:>9}",
        alone.0,
        both.0,
        alone.1,
        both.1,
        kib(alone.2),
        kib(both.2)
    );
}

fn kib(bytes: usize) -> String {
    format!("{} KiB", bytes / 1024)
}

fn main() {
    println!(
        "side              n      append alone/composed     verify alone/composed     verify peak"
    );
    for n in SIZES {
        let mark = |i: usize| marked("k1", at(i), "ada", &i.to_string());
        let alone = measure::<Mark>(&Constructors::default(), &chain((0..n).map(mark)), n, mark);
        let both = measure::<Pair>(
            &pair(),
            &chain::<Pair>((0..n).map(|i| Both::of(Side::Left(mark(i))))),
            n,
            |i| -> Pair { Both::of(Side::Left(mark(i))) },
        );
        row("discrete", n, alone, both);
    }
    for n in SIZES {
        let peak = |i: usize| raised("k1", at(i), "ada", u64::try_from(i).expect("small"));
        let alone = measure::<Peak>(&Constructors::default(), &chain((0..n).map(peak)), n, peak);
        let both = measure::<Pair>(
            &pair(),
            &chain::<Pair>((0..n).map(|i| Both::of(Side::Right(peak(i))))),
            n,
            |i| -> Pair { Both::of(Side::Right(peak(i))) },
        );
        row("inflationary", n, alone, both);
    }
}
