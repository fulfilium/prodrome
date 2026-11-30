//! The depth of a term at which each reader of a term overflows a stack of
//! one MiB. Run BY HAND (`cargo run --example term_depth -p prodrome-core`,
//! and again with `--release`); nothing under `cargo test` runs it.
//!
//! A program built for `wasm32-unknown-unknown` has a stack of one MiB, the
//! smallest stack of any target that reads a term. The program generates
//! three shapes of term in memory, each with one layer for each step:
//!
//! - LEAST: `Least(Flat(0.5), t)`, the link of a chain of todos
//!   `t(i) = Least(Flat, Ref(t(i+1)))`.
//! - SHIFT: `Shift(1 hour, t)`, which the evaluator reads at another instant.
//! - PIECEWISE: `Piecewise(Flat(0.5), [(hour i, Offset(0, t))])`, a nest of
//!   schedules that no smart constructor splices.
//!
//! For each reader and each shape, the program finds the greatest depth at
//! which the reader returns on a thread with a stack of one MiB. The terms
//! are built with `Term::new` and `Closed::new`, which check nothing, so
//! that a reader is measured past the bound on the depth of a term; the
//! reader `construct` builds them by the smart constructors. Each try
//! runs in a child process, because an overflow aborts the process. The
//! search doubles the depth until a try fails or the depth passes `CAP`,
//! and then bisects. A reader that refuses a term (the parse, the link,
//! `expand`) refuses it with a value, and the program prints the depth from
//! which it refuses.
//!
//! The terms are built without recursion, and each try forgets its terms
//! and its answer, so that only the reader runs on the small stack. The
//! reader `drop` measures the drop of a closed term alone.

use std::mem::forget;
use std::process::{exit, Command};
use std::thread;

use prodrome::breaks;
use prodrome::chain;
use prodrome::fpl::{self, Env, Member, Node, Prodrome, Stores};
use prodrome::observe::{self, Observation};
use prodrome::term::{expand, Bodies, Body, Closed, KernelF, Term, TermF};

/// The stack of the main thread of a Rust program built for
/// `wasm32-unknown-unknown`: one MiB.
const STACK: usize = 1 << 20;
/// The greatest depth that the search tries.
const CAP: usize = 1 << 17;

/// The exit status of a try that returned, and of one whose reader refused
/// the term with a value.
const RETURNED: i32 = 0;
const REFUSED: i32 = 3;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    Least,
    Shift,
    Piecewise,
}

const SHAPES: [Shape; 3] = [Shape::Least, Shape::Shift, Shape::Piecewise];

const READERS: [&str; 18] = [
    "construct",
    "parse",
    "print",
    "hash",
    "clone",
    "drop",
    "eq",
    "normalize",
    "fulfillment",
    "explain",
    "breakpoints",
    "range",
    "compile",
    "link",
    "lacks",
    "loop-path",
    "expand",
    "closed-of",
];

fn hour(n: usize) -> fpl::Instant {
    let n = i64::try_from(n).expect("a depth fits an i64");
    fpl::parse_iso("2026-09-01T00:00:00").expect("an instant") + chrono::Duration::hours(n)
}

fn flat() -> Term {
    fpl::mk_flat(0.5).expect("0.5 is a unit")
}

/// One layer of `shape` over `inner`, at step `i`.
fn layer(shape: Shape, i: usize, inner: Term) -> Term {
    match shape {
        Shape::Least => fpl::mk_least(vec![flat(), inner]),
        Shape::Shift => fpl::mk_shift(chrono::Duration::hours(1), inner),
        Shape::Piecewise => fpl::mk_piecewise(
            flat(),
            vec![(hour(i), fpl::mk_offset(0.0, inner).expect("an offset"))],
        ),
    }
    .expect("a layer of a shape")
}

