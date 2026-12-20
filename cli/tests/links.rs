//! Law 235: `migrate-links` replaces the effects of a store by links, and the
//! writer of effects writes links in a store with no effects in force (SPEC
//! §9).
//!
//! A generated store holds todos with percents, and a script of moves of some
//! todos onto some others. The test writes each move as an `EffectsRevised`,
//! the form that the build of the last release wrote, and runs the verb.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use clap::Parser;
use prodrome::event::{
    mk_effects_revised, mk_spec_revised, Bound, Effects, Level, Likelihood, Move, TodoEvent, TodoId,
};
use prodrome::fpl::instant_of;
use prodrome::group::{Edge, Group, Referent};
use prodrome::groups::in_force;
use prodrome::link::goals_of;
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::store::EventStore;
use prodrome_cli::command::Cli;
use prodrome_cli::others::Others;
use prodrome_cli::{open, read, run};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;

#[path = "../../core/tests/common/cases.rs"]
mod cases;

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn said(root: &std::path::Path, args: &[&str]) -> String {
    let mut argv: Vec<String> = vec!["prodrome".to_owned()];
    argv.extend(args.iter().map(|arg| (*arg).to_owned()));
    argv.extend(["--store".to_owned(), root.display().to_string()]);
    run(&Cli::try_parse_from(argv).expect("the arguments parse"))
        .expect("the verb answers")
        .text
}

fn count(text: &str, label: &str) -> usize {
    text.lines()
        .find_map(|line| line.strip_prefix(label))
        .and_then(|rest| rest.trim().parse().ok())
        .unwrap_or_else(|| panic!("no count {label:?} in {text}"))
}

/// A store of `percents.len()` todos `t0`, `t1`, …, where the todo `t{i}`
/// moves the goals `moves[i]` (each a number under `percents.len()`, never
/// `i`), written as effects.
fn old_store(percents: &[u8], moves: &[Vec<usize>]) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "prodrome-links-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    said(&root, &["init", &root.display().to_string()]);
    for (i, percent) in percents.iter().enumerate() {
        said(
            &root,
            &[
                "add",
                &format!("t{i}"),
                "--body",
                "a todo",
                "--priority",
                &percent.to_string(),
                "--actor",
                "ada",
                "--at",
                "2026-12-01T09:00:00",
            ],
        );
    }
    let store = EventStore::<TodoEvent<Todo>, Untrusted>::new(&root, Untrusted::none());
    let at = Datetime::new(2026, 12, 2, 9, 0, 0, 0).expect("an instant");
    for (i, goals) in moves.iter().enumerate() {
        let moves = goals
            .iter()
            .map(|goal| {
                let level = Level::new(1.0).expect("a level");
                let likelihood = Likelihood::new(1.0).expect("a likelihood");
                (
                    TodoId::new(format!("t{goal}")).expect("an id"),
                    Move {
                        bound: Bound::AtLeast { level },
                        likelihood,
                    },
                )
            })
            .collect();
        let effects = mk_effects_revised(&format!("t{i}"), at, "ada", Effects::Open { moves }, "")
            .expect("an event");
        store.append(effects).expect("writes");
    }
    root
}

fn a_script() -> impl Strategy<Value = (Vec<u8>, Vec<Vec<usize>>)> {
    (3usize..6).prop_flat_map(|n| {
        (
            prop::collection::vec(1u8..100, n),
            (0..n)
                .map(|i| {
                    prop::collection::btree_set(0..n, 0..3)
                        .prop_map(move |goals| goals.into_iter().filter(|g| *g != i).collect())
                })
                .collect::<Vec<_>>(),
        )
    })
}

