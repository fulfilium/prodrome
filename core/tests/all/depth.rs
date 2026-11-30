//! Laws 119 to 121 (SPEC §7, "Depth"): the bound on the depth of a term.
//! Every term that the smart constructors, the parse, `expand` and the link
//! give is within the bound; a term or a link beyond the bound is a finding,
//! and never another number; and no reader overflows a stack of one MiB on a
//! term at the bound.
//!
//! The terms are of three shapes, one layer for each step: `Least(Flat, t)`,
//! `Shift(1 hour, t)`, which the evaluator reads at another instant, and
//! `Piecewise(Flat, [(hour i, Offset(0, t))])`, a nest of schedules that no
//! smart constructor splices.

use std::thread;

use prodrome::breaks;
use prodrome::chain;
use prodrome::fpl::{
    self, mk_flat, mk_least, mk_offset, mk_piecewise, mk_ref, mk_shift, parse_term, print_term,
    Env, FplError, Instant, Member, Nesting, Node, Prodrome, Standing, Stores,
};
use prodrome::observe::{self, Observation};
use prodrome::term::{
    expand, Argument, Closed, Expanded, ExpandedF, KernelF, Term, TermF, Unexpanded, DEPTH, LIMIT,
};
use proptest::prelude::*;

use crate::common::calls::{call, library, term as literal};
use crate::common::cases::cases;
use crate::common::terms::{a_term, an_env, an_open_term, moment};

/// The stack of the main thread of a program built for
/// `wasm32-unknown-unknown`: one MiB.
const STACK: usize = 1 << 20;

#[derive(Debug, Clone, Copy)]
enum Shape {
    Least,
    Shift,
    Piecewise,
}

const SHAPES: [Shape; 3] = [Shape::Least, Shape::Shift, Shape::Piecewise];

fn flat() -> Term {
    mk_flat(0.5).expect("0.5 is a unit")
}

/// One layer of `shape` over `inner`, at step `i`, by the smart
/// constructors.
fn layer(shape: Shape, i: usize, inner: Term) -> Result<Term, FplError> {
    let hours = i64::try_from(i).expect("a step fits an i64");
    match shape {
        Shape::Least => mk_least(vec![flat(), inner]),
        Shape::Shift => mk_shift(chrono::Duration::hours(1), inner),
        Shape::Piecewise => mk_piecewise(flat(), vec![(moment(hours), mk_offset(0.0, inner)?)]),
    }
}

/// The term of `shape` of depth `depth`, by the smart constructors.
fn term(shape: Shape, depth: usize) -> Result<Term, FplError> {
    (0..depth)
        .rev()
        .try_fold(flat(), |inner, i| layer(shape, i, inner))
}

