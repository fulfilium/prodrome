//! The definition of a standing at one instant (`docs/design-loops-heal.md`,
//! section 1.2), on generated sets of two stores: it reads what today's
//! `link` reads where today's `link` links, it ends, and the path of a loop
//! is the active chain of the walk. `standing_cases.rs` holds the named
//! inputs of the note.

use crate::common;

use common::cases::cases;
use common::standing::{a_set_with_loops, an_acyclic_set, Drawn, KEYS};
use prodrome_fpl::standing::set::Node;
use prodrome_fpl::standing::walk::{loop_path, Read};
use prodrome_fpl::standing::{standing, Standing};
use proptest::prelude::*;

/// Two values agree: both `∅`, or both numbers within 1e-9.
fn near(left: Option<f64>, right: Option<f64>) -> bool {
    match (left, right) {
        (Some(a), Some(b)) => (a - b).abs() <= 1e-9,
        (a, b) => a == b,
    }
}

/// Each node of the drawn stores that a key names, with its store.
fn known(drawn: &Drawn) -> Vec<(usize, &'static str, Node)> {
    (0..2)
        .flat_map(|n| KEYS.iter().map(move |key| (n, *key, drawn.node(n, key))))
        .collect()
}

/// The standing of every node of `drawn` at every probe, checked against
/// today's `link` where it links.
fn agrees_with_today(drawn: &Drawn) -> Result<(), TestCaseError> {
    let set = drawn.set();
    for (n, key, node) in known(drawn) {
        for at in &drawn.probes {
            let read = standing(&set, &node, *at);
            prop_assert!(read.is_ok(), "{node} at {at}: {read:?}");
            match (drawn.today(n, key, *at), read.expect("checked")) {
                (Some(today), Standing::Value(value)) => prop_assert!(
                    near(today, value),
                    "{node} at {at}: today {today:?}, the definition {value:?}"
                ),
                (Some(today), other) => prop_assert!(
                    false,
                    "{node} at {at}: today links and reads {today:?}, the definition reads {other:?}"
                ),
                (None, _) => {}
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(cases(256))]

    /// Stage 1 of the note, the first form of law 98: the walk reaches what
    /// the evaluator reads. Over stores whose references draw no loop and
    /// name no unknown todo, today's `link` links every todo, and its value
    /// at each instant is the value of the standing at that instant.
    #[test]
    fn a_store_with_no_loop_reads_as_today(drawn in an_acyclic_set()) {
        let set = drawn.set();
        for (n, key, node) in known(&drawn) {
            for at in &drawn.probes {
                let today = drawn.today(n, key, *at);
                prop_assert!(today.is_some(), "{node}: the generator draws specs that link");
                let read = standing(&set, &node, *at);
                match (today, &read) {
                    (Some(today), Ok(Standing::Value(value))) => prop_assert!(
                        near(today, *value),
                        "{node} at {at}: today {today:?}, the definition {value:?}"
                    ),
                    (today, read) => prop_assert!(
                        false,
                        "{node} at {at}: today {today:?}, the definition {read:?}"
                    ),
                }
            }
        }
    }

    /// The same law over stores with loops and unknown todos: where today's
    /// `link` links a todo, its standing at every instant is the value that
    /// today's link reads. So a standing that is `OnLoop` or `Unknown` is a
    /// todo that today's `link` refuses.
    #[test]
    fn where_today_links_the_standing_is_todays_value(drawn in a_set_with_loops()) {
        agrees_with_today(&drawn)?;
    }

    /// Section 1.3: the standing ends. The evaluation returns a
    /// `Contradiction::Repeat` where a chain of its calls comes back to a
    /// node, so an answer that is not an error is an evaluation whose chains
    /// visit each node at most once: their depth is at most the number of
    /// nodes. An answer that is not an error also means that the evaluation
    /// read no node that the set does not hold where the walk met none
    /// (section 1.2, "The walk and the evaluation agree").
    #[test]
    fn a_standing_ends(drawn in a_set_with_loops()) {
        let set = drawn.set();
        for node in drawn.nodes() {
            for at in &drawn.probes {
                let read = standing(&set, &node, *at);
                prop_assert!(read.is_ok(), "{node} at {at}: {read:?}");
            }
        }
    }

    /// Section 1.4: a node is `OnLoop` exactly where `loop_path` gives a
    /// path. The path starts at the node, its last step is the only step to
    /// the node, and the walk enters each of its other steps once. Where
    /// every step of the path is a same-instant read, every node of the path
    /// is on a loop too.
    #[test]
    fn a_loop_path_is_the_active_chain(drawn in a_set_with_loops()) {
        let set = drawn.set();
        for (_, _, node) in known(&drawn) {
            for at in &drawn.probes {
                let path = loop_path(&set, &node, *at);
                let read = standing(&set, &node, *at).map_err(|e| TestCaseError::fail(format!("{e:?}")))?;
                prop_assert_eq!(path.is_some(), read == Standing::OnLoop, "{} at {}", node, at);
                let Some(path) = path else { continue };
                prop_assert_eq!(&path.from, &node);
                let (last, chain) = path.steps.split_last().expect("a path has a step");
                prop_assert_eq!(&last.to, &node);
                prop_assert!(chain.iter().all(|step| step.to != node), "{:?}", path);
                for (i, step) in chain.iter().enumerate() {
                    prop_assert!(
                        chain[..i].iter().all(|before| (&before.to, before.read) != (&step.to, step.read)),
                        "{:?}", path
                    );
                }
                if path.steps.iter().all(|step| step.read == Read::SameInstant) {
                    for step in chain {
                        let on = standing(&set, &step.to, *at).map_err(|e| TestCaseError::fail(format!("{e:?}")))?;
                        prop_assert_eq!(on, Standing::OnLoop, "{} on {:?}", step.to, path);
                    }
                }
            }
        }
    }
}

/// What one standing at one instant is, for the census of the generator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    /// On a loop whose path holds only same-instant reads.
    SameInstantLoop,
    /// On a loop whose path holds a moved read.
    MovedLoop,
    /// On a loop whose path leaves the node's store.
    LoopAcrossStores,
    Unknown,
    Number,
    Absent,
    /// A value where today's `link` refuses the todo: a reading that the
    /// definition changes.
    ValueWhereTodayRefuses,
}

/// The kinds of the standings of `drawn`, at every probe.
fn census(drawn: &Drawn) -> Vec<Kind> {
    let set = drawn.set();
    let mut kinds = Vec::new();
    for (n, key, node) in known(drawn) {
        for at in &drawn.probes {
            match standing(&set, &node, *at).expect("a standing ends") {
                Standing::OnLoop => {
                    let path = loop_path(&set, &node, *at).expect("a loop has a path");
                    if path.steps.iter().any(|step| step.read == Read::Moved) {
                        kinds.push(Kind::MovedLoop);
                    } else {
                        kinds.push(Kind::SameInstantLoop);
                    }
                    if path
                        .steps
                        .iter()
                        .any(|step| step.to.prodrome != node.prodrome)
                    {
                        kinds.push(Kind::LoopAcrossStores);
                    }
                }
                Standing::Unknown(_) => kinds.push(Kind::Unknown),
                Standing::Value(value) => {
                    kinds.push(match value {
                        Some(_) => Kind::Number,
                        None => Kind::Absent,
                    });
                    if drawn.today(n, key, *at).is_none() {
                        kinds.push(Kind::ValueWhereTodayRefuses);
                    }
                }
            }
        }
    }
    kinds
}

/// The generator of the laws above draws every kind of standing, and loops
/// of each kind: through same-instant reads only, through a moved read, and
/// across two stores. Over 256 sets drawn from a fixed seed, each kind
/// occurs at least 20 times.
#[test]
fn the_set_generator_draws_every_kind_of_standing() {
    use proptest::strategy::ValueTree;
    let mut runner = proptest::test_runner::TestRunner::deterministic();
    let strategy = a_set_with_loops();
    let mut counts = std::collections::BTreeMap::new();
    for _ in 0..256 {
        let drawn = strategy.new_tree(&mut runner).expect("a draw").current();
        for kind in census(&drawn) {
            *counts.entry(kind).or_insert(0usize) += 1;
        }
    }
    eprintln!("{counts:?}");
    for kind in [
        Kind::SameInstantLoop,
        Kind::MovedLoop,
        Kind::LoopAcrossStores,
        Kind::Unknown,
        Kind::Number,
        Kind::Absent,
        Kind::ValueWhereTodayRefuses,
    ] {
        let count = counts.get(&kind).copied().unwrap_or(0);
        assert!(count >= 20, "{kind:?} occurs {count} times: {counts:?}");
    }
}