/// Law 235 for one script of moves.
fn migrates(percents: &[u8], moves: &[Vec<usize>]) -> Result<(), TestCaseError> {
    let root = old_store(percents, moves);
    let said = said(
        &root,
        &[
            "migrate-links",
            "--actor",
            "ada",
            "--at",
            "2026-12-03T09:00:00",
        ],
    );
    let in_force: usize = moves.iter().map(Vec::len).sum();
    let with_effects = moves.iter().filter(|goals| !goals.is_empty()).count();
    let goals: std::collections::BTreeSet<&usize> = moves.iter().flatten().collect();
    prop_assert_eq!(count(&said, "moves in force"), in_force);
    prop_assert_eq!(count(&said, "links written"), in_force);
    prop_assert_eq!(count(&said, "todos with effects before"), with_effects);
    prop_assert_eq!(count(&said, "todos linked after"), with_effects);
    prop_assert_eq!(count(&said, "effects in force after"), 0);
    prop_assert_eq!(count(&said, "goals before"), goals.len());
    prop_assert_eq!(count(&said, "goals after"), goals.len());
    prop_assert_eq!(count(&said, "goals with a judged row"), goals.len());
    Ok(())
}

proptest! {
    #![proptest_config(cases::cases(64))]

    /// Law 235: the verb writes one link for each move in force, links each
    /// todo that had effects, leaves no effects in force, and keeps the
    /// goals. Each goal that was a leaf keeps one judged row.
    #[test]
    fn law_235_migrate_links_writes_one_link_for_each_move((percents, moves) in a_script()) {
        migrates(&percents, &moves)?;
    }
}

/// A script for law 235 where the todo `t0` is a group of `t1` and moves the
/// goal `t2`: the members of each group, and the goals that each todo moves.
type GroupScript = (Vec<BTreeSet<usize>>, Vec<BTreeSet<usize>>);

fn a_script_with_a_group_that_moves() -> impl Strategy<Value = GroupScript> {
    (3usize..6).prop_flat_map(|n| {
        let sets = || prop::collection::vec(prop::collection::btree_set(0..n, 0..3), n);
        (sets(), sets()).prop_map(|(mut members, mut moves)| {
            for (i, set) in members.iter_mut().enumerate() {
                set.retain(|member| *member > i);
            }
            for (i, set) in moves.iter_mut().enumerate() {
                set.remove(&i);
            }
            members[0].insert(1);
            moves[0].insert(2);
            (members, moves)
        })
    })
}

/// The groups in force of a store, as each goal and its members.
fn groups_of(root: &std::path::Path, at: Datetime) -> BTreeMap<TodoId, BTreeSet<TodoId>> {
    let store = open(root, Untrusted::none()).expect("the store opens");
    let reading = read(&store, at, Others::none()).expect("the store reads");
    reading
        .rows
        .entries()
        .iter()
        .filter_map(|entry| {
            let group = Group::of_term(in_force(entry.spec(), instant_of(at)))?;
            let members = group
                .edges()
                .iter()
                .filter_map(|edge| match &edge.member {
                    Referent::Here(todo) => Some(todo.clone()),
                    Referent::In { .. } => None,
                })
                .collect();
            Some((entry.key.clone(), members))
        })
        .collect()
}

