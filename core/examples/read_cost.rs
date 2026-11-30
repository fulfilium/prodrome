//! What the readers of a term cost on generated sets of todos. Run BY HAND,
//! in release (`cargo run --release --example read_cost -p prodrome-core`);
//! nothing under `cargo test` runs it.
//!
//! The program generates the RANDOM set of `link_cost.rs` with 200, 2,000
//! and 10,000 todos: each todo is a `Piecewise` of 1 to 3 pieces, and one
//! piece is the `Least` of a `Flat` and of a reference to an earlier todo,
//! drawn at random. A seeded generator draws the set, so every run reads the
//! same set. The program links every todo through one `fpl::Links`, and
//! prints the best time of `ROUNDS` runs of each reader over every todo:
//!
//! - `fulfillment` of each linked term at three instants;
//! - `explain` of each linked term at one instant;
//! - the print of each todo's function and of each linked term;
//! - the hash of each todo's function and of each linked term.
//!
//! It also prints the greatest depth of a linked term, as SPEC §7 "Depth"
//! counts it, so that the depth that such a set holds is known.

use std::hint::black_box;
use std::time::{Duration, Instant};

use prodrome::fpl::{self, Closed, Links, Member, Node, Prodrome, Standing, Stores};
use prodrome::literal::Datetime;
use prodrome::term::{KernelF, Term};

const ROUNDS: usize = 5;
const SIZES: [usize; 3] = [200, 2_000, 10_000];

/// A generator of 64-bit numbers (xorshift64*), as `link_cost.rs` draws.
struct Draw(u64);

impl Draw {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let wide = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33;
        usize::try_from(wide).expect("a 31-bit number fits a usize") % bound
    }
}

fn hour(n: usize) -> fpl::Instant {
    let start = Datetime::new(2026, 9, 1, 0, 0, 0, 0).expect("a real instant");
    let hours = i64::try_from(n).expect("a size under 2^63");
    fpl::instant_of(start) + chrono::Duration::hours(hours)
}

fn flat() -> Term {
    fpl::mk_flat(0.5).expect("a value in [0, 1]")
}

/// The function of each todo of the RANDOM set of `size` todos.
fn functions(size: usize) -> Vec<Term> {
    let mut draw = Draw(0x9e37_79b9_7f4a_7c15);
    (0..size)
        .map(|i| {
            let pieces = 1 + draw.below(3);
            let referring = draw.below(pieces);
            let mut piece = |k: usize| match i {
                0 => flat(),
                _ if k != referring => flat(),
                _ => fpl::mk_least(vec![
                    flat(),
                    fpl::mk_ref(format!("t{}", draw.below(i))).expect("a valid key"),
                ])
                .expect("a valid least"),
            };
            let head = piece(0);
            let rest = (1..pieces).map(|k| (hour(10 * k), piece(k))).collect();
            fpl::mk_piecewise(head, rest).expect("a valid piecewise")
        })
        .collect()
}

/// The depth of `term` by SPEC §7, "Depth", by recursion.
fn depth(term: &Closed) -> usize {
    let own = usize::from(!matches!(term.out(), KernelF::Piecewise(_)));
    term.out()
        .children()
        .into_iter()
        .map(depth)
        .max()
        .map_or(0, |deepest| deepest + own)
}

/// The best time of `ROUNDS` runs of `run`.
fn best(mut run: impl FnMut()) -> Duration {
    (0..ROUNDS)
        .map(|_| {
            let start = Instant::now();
            run();
            start.elapsed()
        })
        .min()
        .unwrap_or_default()
}

fn ms(d: Duration) -> String {
    format!("{:.2}", d.as_secs_f64() * 1000.0)
}

fn main() {
    println!("| todos | depth | fulfillment ms | explain ms | print ms | hash ms |");
    println!("|---|---|---|---|---|---|");
    for size in SIZES {
        let functions = functions(size);
        let specs = functions
            .iter()
            .enumerate()
            .map(|(i, function)| (format!("t{i}"), function.clone()))
            .collect();
        let stores = Stores::new().with(
            Prodrome::Legacy,
            Member {
                specs,
                env: fpl::Env::new(),
            },
        );
        let mut links = Links::new(&stores);
        let at = hour(15);
        let linked: Vec<Closed> = (0..size)
            .filter_map(|i| {
                match links
                    .link(&Node::new(Prodrome::Legacy, format!("t{i}")))
                    .at(at)
                {
                    Standing::Term(term) => Some(term.clone()),
                    Standing::OnLoop | Standing::Unknown(_) => None,
                }
            })
            .collect();
        assert_eq!(linked.len(), size, "every todo of the set links");
        let deepest = linked.iter().map(depth).max().unwrap_or(0);
        let env = fpl::Env::new();
        let printed: Vec<Term> = linked.iter().map(Closed::term).collect();
        let fulfillment = best(|| {
            for term in &linked {
                for now in [hour(5), hour(15), hour(25)] {
                    black_box(fpl::fulfillment(term, now, &env));
                }
            }
        });
        let explain = best(|| {
            for term in &linked {
                black_box(fpl::explained(term, at, &env));
            }
        });
        let print = best(|| {
            for term in functions.iter().chain(&printed) {
                black_box(fpl::print_term(term));
            }
        });
        let hash = best(|| {
            for term in functions.iter().chain(&printed) {
                black_box(term.hash());
            }
        });
        println!(
            "| {size} | {deepest} | {} | {} | {} | {} |",
            ms(fulfillment),
            ms(explain),
            ms(print),
            ms(hash)
        );
    }
}
