//! Law 119 (SPEC §7.5, "Nesting"), for calls: the expansion of a call is no
//! deeper than the bound, `expand` refuses a call whose nesting passes the
//! bound with `TooDeep`, and no part of the expansion, the gas fold
//! included, takes a frame of the call stack for each body of a chain of
//! calls. Each expansion runs on a thread with a stack of one MiB.

use std::collections::BTreeMap;
use std::thread;

use prodrome::fpl::{self, mk_flat, parse_body, Env, Member, Node, Prodrome, Standing, Stores};
use prodrome::term::{
    expand, mk_body, mk_call, Argument, Bodies, Body, BodyF, Draft, Inadmissible, KernelF, Param,
    Span, Term, TermF, Unexpanded, DEPTH, LIMIT,
};

use crate::common::calls::library;

/// `f` on a thread with a stack of one MiB.
fn on_one_mib<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(1 << 20)
            .spawn_scoped(scope, f)
            .expect("a thread")
            .join()
            .unwrap_or_else(|_| panic!("the reader panicked on a stack of one MiB"))
    })
}

fn flat() -> Term {
    mk_flat(0.5).expect("0.5 is a unit")
}

fn body(text: &str) -> Body {
    parse_body(text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// The call of `definition` with the one term argument `arg`, built without
/// the parse, which refuses a literal deeper than 128 levels.
fn call_of(definition: &Body, arg: Term) -> Term {
    Term::new(TermF::Call {
        definition: definition.hash().clone(),
        args: vec![Argument::Term(arg)],
    })
}

/// The bodies `b0 = Arg(0)` and `b(k) = Call(b(k-1), (wrap(Arg(0)),))` for
/// `k` up to `length`: a chain of calls, each body one call of the one
/// below.
fn chain(length: usize, wrap: &str) -> Vec<Body> {
    let mut bodies = vec![body("Arg(index=0, sort='term')")];
    for _ in 0..length {
        let below = bodies.last().expect("a body").hash().clone();
        let argument = wrap.replace("ARG", "Arg(index=0, sort='term')");
        bodies.push(body(&format!(
            "Call(definition='{below}', args=({argument},))"
        )));
    }
    bodies
}

/// The set of one legacy store whose todo `t` is priced by `spec`, with
/// `bodies`.
fn store(spec: Term, bodies: Bodies) -> Stores {
    Stores::new()
        .with(
            Prodrome::Legacy,
            Member {
                specs: BTreeMap::from([("t".to_owned(), spec)]),
                env: Env::new(),
            },
        )
        .defining(Prodrome::Legacy, bodies)
}

/// What a call of the last body of `bodies` over a flat reads through
/// `expand`, through `mk_call`, and through the link of a store: the closed
/// term of depth `depth` where `expands`, and the finding `finding`
/// otherwise.
fn reads(bodies: &[Body], expands: bool, depth: usize, finding: &Unexpanded) {
    let last = bodies.last().expect("a body");
    let held: Bodies = bodies.iter().cloned().collect();
    let call = call_of(last, flat());
    on_one_mib(|| {
        let expanded = expand(&call, &held, LIMIT);
        let linked = fpl::link(
            &Node::new(Prodrome::Legacy, "t"),
            &store(call.clone(), held.clone()),
        );
        let made = mk_call(&held, last.hash().clone(), vec![Argument::Term(flat())]);
        assert!(expanded.depth() <= DEPTH);
        if expands {
            assert_eq!(expanded.finding(), None, "{} bodies", bodies.len());
            assert_eq!(expanded.depth(), depth);
            assert!(matches!(linked.at(fpl::FIRST), Standing::Term(_)));
            assert!(made.is_ok());
        } else {
            assert_eq!(expanded.finding().as_ref(), Some(finding));
            assert!(matches!(
                linked.at(fpl::FIRST),
                Standing::Unknown(unknown) if unknown.calls.contains(finding)
            ));
            assert_eq!(made.err().as_ref(), Some(finding));
        }
    });
}

/// Law 119: a linear chain of calls, `b(k) = Call(b(k-1), (Arg(0),))`. The
/// call of `b(n)` is level 1, the body of each `b(k)` one level below the
/// call of it, and the argument stands at the level of `b0`'s parameter,
/// `n + 2`: so the call expands to its argument exactly where `n + 2` is
/// within the bound, and is `TooDeep` beyond it, through `expand`,
/// `mk_call` and the link of a store, also for a chain of 5,000 bodies.
/// Where a body far down the chain is not held, the call names it
/// (`Undefined`), whatever the length of the chain.
#[test]
fn a_chain_of_calls_nests_within_the_bound_or_is_too_deep() {
    for length in [DEPTH - 3, DEPTH - 2, DEPTH - 1, DEPTH, DEPTH + 1, 5_000] {
        let bodies = chain(length, "ARG");
        let last = bodies.last().expect("a body").hash().clone();
        reads(&bodies, length + 2 <= DEPTH, 0, &Unexpanded::TooDeep(last));
    }
    let bodies = chain(5_000, "ARG");
    let unheld = bodies[0].hash().clone();
    let held: Vec<Body> = bodies[1..].to_vec();
    reads(&held, false, 0, &Unexpanded::Undefined(unheld));
}

/// Law 119: a chain of drafted arguments, `d(k) = Call(d(k-1), (Offset(0,
/// Arg(0)),))`. Each body passes its argument on inside one more offset, so
/// the parameter of `d0` reads a drafted argument that reads another, `n`
/// deep, and the flat stands at level `2n + 2`: the call expands to `n`
/// offsets over the flat exactly where `2n + 2` is within the bound.
#[test]
fn a_chain_of_drafted_arguments_nests_within_the_bound_or_is_too_deep() {
    let half = (DEPTH - 2) / 2;
    for length in [half - 1, half, half + 1] {
        let bodies = chain(length, "Offset(delta=0.0, term=ARG)");
        let last = bodies.last().expect("a body").hash().clone();
        reads(
            &bodies,
            2 * length + 2 <= DEPTH,
            length,
            &Unexpanded::TooDeep(last),
        );
    }
}

/// `n` shifts of one hour over `inner`, built without the smart
/// constructors, so that a term past the bound can stand around a call.
fn shifts(n: usize, inner: Term) -> Term {
    (0..n).fold(inner, |inner, _| {
        Term::new(TermF::Kernel(KernelF::Shift {
            delta: chrono::Duration::hours(1),
            term: inner,
        }))
    })
}

/// The body of `n` shifts of one hour over its parameter, built without
/// the parse, which refuses a literal deeper than 128 levels.
fn shift_body(n: usize) -> Body {
    let draft = (0..n).fold(Draft::new(BodyF::Arg(Param(0))), |inner, _| {
        Draft::new(BodyF::Kernel(KernelF::Shift {
            delta: Span::Lit(chrono::Duration::hours(1)),
            term: inner,
        }))
    });
    mk_body(draft).expect("a body within the bound")
}

/// Law 119: a call of the term starts at the level of its place in the
/// stored term, so the expansion is no deeper than the bound. `k` shifts
/// around a call of `identity` over `m` shifts expand to `k + m` shifts
/// exactly where the deepest level, `k + 2 + m`, is within the bound; a
/// call below 192 shifts, inside a body of 190 more, is `TooDeep` and its
/// leaf stands at depth 192.
#[test]
fn a_call_starts_at_the_depth_of_its_place() {
    let identity = &library().identity;
    let bodies = library().all();
    for (k, m) in [
        (0, 190),
        (95, 95),
        (100, 90),
        (100, 91),
        (150, 50),
        (190, 0),
    ] {
        let term = shifts(k, call_of(identity, shifts(m, flat())));
        let expanded = on_one_mib(|| expand(&term, &bodies, LIMIT));
        assert!(expanded.depth() <= DEPTH, "{k} around {m}");
        if k + 2 + m <= DEPTH {
            assert_eq!(expanded.finding(), None, "{k} around {m}");
            assert_eq!(expanded.depth(), k + m);
        } else {
            assert_eq!(
                expanded.finding(),
                Some(Unexpanded::TooDeep(identity.hash().clone())),
                "{k} around {m}"
            );
        }
    }
    let deep = shift_body(190);
    let bodies = library().all().with(deep.clone());
    let term = shifts(DEPTH, call_of(&deep, flat()));
    let expanded = on_one_mib(|| expand(&term, &bodies, LIMIT));
    assert_eq!(
        expanded.finding(),
        Some(Unexpanded::TooDeep(deep.hash().clone()))
    );
    assert_eq!(expanded.depth(), DEPTH);
}

/// Law 119: a call in an argument of another call continues the levels of
/// that call, and where its nesting passes the bound, the call of the term
/// outside every other call does not expand, and names its own body. The
/// chain `b(190)` expands alone, and is too deep inside an argument of
/// `identity`.
#[test]
fn a_call_too_deep_inside_an_argument_names_the_call_of_the_term() {
    let identity = library().identity.clone();
    let bodies_of_chain = chain(DEPTH - 2, "ARG");
    let last = bodies_of_chain.last().expect("a body").clone();
    let bodies: Bodies = bodies_of_chain
        .into_iter()
        .chain([identity.clone()])
        .collect();
    let alone = call_of(&last, flat());
    let inside = call_of(&identity, call_of(&last, flat()));
    on_one_mib(|| {
        assert_eq!(expand(&alone, &bodies, LIMIT).finding(), None);
        assert_eq!(
            expand(&inside, &bodies, LIMIT).finding(),
            Some(Unexpanded::TooDeep(identity.hash().clone()))
        );
    });
}

/// Law 119: a `Piecewise` directly in a `Piecewise` stands only in the
/// expansion of a call, where a piece holds a finding and the expansion
/// keeps the schedule as it was built. The nesting counts each `Piecewise`
/// as a level, so such a nest is no deeper than the bound in layers. The
/// bodies `p0 = Call(identity, ())`, a call of a wrong count and so a leaf
/// in its own place, and `p(k) = Piecewise(Flat, [(at, Call(p(k-1),
/// (Arg(0),)))])` nest `k` schedules; at the deepest `k` within the bound,
/// on one MiB, the expansion holds the finding, reads no closed term, and
/// its row does not link.
#[test]
fn a_nest_of_schedules_around_a_finding_reads_on_one_mib() {
    let identity = library().identity.clone();
    let mut bodies = vec![body(&format!(
        "Call(definition='{}', args=())",
        identity.hash()
    ))];
    // The call is level 1, `p(k)`'s schedule level 2, its call of `p(k-1)`
    // level 3, and `p0`'s leaf level `2k + 2`.
    let deepest = (DEPTH - 2) / 2;
    for _ in 0..deepest {
        let below = bodies.last().expect("a body").hash().clone();
        bodies.push(body(&format!(
            "Piecewise(head=Flat(value=0.5), pieces=(Piece(at=datetime(2026, 9, 1), \
             term=Call(definition='{below}', args=(Arg(index=0, sort='term'),))),))"
        )));
    }
    let last = bodies.last().expect("a body").clone();
    let held: Bodies = bodies.into_iter().chain([identity]).collect();
    let call = call_of(&last, flat());
    on_one_mib(|| {
        let expanded = expand(&call, &held, LIMIT);
        assert!(matches!(expanded.finding(), Some(Unexpanded::Unfit(..))));
        assert_eq!(expanded.closed(), None);
        let mut nested = 0;
        let mut layer = &expanded;
        while let prodrome::term::ExpandedF::Kernel(KernelF::Piecewise(schedule)) = layer.out() {
            nested += 1;
            layer = &schedule.knots()[0].1;
        }
        assert_eq!(nested, deepest);
        let linked = fpl::link(
            &Node::new(Prodrome::Legacy, "t"),
            &store(call.clone(), held.clone()),
        );
        let after = fpl::parse_iso("2026-09-02T00:00:00").expect("an instant");
        assert!(matches!(linked.at(after), Standing::Unknown(_)));
        let lacked = fpl::lacks(
            &store(call.clone(), held.clone()),
            &Node::new(Prodrome::Legacy, "t"),
            after,
        );
        assert!(lacked.is_empty());
    });
}

/// Law 119: `mk_body` refuses a draft deeper than the bound, before it
/// reads the draft, and admits one at the bound. The parse of a body never
/// gives a deeper one, because a literal nests at most 128 levels.
#[test]
fn mk_body_keeps_the_bound() {
    let offsets = |n: usize| {
        (0..n).fold(Draft::new(BodyF::Arg(Param(0))), |inner, _| {
            Draft::new(BodyF::Kernel(KernelF::Offset {
                delta: prodrome::term::Number::Lit(0.0),
                term: inner,
            }))
        })
    };
    assert_eq!(offsets(DEPTH).depth(), DEPTH);
    assert!(mk_body(offsets(DEPTH)).is_ok());
    assert_eq!(
        mk_body(offsets(DEPTH + 1)).err(),
        Some(Inadmissible::TooDeep(DEPTH + 1))
    );
    const { assert!(prodrome::literal::MAX_DEPTH < DEPTH) };
}
