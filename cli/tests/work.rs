//! Laws 251 and 252: `link` writes the work of a todo in the effects of the
//! todo, and `migrate-work` moves the links of a store in the form of
//! `migrate-links` (SPEC §9).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use clap::Parser;
use prodrome::event::TodoEvent;
use prodrome::fpl::{instant_of, mk_absent, mk_flat};
use prodrome::groups::{in_force, Moves, Plan};
use prodrome::literal::Datetime;
use prodrome::migrate::migrate;
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo};
use prodrome::store::{sync, EventStore, Sender};
use prodrome_cli::command::Cli;
use prodrome_cli::others::Others;
use prodrome_cli::{open, read, run, Row};
use proptest::prelude::*;

#[path = "../../core/tests/common/cases.rs"]
mod cases;

#[path = "../../core/tests/common/links_form.rs"]
mod links_form;

use links_form::{
    a_due, a_step, entry, evening, hour, links, old_events, same, wanted, Due, Goal, Step, DUE,
};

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

/// The day `day` of December, as `--deadline` takes it.
fn day(day: u32) -> String {
    format!("2026-12-{day:02}")
}

fn entries(root: &Path, at: Datetime) -> Vec<Row> {
    let store = open(root, Untrusted::none()).expect("the store opens");
    let reading = read(&store, at, Others::none()).expect("the store reads");
    reading.rows.entries().to_vec()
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

/// The store after the writes of [`old_events`], and what the script says
/// about each goal.
fn old_store(judged: [f64; 2], dues: &[Due], script: &[Step]) -> (PathBuf, Vec<Goal>) {
    let authored = |todo: &str, at, spec| {
        let (spec, none) = (Some(spec), Vec::new);
        let record = mk_authored(
            todo,
            at,
            "ada",
            "todo",
            at,
            "a todo",
            spec,
            none(),
            "",
            "",
            "",
            None,
            vec![],
            vec![],
            "",
        );
        record.expect("a record")
    };
    let root = fresh();
    answer(&root, &["init", &root.display().to_string()]).expect("a store");
    let (events, goals) = old_events(authored, judged, dues, script);
    append(&root, events);
    (root, goals)
}

fn append(root: &Path, events: Vec<TodoEvent<Todo>>) {
    let store = EventStore::<TodoEvent<Todo>, Untrusted>::new(root, Untrusted::none());
    for event in events {
        store.append(event).expect("writes");
    }
}

proptest! {
    #![proptest_config(cases::cases(64))]

    /// Law 252: `migrate-work` appends the events that `migrate` gives, and
    /// prints its counts. A host that appends the events by hand to a copy of
    /// the store has the same rows. The verb lists each link that needs a
    /// level and then writes nothing, and a second run writes nothing.
    #[test]
    fn law_252_migrate_work_appends_the_events_of_migrate(
        judged in [0.05f64..0.95, 0.05f64..0.95],
        dues in prop::collection::vec(a_due(), 4),
        script in prop::collection::vec(a_step(), 0..14),
        ones in [prop::array::uniform4(any::<bool>()), prop::array::uniform4(any::<bool>())],
    ) {
        let (root, goals) = old_store(judged, &dues, &script);
        let at = hour(100);
        let wanted = wanted(&goals, &dues, &ones);
        let copy = fresh();
        let store = open(&root, Untrusted::none()).expect("the store opens");
        sync(&store, &open(&copy, Untrusted::none()).expect("a store"), Sender::Stranger)
            .expect("the copy takes each object");

        if !wanted.needed.is_empty() {
            let before = answer(&root, &["verify"]);
            let args = ["migrate-work", "--actor", "ada", "--at", &stamp(at)];
            let refused = answer(&root, &args).expect_err("a link that states no level");
            let listed: Vec<&str> = refused.lines().skip(1).collect();
            prop_assert_eq!(listed, wanted.needed);
            prop_assert_eq!(before, answer(&root, &["verify"]));
        }
        let file = root.with_extension("levels");
        let stated: String = wanted
            .levels
            .iter()
            .map(|(key, level)| format!("{key} {}\n", level.get()))
            .collect();
        std::fs::write(&file, &stated).expect("the levels");
        let levels = file.display().to_string();
        let said = write(&root, at, &["migrate-work", "--levels", &levels]);

        let reading = read(&open(&copy, Untrusted::none()).expect("opens"), at, Others::none())
            .expect("the copy reads");
        let rows = &reading.rows;
        let policy = Untrusted::none();
        let moved = migrate(
            rows.nodes(), rows.entries(), rows.stores(), &policy, at, "ada", "", wanted.levels,
        )
        .expect("the events");
        append(&copy, moved.events);
        prop_assert!(entries(&root, at) == entries(&copy, at), "the rows differ");
        for (label, number) in [
            ("goals given their own reading", moved.own),
            ("goals given their links back", moved.restored),
            ("links written", moved.written),
            ("functions ended", moved.ended),
            ("links with the offset 1, not written", moved.left_out),
            ("links with the offset 1 whose todo is open", moved.left_open.len()),
            (
                "links with no missed level, written with the level of the goal",
                moved.assumed.len(),
            ),
            ("links not decided", moved.undecided.len()),
        ] {
            prop_assert_eq!(count(&said, label), number);
        }

        let before = answer(&root, &["verify"]);
        write(&root, hour(101), &["migrate-work"]);
        prop_assert_eq!(before, answer(&root, &["verify"]));
        for store in [&root, &copy] {
            std::fs::remove_dir_all(store).expect("the store goes");
        }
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
