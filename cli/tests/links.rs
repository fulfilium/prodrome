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
    mk_effects_revised, mk_outcome, mk_spec_revised, Bound, Effects, Level, Likelihood, Move,
    TodoEvent, TodoId,
};
use prodrome::fpl::instant_of;
use prodrome::group::{Edge, Group, Referent};
use prodrome::groups::in_force;
use prodrome::link::{deadline_of, goals_of, write};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::store::EventStore;
use prodrome::term::{CurvePoint, Term};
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
    prop_assert_eq!(count(&said, "goals with an own reading"), goals.len());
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

/// The spec in force of each todo at `at`.
fn specs_of(root: &std::path::Path, at: Datetime) -> BTreeMap<TodoId, Term> {
    let store = open(root, Untrusted::none()).expect("the store opens");
    let reading = read(&store, at, Others::none()).expect("the store reads");
    reading
        .rows
        .entries()
        .iter()
        .map(|entry| {
            (
                entry.key.clone(),
                in_force(entry.spec(), instant_of(at)).clone(),
            )
        })
        .collect()
}

/// A kind of own course that a generated todo holds before the verb runs.
#[derive(Debug, Clone)]
enum Course {
    Unpriced,
    Flat(u8),
    Decay(u8, u8),
    Offset(u8, u8),
    Recur,
    Curve,
    Ref,
}

fn a_course() -> impl Strategy<Value = Course> {
    prop_oneof![
        Just(Course::Unpriced),
        (1u8..98).prop_map(Course::Flat),
        (1u8..98, 1u8..20).prop_map(|(p, d)| Course::Decay(p, d)),
        (1u8..98, 1u8..20).prop_map(|(p, d)| Course::Offset(p, d)),
        Just(Course::Recur),
        Just(Course::Curve),
        Just(Course::Ref),
    ]
}

fn day(days: u8) -> Datetime {
    Datetime::new(2026, 12, 10 + u32::from(days), 9, 0, 0, 0).expect("an instant")
}

/// The spec that the course states for the todo `t{i}`, and none for an
/// unpriced todo.
fn spec_of(i: usize, course: &Course) -> Option<Term> {
    use prodrome::fpl::{
        delta_from_hours, mk_curve, mk_decay, mk_flat, mk_offset, mk_recur, mk_ref,
    };
    let percent = |p: &u8| f64::from(*p) / 100.0;
    let anchor = instant_of(day(0));
    let curve = || {
        mk_curve(vec![
            CurvePoint {
                at: anchor,
                value: 1.0,
                label: String::new(),
            },
            CurvePoint {
                at: instant_of(day(9)),
                value: 0.3,
                label: String::new(),
            },
        ])
    };
    Some(
        match course {
            Course::Unpriced => return None,
            Course::Flat(p) => mk_flat(percent(p)),
            Course::Decay(p, d) => mk_decay(
                percent(p),
                0.0,
                instant_of(day(*d)),
                delta_from_hours(24.0),
                None,
            ),
            Course::Offset(p, d) => {
                mk_decay(0.98, 0.0, instant_of(day(*d)), delta_from_hours(24.0), None)
                    .and_then(|term| mk_offset(percent(p), term))
            }
            Course::Recur => curve().and_then(|curve| {
                mk_flat(0.8).and_then(|pending| mk_recur(format!("t{i}"), anchor, curve, pending))
            }),
            Course::Curve => curve(),
            Course::Ref => mk_ref("g0".to_owned()),
        }
        .expect("a term"),
    )
}

fn open_moves(goal: &str) -> Effects {
    let level = Level::new(1.0).expect("a level");
    let likelihood = Likelihood::new(1.0).expect("a likelihood");
    let bound = Move {
        bound: Bound::AtLeast { level },
        likelihood,
    };
    Effects::Open {
        moves: BTreeMap::from([(TodoId::new(goal).expect("an id"), bound)]),
    }
}