/// The closed term of `shape` of depth `depth`, built without a smart
/// constructor and without recursion: the judge of what a link gives.
fn closed(shape: Shape, depth: usize) -> Closed {
    let flat = || Closed::new(KernelF::Flat { value: 0.5 });
    (0..depth).rev().fold(flat(), |inner, i| {
        let hours = i64::try_from(i).expect("a step fits an i64");
        Closed::new(match shape {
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
                        moment(hours),
                        Closed::new(KernelF::Offset {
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

/// A chain of `length` todos of `shape`, `t0` to `t(length - 1)`: each todo
/// is one layer over a reference to the next, and the last is one layer over
/// a `Flat`. So the link of `t(i)` has the depth `length - i`.
fn chain_of(shape: Shape, length: usize) -> Stores {
    let specs = (0..length)
        .map(|i| {
            let next = if i + 1 == length {
                flat()
            } else {
                mk_ref(format!("t{}", i + 1)).expect("a todo id")
            };
            let spec = layer(shape, i, next).expect("a layer over a leaf");
            (format!("t{i}"), spec)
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

/// `f` on a thread with a stack of one MiB.
fn on_one_mib<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(STACK)
            .spawn_scoped(scope, f)
            .expect("a thread")
            .join()
            .unwrap_or_else(|_| panic!("the reader panicked on a stack of one MiB"))
    })
}

/// The depth of `term` by its definition (SPEC §7, "Depth"), by recursion:
/// the judge of the depth that each node holds.
fn judged(term: &Term) -> usize {
    let own = match term.out() {
        TermF::Kernel(KernelF::Piecewise(_)) => 0,
        TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => 1,
    };
    term.out()
        .children()
        .into_iter()
        .map(judged)
        .max()
        .map_or(0, |deepest| deepest + own)
}

/// The number of `After` layers on the path of `term` that holds the most.
fn afters(term: &Closed) -> usize {
    let own = usize::from(matches!(term.out(), KernelF::After { .. }));
    own + term
        .out()
        .children()
        .into_iter()
        .map(afters)
        .max()
        .unwrap_or(0)
}

/// Law 119: the smart constructors build each shape at the bound and refuse
/// it one level deeper, with the depth in the refusal.
#[test]
fn the_smart_constructors_keep_the_bound() {
    for shape in SHAPES {
        let within = term(shape, DEPTH).unwrap_or_else(|e| panic!("{shape:?}: {e}"));
        assert_eq!(within.depth(), DEPTH, "{shape:?}");
        let refused = layer(shape, 0, within).expect_err("a term one level too deep");
        assert!(
            refused.0.contains(&format!("{}", DEPTH + 1)),
            "{shape:?}: {refused}"
        );
    }
}

/// `depth` offsets of 0 over `leaf`: each offset is one level of the
/// literal, because its field `delta` is a number.
fn offsets(depth: usize, leaf: Term) -> Term {
    (0..depth).fold(leaf, |inner, _| {
        mk_offset(0.0, inner).expect("an offset within the bound")
    })
}

/// Law 119: the parse gives no term deeper than 128, the depth of the
/// deepest literal that the grammar admits, and so no stored term is beyond
/// the bound. A chain of 128 offsets over `Absent()`, a leaf with no field,
/// parses; a chain of 129 does not, and nor does a chain of 128 over a
/// `Flat`, whose value is one level deeper still.
#[test]
fn the_parse_gives_no_term_deeper_than_the_literal() {
    let deepest = offsets(128, fpl::mk_absent());
    let parsed = parse_term(&print_term(&deepest)).expect("128 offsets parse");
    assert_eq!(parsed, deepest);
    assert_eq!(parsed.depth(), 128);
    for deeper in [offsets(129, fpl::mk_absent()), offsets(128, flat())] {
        assert!(parse_term(&print_term(&deeper)).is_err());
    }
    const { assert!(128 < DEPTH) };
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 119: each node holds the depth of its definition, the normal
    /// form never makes a term deeper, and the chain compiler makes it at
    /// most one level deeper for each `After` on a path. `children` gives
    /// the children of `traverse`, in its order.
    #[test]
    fn the_normal_form_never_makes_a_term_deeper(t in a_term(), env in an_env()) {
        prop_assert_eq!(t.depth(), judged(&t));
        let mut traversed = Vec::new();
        t.out().map(|child| traversed.push(child));
        prop_assert_eq!(t.out().children(), traversed);
        let closed = Closed::of(&t).expect("a closed term");
        prop_assert_eq!(closed.depth(), t.depth());
        prop_assert!(closed.normalize().depth() <= closed.depth());
        let compiled = chain::compile(&closed, &env).into_term();
        prop_assert!(compiled.depth() <= closed.depth() + afters(&closed));
    }

    /// Law 119: an open term holds the depth of its definition, and its
    /// expansion with no call is the same depth.
    #[test]
    fn an_open_term_holds_its_depth(t in an_open_term()) {
        prop_assert_eq!(t.depth(), judged(&t));
        let expanded = expand(&t, &library().all(), LIMIT);
        prop_assert_eq!(expanded.depth(), t.depth());
    }
}

/// The call of `n(k)` of the test library over `Flat(0.5)`, the depth of
/// its expansion, `2^k` offsets over the flat, and the nesting of its plain
/// expansion with each call kept as a node. A call of `n(k)` is one level
/// above the expansion of `n(k-1)` over a call of `n(k-1)`, so it nests
/// `N(k) = 1 + 2 N(k-1)` levels above its argument, with `N(0) = 2` (the
/// call and the offset): `3 · 2^k - 1`, and one more for the flat.
fn nest(k: usize) -> (Term, usize, usize) {
    (
        call(&library().nest[k], &[literal(&flat())]),
        1 << k,
        3 * (1 << k),
    )
}

/// Law 119: a call whose plain expansion nests deeper than the bound does
/// not expand, with the finding `TooDeep`, and a call within the bound
/// expands to the term of its plain expansion. The nesting counts the call
/// of the term as level 1 and each call that a body makes as one level, so
/// that a chain of calls that writes no layer is bounded too.
#[test]
fn a_call_that_nests_too_deep_does_not_expand() {
    let bodies = library().all();
    for k in 0..=8 {
        let (call, offsets, nesting) = nest(k);
        let expanded = on_one_mib(|| expand(&call, &bodies, LIMIT));
        match expanded.finding() {
            None => {
                assert!(nesting <= DEPTH, "n{k} nests {nesting}");
                assert_eq!(expanded.depth(), offsets, "n{k}");
            }
            Some(Unexpanded::TooDeep(hash)) => {
                assert!(nesting > DEPTH, "n{k} nests {nesting}");
                assert_eq!(&hash, library().nest[k].hash());
                assert!(matches!(expanded.out(), ExpandedF::Unexpanded(_)));
            }
            Some(other) => panic!("n{k}: {other}"),
        }
    }
    let deep = Term::new(TermF::Call {
        definition: library().identity.hash().clone(),
        args: vec![Argument::Term(term(Shape::Shift, DEPTH).expect("a term"))],
    });
    assert!(matches!(
        expand(&deep, &bodies, LIMIT).finding(),
        Some(Unexpanded::TooDeep(_))
    ));
    assert!(matches!(
        prodrome::term::mk_call(
            &bodies,
            library().identity.hash().clone(),
            vec![Argument::Term(term(Shape::Shift, DEPTH).expect("a term"))],
        ),
        Err(Unexpanded::TooDeep(_))
    ));
}

/// What the link of `t(i)` of a chain of `length` todos reads at `at`: the
/// value of the closed term of depth `length - i` built by hand, where that
/// depth is within the bound, and a stretch that does not link for a term
/// too deep, and nothing else, where it is beyond.
fn chain_reads_as_built(shape: Shape, length: usize, stores: &Stores, i: usize, at: Instant) {
    let node = Node::new(Prodrome::Legacy, format!("t{i}"));
    let linked = fpl::link(&node, stores);
    let depth = length - i;
    match linked.at(at) {
        Standing::Term(term) => {
            assert!(
                depth <= DEPTH,
                "{shape:?} t{i} of {length} links at depth {depth}"
            );
            assert!(term.depth() <= DEPTH);
            let built = closed(shape, depth);
            assert_eq!(
                fpl::fulfillment(term, at, &Env::new()),
                fpl::fulfillment(&built, at, &Env::new()),
                "{shape:?} t{i} of {length}"
            );
        }
        Standing::Unknown(unknown) => {
            assert!(
                depth > DEPTH,
                "{shape:?} t{i} of {length} does not link: {unknown:?}"
            );
            assert!(unknown.nodes.is_empty() && unknown.calls.is_empty());
            assert_eq!(unknown.nesting, Nesting::TooDeep);
        }
        Standing::OnLoop => panic!("{shape:?} t{i} of {length} is on a loop"),
    }
}

/// Law 120: a link deeper than the bound does not link, with the finding of
/// a term too deep, and never reads another number. For chains of each
/// shape around the bound and far beyond it, on a stack of one MiB, the
/// link of each todo reads the value of the term built by hand where its
/// depth is within the bound, and does not link where it is beyond.
#[test]
fn a_chain_deeper_than_the_bound_does_not_link() {
    for shape in SHAPES {
        for length in [DEPTH - 1, DEPTH, DEPTH + 1, DEPTH + 2, 3_000] {
            let stores = chain_of(shape, length);
            on_one_mib(|| {
                let probes = [0, 1, length - DEPTH.min(length), length / 2, length - 1];
                for i in probes {
                    for at in [moment(-1), moment(0), moment(2), moment(5_000)] {
                        chain_reads_as_built(shape, length, &stores, i, at);
                    }
                }
            });
        }
    }
}

/// Law 120, through `link_term`: a term that reads the head of a chain too
/// deep does not link, and one that reads a todo within the bound links.
#[test]
fn a_term_that_reads_a_chain_too_deep_does_not_link() {
    let length = DEPTH + 5;
    let stores = chain_of(Shape::Least, length);
    let reader = |i: usize| {
        mk_least(vec![flat(), mk_ref(format!("t{i}")).expect("a todo id")]).expect("a term")
    };
    on_one_mib(|| {
        let linked = fpl::link_term(&reader(0), &Prodrome::Legacy, &stores);
        assert!(matches!(
            linked.at(moment(0)),
            Standing::Unknown(unknown) if unknown.nesting == Nesting::TooDeep
        ));
        let linked = fpl::link_term(&reader(length - DEPTH + 1), &Prodrome::Legacy, &stores);
        assert!(matches!(linked.at(moment(0)), Standing::Term(t) if t.depth() == DEPTH));
    });
}

/// Each reader of a closed term, once, on `term` at `now`.
fn read_closed(term: &Closed, now: Instant) {
    let env = Env::new();
    let copy = term.clone();
    assert!(copy == *term);
    drop(copy);
    let _ = fpl::fulfillment(term, now, &env);
    let _ = fpl::explained(term, now, &env);
    let _ = breaks::breakpoints(term);
    let _ = observe::next_change(term, now, &env, Observation::PERCENT);
    let _ = term.normalize();
    let _ = chain::compile(term, &env);
    let printed = term.term();
    let _ = printed.hash();
    let _ = print_term(&printed);
}

/// Law 121: no reader overflows a stack of one MiB on a term at the bound.
/// For each shape, at the bound: the print and the hash of the term, the
/// parse of the deepest print that the grammar admits, `Closed::of`, the
/// clone, the comparison and the drop, the normal form, the fulfillment, the
/// explanation, the breakpoints, the next change, the chain compiler; and
/// the link of the chain whose head is at the bound, and the expansion of a
/// call that nests to the bound.
#[test]
fn no_reader_overflows_a_stack_of_one_mib_at_the_bound() {
    let now = moment(DEPTH as i64 / 2);
    for shape in SHAPES {
        let t = term(shape, DEPTH).expect("a term at the bound");
        let text = print_term(&offsets(128, fpl::mk_absent()));
        let stores = chain_of(shape, DEPTH);
        on_one_mib(|| {
            let closed = Closed::of(&t).expect("a closed term");
            read_closed(&closed, now);
            let _ = parse_term(&text);
            let linked = fpl::link(&Node::new(Prodrome::Legacy, "t0"), &stores);
            let Standing::Term(head) = linked.at(now) else {
                panic!("{shape:?}: the head of a chain at the bound links");
            };
            assert_eq!(head.depth(), DEPTH);
            read_closed(head, now);
        });
    }
    // Two calls that nest to the bound: `n6` over a flat, whose expansion
    // passes through the most calls, and `identity` (level 1) over a chain
    // of shifts whose root stands at level 2, the deepest expansion.
    let bodies = library().all();
    let (nested, _, nesting) = nest(6);
    assert_eq!(nesting, DEPTH);
    let identity = Term::new(TermF::Call {
        definition: library().identity.hash().clone(),
        args: vec![Argument::Term(
            term(Shape::Shift, DEPTH - 2).expect("a term"),
        )],
    });
    for call in [nested, identity] {
        on_one_mib(|| {
            let expanded: Expanded = expand(&call, &bodies, LIMIT);
            assert_eq!(expanded.finding(), None);
            let closed = expanded.closed().expect("a closed term");
            read_closed(&closed, now);
        });
    }
}
