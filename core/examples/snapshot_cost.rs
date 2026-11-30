//! What a snapshot holds and what it costs (SPEC §7.2, "A snapshot"). Run BY
//! HAND, in release (`cargo run --release --example snapshot_cost -p
//! prodrome-core`); nothing under `cargo test` runs it.
//!
//! The program measures generated data only:
//!
//! - THE WORKED CASE of `docs/design-kernel-definitions.md`, section 6: the
//!   snapshot of `claim-9`, priced `claim(0.7, 0.4)`, in nodes and in bytes
//!   of its print.
//! - RANDOM SETS of 200 and 2,000 todos of the legacy chain, drawn by a
//!   seeded generator: each todo is a `Piecewise` of 1 to 3 pieces, and one
//!   piece is the `Least` of a `Flat` and of a reference to an earlier todo.
//!   For each set, the median and the largest snapshot of its todos, in
//!   nodes and in bytes.
//! - A CHAIN whose last todo links to a term at the bound of depth (SPEC §7,
//!   "Depth"): each todo is `Offset(0, Ref(previous))`. The program prints
//!   the best time of `ROUNDS` snapshots of that todo, which is refused
//!   because its print nests deeper than a stored event holds, and of the
//!   deepest todo of the chain whose snapshot is written, each through a
//!   new `fpl::Links`.

use std::time::{Duration, Instant};

use prodrome::fpl::{self, Closed, Links, Member, Node, Prodrome, Stores};
use prodrome::term::{Bodies, KernelF, Term, DEPTH};

const ROUNDS: usize = 5;

/// A generator of 64-bit numbers (xorshift64*), so that every run draws the
/// same sets.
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
    fpl::parse_iso("2026-09-01T00:00:00").expect("an instant")
        + chrono::Duration::hours(i64::try_from(n).expect("a small number"))
}

fn flat(value: f64) -> Term {
    fpl::mk_flat(value).expect("a fulfillment")
}

fn reference(i: usize) -> Term {
    fpl::mk_ref(format!("t{i}")).expect("a todo id")
}

fn stores(functions: Vec<Term>) -> Stores {
    Stores::new().with(
        Prodrome::Legacy,
        Member {
            specs: functions
                .into_iter()
                .enumerate()
                .map(|(i, term)| (format!("t{i}"), term))
                .collect(),
            env: fpl::Env::new(),
        },
    )
}

fn random(size: usize, draw: &mut Draw) -> Vec<Term> {
    (0..size)
        .map(|i| {
            let pieces = 1 + draw.below(3);
            let with = draw.below(pieces);
            let mut terms: Vec<Term> = (0..pieces)
                .map(|piece| {
                    let value = flat(0.1 + 0.8 * (draw.below(100) as f64) / 100.0);
                    if piece == with && i > 0 {
                        fpl::mk_least(vec![value, reference(draw.below(i))]).expect("two members")
                    } else {
                        value
                    }
                })
                .collect();
            let head = terms.remove(0);
            let knots = terms
                .into_iter()
                .enumerate()
                .map(|(k, term)| (hour(24 * (k + 1) + draw.below(24)), term))
                .collect();
            fpl::mk_piecewise(head, knots).expect("increasing instants")
        })
        .collect()
}

fn nodes(term: &Term) -> usize {
    Closed::of(term)
        .expect("a snapshot is closed")
        .cata(|layer: KernelF<usize>| 1 + layer.children().into_iter().sum::<usize>())
}

/// The median and the largest of `sizes`.
fn spread(mut sizes: Vec<usize>) -> (usize, usize) {
    sizes.sort_unstable();
    (sizes[sizes.len() / 2], sizes[sizes.len() - 1])
}

fn best(mut run: impl FnMut()) -> Duration {
    (0..ROUNDS)
        .map(|_| {
            let started = Instant::now();
            run();
            started.elapsed()
        })
        .min()
        .expect("a round")
}

fn worked_case() {
    let body = |text: &str| fpl::parse_body(text).expect("a body");
    let not = body("Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))");
    let n = not.hash().clone();
    let or = body(&format!("Call(definition='{n}', args=(Conj(terms=(Call(definition='{n}', args=(Arg(index=0, sort='term'),)), Call(definition='{n}', args=(Arg(index=1, sort='term'),))), p=0.0),))"));
    let o = or.hash().clone();
    let claim = body(&format!("Call(definition='{o}', args=(Flat(value=Arg(index=0, sort='unit')), Call(definition='{n}', args=(Flat(value=Arg(index=1, sort='unit')),))))"));
    let call = fpl::parse_term(&format!(
        "Call(definition='{}', args=(0.7, 0.4))",
        claim.hash()
    ))
    .expect("a call");
    let set = stores(vec![call]).defining(
        Prodrome::Legacy,
        Bodies::new().with(not).with(or).with(claim),
    );
    let taken = fpl::snapshot(&mut Links::new(&set), &Node::new(Prodrome::Legacy, "t0"))
        .expect("a snapshot")
        .into_term();
    println!(
        "the worked case: {} nodes, {} bytes",
        nodes(&taken),
        fpl::print_term(&taken).len()
    );
}

fn main() {
    worked_case();
    let mut draw = Draw(0x9e37_79b9_7f4a_7c15);
    for size in [200, 2_000] {
        let set = stores(random(size, &mut draw));
        let mut links = Links::new(&set);
        let mut sizes = Vec::new();
        let mut bytes = Vec::new();
        for i in 0..size {
            let taken = fpl::snapshot(&mut links, &Node::new(Prodrome::Legacy, format!("t{i}")))
                .expect("a set with no loop has a snapshot of each todo")
                .into_term();
            sizes.push(nodes(&taken));
            bytes.push(fpl::print_term(&taken).len());
        }
        let (median, largest) = spread(sizes);
        let (median_bytes, largest_bytes) = spread(bytes);
        println!(
            "{size} random todos: median {median} nodes, {median_bytes} bytes; largest {largest} nodes, {largest_bytes} bytes"
        );
    }
    // `t0` is a `Flat` and each later todo an `Offset` over the one before,
    // so the link of `tn` is a term of depth `n`, whose print nests `n + 1`
    // levels. The link of `t(DEPTH)` is at the bound of depth, and its
    // snapshot is refused, because its print nests deeper than a stored
    // event holds; `t(TERM_NESTING - 1)` is the deepest that is written.
    let chain: Vec<Term> = (0..=DEPTH)
        .map(|i| match i {
            0 => flat(0.5),
            i => fpl::mk_offset(0.0, reference(i - 1)).expect("an offset"),
        })
        .collect();
    let set = stores(chain);
    for n in [DEPTH, fpl::TERM_NESTING - 1] {
        let last = Node::new(Prodrome::Legacy, format!("t{n}"));
        let mut answer = String::new();
        let time = best(|| {
            answer = match fpl::snapshot(&mut Links::new(&set), &last) {
                Ok(taken) => format!("a term of depth {}", taken.term().depth()),
                Err(why) => format!("refused: {why:?}"),
            };
        });
        println!(
            "the snapshot of t{n}, through a new Links: {answer}, in {:.2} ms",
            time.as_secs_f64() * 1e3
        );
    }
}
