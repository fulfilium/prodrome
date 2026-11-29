//! The laws of the link over generated sets of two stores
//! (`docs/design-loops-heal.md`, section 5): the schedule that `link`
//! builds reads the definition of a standing at every instant (law 94), a
//! node and its function as an anonymous term read alike off the loops
//! (law 14), a piece that no walk reaches decides nothing (law 96), and a
//! set with no loop links as release 0.10 linked it (law 98).

use crate::common;

use std::collections::BTreeSet;

use common::cases::cases;
use common::standing::{a_set_with_loops, agrees, an_acyclic_set, link_010, Drawn, KEYS, UNKNOWN};
use prodrome::fpl::{self, Instant, Linked, Node, Standing, Stores};
use prodrome::schedule::Schedule;
use prodrome::term::{Term, TermF};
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

/// Two standings of values that agree: the same case, the same nodes, and
/// values within 1e-9.
fn same(mine: &Standing<Option<f64>>, theirs: &Standing<Option<f64>>) -> bool {
    match (mine, theirs) {
        (Standing::Term(Some(a)), Standing::Term(Some(b))) => (a - b).abs() <= 1e-9,
        (a, b) => a == b,
    }
}

/// Whether `term` holds a reference beneath a constructor that moves time:
/// `Shift`, `Within`, `Periodic`, or the `term` branch of `After` or `Recur`.
fn moves(term: &Term) -> bool {
    let holds_ref = |below: &Term| below.any(|node| matches!(node, TermF::Ref { .. }));
    match term.out() {
        TermF::Shift { term, .. } | TermF::Within { term, .. } | TermF::Periodic { term, .. } => {
            holds_ref(term)
        }
        TermF::After { term, pending, .. } | TermF::Recur { term, pending, .. } => {
            holds_ref(term) || moves(pending)
        }
        layer @ (TermF::Flat { .. }
        | TermF::Decay { .. }
        | TermF::Curve { .. }
        | TermF::Absent
        | TermF::Conj { .. }
        | TermF::Least { .. }
        | TermF::Offset { .. }
        | TermF::Importance { .. }
        | TermF::Gate { .. }
        | TermF::OffsetBy { .. }
        | TermF::Piecewise(_)
        | TermF::Ref { .. }) => layer.children().into_iter().any(moves),
    }
}

/// `term` with each reference beneath a constructor that moves time read as
/// `Absent`.
fn unmoved(term: &Term) -> Term {
    let absent = |below: &Term| {
        below.cata(|layer| match layer {
            TermF::Ref { .. } => fpl::mk_absent(),
            layer @ (TermF::Flat { .. }
            | TermF::Decay { .. }
            | TermF::Curve { .. }
            | TermF::Absent
            | TermF::Conj { .. }
            | TermF::Least { .. }
            | TermF::Offset { .. }
            | TermF::Importance { .. }
            | TermF::Gate { .. }
            | TermF::OffsetBy { .. }
            | TermF::Shift { .. }
            | TermF::Within { .. }
            | TermF::Periodic { .. }
            | TermF::After { .. }
            | TermF::Recur { .. }
            | TermF::Piecewise(_)) => Term::new(layer),
        })
    };
    match term.out() {
        TermF::Shift { delta, term } => Term::new(TermF::Shift {
            delta: *delta,
            term: absent(term),
        }),
        TermF::Within { window, p, term } => Term::new(TermF::Within {
            window: *window,
            p: *p,
            term: absent(term),
        }),
        TermF::Periodic {
            period,
            anchor,
            term,
        } => Term::new(TermF::Periodic {
            period: *period,
            anchor: *anchor,
            term: absent(term),
        }),
        TermF::After {
            event,
            anchor,
            term: body,
            pending,
            needs,
        } => Term::new(TermF::After {
            event: event.clone(),
            anchor: *anchor,
            term: absent(body),
            pending: unmoved(pending),
            needs: *needs,
        }),
        TermF::Recur {
            todo,
            anchor,
            term: body,
            pending,
        } => Term::new(TermF::Recur {
            todo: todo.clone(),
            anchor: *anchor,
            term: absent(body),
            pending: unmoved(pending),
        }),
        layer @ (TermF::Flat { .. }
        | TermF::Decay { .. }
        | TermF::Curve { .. }
        | TermF::Absent
        | TermF::Conj { .. }
        | TermF::Least { .. }
        | TermF::Offset { .. }
        | TermF::Importance { .. }
        | TermF::Gate { .. }
        | TermF::OffsetBy { .. }
        | TermF::Piecewise(_)
        | TermF::Ref { .. }) => Term::new(layer.map(unmoved)),
    }
}

/// `term`, a function of `key`, with each branch of each `Piecewise` at a
/// same-instant position that is not in force at `at` replaced by
/// `Conj([Ref(key), Ref(UNKNOWN)])`: a loop of one, and an unknown todo. A
/// branch beneath a constructor that moves time is read at other instants,
/// so it is kept.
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
        TermF::Piecewise(schedule) => {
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
            Term::new(TermF::Piecewise(Schedule::of(head, knots)))
        }
        TermF::Shift { .. } | TermF::Within { .. } | TermF::Periodic { .. } => term.clone(),
        TermF::After {
            event,
            anchor,
            term: body,
            pending,
            needs,
        } => Term::new(TermF::After {
            event: event.clone(),
            anchor: *anchor,
            term: body.clone(),
            pending: spliced(pending, key, at),
            needs: *needs,
        }),
        TermF::Recur {
            todo,
            anchor,
            term: body,
            pending,
        } => Term::new(TermF::Recur {
            todo: todo.clone(),
            anchor: *anchor,
            term: body.clone(),
            pending: spliced(pending, key, at),
        }),
        layer @ (TermF::Flat { .. }
        | TermF::Decay { .. }
        | TermF::Curve { .. }
        | TermF::Absent
        | TermF::Conj { .. }
        | TermF::Least { .. }
        | TermF::Offset { .. }
        | TermF::Importance { .. }
        | TermF::Gate { .. }
        | TermF::OffsetBy { .. }
        | TermF::Ref { .. }) => Term::new(layer.map(|child| spliced(child, key, at))),
    }
}

/// The generator of law 94 draws links whose standing changes case over
/// time: a loop that stands on some stretches and not on others, and a link
/// that does not link on some stretches only. Over 256 sets drawn from a
/// fixed seed, each kind of change occurs at least 20 times.
#[test]
fn the_set_generator_draws_links_whose_standing_changes() {
    use proptest::strategy::ValueTree;
    let mut runner = proptest::test_runner::TestRunner::deterministic();
    let strategy = a_set_with_loops();
    let (mut looped, mut unknown) = (0usize, 0usize);
    for _ in 0..256 {
        let drawn = strategy.new_tree(&mut runner).expect("a draw").current();
        for node in drawn.nodes() {
            let linked = fpl::link(&node, drawn.set());
            let schedule = linked.schedule();
            let cases: Vec<&Standing> = std::iter::once(schedule.head())
                .chain(schedule.knots().iter().map(|(_, standing)| standing))
                .collect();
            let term = cases.iter().any(|s| matches!(s, Standing::Term(_)));
            if term && cases.iter().any(|s| matches!(s, Standing::OnLoop)) {
                looped += 1;
            }
            if term && cases.iter().any(|s| matches!(s, Standing::Unknown(_))) {
                unknown += 1;
            }
        }
    }
    eprintln!("a loop on some stretches: {looped}, unknown on some stretches: {unknown}");
    assert!(looped >= 20 && unknown >= 20, "{looped} {unknown}");
}