/// The term of `shape` with `depth` layers above a leaf, built by the smart
/// constructors, or `None` where one refuses it.
fn constructed(shape: Shape, depth: usize) -> Option<Term> {
    (0..depth).rev().try_fold(flat(), |inner, i| {
        let hours = i64::try_from(i).expect("a depth fits an i64");
        match shape {
            Shape::Least => fpl::mk_least(vec![flat(), inner]),
            Shape::Shift => fpl::mk_shift(chrono::Duration::hours(1), inner),
            Shape::Piecewise => fpl::mk_offset(0.0, inner).and_then(|offset| {
                fpl::mk_piecewise(
                    flat(),
                    vec![(hour(0) + chrono::Duration::hours(hours), offset)],
                )
            }),
        }
        .ok()
    })
}

/// The term of `shape` with `depth` layers above `leaf`, of a stage whose
/// node `node` builds without a check and without recursion, so that a
/// reader can be measured past the bound on the depth of a term.
fn layered<T>(shape: Shape, depth: usize, leaf: T, node: impl Fn(KernelF<T>) -> T) -> T {
    let flat = || node(KernelF::Flat { value: 0.5 });
    (0..depth).rev().fold(leaf, |inner, i| {
        node(match shape {
            Shape::Least => KernelF::Least {
                terms: vec![flat(), inner],
            },
            Shape::Shift => KernelF::Shift {
                delta: chrono::Duration::hours(1),
                term: inner,
            },
            Shape::Piecewise => KernelF::Piecewise(
                prodrome::schedule::Schedule::new(
                    flat(),
                    vec![(
                        hour(i),
                        node(KernelF::Offset {
                            delta: 0.0,
                            term: inner,
                        }),
                    )],
                )
                .expect("one knot"),
            ),
        })
    })
}

fn term(shape: Shape, depth: usize, leaf: Term) -> Term {
    layered(shape, depth, leaf, |layer| Term::new(TermF::Kernel(layer)))
}

/// The closed term of `shape` with `depth` layers, built without the fold of
/// `Closed::of`.
fn closed(shape: Shape, depth: usize, leaf: Closed) -> Closed {
    layered(shape, depth, leaf, Closed::new)
}

fn closed_flat() -> Closed {
    Closed::new(KernelF::Flat { value: 0.5 })
}

/// A chain of `depth` todos of `shape`, each reading the next.
fn chain_stores(shape: Shape, depth: usize) -> Stores {
    let specs = (0..depth)
        .map(|i| {
            let next = if i + 1 == depth {
                flat()
            } else {
                fpl::mk_ref(format!("t{}", i + 1)).expect("a todo id")
            };
            (format!("t{i}"), layer(shape, i, next))
        })
        .collect();
    Stores::new().with(
        Prodrome::Legacy,
        Member {
            specs,
            env: Env::new(),
        },
    )
}

