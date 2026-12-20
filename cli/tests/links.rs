//! Law 235: `migrate-links` replaces the effects of a store by links, and the
//! writer of effects writes links in a store with no effects in force (SPEC
//! §9).
//!
//! A generated store holds todos with percents, and a script of moves of some
//! todos onto some others. The test writes each move as an `EffectsRevised`,
//! the form that the build of the last release wrote, and runs the verb.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use clap::Parser;
use prodrome::event::{
    mk_effects_revised, Bound, Effects, Level, Likelihood, Move, TodoEvent, TodoId,
};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::store::EventStore;
use prodrome_cli::command::Cli;
use prodrome_cli::run;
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
    /// `effects` leaves no effects in force.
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
