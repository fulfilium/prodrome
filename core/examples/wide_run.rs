//! What one entity with many concurrent writes costs (pull request 160).
//! Run BY HAND, in release (`cargo run --release --example wide_run -p
//! prodrome-core`); nothing under `cargo test` runs it. An argument sets the
//! largest width, for example `... -- 4000`; the default is 10,000.
//!
//! Each row makes `k` writes to one entity on generated data, none of which
//! rests on another: `k` changes whose deps are empty, as `k` replicas that
//! wrote apart would make them, or, in the legacy prodrome, `k` sealed roots.
//! A store in memory receives them in one receipt, so the entity has `k`
//! heads. The columns are the time of the receipt, of the cold fold (the
//! first read after the receipt, which folds the whole history), and of one
//! append above all `k` writes, whose deps are the `k` heads.
//!
//! The rows are:
//!
//! - discrete: the inbox schema, whose proposals write texts;
//! - an antichain: the proposal schema, each write a tag set of one tag of
//!   its own, so that the reading of the inflationary register of the tags
//!   holds `k` incomparable values;
//! - composed: the schema `Both<Mark, Peak>`, each write a peak raised to a
//!   height of its own;
//! - legacy: the inbox schema in the legacy prodrome.

#[path = "../tests/schemas/inbox.rs"]
mod inbox;
#[path = "../tests/schemas/proposal.rs"]
#[allow(dead_code)]
mod proposal;
#[path = "../tests/schemas/sides.rs"]
#[allow(dead_code)]
mod sides;

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use prodrome::change::mk_change;
use prodrome::event::{canonical_envelope, mk_sealed, seal_hash, Actor, Envelope, Hash};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::schema::Schema;
use prodrome::store::{MemoryStore, Replica, Sender};

use inbox::{Id, Inbox, Says};
use proposal::{Proposal, ProposalVocabulary};
use sides::{pair, raised, Pair};

const WIDTHS: [usize; 3] = [1_000, 4_000, 10_000];

/// The instant of the `n`th write: a microsecond after the one before, from
/// 12:00 on a fixed day.
fn instant(n: usize) -> Datetime {
    let second = u32::try_from(n / 1_000_000).expect("a small count");
    let micro = u32::try_from(n % 1_000_000).expect("a small count");
    Datetime::new(2026, 9, 1, 12, 0, second, micro).expect("an instant")
}

fn ada() -> Actor {
    Actor::new("ada").expect("an actor")
}

/// The `n`th proposal's text.
fn proposed(n: usize) -> Inbox {
    Inbox {
        proposal: Id("p".to_owned()),
        at: instant(n),
        actor: ada(),
        says: Says::Proposed(format!("text {n}")),
    }
}

/// The tag set `tags` on one proposal, at the `n`th instant.
fn tagged(n: usize, tags: Vec<String>) -> Proposal {
    Proposal {
        proposal: proposal::Id("p".to_owned()),
        at: instant(n),
        actor: ada(),
        says: proposal::Says::Tagged(tags),
    }
}

/// The peak raised to the height `n + 1`, at the `n`th instant.
fn peak(n: usize) -> Pair {
    Both::of(Side::Right(raised(
        "k",
        instant(n),
        "ada",
        u64::try_from(n + 1).expect("a small count"),
    )))
}

/// Where the `k` writes are.
#[derive(Clone, Copy)]
enum Prodrome {
    /// In the prodrome of a `Genesis`, as changes with empty deps.
    Genesis,
    /// In the legacy prodrome, as sealed roots.
    Legacy,
}

/// The times of one row.
struct Took {
    receipt: Duration,
    cold: Duration,
    append: Duration,
}

/// A store at `vocabulary` receives `writes` in one receipt, folds them, and
/// appends `top`.
fn time<E: Schema>(vocabulary: E::Vocabulary, prodrome: Prodrome, writes: Vec<E>, top: E) -> Took {
    let mut prints: BTreeMap<Hash, Vec<u8>> = BTreeMap::new();
    let mut put = |object: &Envelope<E>| {
        let name = seal_hash(object);
        prints.insert(name.clone(), canonical_envelope(object).into_bytes());
        name
    };
    let mut seeds = Vec::new();
    match prodrome {
        Prodrome::Genesis => {
            let genesis: Envelope<E> =
                Envelope::Genesis(mk_genesis("wide-run", &"0".repeat(32)).expect("a genesis"));
            let genesis = put(&genesis);
            for write in writes {
                let change = mk_change(genesis.clone(), Vec::new(), write).expect("a change");
                seeds.push(put(&Envelope::Change(change)));
            }
        }
        Prodrome::Legacy => {
            for write in writes {
                seeds.push(put(&mk_sealed(None, write)));
            }
        }
    }
    let store = MemoryStore::<E>::at(vocabulary);
    let start = Instant::now();
    store
        .receive(
            seeds.into_iter().collect(),
            &|name| prints.get(name).cloned(),
            Sender::Stranger,
        )
        .expect("receives");
    let receipt = start.elapsed();
    let start = Instant::now();
    drop(store.held().expect("folds"));
    let cold = start.elapsed();
    let start = Instant::now();
    store.append(top).expect("appends");
    let append = start.elapsed();
    Took {
        receipt,
        cold,
        append,
    }
}

fn row(label: &str, k: usize, took: &Took) {
    let ms = |took: Duration| took.as_secs_f64() * 1e3;
    println!(
        "{label:<14} {k:>7} {:>11.1} ms {:>11.1} ms {:>11.1} ms",
        ms(took.receipt),
        ms(took.cold),
        ms(took.append),
    );
}

fn main() {
    let largest: usize = std::env::args()
        .nth(1)
        .map_or(10_000, |text| text.parse().expect("a number of writes"));
    println!(
        "{:<14} {:>7} {:>14} {:>14} {:>14}",
        "row", "width", "receipt", "cold fold", "append"
    );
    for k in WIDTHS.into_iter().filter(|k| *k <= largest) {
        let took = time(
            Default::default(),
            Prodrome::Genesis,
            (0..k).map(proposed).collect(),
            proposed(k),
        );
        row("discrete", k, &took);
        let took = time(
            ProposalVocabulary,
            Prodrome::Genesis,
            (0..k).map(|n| tagged(n, vec![format!("t{n}")])).collect(),
            tagged(k, (0..k).map(|n| format!("t{n}")).collect()),
        );
        row("antichain", k, &took);
        let took = time(
            pair(),
            Prodrome::Genesis,
            (0..k).map(peak).collect(),
            peak(k),
        );
        row("composed", k, &took);
        let took = time(
            Default::default(),
            Prodrome::Legacy,
            (0..k).map(proposed).collect(),
            proposed(k),
        );
        row("legacy", k, &took);
    }
}
