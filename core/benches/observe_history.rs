//! The time of `observe::observed`, `observe::next_change` and the search of
//! `next_change` off the exact fragment, for a group term whose children
//! carry their histories. Run it in a release build:
//!
//! ```console
//! $ cargo bench -p prodrome-core --bench observe_history
//! ```
//!
//! The terms are generated. A child is a `Piecewise` that starts with a flat
//! piece, and each rewrite of the child adds a piece one day after the one
//! before: a decay whose window ends ten days after the rewrite. The last
//! rewrite is one day before the instant of the reads. A group is the
//! `Least` of ten children, which is on the exact fragment, or the `Mean` of
//! ten children, which is not, so that `next_change` searches; with no rewrite
//! it never changes. The bench prints the best of five reads for each number of rewrites.

use std::time::{Duration, Instant};

use chrono::NaiveDate;
use prodrome::fpl::{self, mk_decay, mk_flat, mk_least, mk_mean, mk_piecewise, Closed, Env};
use prodrome::observe::{next_change, observed, Observation};
use prodrome::term::{Member, Term};

const CHILDREN: usize = 10;
const REWRITES: [i64; 4] = [0, 10, 20, 60];
const READS: usize = 5;

fn now() -> fpl::Instant {
    NaiveDate::from_ymd_opt(2026, 9, 1)
        .and_then(|day| day.and_hms_opt(12, 0, 0))
        .expect("a real instant")
}

/// The child `i` after `rewrites` rewrites.
fn child(i: usize, rewrites: i64) -> Term {
    let offset = chrono::Duration::hours(i64::try_from(i).expect("a small index"));
    let pieces = (1..=rewrites)
        .map(|k| {
            let at = now() - chrono::Duration::days(rewrites - k + 1) + offset;
            let piece = mk_decay(
                0.9,
                0.1,
                at + chrono::Duration::days(10),
                chrono::Duration::days(8),
                None,
            )
            .expect("a valid decay");
            (at, piece)
        })
        .collect();
    mk_piecewise(mk_flat(0.5).expect("a valid flat"), pieces).expect("a valid schedule")
}

fn children(rewrites: i64) -> Vec<Term> {
    (0..CHILDREN).map(|i| child(i, rewrites)).collect()
}

fn closed(term: &Term) -> Closed {
    Closed::of(term).expect("the bench builds no reference")
}

/// The best of [`READS`] runs of `read`.
fn best(mut read: impl FnMut()) -> Duration {
    (0..READS)
        .map(|_| {
            let start = Instant::now();
            read();
            start.elapsed()
        })
        .min()
        .unwrap_or_default()
}

fn main() {
    let env = Env::new();
    let view = Observation::PERCENT;
    println!("rewrites  observed     next_change       search");
    for rewrites in REWRITES {
        let least = closed(&mk_least(children(rewrites)).expect("a valid least"));
        let members = children(rewrites)
            .into_iter()
            .map(|term| Member { weight: 1.0, term })
            .collect();
        let mean = closed(&mk_mean(members, -1.0).expect("a valid mean"));
        let observed_time = best(|| {
            assert!(observed(&least, now(), &env, view).is_some());
        });
        let exact_time = best(|| {
            assert!(next_change(&least, now(), &env, view).exact);
        });
        let search_time = best(|| {
            let changes = next_change(&mean, now(), &env, view).at.is_some();
            assert_eq!(changes, rewrites > 0);
        });
        println!(
            "{rewrites:>8}  {observed_time:>11.3?}  {exact_time:>11.3?}  {search_time:>12.3?}"
        );
    }
}
