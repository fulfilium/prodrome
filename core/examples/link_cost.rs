//! What the link of every todo of a reading costs. Run BY HAND, in release
//! (`cargo run --release --example link_cost -p prodrome-core`); nothing
//! under `cargo test` runs it.
//!
//! The program generates five shapes of a set of todos in memory. Each todo
//! is a todo of the legacy chain, named `t0`, `t1` and so on:
//!
//! - RANDOM: each todo is a `Piecewise` of 1 to 3 pieces. One piece, drawn
//!   at random, is the `Least` of a `Flat` and of a reference to an earlier
//!   todo, drawn at random, and the other pieces are a `Flat`. No todo is on
//!   a cycle. With one reference for each todo, a substituted term grows as
//!   the logarithm of the number of todos, so the time measures the link and
//!   not the size of its terms.
//! - CHAIN: each todo is priced as the next (`t0 = Ref(t1)`), and the last
//!   todo is a `Flat`.
//! - RING: the todo `ti` is `Flat` until hour `i`, and `Ref` of the next todo
//!   of the ring from hour `i` on. So the ring has one knot for each todo,
//!   and from the last knot on, every todo is on the loop.
//! - UNKNOWN: `t0` names the todo `missing`, which the set does not hold.
//!   Each other todo `ti` reads `t((i - 1) / 2)` and one random earlier
//!   todo, so every todo reaches `t0`.
//!
//! For each shape and size, the program prints the best time of `ROUNDS`
//! runs of three readings: `fpl::link` of each todo of the set alone, the
//! link of every todo through one `fpl::Links`, and `view::entries` of a
//! legacy chain of one `authored` event for each todo.
//! A seeded generator draws the random shapes, so every run reads the same
//! sets.
//!
//! The program runs each reading on a thread with a stack of `STACK` bytes,
//! the default stack of a program built for `wasm32-unknown-unknown`, so a
//! reading that needs a deeper stack than the WebAssembly module has fails
//! here too.

use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use prodrome::dag::Dag;
use prodrome::event::{mk_sealed, seal_hash, TodoEvent};
use prodrome::fpl::{self, Member, Node, Prodrome, Stores};
use prodrome::literal::Datetime;
use prodrome::policy::Everything;
use prodrome::reference::{mk_authored, Todo};
use prodrome::term::Term;
use prodrome::view;

type Event = TodoEvent<Todo>;

const ROUNDS: usize = 3;
/// The time after which a reading is run only once.
const LONG: Duration = Duration::from_secs(10);
/// The stack of the main thread of a Rust program built for
/// `wasm32-unknown-unknown`: one MiB.
const STACK: usize = 1 << 20;

/// The shapes of a set of todos.
#[derive(Debug, Clone, Copy)]
enum Shape {
    Random,
    Chain,
    Ring,
    Unknown,
}

/// A generator of 64-bit numbers (xorshift64*), so that the program needs no
/// other crate and every run draws the same numbers.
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

/// The `n`th hour after the first of September 2026.
fn hour(n: usize) -> fpl::Instant {
    let start = Datetime::new(2026, 9, 1, 0, 0, 0, 0).expect("a real instant");
    let hours = i64::try_from(n).expect("a size under 2^63");
    fpl::instant_of(start) + chrono::Duration::hours(hours)
}

fn name(i: usize) -> String {
    format!("t{i}")
}

fn reference(key: String) -> Term {
    fpl::mk_ref(key).expect("a valid key")
}

fn flat() -> Term {
    fpl::mk_flat(0.5).expect("a value in [0, 1]")
}

/// The function of each todo of `shape` with `size` todos, in order.
fn functions(shape: Shape, size: usize) -> Vec<Term> {
    let mut draw = Draw(0x9e37_79b9_7f4a_7c15);
    (0..size)
        .map(|i| match shape {
            Shape::Random => {
                let pieces = 1 + draw.below(3);
                let referring = draw.below(pieces);
                let mut piece = |k: usize| match i {
                    0 => flat(),
                    _ if k != referring => flat(),
                    _ => fpl::mk_least(vec![flat(), reference(name(draw.below(i)))])
                        .expect("a valid least"),
                };
                let head = piece(0);
                let rest = (1..pieces).map(|k| (hour(10 * k), piece(k))).collect();
                fpl::mk_piecewise(head, rest).expect("a valid piecewise")
            }
            Shape::Chain if i + 1 == size => flat(),
            Shape::Chain => reference(name(i + 1)),
            Shape::Ring => {
                fpl::mk_piecewise(flat(), vec![(hour(i), reference(name((i + 1) % size)))])
                    .expect("a valid piecewise")
            }
            Shape::Unknown if i == 0 => reference("missing".to_owned()),
            Shape::Unknown => fpl::mk_least(vec![
                reference(name((i - 1) / 2)),
                reference(name(draw.below(i))),
            ])
            .expect("a valid least"),
        })
        .collect()
}