/// Law 235 for a store where a todo is a group and also moves goals: each
/// group before is a group after, and keeps its members.
fn keeps_groups((members, moves): &GroupScript) -> Result<(), TestCaseError> {
    let n = members.len();
    let root = old_store(&vec![50; n], &vec![Vec::new(); n]);
    let store = EventStore::<TodoEvent<Todo>, Untrusted>::new(&root, Untrusted::none());
    let at = Datetime::new(2026, 12, 2, 9, 0, 0, 0).expect("an instant");
    let id = |i: usize| TodoId::new(format!("t{i}")).expect("an id");
    for (i, set) in members
        .iter()
        .enumerate()
        .filter(|(_, set)| !set.is_empty())
    {
        let edges = set.iter().map(|member| Edge::to(id(*member))).collect();
        let group = Group::new(-4.0, edges).expect("a group");
        let spec = mk_spec_revised(&format!("t{i}"), at, "ada", group.term().clone(), "")
            .expect("an event");
        store.append(spec).expect("writes");
    }
    for (i, goals) in moves
        .iter()
        .enumerate()
        .filter(|(_, goals)| !goals.is_empty())
    {
        let moves = goals
            .iter()
            .map(|goal| {
                let level = Level::new(1.0).expect("a level");
                let likelihood = Likelihood::new(1.0).expect("a likelihood");
                (
                    id(*goal),
                    Move {
                        bound: Bound::AtLeast { level },
                        likelihood,
                    },
                )
            })
            .collect();
        let effects = mk_effects_revised(&format!("t{i}"), at, "ada", Effects::Open { moves }, "")
            .expect("an event");
        store.append(effects).expect("writes");
    }
    let then = Datetime::new(2026, 12, 3, 9, 0, 0, 0).expect("an instant");
    let before = groups_of(&root, then);
    said(
        &root,
        &[
            "migrate-links",
            "--actor",
            "ada",
            "--at",
            "2026-12-03T09:00:00",
        ],
    );
    let after = groups_of(&root, then);
    for (goal, kept) in &before {
        let now = after.get(goal);
        prop_assert!(now.is_some(), "{goal} is no longer a group");
        prop_assert!(kept.is_subset(now.expect("a group")));
    }
    Ok(())
}

proptest! {
    #![proptest_config(cases::cases(64))]

    /// Law 235: a todo that is a group and also moves goals stays a group with
    /// its members, and gets links into the goals that it moved.
    #[test]
    fn law_235_migrate_links_keeps_the_group_of_a_todo_that_moves(
        script in a_script_with_a_group_that_moves(),
    ) {
        keeps_groups(&script)?;
    }
}

/// A store of the goals `g0`, `g1`, … and the todos `t0`, `t1`, …, with no
/// effects in force.
fn plain_store(goals: usize, todos: usize) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "prodrome-writer-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    said(&root, &["init", &root.display().to_string()]);
    let ids = (0..goals)
        .map(|i| format!("g{i}"))
        .chain((0..todos).map(|i| format!("t{i}")));
    for id in ids {
        said(
            &root,
            &[
                "add",
                &id,
                "--body",
                "a todo",
                "--actor",
                "ada",
                "--at",
                "2026-12-01T09:00:00",
            ],
        );
    }
    root
}

type Writes = Vec<(usize, std::collections::BTreeSet<usize>)>;

fn a_script_of_writes() -> impl Strategy<Value = Writes> {
    prop::collection::vec(
        (0usize..3, prop::collection::btree_set(0usize..3, 0..3)),
        0..6,
    )
}

/// Law 236 for one script of writes of the verb `effects`, which calls
/// `prodrome::link::write`. `migrate-links` counts the moves in force after
/// the writes.
fn writes(script: &Writes) -> Result<(), TestCaseError> {
    let root = plain_store(3, 3);
    for (todo, goals) in script {
        let moves: String = goals
            .iter()
            .map(|goal| format!("('g{goal}', Move(bound=AtLeast(level=1.0), likelihood=1.0)),"))
            .collect();
        said(
            &root,
            &[
                "effects",
                &format!("t{todo}"),
                &format!("Open(moves=({moves}))"),
                "--actor",
                "ada",
                "--at",
                "2026-12-02T09:00:00",
            ],
        );
    }
    let at = Datetime::new(2026, 12, 3, 9, 0, 0, 0).expect("an instant");
    let store = open(&root, Untrusted::none()).expect("the store opens");
    let reading = read(&store, at, Others::none()).expect("the store reads");
    for (todo, _) in script {
        let moved: std::collections::BTreeSet<TodoId> = script
            .iter()
            .filter(|(other, _)| other == todo)
            .flat_map(|(_, goals)| goals)
            .map(|goal| TodoId::new(format!("g{goal}")).expect("an id"))
            .collect();
        let found = goals_of(
            reading.rows.entries(),
            &TodoId::new(format!("t{todo}")).expect("an id"),
            at,
        );
        prop_assert!(moved.iter().all(|goal| found.contains(goal)));
        prop_assert!(found.windows(2).all(|pair| pair[0] < pair[1]));
    }
    let after = said(
        &root,
        &[
            "migrate-links",
            "--actor",
            "ada",
            "--at",
            "2026-12-03T09:00:00",
        ],
    );
    prop_assert_eq!(count(&after, "moves in force"), 0);
    Ok(())
}

