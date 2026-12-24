//! The laws of the link over generated sets of two stores
//! (`docs/design-loops-heal.md`, section 5): the schedule that `link`
//! builds reads the definition of a standing at every instant (law 94), a
//! node and its function as an anonymous term read alike off the loops
//! (law 14), a piece that no walk reaches decides nothing (law 96), a set
//! with no loop links as release 0.10 linked it (law 98), a walk starts
//! at the steps of the piece in force (law 113), the qualified
//! references that a walk meets and the set does not hold are what a set
//! that holds them adds to the walk (law 115), the links of one set answer
//! each question as a link made alone does, in any order (law 117), and the
//! link as one term reads the standing at every instant (law 267).

use crate::common;

use std::collections::{BTreeMap, BTreeSet};

use common::cases::cases;
use common::horizon::a_cut;
use common::standing::{
    a_set_that_lacks, a_set_with_loops, agrees, an_acyclic_set, genesis, link_010, once, Drawn,
    KEYS, NAMES, UNKNOWN,
};
use prodrome::event::Hash;
use prodrome::fpl::{self, First, Instant, Lack, Linked, Member, Node, Prodrome, Standing, Stores};
use prodrome::schedule::Schedule;
use prodrome::term::{KernelF, Term, TermF, Unexpanded, Unfit};
use prodrome_fpl::standing::standing;
use proptest::prelude::*;

/// The instants at which a law reads `linked`: the drawn probes, and each
/// knot of the schedule with the microsecond before it.
fn probes(drawn: &Drawn, linked: &Linked) -> Vec<Instant> {
    let mut at: BTreeSet<Instant> = drawn.probes.iter().copied().collect();
    for (knot, _) in linked.schedule().knots() {
        at.insert(*knot);
        if let Some(before) = knot.checked_sub_signed(chrono::Duration::microseconds(1)) {
            at.insert(before);
        }
    }
    at.into_iter().collect()
}

/// The environment of the prodrome of `node`, or the empty one where the
/// set does not hold it.
fn env_of(stores: &Stores, node: &Node) -> fpl::Env {
    stores
        .function(node)
        .map_or_else(fpl::Env::new, |(_, env)| env.clone())
}

