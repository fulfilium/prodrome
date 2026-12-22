//! Laws 251 and 252: `link` writes the work of a todo in the effects of the
//! todo, and `migrate-work` moves the links of a store in the form of
//! `migrate-links` (SPEC §9).
//!
//! The function [`old_form`] builds the function of a goal in that form, as
//! the builds before `migrate-work` wrote it: the mean of the judged level and
//! of one mean of the links, each link under its offset.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use clap::Parser;
use prodrome::event::{
    mk_effects_revised, mk_outcome, mk_spec_revised, Bound, Effects, Level, Likelihood, Move,
    TodoEvent, TodoId,
};
use prodrome::fpl::{instant_of, mk_absent, mk_flat, mk_mean, mk_offset, mk_ref};
use prodrome::groups::{in_force, Moves, Plan};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::store::EventStore;
use prodrome::term::{Member, Term};
use prodrome_cli::command::Cli;
use prodrome_cli::others::Others;
use prodrome_cli::{open, read, run, Row};
use proptest::prelude::*;

#[path = "../../core/tests/common/cases.rs"]
mod cases;

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// The path of a store that does not exist yet.
fn fresh() -> PathBuf {
    std::env::temp_dir().join(format!(
        "prodrome-work-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

/// What the command `args` prints on the store `root`, or its refusal.
fn answer(root: &Path, args: &[&str]) -> Result<String, String> {
    let mut argv: Vec<String> = vec!["prodrome".to_owned()];
    argv.extend(args.iter().map(|arg| (*arg).to_owned()));
    argv.extend(["--store".to_owned(), root.display().to_string()]);
    run(&Cli::try_parse_from(argv).expect("the arguments parse"))
        .map(|outcome| outcome.text)
        .map_err(|refused| refused.to_string())
}

/// What the write `args` of `ada` at `at` prints.
fn write(root: &Path, at: Datetime, args: &[&str]) -> String {
    let at = stamp(at);
    let args = [args, &["--actor", "ada", "--at", &at]].concat();
    answer(root, &args).expect("the verb answers")
}

fn stamp(at: Datetime) -> String {
    instant_of(at).format("%Y-%m-%dT%H:%M:%S").to_string()
}

fn count(text: &str, label: &str) -> usize {
    text.lines()
        .find_map(|line| line.strip_prefix(label))
        .and_then(|rest| rest.trim().parse().ok())
        .unwrap_or_else(|| panic!("no count {label:?} in {text}"))
}

/// The instant `hour` hours after 2026-12-02, in December.
fn hour(hour: u32) -> Datetime {
    Datetime::new(2026, 12, 2 + hour / 24, hour % 24, 0, 0, 0).expect("an instant")
}

/// The day of December of a deadline, and the day of a newer deadline.
const DUE: u32 = 10;
const NEWER: u32 = 12;

/// The day `day` of December, as `--deadline` takes it.
fn day(day: u32) -> String {
    format!("2026-12-{day:02}")
}

/// The instant of the deadline `day`: `--deadline` means 17:00 of the day.
fn evening(day: u32) -> Datetime {
    Datetime::new(2026, 12, day, 17, 0, 0, 0).expect("an instant")
}

fn id(name: &str) -> TodoId {
    TodoId::new(name).expect("an id")
}

fn level(at: f64) -> Level {
    Level::new(at).expect("a level")
}

fn certain(done: f64) -> Move {
    Move {
        bound: Bound::AtLeast { level: level(done) },
        likelihood: Likelihood::CERTAIN,
    }
}

fn entries(root: &Path, at: Datetime) -> Vec<Row> {
    let store = open(root, Untrusted::none()).expect("the store opens");
    let reading = read(&store, at, Others::none()).expect("the store reads");
    reading.rows.entries().to_vec()
}

fn entry<'a>(rows: &'a [Row], name: &str) -> &'a Row {
    rows.iter()
        .find(|entry| entry.key == id(name))
        .expect("the todo is in the store")
}

/// The effects in force of a todo with one writer.
fn effects(rows: &[Row], name: &str) -> Effects {
    match &entry(rows, name).reading.effects[..] {
        [effects] => effects.clone(),
        more => panic!("{} effects of {name}", more.len()),
    }
}

/// The level that the plan gives to the goal `name`.
fn level_of(root: &Path, at: Datetime, name: &str) -> f64 {
    let store = open(root, Untrusted::none()).expect("the store opens");
    let reading = read(&store, at, Others::none()).expect("the store reads");
    let rows = reading.rows.entries();
    let plan = Plan::read_unpriced(
        rows,
        instant_of(at),
        &Moves::of(rows),
        reading.rows.stores(),
    )
    .expect("a plan");
    plan.level(&prodrome::groups::located(entry(rows, name)))
        .expect("the goal has a level")
}

/// For each goal, the share of its shortfall that the todo closes, and its
/// missed level where the todo has a deadline.
type Shares = BTreeMap<String, (f64, Option<f64>)>;

/// The deadline of the todo `name`, and its links.
fn links(rows: &[Row], name: &str) -> (Option<Datetime>, Shares) {
    let done = |done: Move| match done.bound {
        Bound::Closes { share } => share.get(),
        Bound::AtLeast { .. } | Bound::AtMost { .. } => panic!("{name} holds a level: {done:?}"),
    };
    match effects(rows, name) {
        Effects::Open { moves } => (
            None,
            moves
                .into_iter()
                .map(|(goal, made)| (goal.to_string(), (done(made), None)))
                .collect(),
        ),
        Effects::Due { deadline, moves } => (
            Some(deadline),
            moves
                .into_iter()
                .map(|(goal, made)| {
                    let missed = made.missed().get();
                    (goal.to_string(), (done(made.done()), Some(missed)))
                })
                .collect(),
        ),
    }
}

/// Whether each goal has the share and the missed level of `wanted`.
fn same(links: &Shares, wanted: &Shares) -> Result<(), TestCaseError> {
    prop_assert_eq!(
        links.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>()
    );
    for ((share, missed), (wanted, stated)) in links.values().zip(wanted.values()) {
        prop_assert!((share - wanted).abs() <= 1e-9, "{share} != {wanted}");
        prop_assert_eq!(missed, stated);
    }
    Ok(())
}

/// One write of a link: the todo, the goal, the done level, and the missed
/// level as a share of the done level.
type Linked = (usize, usize, f64, f64);

/// The store of the todos `t0` to `t2` and the goals `g0` to `g2` after the
/// verb `link` wrote `script`. `t0` has a deadline.
fn linked_store(script: &[Linked]) -> PathBuf {
    let root = fresh();
    answer(&root, &["init", &root.display().to_string()]).expect("a store");
    for name in ["g0", "g1", "g2", "t1", "t2"] {
        let args = ["add", name, "--body", "a todo", "--priority", "50"];
        write(&root, hour(0), &args);
    }
    let due = day(DUE);
    write(
        &root,
        hour(0),
        &["add", "t0", "--body", "a todo", "--deadline", &due],
    );
    for (step, (todo, goal, done, share)) in script.iter().enumerate() {
        let (todo_id, goal) = (format!("t{todo}"), format!("g{goal}"));
        let (done, missed) = (done.to_string(), (done * share).to_string());
        let mut args = vec!["link", &todo_id, &goal, "--done", &done];
        if *todo == 0 {
            args.extend(["--missed", &missed]);
        }
        write(&root, hour(1 + step as u32), &args);
    }
    root
}

proptest! {
    #![proptest_config(cases::cases(48))]

    /// Law 251: after any writes of links, the effects of each todo hold the
    /// last link to each goal and the deadline of the todo. A link holds the
    /// share of the shortfall that the level of `--done` closes, and no goal
    /// has a new judgment.
    #[test]
    fn law_251_a_link_writes_the_effects_of_its_todo(
        script in prop::collection::vec((0usize..3, 0usize..3, 0.51f64..=1.0, 0.0f64..=1.0), 0..8),
    ) {
        let root = linked_store(&script);
        let rows = entries(&root, hour(100));
        for goal in ["g0", "g1", "g2"] {
            let goal = entry(&rows, goal);
            prop_assert_eq!(&goal.reading.judged, &vec![hour(0)]);
            prop_assert_eq!(goal.spec(), &mk_flat(0.5).expect("a level"));
        }
        for todo in 0usize..3 {
            let mut wanted = BTreeMap::new();
            for (_, goal, done, share) in script.iter().filter(|(by, ..)| *by == todo) {
                let missed = (todo == 0).then_some(done * share);
                wanted.insert(format!("g{goal}"), ((done - 0.5) / 0.5, missed));
            }
            let deadline = (todo == 0 && !wanted.is_empty()).then_some(evening(DUE));
            let (stored, links) = links(&rows, &format!("t{todo}"));
            prop_assert_eq!(stored, deadline);
            same(&links, &wanted)?;
        }
        std::fs::remove_dir_all(&root).expect("the store goes");
    }
}

/// `link` refuses a link with no level or with a level that is not above the
/// level that the goal has, a link from a group or to one, a link from a todo
/// to itself or from a todo that no plan can do, and a missed level that does
/// not agree with the deadline of the todo. It then writes nothing.
#[test]
fn a_link_that_states_no_gain_is_refused() {
    let root = linked_store(&[]);
    write(
        &root,
        hour(1),
        &["add", "all", "--body", "a group", "--all-of", "g0,g1"],
    );
    write(&root, hour(1), &["done", "t2"]);
    let before = answer(&root, &["verify"]).expect("the store verifies");
    let late = stamp(evening(DUE + 1));
    for (args, words) in [
        (&["link", "t1", "g0"][..], "give --done LEVEL"),
        (&["link", "t1", "all", "--done", "0.9"], "all is a group"),
        (&["link", "all", "g2", "--done", "0.9"], "all is a group"),
        (&["link", "t1", "t1", "--done", "0.9"], "raises itself"),
        (
            &["link", "t0", "g0", "--done", "0.9"],
            "give --missed LEVEL",
        ),
        (
            &["link", "t1", "g0", "--done", "0.9", "--missed", "0.1"],
            "has no deadline",
        ),
        (
            &["link", "t0", "g0", "--done", "0.5", "--missed", "0.6"],
            "missed",
        ),
        (
            &["link", "t1", "g0", "--done", "0.5"],
            "g0 has the level 0.5 without this link",
        ),
        (&["link", "t2", "g0", "--done", "0.9"], "t2 is not open"),
        (
            &[
                "link", "t0", "g0", "--done", "0.9", "--missed", "0.1", "--at", &late,
            ],
            "the deadline of t0 passed",
        ),
        (&["link", "t1", "g0", "--done", "1.5"], "1.5"),
        (&["link", "t1", "g9", "--done", "0.9"], "g9"),
    ] {
        let now = stamp(hour(2));
        let at: &[&str] = if args.contains(&"--at") {
            &[]
        } else {
            &["--at", &now]
        };
        let args = [args, at, &["--actor", "ada"]].concat();
        let refused = answer(&root, &args).expect_err("a refusal");
        assert!(refused.contains(words), "{args:?}: {refused}");
    }
    assert_eq!(
        answer(&root, &["verify"]).expect("the store verifies"),
        before
    );
}

/// A todo keeps its function only where the function says more than open,
/// done and missed: `link` ends a plain function, and keeps a `Recur`.
#[test]
fn a_link_ends_a_function_that_says_no_more_than_the_effects() {
    let root = linked_store(&[(0, 0, 0.9, 0.5), (1, 0, 0.9, 0.0)]);
    let recur = "Recur(todo='t2', anchor=datetime(2026, 12, 2, 0, 0, 0), \
                 term=Flat(value=0.2), pending=Flat(value=0.4))";
    write(&root, hour(5), &["revise", "t2", "--term", recur]);
    write(&root, hour(6), &["link", "t2", "g0", "--done", "0.9"]);
    let rows = entries(&root, hour(7));
    let at = instant_of(hour(7));
    for todo in ["t0", "t1"] {
        assert_eq!(in_force(entry(&rows, todo).spec(), at), &mk_absent());
    }
    assert_ne!(in_force(entry(&rows, "t2").spec(), at), &mk_absent());
}

/// The function of a goal in the form of `migrate-links`.
fn old_form(judged: f64, links: &[(usize, f64)]) -> Term {
    let row = |term| Member { weight: 1.0, term };
    let inner = links
        .iter()
        .map(|(todo, offset)| {
            let todo = mk_ref(format!("t{todo}")).expect("a reference");
            row(mk_offset(*offset, todo).expect("a link"))
        })
        .collect();
    let mut rows = vec![row(mk_flat(judged).expect("a level"))];
    if !links.is_empty() {
        rows.push(row(mk_mean(inner, -4.0).expect("the links")));
    }
    mk_mean(rows, -4.0).expect("a goal")
}

/// One write of a store in the old form.
#[derive(Debug, Clone)]
enum Step {
    /// The goal gets a link of the todo, with the offset.
    Links(usize, usize, f64),
    /// Somebody judges the goal, and the program keeps the links.
    Judges(usize, f64),
    /// Somebody judges the goal with a plain level, which drops the links.
    Drops(usize, f64),
    /// The todo is done.
    Does(usize),
}

fn a_step() -> impl Strategy<Value = Step> {
    let offset = prop_oneof![1 => Just(0.0), 1 => Just(1.0), 6 => 0.01f64..0.99];
    prop_oneof![
        5 => (0usize..2, 0usize..4, offset).prop_map(|(goal, todo, d)| Step::Links(goal, todo, d)),
        2 => (0usize..2, 0.05f64..0.95).prop_map(|(goal, judged)| Step::Judges(goal, judged)),
        1 => (0usize..2, 0.05f64..0.95).prop_map(|(goal, judged)| Step::Drops(goal, judged)),
        2 => (0usize..4).prop_map(Step::Does),
    ]
}

/// The deadline of a todo in the old form: its effects before `migrate-links`
/// held a deadline and one missed level, and a later write of its function
/// can hold a newer deadline.
#[derive(Debug, Clone, Copy)]
enum Due {
    Never,
    Effects(f64),
    Function(f64),
}

fn a_due() -> impl Strategy<Value = Due> {
    prop_oneof![
        Just(Due::Never),
        (0.0f64..0.5).prop_map(Due::Effects),
        (0.0f64..0.5).prop_map(Due::Function),
    ]
}

/// What the script says about one goal.
struct Goal {
    judged: f64,
    /// The offset of each link of the latest group.
    links: BTreeMap<usize, f64>,
    /// The todos done since the latest judgment.
    done: Vec<usize>,
    dropped: bool,
}

/// The store of two goals and four todos after `script`, and what the script
/// says about each goal.
fn old_store(judged: [f64; 2], dues: &[Due], script: &[Step]) -> (PathBuf, Vec<Goal>) {
    let root = fresh();
    answer(&root, &["init", &root.display().to_string()]).expect("a store");
    let store = EventStore::<TodoEvent<Todo>, Untrusted>::new(&root, Untrusted::none());
    let revise = |goal: usize, at, term| {
        let event = mk_spec_revised(&format!("g{goal}"), at, "ada", term, "").expect("an event");
        store.append(event).expect("writes");
    };
    let mut goals: Vec<Goal> = Vec::new();
    for (goal, judged) in judged.into_iter().enumerate() {
        let name = format!("g{goal}");
        write(&root, hour(0), &["add", &name, "--body", "a goal"]);
        revise(goal, hour(0), mk_flat(judged).expect("a level"));
        goals.push(Goal {
            judged,
            links: BTreeMap::new(),
            done: Vec::new(),
            dropped: false,
        });
    }
    for (todo, due) in dues.iter().enumerate() {
        let name = format!("t{todo}");
        write(
            &root,
            hour(0),
            &["add", &name, "--body", "a todo", "--priority", "50"],
        );
        let (Due::Effects(missed) | Due::Function(missed)) = *due else {
            continue;
        };
        let outcome = mk_outcome(certain(1.0), level(missed)).expect("an outcome");
        let moves = [("g0", outcome), ("g1", outcome)]
            .into_iter()
            .map(|(goal, outcome)| (id(goal), outcome))
            .collect();
        let stated = Effects::Due {
            deadline: evening(DUE),
            moves,
        };
        let cleared = Effects::Open {
            moves: BTreeMap::new(),
        };
        for (at, effects) in [(hour(1), stated), (hour(2), cleared)] {
            let event = mk_effects_revised(&name, at, "ada", effects, "").expect("an event");
            store.append(event).expect("writes");
        }
        if let Due::Function(_) = due {
            write(
                &root,
                hour(3),
                &["revise", &name, "--deadline", &day(NEWER)],
            );
        }
    }
    let mut closed = [false; 4];
    for (step, write_of) in script.iter().enumerate() {
        let at = hour(4 + step as u32);
        let kept = |goal: &Goal| {
            let links: Vec<_> = goal.links.iter().map(|(todo, d)| (*todo, *d)).collect();
            old_form(goal.judged, &links)
        };
        match *write_of {
            Step::Links(goal, todo, offset) => {
                let held = &mut goals[goal];
                if closed[todo] || !held.dropped && held.links.contains_key(&todo) {
                    continue;
                }
                if std::mem::take(&mut held.dropped) {
                    held.links.clear();
                }
                held.links.insert(todo, offset);
                revise(goal, at, kept(held));
            }
            Step::Judges(goal, judged) | Step::Drops(goal, judged) => {
                let drops = matches!(write_of, Step::Drops(..));
                let held = &mut goals[goal];
                held.judged = judged;
                held.done.clear();
                held.dropped |= drops;
                if held.dropped || held.links.is_empty() {
                    revise(goal, at, mk_flat(judged).expect("a level"));
                } else {
                    revise(goal, at, kept(held));
                }
            }
            Step::Does(todo) => {
                if !std::mem::replace(&mut closed[todo], true) {
                    write(&root, at, &["done", &format!("t{todo}")]);
                    for goal in &mut goals {
                        goal.done.push(todo);
                    }
                }
            }
        }
    }
    (root, goals)
}

proptest! {
    #![proptest_config(cases::cases(64))]

    /// Law 252: `migrate-work` moves each link of the latest group of each
    /// goal into the effects of its todo, as the share `1 − d` of the offset
    /// `d`, with the missed level and the deadline of the todo. A link of the
    /// offset 0 takes the share of the level that `--levels` states, and the
    /// verb refuses it with no level. A link of the offset 1 takes the share of
    /// its level too, and with no level it is not written. The function of each
    /// goal is then its own reading, at the level that the finished work gives.
    /// A second run writes nothing.
    #[test]
    fn law_252_migrate_work_keeps_each_link_and_each_level(
        judged in [0.05f64..0.95, 0.05f64..0.95],
        dues in prop::collection::vec(a_due(), 4),
        script in prop::collection::vec(a_step(), 0..14),
        levels_of_ones in [prop::array::uniform4(any::<bool>()), prop::array::uniform4(any::<bool>())],
    ) {
        let (root, goals) = old_store(judged, &dues, &script);
        let at = hour(100);
        let mut wanted: Vec<Shares> = vec![BTreeMap::new(); 4];
        let mut stated = String::new();
        let (mut needed, mut left_out) = (Vec::new(), 0);
        for (number, goal) in goals.iter().enumerate() {
            for (todo, offset) in &goal.links {
                if *offset == 1.0 && !levels_of_ones[number][*todo] {
                    left_out += 1;
                    continue;
                }
                let share = if *offset == 0.0 || *offset == 1.0 {
                    if *offset == 0.0 {
                        needed.push(format!("g{number}<t{todo}"));
                    }
                    stated.push_str(&format!("g{number}<t{todo} 0.97\n"));
                    (0.97 - goal.judged) / (1.0 - goal.judged)
                } else {
                    1.0 - offset
                };
                let missed = match dues[*todo] {
                    Due::Never => None,
                    Due::Effects(missed) | Due::Function(missed) => Some(missed),
                };
                wanted[*todo].insert(format!("g{number}"), (share, missed));
            }
        }
        let file = root.with_extension("levels");
        if !needed.is_empty() {
            let before = answer(&root, &["verify"]);
            let args = ["migrate-work", "--actor", "ada", "--at", &stamp(at)];
            let refused = answer(&root, &args).expect_err("a link that states no level");
            let listed: Vec<&str> = refused.lines().skip(1).collect();
            prop_assert_eq!(listed, needed);
            prop_assert_eq!(before, answer(&root, &["verify"]));
        }
        std::fs::write(&file, &stated).expect("the levels");
        let levels = file.display().to_string();
        let said = write(&root, at, &["migrate-work", "--levels", &levels]);
        prop_assert_eq!(count(&said, "links written"), wanted.iter().map(BTreeMap::len).sum::<usize>());
        prop_assert_eq!(count(&said, "links with the offset 1, not written"), left_out);
        prop_assert_eq!(count(&said, "links not decided"), 0);
        let rows = entries(&root, at);
        for (todo, wanted) in wanted.iter().enumerate() {
            let (deadline, links) = links(&rows, &format!("t{todo}"));
            same(&links, wanted)?;
            let due = match dues[todo] {
                Due::Never => None,
                Due::Effects(_) => Some(evening(DUE)),
                Due::Function(_) => Some(evening(NEWER)),
            };
            if !wanted.is_empty() {
                prop_assert_eq!(deadline, due);
            }
        }
        for (number, goal) in goals.iter().enumerate().filter(|(_, goal)| !goal.dropped) {
            let name = format!("g{number}");
            let left: f64 = goal
                .done
                .iter()
                .filter_map(|todo| wanted[*todo].get(&name))
                .map(|(share, _)| 1.0 - share)
                .product();
            let (read, wanted) = (level_of(&root, at, &name), 1.0 - (1.0 - goal.judged) * left);
            prop_assert!((read - wanted).abs() <= 1e-9, "{name}: {read} != {wanted}");
        }
        let before = answer(&root, &["verify"]);
        std::fs::write(&file, "").expect("the levels");
        let again = write(&root, hour(101), &["migrate-work"]);
        prop_assert_eq!(count(&again, "links written"), 0);
        prop_assert_eq!(count(&again, "goals given their own reading"), 0);
        prop_assert_eq!(before, answer(&root, &["verify"]));
        std::fs::remove_dir_all(&root).expect("the store goes");
        std::fs::remove_file(&file).expect("the levels go");
    }
}

/// A goal at the level 1 whose links have the offset 1 needs no levels file: no
/// level is above 1. The verb leaves the links out, and names the one whose
/// todo is open.
#[test]
fn a_link_that_closes_nothing_is_left_out() {
    let script = [
        Step::Links(0, 0, 1.0),
        Step::Links(0, 1, 1.0),
        Step::Does(1),
    ];
    let (root, _) = old_store([1.0, 0.5], &[Due::Never; 4], &script);
    let said = write(&root, hour(100), &["migrate-work"]);
    assert_eq!(
        said,
        "goals given their own reading 1\n\
         goals given their links back 0\n\
         links written 0\n\
         functions ended 0\n\
         links with the offset 1, not written 2\n\
         links with the offset 1 whose todo is open 1\n  g0<t0\n\
         links with no missed level, written with the level of the goal 0\n\
         links not decided 0"
    );
    let rows = entries(&root, hour(100));
    assert_eq!(links(&rows, "t0"), (None, BTreeMap::new()));
    assert_eq!(level_of(&root, hour(100), "g0"), 1.0);
}