/// Law 235 for one script of own courses: each todo `t{i}` holds the course
/// `courses[i]` and moves the goal `g0`.
fn keeps_courses(courses: &[Course]) -> Result<(), TestCaseError> {
    let root = plain_store(1, courses.len());
    let store = EventStore::<TodoEvent<Todo>, Untrusted>::new(&root, Untrusted::none());
    let at = Datetime::new(2026, 12, 2, 9, 0, 0, 0).expect("an instant");
    for (i, course) in courses.iter().enumerate() {
        if let Some(spec) = spec_of(i, course) {
            store
                .append(mk_spec_revised(&format!("t{i}"), at, "ada", spec, "").expect("an event"))
                .expect("writes");
        }
        store
            .append(
                mk_effects_revised(&format!("t{i}"), at, "ada", open_moves("g0"), "")
                    .expect("an event"),
            )
            .expect("writes");
    }
    let then = Datetime::new(2026, 12, 3, 9, 0, 0, 0).expect("an instant");
    let before = specs_of(&root, then);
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
    let after = specs_of(&root, then);
    let unpriced = courses
        .iter()
        .filter(|c| matches!(c, Course::Unpriced))
        .count();
    for (i, course) in courses.iter().enumerate() {
        let id = TodoId::new(format!("t{i}")).expect("an id");
        if !matches!(course, Course::Unpriced) {
            prop_assert_eq!(&before[&id], &after[&id], "the course of {} changed", id);
        }
    }
    // The count holds the judged level of the goal `g0`, which has no spec.
    prop_assert_eq!(count(&said, "todos given the default 0.5"), unpriced + 1);
    prop_assert_eq!(count(&said, "own courses kept"), courses.len() - unpriced);
    let members = &groups_of(&root, then)[&TodoId::new("g0").expect("an id")];
    prop_assert_eq!(members.len(), courses.len());
    Ok(())
}

proptest! {
    #![proptest_config(cases::cases(64))]

    /// Law 235: the verb keeps the spec of each todo that has one and is no
    /// group, and writes the default percent only for a todo with no spec.
    /// Each mover is a member of its goal.
    #[test]
    fn law_235_migrate_links_keeps_every_own_course(
        courses in prop::collection::vec(a_course(), 1..5),
    ) {
        keeps_courses(&courses)?;
    }
}

/// Law 235 over 20,000 scripts of own courses, run once before a change to the
/// verb is ready: `cargo test -p prodrome-cli --test links -- --ignored`.
#[test]
#[ignore = "run once before a change to the verb is ready"]
fn a_long_run_of_kept_courses() {
    let mut runner = proptest::test_runner::TestRunner::new(cases::cases(20_000));
    let courses = prop::collection::vec(a_course(), 1..5);
    if let Err(failure) = runner.run(&courses, |courses| keeps_courses(&courses)) {
        panic!("{failure}");
    }
}