/// The set of stores that holds the todos of `functions` in the legacy
/// chain.
fn stores(functions: &[Term]) -> Stores {
    let specs = functions
        .iter()
        .enumerate()
        .map(|(i, function)| (name(i), function.clone()))
        .collect();
    Stores::new().with(
        Prodrome::Legacy,
        Member {
            specs,
            env: fpl::Env::new(),
        },
    )
}

/// A legacy chain with one `authored` event for each todo of `functions`.
fn chain(functions: &[Term]) -> Vec<prodrome::registers::Node<Event>> {
    let at = Datetime::new(2026, 8, 1, 0, 0, 0, 0).expect("a real instant");
    let mut prev = None;
    let mut objects = Vec::new();
    for (i, function) in functions.iter().enumerate() {
        let event = mk_authored(
            &name(i),
            at,
            "ada",
            "todo",
            at,
            "body",
            Some(function.clone()),
            vec![],
            "",
            "",
            "",
            None,
            vec![],
            vec![],
            "",
        )
        .expect("a valid event");
        let envelope = mk_sealed(prev, event);
        let hash = seal_hash(&envelope);
        prev = Some(hash.clone());
        objects.push((hash, envelope));
    }
    objects
        .into_iter()
        .collect::<Dag<Event>>()
        .nodes()
        .expect("a chain")
}

/// The best time of `ROUNDS` runs of `run`, and the answer of the last run.
/// A run that takes more than `LONG` is run once.
fn best<T>(mut run: impl FnMut() -> T) -> (Duration, T) {
    let start = Instant::now();
    let mut answer = run();
    let mut best = start.elapsed();
    for _ in 1..ROUNDS {
        if best > LONG {
            break;
        }
        let start = Instant::now();
        answer = run();
        best = best.min(start.elapsed());
    }
    (best, answer)
}

fn measure(shape: Shape, size: usize) {
    let functions = functions(shape, size);
    let set = stores(&functions);
    let nodes: Vec<Node> = (0..size)
        .map(|i| Node::new(Prodrome::Legacy, name(i)))
        .collect();
    let later = hour(size + 100);
    let (alone, on_loop) = best(|| {
        nodes
            .iter()
            .filter(|node| matches!(fpl::link(node, &set).at(later), fpl::Standing::OnLoop))
            .count()
    });
    let (shared, also) = best(|| {
        let mut links = fpl::Links::new(&set);
        nodes
            .iter()
            .filter(|node| matches!(links.link(node).at(later), fpl::Standing::OnLoop))
            .count()
    });
    assert_eq!(on_loop, also, "the links of one set answer as a link alone");
    let chain = chain(&functions);
    let now = Datetime::new(2026, 12, 1, 0, 0, 0, 0).expect("a real instant");
    let (entries, rows) = best(|| {
        view::entries(&chain, &prodrome::fpl::Library::new(), now, &Everything)
            .expect("folds")
            .len()
    });
    println!(
        "{shape:?} {size}: link of each todo alone {alone:?}, through one Links {shared:?} \
         ({on_loop} on a loop), view::entries {entries:?} ({rows} rows)"
    );
}

/// The shape that `text` names.
fn shape_of(text: &str) -> Shape {
    match text {
        "random" => Shape::Random,
        "chain" => Shape::Chain,
        "ring" => Shape::Ring,
        "unknown" => Shape::Unknown,
        other => panic!("no shape {other}"),
    }
}

/// With a shape and a size as arguments, the program measures them on a
/// thread with a stack of `STACK` bytes. With no argument, it runs itself
/// once for each shape and size, so that a stack that overflows ends only
/// that run.
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let [shape, size] = args.as_slice() {
        let (shape, size) = (shape_of(shape), size.parse().expect("a size"));
        thread::Builder::new()
            .stack_size(STACK)
            .spawn(move || measure(shape, size))
            .expect("a thread")
            .join()
            .expect("the measure ends");
        return;
    }
    let runs: &[(&str, &[usize])] = &[
        ("random", &[200, 2_000, 10_000]),
        ("chain", &[100, 1_000, 10_000]),
        ("ring", &[10, 50, 200]),
        ("unknown", &[200, 2_000, 10_000]),
    ];
    let me = std::env::current_exe().expect("the program's path");
    for (shape, sizes) in runs {
        for size in *sizes {
            let status = Command::new(&me)
                .args([shape.to_string(), size.to_string()])
                .status()
                .expect("the program runs");
            if !status.success() {
                println!("{shape} {size}: the run failed ({status}), as where the stack of {STACK} bytes overflows");
            }
        }
    }
}