/// The body of one layer of `shape` over its parameter 0.
fn base_body(shape: Shape) -> Body {
    let text = match shape {
        Shape::Least => "Least(terms=(Flat(value=0.5), Arg(index=0, sort='term')))",
        Shape::Shift => "Shift(delta=timedelta(hours=1), term=Arg(index=0, sort='term'))",
        Shape::Piecewise => {
            "Piecewise(head=Flat(value=0.5), pieces=(Piece(at=datetime(2026, 9, 1), \
             term=Offset(delta=0.0, term=Arg(index=0, sort='term'))),))"
        }
    };
    fpl::parse_body(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// The bodies `d0` to `d17` of `shape`: `d0` is one layer, and `d(k+1)`
/// calls `d(k)` twice, so that a call of `d(k)` expands to `2^k` layers. The
/// call of the term is a call of `d(k)` for each binary digit of `depth`.
fn expansion(shape: Shape, depth: usize) -> (Bodies, Term) {
    let mut family = vec![base_body(shape)];
    for _ in 0..17 {
        let h = family.last().expect("a body").hash().clone();
        let text = format!(
            "Call(definition='{h}', args=(Call(definition='{h}', \
             args=(Arg(index=0, sort='term'),)),))"
        );
        family.push(fpl::parse_body(&text).unwrap_or_else(|e| panic!("{text}: {e}")));
    }
    let mut term = flat();
    for (k, body) in family.iter().enumerate() {
        if depth & (1 << k) != 0 {
            term = Term::new(prodrome::term::TermF::Call {
                definition: body.hash().clone(),
                args: vec![prodrome::term::Argument::Term(term)],
            });
        }
    }
    let bodies = family.into_iter().collect();
    (bodies, term)
}

/// Runs `reader` on a term of `shape` with `depth` layers, on a stack of one
/// MiB, and exits with its status.
fn probe(reader: &str, shape: Shape, depth: usize) -> ! {
    let now = hour(depth / 2);
    let env = Env::new();
    let status = thread::scope(|scope| {
        let job: Box<dyn FnOnce() -> i32 + Send> = match reader {
            "construct" => Box::new(move || match constructed(shape, depth) {
                Some(term) => {
                    forget(term);
                    RETURNED
                }
                None => REFUSED,
            }),
            "parse" => {
                let text = fpl::print_term(&term(shape, depth, flat()));
                Box::new(move || match fpl::parse_term(&text) {
                    Ok(term) => {
                        forget(term);
                        RETURNED
                    }
                    Err(_) => REFUSED,
                })
            }
            "print" => {
                let term = term(shape, depth, flat());
                Box::new(move || {
                    forget(fpl::print_term(&term));
                    forget(term);
                    RETURNED
                })
            }
            "hash" => {
                let term = term(shape, depth, flat());
                Box::new(move || {
                    forget(term.hash());
                    forget(term);
                    RETURNED
                })
            }
            "closed-of" => {
                let term = term(shape, depth, flat());
                Box::new(move || {
                    forget(Closed::of(&term));
                    forget(term);
                    RETURNED
                })
            }
            "clone" | "drop" | "eq" | "normalize" | "fulfillment" | "explain" | "breakpoints"
            | "compile" => {
                let one = closed(shape, depth, closed_flat());
                let other = closed(shape, depth, closed_flat());
                let reader = reader.to_owned();
                Box::new(move || {
                    match reader.as_str() {
                        "clone" => forget(one.clone()),
                        "drop" => {
                            drop(other);
                            forget(one);
                            return RETURNED;
                        }
                        "eq" => assert!(one == other),
                        "normalize" => forget(one.normalize()),
                        "fulfillment" => {
                            std::hint::black_box(fpl::fulfillment(&one, now, &env));
                        }
                        "explain" => forget(fpl::explained(&one, now, &env)),
                        "breakpoints" => forget(breaks::breakpoints(&one)),
                        _ => forget(chain::compile(&one, &env)),
                    }
                    forget(one);
                    forget(other);
                    RETURNED
                })
            }
            "range" => {
                // A `Within` at the bottom takes the term off the exact
                // fragment, so that the answer reads the enclosure.
                let within = Closed::new(KernelF::Within {
                    window: chrono::Duration::hours(1),
                    p: 0.0,
                    term: closed_flat(),
                });
                let one = closed(shape, depth, within);
                Box::new(move || {
                    std::hint::black_box(observe::next_change(
                        &one,
                        now,
                        &env,
                        Observation::PERCENT,
                    ));
                    forget(one);
                    RETURNED
                })
            }
            "link" => {
                let stores = chain_stores(shape, depth);
                Box::new(move || {
                    let linked = fpl::link(&Node::new(Prodrome::Legacy, "t0"), &stores);
                    let status = match linked.at(now) {
                        fpl::Standing::Term(_) => RETURNED,
                        fpl::Standing::OnLoop | fpl::Standing::Unknown(_) => REFUSED,
                    };
                    forget(linked);
                    forget(stores);
                    status
                })
            }
            "lacks" | "loop-path" => {
                let stores = chain_stores(shape, depth);
                let reader = reader.to_owned();
                Box::new(move || {
                    let node = Node::new(Prodrome::Legacy, "t0");
                    match reader.as_str() {
                        "lacks" => forget(fpl::lacks(&stores, &node, now)),
                        _ => forget(fpl::loop_path(&stores, &node, now)),
                    }
                    forget(stores);
                    RETURNED
                })
            }
            "expand" => {
                let (bodies, term) = expansion(shape, depth);
                Box::new(move || {
                    let expanded = expand(&term, &bodies, u128::MAX);
                    let status = match expanded.finding() {
                        None => RETURNED,
                        Some(_) => REFUSED,
                    };
                    forget(expanded);
                    forget(bodies);
                    forget(term);
                    status
                })
            }
            other => panic!("no reader {other}"),
        };
        thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, job)
            .expect("a thread")
            .join()
            .unwrap_or(1)
    });
    exit(status)
}

/// What one try of a reader at one depth gave.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Try {
    Returned,
    Refused,
    Overflowed,
    /// The try ran longer than `SLOW`, and the program stopped it.
    Slow,
}