/// Law 241 for one move: the goal `g` has the priority `judged`, and the todo
/// `m` moves it to `x` with the likelihood `q`, all in hundredths.
fn offsets_a_move(judged: u8, x: u8, q: u8) -> Result<(), TestCaseError> {
    let root = std::env::temp_dir().join(format!(
        "prodrome-links-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    said(&root, &["init", &root.display().to_string()]);
    for (todo, priority) in [("g", judged), ("m", 50)] {
        said(
            &root,
            &[
                "add",
                todo,
                "--body",
                "a todo",
                "--priority",
                &priority.to_string(),
                "--actor",
                "ada",
                "--at",
                "2026-12-01T09:00:00",
            ],
        );
    }
    let store = EventStore::<TodoEvent<Todo>, Untrusted>::new(&root, Untrusted::none());
    let at = Datetime::new(2026, 12, 2, 9, 0, 0, 0).expect("an instant");
    let bound = Bound::AtLeast {
        level: Level::new(f64::from(x) / 100.0).expect("a level"),
    };
    let likelihood = Likelihood::new(f64::from(q) / 100.0).expect("a likelihood");
    let moves = BTreeMap::from([(TodoId::new("g").expect("an id"), Move { bound, likelihood })]);
    store
        .append(mk_effects_revised("m", at, "ada", Effects::Open { moves }, "").expect("an event"))
        .expect("writes");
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
    let then = Datetime::new(2026, 12, 4, 9, 0, 0, 0).expect("an instant");
    let group = Group::of_term(&specs_of(&root, then)[&TodoId::new("g").expect("an id")])
        .expect("g is a group");
    let (judged, x, q) = (
        f64::from(judged) / 100.0,
        f64::from(x) / 100.0,
        f64::from(q) / 100.0,
    );
    let lift = if judged < 1.0 {
        q * (x - judged).max(0.0) / (1.0 - judged)
    } else {
        0.0
    };
    let offsets: Vec<f64> = group.edges().iter().map(|edge| edge.offset).collect();
    prop_assert_eq!(offsets.len(), 1);
    prop_assert!(
        (offsets[0] - (1.0 - lift)).abs() <= 1e-9,
        "{offsets:?} {lift}"
    );
    if x <= judged {
        prop_assert!((offsets[0] - 1.0).abs() <= 1e-12);
    }
    Ok(())
}

proptest! {
    #![proptest_config(cases::cases(64))]

    /// Law 241: the verb writes the offset `1 - lift` for each link, and the
    /// offset 1 for a move whose target is at or below the judged level.
    #[test]
    fn law_241_migrate_links_writes_the_offset_of_each_move(
        judged in 1u8..=100,
        x in 1u8..=100,
        q in 1u8..=100,
    ) {
        offsets_a_move(judged, x, q)?;
    }
}

/// An ask of the writer: no deadline, or the deadline `day(d)`.
fn an_ask() -> impl Strategy<Value = Option<u8>> {
    prop::option::of(1u8..4)
}

fn effects_of(ask: Option<u8>) -> Effects {
    match ask {
        None => open_moves("g0"),
        Some(d) => {
            let level = Level::new(1.0).expect("a level");
            let likelihood = Likelihood::new(1.0).expect("a likelihood");
            let done = Move {
                bound: Bound::AtLeast { level },
                likelihood,
            };
            let missed = Level::new(0.0).expect("a level");
            Effects::Due {
                deadline: day(d),
                moves: BTreeMap::from([(
                    TodoId::new("g0").expect("an id"),
                    mk_outcome(done, missed).expect("an outcome"),
                )]),
            }
        }
    }
}

/// Law 236 for one todo that holds `course`, and two writes that ask
/// `first` and then `second`.
fn retimes(course: &Course, first: Option<u8>, second: Option<u8>) -> Result<(), TestCaseError> {
    let root = plain_store(1, 1);
    let store = EventStore::<TodoEvent<Todo>, Untrusted>::new(&root, Untrusted::none());
    let at = Datetime::new(2026, 12, 2, 9, 0, 0, 0).expect("an instant");
    if let Some(spec) = spec_of(0, course) {
        store
            .append(mk_spec_revised("t0", at, "ada", spec, "").expect("an event"))
            .expect("writes");
    }
    let todo = TodoId::new("t0").expect("an id");
    let now = Datetime::new(2026, 12, 3, 9, 0, 0, 0).expect("an instant");
    let mut written = Vec::new();
    for ask in [first, second] {
        let opened = open(&root, Untrusted::none()).expect("the store opens");
        let reading = read(&opened, now, Others::none()).expect("the store reads");
        written = write(
            reading.rows.entries(),
            reading.rows.stores(),
            now,
            "ada",
            "",
            todo.clone(),
            effects_of(ask),
        )
        .expect("the writer accepts");
        for event in written.clone() {
            store.append(event).expect("writes");
        }
    }
    let opened = open(&root, Untrusted::none()).expect("the store opens");
    let reading = read(&opened, now, Others::none()).expect("the store reads");
    let entry = reading
        .rows
        .entries()
        .iter()
        .find(|e| e.key == todo)
        .expect("a row");
    match course {
        Course::Recur | Course::Curve | Course::Ref => {
            let before = spec_of(0, course).expect("a spec");
            prop_assert_eq!(&before, in_force(entry.spec(), instant_of(now)));
        }
        Course::Unpriced | Course::Flat(_) | Course::Decay(..) | Course::Offset(..) => {
            prop_assert_eq!(deadline_of(entry, now), second.map(|d| instant_of(day(d))));
            if first == second {
                let revised = written.iter().any(|event| {
                    matches!(event, TodoEvent::SpecRevised(_)) && event.todo() == &todo
                });
                prop_assert!(!revised, "the second write revised the spec");
            }
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(cases::cases(64))]

    /// Law 236: a write that asks a deadline leaves that deadline in force,
    /// a write that asks none leaves none, a write that asks the deadline in
    /// force writes no course, and a course that is not a percent with a
    /// deadline stays as it is.
    #[test]
    fn law_236_the_writer_sets_the_deadline_that_it_is_asked(
        course in a_course(),
        first in an_ask(),
        second in an_ask(),
    ) {
        retimes(&course, first, second)?;
    }
}