proptest! {
    #![proptest_config(cases::cases(64))]

    /// Law 236: in a store with no effects in force, each write of the verb
    /// `effects` leaves no effects in force, and `goals_of` a todo holds each
    /// goal that a write moved it onto, sorted.
    #[test]
    fn law_236_the_writer_leaves_no_effects_in_force(script in a_script_of_writes()) {
        writes(&script)?;
    }
}

/// Law 236 over 20,000 scripts, run once before a change to the writer is
/// ready: `cargo test -p prodrome-cli --test links -- --ignored`.
#[test]
#[ignore = "run once before a change to the writer is ready"]
fn a_long_run_of_writes() {
    let mut runner = proptest::test_runner::TestRunner::new(cases::cases(20_000));
    if let Err(failure) = runner.run(&a_script_of_writes(), |script| writes(&script)) {
        panic!("{failure}");
    }
}

/// Law 235 over 20,000 scripts, run once before a change to the verb is
/// ready: `cargo test -p prodrome-cli --test links -- --ignored`.
#[test]
#[ignore = "run once before a change to the verb is ready"]
fn a_long_run_of_migrations() {
    let mut runner = proptest::test_runner::TestRunner::new(cases::cases(20_000));
    if let Err(failure) = runner.run(&a_script(), |(percents, moves)| migrates(&percents, &moves)) {
        panic!("{failure}");
    }
}

/// Law 235 for one store: `t0` is a group of `t1` and moves the goal `t2`.
/// The verb keeps the group of `t0`, and links `t0` into `t2`.
#[test]
fn a_group_that_moves_a_goal_keeps_its_members() {
    let root = old_store(&[50, 50, 50], &[Vec::new(), Vec::new(), Vec::new()]);
    let store = EventStore::<TodoEvent<Todo>, Untrusted>::new(&root, Untrusted::none());
    let at = Datetime::new(2026, 12, 2, 9, 0, 0, 0).expect("an instant");
    let group =
        Group::new(-4.0, vec![Edge::to(TodoId::new("t1").expect("an id"))]).expect("a group");
    store
        .append(mk_spec_revised("t0", at, "ada", group.term().clone(), "").expect("an event"))
        .expect("writes");
    let level = Level::new(1.0).expect("a level");
    let likelihood = Likelihood::new(1.0).expect("a likelihood");
    let bound = Move {
        bound: Bound::AtLeast { level },
        likelihood,
    };
    let moves = BTreeMap::from([(TodoId::new("t2").expect("an id"), bound)]);
    store
        .append(mk_effects_revised("t0", at, "ada", Effects::Open { moves }, "").expect("an event"))
        .expect("writes");
    let said = said(
        &root,
        &[
            "migrate-links",
            "--actor",
            "ada",
            "--at",
            "2026-12-03T09:00:00",
        ],
    );
    assert_eq!(count(&said, "goals before"), 2);
    assert_eq!(count(&said, "goals after"), 2);
    let then = Datetime::new(2026, 12, 3, 9, 0, 0, 0).expect("an instant");
    let after = groups_of(&root, then);
    let id = |todo: &str| TodoId::new(todo).expect("an id");
    assert_eq!(after[&id("t0")], BTreeSet::from([id("t1")]));
    assert_eq!(after[&id("t2")], BTreeSet::from([id("t0")]));
}