/// The time after which a try is stopped.
const SLOW: std::time::Duration = std::time::Duration::from_secs(20);

fn tries(reader: &str, shape: Shape, depth: usize) -> Try {
    let mut child = Command::new(std::env::current_exe().expect("the program"))
        .args(["probe", reader, &format!("{shape:?}"), &depth.to_string()])
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("a child");
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().expect("a status") {
            return match status.code() {
                Some(RETURNED) => Try::Returned,
                Some(REFUSED) => Try::Refused,
                _ => Try::Overflowed,
            };
        }
        if start.elapsed() > SLOW {
            child.kill().expect("the child stops");
            child.wait().expect("the child is reaped");
            return Try::Slow;
        }
        thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// The greatest depth at which `reader` returns or refuses, where the
/// search met an overflow, and the first depth at which it refuses, where
/// the search met a refusal.
fn search(reader: &str, shape: Shape) -> (String, String) {
    let mut good = 1;
    let mut refused: Option<usize> = None;
    let mut stop = None;
    let mut depth = 2;
    while depth <= CAP {
        match tries(reader, shape, depth) {
            Try::Returned => {}
            Try::Refused => {
                refused = refused.or(Some(depth));
            }
            stopped @ (Try::Overflowed | Try::Slow) => {
                stop = Some((depth, stopped));
                break;
            }
        }
        good = depth;
        depth *= 2;
    }
    let overflow = match stop {
        None => format!("> {CAP}"),
        Some((_, Try::Slow)) => format!("slow past {good}"),
        Some((mut high, _)) => {
            while high - good > 1 {
                let mid = good + (high - good) / 2;
                match tries(reader, shape, mid) {
                    Try::Returned | Try::Refused => good = mid,
                    Try::Overflowed | Try::Slow => high = mid,
                }
            }
            format!("{}", good + 1)
        }
    };
    let refusal = match refused {
        None => "-".to_owned(),
        Some(mut high) => {
            // The first depth at which the reader refuses, by bisection
            // below the first refusal that the search met.
            let mut low = 1;
            while high - low > 1 {
                let mid = low + (high - low) / 2;
                match tries(reader, shape, mid) {
                    Try::Refused => high = mid,
                    Try::Returned | Try::Overflowed | Try::Slow => low = mid,
                }
            }
            format!("{high}")
        }
    };
    (overflow, refusal)
}

fn shape_of(name: &str) -> Shape {
    SHAPES
        .into_iter()
        .find(|shape| format!("{shape:?}") == name)
        .unwrap_or_else(|| panic!("no shape {name}"))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, probe_word, reader, shape, depth] = args.as_slice() {
        if probe_word == "probe" {
            probe(reader, shape_of(shape), depth.parse().expect("a depth"));
        }
    }
    let only: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    println!("| reader | shape | overflows at | refuses from |");
    println!("|---|---|---|---|");
    for reader in READERS {
        if !only.is_empty() && !only.contains(&reader) {
            continue;
        }
        for shape in SHAPES {
            let (overflow, refusal) = search(reader, shape);
            println!("| {reader} | {shape:?} | {overflow} | {refusal} |");
        }
    }
}