/// Law 94 over every node of `drawn`, at every probe.
fn law_94(drawn: &Drawn) -> Result<(), TestCaseError> {
    let stores = drawn.set();
    for node in drawn.nodes() {
        let linked = fpl::link(&node, stores);
        // The precondition of law 94: no stretch of the link is too deep
        // (SPEC §7.2, "Depth"), because the definition builds no term.
        let stretches = std::iter::once(linked.schedule().head()).chain(
            linked
                .schedule()
                .knots()
                .iter()
                .map(|(_, standing)| standing),
        );
        for standing in stretches {
            if let Standing::Unknown(unknown) = standing {
                prop_assert_eq!(unknown.nesting, fpl::Nesting::Within, "{}", node);
            }
        }
        let env = env_of(stores, &node);
        for at in probes(drawn, &linked) {
            let oracle = standing(stores, &node, at)
                .map_err(|e| TestCaseError::fail(format!("{node} at {at}: {e:?}")))?;
            agrees(&linked, &env, at, &oracle)
                .map_err(|e| TestCaseError::fail(format!("{node}: {e}")))?;
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 94: the schedule is the definition. For every node of two stores
    /// whose todos read each other, with loops through same-instant and
    /// moved reads, across the stores, and references to unknown todos, the
    /// link read at any instant is the standing of the definition there:
    /// `OnLoop` with `OnLoop`, `Unknown` with the same nodes, and a term
    /// whose fulfillment in the node's environment is the value. The
    /// probes fall on the grid of knots, between knots, and at each knot of
    /// the schedule and the microsecond before it.
    #[test]
    fn a_link_reads_the_standing_at_every_instant(drawn in a_set_with_loops()) {
        law_94(&drawn)?;
    }

    /// Law 267: the link as one term reads at each instant what the standing
    /// there reads, and a loop and a node that does not link read no value. A
    /// link of one term gives that term.
    #[test]
    fn law_267_the_whole_link_reads_the_standing_at_every_instant(drawn in a_set_with_loops()) {
        let stores = drawn.set();
        for node in drawn.nodes() {
            let (linked, env) = (fpl::link(&node, stores), env_of(stores, &node));
            let whole = linked.whole();
            for at in probes(&drawn, &linked) {
                let there = match linked.at(at) {
                    Standing::Term(closed) => fpl::fulfillment(closed, at, &env),
                    Standing::OnLoop | Standing::Unknown(_) => None,
                };
                prop_assert_eq!(fpl::fulfillment(&whole, at, &env), there, "{} at {}", node, at);
            }
            if let Some(closed) = once(&linked) {
                prop_assert_eq!(whole, closed, "{}", node);
            }
        }
    }

    /// Law 113: a walk starts at the steps of the piece in force. Where a
    /// node is on a loop at an instant, the first step of its path is one of
    /// the first steps of its function, with the same kind of read. Where
    /// the function is a schedule, its first steps are the first steps of
    /// its piece in force.
    #[test]
    fn the_first_steps_of_a_walk_start_its_path(drawn in a_set_with_loops()) {
        let stores = drawn.set();
        for node in drawn.nodes() {
            let Some((function, _)) = stores.function(&node) else { continue };
            for at in &drawn.probes {
                let steps = fpl::steps(stores, function, &node.prodrome, *at);
                if let Some(path) = fpl::loop_path(stores, &node, *at) {
                    prop_assert!(
                        steps.contains(&First::Step(path.steps[0].clone())),
                        "{} at {}: the path starts with {:?}, not one of {:?}", node, at, path.steps[0], steps
                    );
                }
                if let TermF::Kernel(KernelF::Piecewise(schedule)) = function.out() {
                    let piece = fpl::steps(stores, schedule.at(*at), &node.prodrome, *at);
                    prop_assert_eq!(&steps, &piece, "{} at {}", node, at);
                }
            }
        }
    }

    /// Law 115: a walk names the stores that its set lacks. For every node
    /// of a set of `a_set_with_loops()` with the second store, one key of
    /// it, or nothing left out, and every probe: each `First::Lack` of the
    /// first steps of the node's function is one of `fpl::lacks`; and where
    /// the node is on no loop, a set that also holds each lacked entity,
    /// with a function that reads a key that no store holds, gives the
    /// node the standing of the definition with exactly one more unknown
    /// node for each store that holds a lacked entity, the lacked entities
    /// that were unknown nodes no longer unknown, and the same calls.
    #[test]
    fn a_walk_names_the_stores_that_its_set_lacks(drawn in a_set_that_lacks()) {
        let stores = drawn.set();
        for node in drawn.nodes() {
            let Some((function, _)) = stores.function(&node) else { continue };
            for at in &drawn.probes {
                let lacks = fpl::lacks(stores, &node, *at);
                for first in fpl::steps(stores, function, &node.prodrome, *at) {
                    if let First::Lack(lack) = first {
                        prop_assert!(lacks.contains(&lack), "{} at {}: {:?} not in {:?}", node, at, lack, lacks);
                    }
                }
                if fpl::returns(stores, &node, *at) {
                    continue;
                }
                let (held, probes, entities) = holding(stores, &lacks);
                let unknown = |set: &Stores| match standing(set, &node, *at) {
                    Ok(prodrome_fpl::standing::Standing::Unknown(unknown)) => Ok(unknown),
                    Ok(_) => Ok(fpl::Unknown::default()),
                    Err(e) => Err(TestCaseError::fail(format!("{node} at {at}: {e:?}"))),
                };
                let (before, after) = (unknown(stores)?, unknown(&held)?);
                let mut expected: BTreeSet<Node> =
                    before.nodes.difference(&entities).cloned().collect();
                expected.extend(probes);
                prop_assert_eq!(&after.nodes, &expected, "{} at {}: {:?}", node, at, lacks);
                prop_assert_eq!(&after.calls, &before.calls, "{} at {}", node, at);
            }
        }
    }

    /// Law 14: linking is total, and a node and its function read alike off
    /// the loops. At an instant at which the node is not `OnLoop`, the
    /// anonymous `link_term(F(x))` reads what `link(x)` reads. An anonymous
    /// term is no node, so it is never `OnLoop`.
    #[test]
    fn a_node_and_its_function_read_alike_off_the_loops(drawn in a_set_with_loops()) {
        let stores = drawn.set();
        for node in drawn.nodes() {
            let Some((function, env)) = stores.function(&node) else { continue };
            let linked = fpl::link(&node, stores);
            let anonymous = fpl::link_term(function, &node.prodrome, stores);
            for at in probes(&drawn, &linked) {
                let theirs = anonymous.fulfillment(at, env);
                prop_assert!(theirs != Standing::OnLoop, "{} at {}: an anonymous term on a loop", node, at);
                match linked.fulfillment(at, env) {
                    Standing::OnLoop => {}
                    mine => prop_assert!(
                        same(&mine, &theirs),
                        "{} at {}: the node reads {:?}, its function {:?}", node, at, mine, theirs
                    ),
                }
            }
        }
    }

    /// Law 96: a reading is local in time. In a set where no reference is
    /// beneath a constructor that moves time (the drawn set, with each such
    /// reference read as `Absent`), the walk of a row at `t` reads only the
    /// pieces in force at `t`. Replace every other piece of every function by
    /// a reference that closes a loop and names an unknown todo: every
    /// standing at `t` stays the same.
    #[test]
    fn a_piece_that_no_walk_reaches_decides_nothing(drawn in a_set_with_loops()) {
        let drawn = drawn.mapped(|_, function| unmoved(function));
        let stores = drawn.set();
        prop_assert!(stores.members().all(|(_, member)| member.specs.values().all(|f| !moves(f))));
        for at in &drawn.probes {
            let spliced = drawn.mapped(|key, function| spliced(function, key, *at));
            let spliced = spliced.set();
            for node in drawn.nodes() {
                let before = standing(stores, &node, *at).map_err(|e| TestCaseError::fail(format!("{e:?}")))?;
                let after = standing(spliced, &node, *at).map_err(|e| TestCaseError::fail(format!("{e:?}")))?;
                prop_assert_eq!(&before, &after, "{} at {}", node, at);
                agrees(&fpl::link(&node, spliced), &env_of(spliced, &node), *at, &after)
                    .map_err(|e| TestCaseError::fail(format!("{node}: {e}")))?;
            }
        }
    }

    /// Law 98, for the link: where the link of release 0.10 links a node's
    /// function (no loop and no unknown todo in any piece of any function
    /// that it reaches), `link` gives one `Term` stretch with the same
    /// closed term, byte for byte. Over sets that draw no loop, and over the
    /// sets with loops, at each node that 0.10 links.
    #[test]
    fn a_set_with_no_loop_links_as_before(acyclic in an_acyclic_set(), looped in a_set_with_loops()) {
        for drawn in [&acyclic, &looped] {
            let stores = drawn.set();
            for (n, prodrome) in drawn.prodromes.iter().enumerate() {
                let member = drawn.member(n);
                for key in KEYS {
                    let Some(before) = link_010(&member.specs[key], &member.specs, stores) else {
                        continue;
                    };
                    let node = Node::new(prodrome.clone(), key);
                    prop_assert_eq!(fpl::link(&node, stores), Linked::from(before), "{}", node);
                }
            }
        }
    }
}

/// One question that a law asks of the links of a set: the link of a node,
/// the link of a node's function as an anonymous term, or the lacks of a
/// node at a probe. Each index picks a node or a probe of the drawn set.
#[derive(Debug, Clone)]
enum Ask {
    Link(prop::sample::Index),
    Term(prop::sample::Index),
    Lacks(prop::sample::Index, prop::sample::Index),
}

/// A sequence of questions, a node asked again included.
fn questions() -> impl Strategy<Value = Vec<Ask>> {
    let ask = prop_oneof![
        any::<prop::sample::Index>().prop_map(Ask::Link),
        any::<prop::sample::Index>().prop_map(Ask::Term),
        (any::<prop::sample::Index>(), any::<prop::sample::Index>())
            .prop_map(|(node, at)| Ask::Lacks(node, at)),
    ];
    prop::collection::vec(ask, 1..16)
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 117: the links of one set are the link made alone. For every
    /// generated set and every sequence of questions, each answer of one
    /// `Links` of the set, which keeps what it built between questions,
    /// equals the answer of a value made for that question alone: `link`,
    /// `link_term` of the node's function, and `lacks` at a probe.
    #[test]
    fn the_links_of_a_set_answer_as_a_link_made_alone(
        drawn in a_set_with_loops(),
        asks in questions(),
    ) {
        let stores = drawn.set();
        let nodes = drawn.nodes();
        let mut links = fpl::Links::new(stores);
        for ask in &asks {
            match ask {
                Ask::Link(node) => {
                    let node = node.get(&nodes);
                    prop_assert_eq!(links.link(node), fpl::link(node, stores), "{}", node);
                }
                Ask::Term(node) => {
                    let node = node.get(&nodes);
                    let Some((function, _)) = stores.function(node) else { continue };
                    prop_assert_eq!(
                        links.link_term(function, &node.prodrome),
                        fpl::link_term(function, &node.prodrome, stores),
                        "{}", node
                    );
                }
                Ask::Lacks(node, at) => {
                    let (node, at) = (node.get(&nodes), *at.get(&drawn.probes));
                    prop_assert_eq!(links.lacks(node, at), fpl::lacks(stores, node, at), "{} at {}", node, at);
                }
            }
        }
    }
}

proptest! {
    #![proptest_config(cases(128))]

    /// Law 38 over a link: a next change is never late. From each probe, what
    /// a view sees of the link is the same at every sampled instant before
    /// the answer, at each knot of the schedule before it too, and where the
    /// answer is exact, it differs at the answer.
    #[test]
    fn a_next_change_of_a_link_is_never_late(drawn in a_set_with_loops()) {
        let stores = drawn.set();
        let percent = prodrome::observe::Observation::PERCENT;
        for node in drawn.nodes() {
            let linked = fpl::link(&node, stores);
            let env = env_of(stores, &node);
            let seen = |at: Instant| match linked.fulfillment(at, &env) {
                Standing::Term(value) => Ok(percent.observe(value)),
                Standing::OnLoop => Ok(None),
                Standing::Unknown(nodes) => Err(nodes),
            };
            for now in &drawn.probes {
                let next = prodrome::observe::linked_next_change(&linked, *now, &env, percent);
                let until = next.at.unwrap_or_else(|| *now + chrono::Duration::days(40));
                let span = until - *now;
                let mut at: Vec<Instant> = (0..32).map(|i| *now + span * i / 32).collect();
                at.extend(linked.schedule().knots().iter().map(|(knot, _)| *knot).filter(|knot| knot < &until && knot >= now));
                for t in at {
                    prop_assert_eq!(seen(t), seen(*now), "{} from {}: changes at {} before {:?}", node, now, t, next);
                }
                if let (Some(at), true) = (next.at, next.exact) {
                    prop_assert!(seen(at) != seen(*now), "{} from {}: no change at {}", node, now, at);
                }
            }
        }
    }
}

proptest! {
    #![proptest_config(cases(128))]

    /// Law 200 over a link: a horizon changes no answer that a caller keeps
    /// with `sooner`, from each probe of a set with loops.
    #[test]
    fn a_horizon_of_a_link_keeps_what_sooner_keeps(
        drawn in a_set_with_loops(),
        cut in a_cut(),
    ) {
        let stores = drawn.set();
        let percent = prodrome::observe::Observation::PERCENT;
        for node in drawn.nodes() {
            let linked = fpl::link(&node, stores);
            let env = env_of(stores, &node);
            for now in &drawn.probes {
                let plain = prodrome::observe::linked_next_change(&linked, *now, &env, percent);
                let before = cut.before(plain, *now);
                let answer = prodrome::observe::linked_next_change_before(
                    &linked, *now, &env, percent, Some(before),
                );
                cut.agrees(plain, answer, before)?;
            }
        }
    }
}

/// Two standings of values that agree: the same case, the same nodes, and
/// values within 1e-9.
fn same(mine: &Standing<Option<f64>>, theirs: &Standing<Option<f64>>) -> bool {
    match (mine, theirs) {
        (Standing::Term(Some(a)), Standing::Term(Some(b))) => (a - b).abs() <= 1e-9,
        (a, b) => a == b,
    }
}

/// Whether `term` holds a reference beneath a constructor that moves time:
/// `Shift`, `Within`, `Periodic`, the `term` branch of `After` or `Recur`,
/// or a call, whose body can read an argument at another instant.
fn moves(term: &Term) -> bool {
    let holds_ref =
        |below: &Term| below.any(|node| matches!(node, TermF::Ref { .. } | TermF::Call { .. }));
    match term.out() {
        TermF::Kernel(KernelF::Shift { term, .. })
        | TermF::Kernel(KernelF::Within { term, .. })
        | TermF::Kernel(KernelF::Periodic { term, .. }) => holds_ref(term),
        TermF::Call { .. } => holds_ref(term),
        TermF::Kernel(KernelF::After { term, pending, .. })
        | TermF::Kernel(KernelF::Recur { term, pending, .. }) => holds_ref(term) || moves(pending),
        layer @ (TermF::Kernel(KernelF::Flat { .. })
        | TermF::Kernel(KernelF::Decay { .. })
        | TermF::Kernel(KernelF::Curve { .. })
        | TermF::Kernel(KernelF::Absent)
        | TermF::Kernel(KernelF::Conj { .. })
        | TermF::Kernel(KernelF::Least { .. })
        | TermF::Kernel(KernelF::Mean { .. })
        | TermF::Kernel(KernelF::Offset { .. })
        | TermF::Kernel(KernelF::Importance { .. })
        | TermF::Kernel(KernelF::Gate { .. })
        | TermF::Kernel(KernelF::OffsetBy { .. })
        | TermF::Kernel(KernelF::Piecewise(_))
        | TermF::Ref { .. }) => layer.children().into_iter().any(moves),
    }
}

/// `term` with each reference beneath a constructor that moves time, a call
/// included, read as `Absent`. A call can hold a reference in its body
/// (`calls::Library::refer`), so a call is read as `Absent` where a
/// reference is, and a call of the term is read as `Absent` whole.
fn unmoved(term: &Term) -> Term {
    let absent = |below: &Term| {
        below.cata(|layer| match layer {
            TermF::Ref { .. } | TermF::Call { .. } => fpl::mk_absent(),
            layer @ (TermF::Kernel(KernelF::Flat { .. })
            | TermF::Kernel(KernelF::Decay { .. })
            | TermF::Kernel(KernelF::Curve { .. })
            | TermF::Kernel(KernelF::Absent)
            | TermF::Kernel(KernelF::Conj { .. })
            | TermF::Kernel(KernelF::Least { .. })
            | TermF::Kernel(KernelF::Mean { .. })
            | TermF::Kernel(KernelF::Offset { .. })
            | TermF::Kernel(KernelF::Importance { .. })
            | TermF::Kernel(KernelF::Gate { .. })
            | TermF::Kernel(KernelF::OffsetBy { .. })
            | TermF::Kernel(KernelF::Shift { .. })
            | TermF::Kernel(KernelF::Within { .. })
            | TermF::Kernel(KernelF::Periodic { .. })
            | TermF::Kernel(KernelF::After { .. })
            | TermF::Kernel(KernelF::Recur { .. })
            | TermF::Kernel(KernelF::Piecewise(_))) => Term::new(layer),
        })
    };
    match term.out() {
        TermF::Call { .. } => absent(term),
        TermF::Kernel(KernelF::Shift { delta, term }) => Term::new(TermF::Kernel(KernelF::Shift {
            delta: *delta,
            term: absent(term),
        })),
        TermF::Kernel(KernelF::Within { window, p, term }) => {
            Term::new(TermF::Kernel(KernelF::Within {
                window: *window,
                p: *p,
                term: absent(term),
            }))
        }
        TermF::Kernel(KernelF::Periodic {
            period,
            anchor,
            term,
        }) => Term::new(TermF::Kernel(KernelF::Periodic {
            period: *period,
            anchor: *anchor,
            term: absent(term),
        })),
        TermF::Kernel(KernelF::After {
            event,
            anchor,
            term: body,
            pending,
            needs,
        }) => Term::new(TermF::Kernel(KernelF::After {
            event: event.clone(),
            anchor: *anchor,
            term: absent(body),
            pending: unmoved(pending),
            needs: *needs,
        })),
        TermF::Kernel(KernelF::Recur {
            todo,
            anchor,
            term: body,
            pending,
        }) => Term::new(TermF::Kernel(KernelF::Recur {
            todo: todo.clone(),
            anchor: *anchor,
            term: absent(body),
            pending: unmoved(pending),
        })),
        layer @ (TermF::Kernel(KernelF::Flat { .. })
        | TermF::Kernel(KernelF::Decay { .. })
        | TermF::Kernel(KernelF::Curve { .. })
        | TermF::Kernel(KernelF::Absent)
        | TermF::Kernel(KernelF::Conj { .. })
        | TermF::Kernel(KernelF::Least { .. })
        | TermF::Kernel(KernelF::Mean { .. })
        | TermF::Kernel(KernelF::Offset { .. })
        | TermF::Kernel(KernelF::Importance { .. })
        | TermF::Kernel(KernelF::Gate { .. })
        | TermF::Kernel(KernelF::OffsetBy { .. })
        | TermF::Kernel(KernelF::Piecewise(_))
        | TermF::Ref { .. }) => Term::new(layer.map(unmoved)),
    }
}

/// `term`, a function of `key`, with each branch of each `Piecewise` at a
/// same-instant position that is not in force at `at` replaced by
/// `Conj([Ref(key), Ref(UNKNOWN)])`: a loop of one, and an unknown todo. A
/// branch beneath a constructor that moves time, or beneath a call, whose
/// body can read it at other instants, is kept.
fn spliced(term: &Term, key: &str, at: Instant) -> Term {
    let poison = || {
        fpl::mk_conj(
            vec![
                fpl::mk_ref(key.to_owned()).expect("a key"),
                fpl::mk_ref(UNKNOWN.to_owned()).expect("a key"),
            ],
            -1.0,
        )
        .expect("a conjunction")
    };
    match term.out() {
        TermF::Kernel(KernelF::Piecewise(schedule)) => {
            let (since, _) = schedule.since(at);
            let keep = |from: Option<Instant>, piece: &Term| {
                if from == since {
                    spliced(piece, key, at)
                } else {
                    poison()
                }
            };
            let head = keep(None, schedule.head());
            let knots = schedule
                .knots()
                .iter()
                .map(|(knot, piece)| (*knot, keep(Some(*knot), piece)))
                .collect();
            Term::new(TermF::Kernel(KernelF::Piecewise(Schedule::of(head, knots))))
        }
        TermF::Kernel(KernelF::Shift { .. })
        | TermF::Kernel(KernelF::Within { .. })
        | TermF::Kernel(KernelF::Periodic { .. })
        | TermF::Call { .. } => term.clone(),
        TermF::Kernel(KernelF::After {
            event,
            anchor,
            term: body,
            pending,
            needs,
        }) => Term::new(TermF::Kernel(KernelF::After {
            event: event.clone(),
            anchor: *anchor,
            term: body.clone(),
            pending: spliced(pending, key, at),
            needs: *needs,
        })),
        TermF::Kernel(KernelF::Recur {
            todo,
            anchor,
            term: body,
            pending,
        }) => Term::new(TermF::Kernel(KernelF::Recur {
            todo: todo.clone(),
            anchor: *anchor,
            term: body.clone(),
            pending: spliced(pending, key, at),
        })),
        layer @ (TermF::Kernel(KernelF::Flat { .. })
        | TermF::Kernel(KernelF::Decay { .. })
        | TermF::Kernel(KernelF::Curve { .. })
        | TermF::Kernel(KernelF::Absent)
        | TermF::Kernel(KernelF::Conj { .. })
        | TermF::Kernel(KernelF::Least { .. })
        | TermF::Kernel(KernelF::Mean { .. })
        | TermF::Kernel(KernelF::Offset { .. })
        | TermF::Kernel(KernelF::Importance { .. })
        | TermF::Kernel(KernelF::Gate { .. })
        | TermF::Kernel(KernelF::OffsetBy { .. })
        | TermF::Ref { .. }) => Term::new(layer.map(|child| spliced(child, key, at))),
    }
}

/// What a census of the generator of law 94 counts, at a node and a probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Shape {
    /// A link that holds a loop on some stretches and a term on others.
    LoopOnSomeStretches,
    /// A link that does not link on some stretches and links on others.
    UnknownOnSomeStretches,
    /// A node on a loop whose path holds a moved read.
    LoopThroughAMovedRead,
    /// A node on a loop whose path leaves the node's store.
    LoopAcrossTheStores,
    /// Two loops at one instant, of different nodes, that share a node.
    TwoLoopsShareANode,
    /// A shift in the piece in force whose instant falls in an interior
    /// stretch of the schedule of the node that it reads.
    MovedReadInAnInteriorStretch,
    /// A same-instant read, in the piece in force, of a node that does not
    /// link on some stretches only.
    ReadOfANodeUnknownOnSomeStretches,
    /// A node whose function holds a call, and which links at a probe.
    CallThatLinks,
    /// A stretch that does not link because of a call of no body.
    UndefinedCall,
    /// A stretch that does not link because of a call with a wrong count of
    /// arguments.
    UnfitByCount,
    /// ... of an argument of a wrong sort.
    UnfitBySort,
    /// ... of an argument whose value its sort refuses.
    UnfitByValue,
    /// ... of a call that costs more gas than the limit.
    TooLargeCall,
    /// ... of a call whose expansion nests deeper than the bound.
    TooDeepCall,
    /// A node that does not link at a probe because of a call that its own
    /// function does not hold: the finding spreads through a reference.
    FindingThroughARef,
    /// A node on a loop at a probe whose function holds a call.
    CallOnALoop,
    /// A node of the first store that links at a probe and reads, through a
    /// `RefIn`, a function of the second store that calls `shift`, a body
    /// that only the second store holds.
    CallReadThroughRefIn,
}

/// Whether `term` holds a call.
fn holds_call(term: &Term) -> bool {
    term.any(|node| matches!(node, TermF::Call { .. }))
}

/// Whether `term` holds a call of the body `shift` of the library.
fn calls_shift(term: &Term) -> bool {
    let shift = common::calls::library().shift.hash();
    term.any(|node| matches!(node, TermF::Call { definition, .. } if definition == shift))
}

/// The references of `term`, read at `at` from a function of `home`: each
/// same-instant reference with its node, and each reference directly beneath
/// a `Shift` with its node and the instant at which the shift reads it.
fn reads_at(
    stores: &Stores,
    term: &Term,
    home: &fpl::Prodrome,
    at: Instant,
    same: &mut Vec<Node>,
    shifted: &mut Vec<(Node, Instant)>,
) {
    match term.out() {
        TermF::Kernel(KernelF::Piecewise(schedule)) => {
            reads_at(stores, schedule.at(at), home, at, same, shifted)
        }
        TermF::Ref { store, entity } => same.extend(stores.target(home, store.as_deref(), entity)),
        TermF::Kernel(KernelF::Shift { delta, term }) => {
            if let TermF::Ref { store, entity } = term.out() {
                if let (Some(node), Some(moved)) = (
                    stores.target(home, store.as_deref(), entity),
                    at.checked_add_signed(*delta),
                ) {
                    shifted.push((node, moved));
                }
            }
        }
        TermF::Kernel(KernelF::After { pending, .. })
        | TermF::Kernel(KernelF::Recur { pending, .. }) => {
            reads_at(stores, pending, home, at, same, shifted);
        }
        // The census counts the moved reads of a shift only.
        TermF::Kernel(KernelF::Within { .. }) | TermF::Kernel(KernelF::Periodic { .. }) => {}
        layer @ (TermF::Kernel(KernelF::Flat { .. })
        | TermF::Kernel(KernelF::Decay { .. })
        | TermF::Kernel(KernelF::Curve { .. })
        | TermF::Kernel(KernelF::Absent)
        | TermF::Kernel(KernelF::Conj { .. })
        | TermF::Kernel(KernelF::Least { .. })
        | TermF::Kernel(KernelF::Mean { .. })
        | TermF::Kernel(KernelF::Offset { .. })
        | TermF::Kernel(KernelF::Importance { .. })
        | TermF::Kernel(KernelF::Gate { .. })
        | TermF::Kernel(KernelF::OffsetBy { .. })
        | TermF::Call { .. }) => {
            for child in layer.children() {
                reads_at(stores, child, home, at, same, shifted);
            }
        }
    }
}

/// The shapes of `drawn`, at every probe.
fn census(drawn: &Drawn) -> Vec<Shape> {
    let stores = drawn.set();
    let linked: Vec<(Node, Linked)> = drawn
        .nodes()
        .into_iter()
        .map(|node| {
            let linked = fpl::link(&node, stores);
            (node, linked)
        })
        .collect();
    let of = |node: &Node| linked.iter().find(|(n, _)| n == node).map(|(_, l)| l);
    let mut shapes = Vec::new();
    let second = &drawn.member(1).specs;
    for (node, link) in &linked {
        let function = stores.function(node).map(|(function, _)| function);
        let held = function.is_some_and(holds_call);
        for at in &drawn.probes {
            match link.at(*at) {
                Standing::Term(_) => {
                    if held {
                        shapes.push(Shape::CallThatLinks);
                    }
                    let through = function.is_some_and(|function| {
                        node.prodrome == drawn.prodromes[0]
                            && function.any(|layer| match layer {
                                TermF::Ref {
                                    store: Some(store),
                                    entity,
                                } => {
                                    store == NAMES[1] && second.get(entity).is_some_and(calls_shift)
                                }
                                TermF::Kernel(_)
                                | TermF::Ref { store: None, .. }
                                | TermF::Call { .. } => false,
                            })
                    });
                    if through {
                        shapes.push(Shape::CallReadThroughRefIn);
                    }
                }
                Standing::Unknown(unknown) if !unknown.calls.is_empty() => {
                    for call in &unknown.calls {
                        shapes.push(match call {
                            Unexpanded::Undefined(_) => Shape::UndefinedCall,
                            Unexpanded::Unfit(_, Unfit::Count { .. }) => Shape::UnfitByCount,
                            Unexpanded::Unfit(_, Unfit::Sort { .. }) => Shape::UnfitBySort,
                            Unexpanded::Unfit(_, Unfit::Value { .. } | Unfit::Bound(_)) => {
                                Shape::UnfitByValue
                            }
                            Unexpanded::TooLarge(..) => Shape::TooLargeCall,
                            Unexpanded::TooDeep(_) => Shape::TooDeepCall,
                        });
                    }
                    if function.is_some_and(|function| !holds_call(function)) {
                        shapes.push(Shape::FindingThroughARef);
                    }
                }
                Standing::OnLoop if held => shapes.push(Shape::CallOnALoop),
                Standing::Unknown(_) | Standing::OnLoop => {}
            }
        }
    }
    for (_, link) in &linked {
        let cases: Vec<&Standing> = std::iter::once(link.schedule().head())
            .chain(link.schedule().knots().iter().map(|(_, standing)| standing))
            .collect();
        let term = cases.iter().any(|s| matches!(s, Standing::Term(_)));
        if term && cases.iter().any(|s| matches!(s, Standing::OnLoop)) {
            shapes.push(Shape::LoopOnSomeStretches);
        }
        if term && cases.iter().any(|s| matches!(s, Standing::Unknown(_))) {
            shapes.push(Shape::UnknownOnSomeStretches);
        }
    }
    for at in &drawn.probes {
        let mut loops: Vec<(Node, BTreeSet<Node>)> = Vec::new();
        for (node, link) in &linked {
            let Some((function, _)) = stores.function(node) else {
                continue;
            };
            if link.at(*at) == &Standing::OnLoop {
                let path = fpl::loop_path(stores, node, *at).expect("a loop has a path");
                if path.steps.iter().any(|step| step.read == fpl::Read::Moved) {
                    shapes.push(Shape::LoopThroughAMovedRead);
                }
                if path
                    .steps
                    .iter()
                    .any(|step| step.to.prodrome != node.prodrome)
                {
                    shapes.push(Shape::LoopAcrossTheStores);
                }
                loops.push((
                    node.clone(),
                    path.steps.into_iter().map(|step| step.to).collect(),
                ));
            }
            let (mut same, mut shifted) = (Vec::new(), Vec::new());
            reads_at(
                stores,
                function,
                &node.prodrome,
                *at,
                &mut same,
                &mut shifted,
            );
            for (target, moved) in shifted {
                let Some(target) = of(&target) else { continue };
                let knots = target.schedule().knots();
                let inside = knots
                    .windows(2)
                    .any(|pair| pair[0].0 <= moved && moved < pair[1].0);
                if inside {
                    shapes.push(Shape::MovedReadInAnInteriorStretch);
                }
            }
            for target in same {
                let Some(target) = of(&target) else { continue };
                let schedule = target.schedule();
                let all: Vec<&Standing> = std::iter::once(schedule.head())
                    .chain(schedule.knots().iter().map(|(_, s)| s))
                    .collect();
                if all.iter().any(|s| matches!(s, Standing::Unknown(_)))
                    && all.iter().any(|s| !matches!(s, Standing::Unknown(_)))
                {
                    shapes.push(Shape::ReadOfANodeUnknownOnSomeStretches);
                }
            }
        }
        let shared = loops.iter().enumerate().any(|(i, (_, one))| {
            loops[i + 1..]
                .iter()
                .any(|(_, other)| one != other && !one.is_disjoint(other))
        });
        if shared {
            shapes.push(Shape::TwoLoopsShareANode);
        }
    }
    shapes
}

/// The generator of law 94 draws the shapes that the link is built for: a
/// standing that changes case over time, loops through a moved read and
/// across the two stores, two loops that share a node, a moved read that
/// lands in an interior stretch of its target, and a same-instant read of a
/// node that does not link on some stretches only. It also draws the calls
/// of `common::calls`: a call that links, a call of each finding (no body, a
/// wrong count, sort or value, and too much gas), a finding that spreads
/// through a reference, a call on a node on a loop, and a call of a body
/// that only the second store holds, read through a `RefIn`. Over 256 sets
/// drawn from a fixed seed, each occurs at least 20 times.
#[test]
fn the_set_generator_draws_the_shapes_of_the_link() {
    use proptest::strategy::ValueTree;
    let mut runner = proptest::test_runner::TestRunner::deterministic();
    let strategy = a_set_with_loops();
    let mut counts = std::collections::BTreeMap::new();
    for _ in 0..256 {
        let drawn = strategy.new_tree(&mut runner).expect("a draw").current();
        for shape in census(&drawn) {
            *counts.entry(shape).or_insert(0usize) += 1;
        }
    }
    eprintln!("{counts:?}");
    for shape in [
        Shape::LoopOnSomeStretches,
        Shape::UnknownOnSomeStretches,
        Shape::LoopThroughAMovedRead,
        Shape::LoopAcrossTheStores,
        Shape::TwoLoopsShareANode,
        Shape::MovedReadInAnInteriorStretch,
        Shape::ReadOfANodeUnknownOnSomeStretches,
        Shape::CallThatLinks,
        Shape::UndefinedCall,
        Shape::UnfitByCount,
        Shape::UnfitBySort,
        Shape::UnfitByValue,
        Shape::TooLargeCall,
        Shape::TooDeepCall,
        Shape::FindingThroughARef,
        Shape::CallOnALoop,
        Shape::CallReadThroughRefIn,
    ] {
        let count = counts.get(&shape).copied().unwrap_or(0);
        assert!(count >= 20, "{shape:?} occurs {count} times: {counts:?}");
    }
}

/// A key that no store of the generator holds.
const PROBE: &str = "probe";

/// `stores` with each lacked entity of `lacks` held, with the function
/// `Ref(PROBE)`: in a new member for a store that the set does not hold,
/// under the store's name, or in the member that lacks the entity. It also
/// gives the node `PROBE` of each such member, which the set does not hold,
/// and the lacked entities that the set now holds.
fn holding(stores: &Stores, lacks: &[Lack]) -> (Stores, BTreeSet<Node>, BTreeSet<Node>) {
    let probe = || fpl::mk_ref(PROBE.to_owned()).expect("a key");
    let mut members: BTreeMap<Prodrome, Member> = BTreeMap::new();
    let mut names: BTreeMap<String, Hash> = BTreeMap::new();
    let mut entities = BTreeSet::new();
    for lack in lacks {
        let (prodrome, key) = match lack {
            Lack::Store { store, entity } => {
                let genesis = Hash::new(store.as_str()).unwrap_or_else(|_| {
                    let fresh = u8::try_from(10 + names.len()).expect("few names");
                    *names.entry(store.clone()).or_insert_with(|| genesis(fresh))
                });
                (Prodrome::Genesis(genesis), entity.clone())
            }
            Lack::Entity(node) => {
                entities.insert(node.clone());
                (node.prodrome.clone(), node.key.clone())
            }
        };
        members
            .entry(prodrome.clone())
            .or_insert_with(|| stores.member(&prodrome).cloned().unwrap_or_default())
            .specs
            .insert(key, probe());
    }
    let probes = members
        .keys()
        .map(|prodrome| Node::new(prodrome.clone(), PROBE))
        .collect();
    let mut held = stores.clone();
    for (name, genesis) in names {
        held = held.named(name, genesis);
    }
    for (prodrome, member) in members {
        held = held.with(prodrome, member);
    }
    (held, probes, entities)
}
