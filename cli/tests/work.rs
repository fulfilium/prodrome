//! What `link` and `cancel` refuse, and the words that they print: a write that
//! no number of the plan can hold is refused, and the store stays as it is
//! (SPEC §7.6, "The writers").

mod stores;

use clap::Parser;
use prodrome_cli::command::Cli;
use prodrome_cli::run;
use stores::{answer, fresh, write};

/// A store with the goals `g0` to `g2` at 0.5, the todos `t1` and `t2`, and the
/// todo `t0`, which has a deadline.
fn store() -> std::path::PathBuf {
    let root = fresh();
    answer(&root, &["init", &root.display().to_string()]).expect("a store");
    for name in ["g0", "g1", "g2", "t1", "t2"] {
        let args = ["add", name, "--body", "a todo", "--priority", "50"];
        write(&root, "2026-12-02", &args);
    }
    for args in [
        &["add", "t0", "--body", "a todo", "--deadline", "2026-12-08"][..],
        &["add", "all", "--body", "a group", "--all-of", "g0,g1"],
        &["done", "t2"],
    ] {
        write(&root, "2026-12-02", args);
    }
    root
}

/// The refusal of the write `args` names `words`.
fn refuses(root: &std::path::Path, args: &[&str], words: &str) {
    let at: &[&str] = if args.contains(&"--at") {
        &[]
    } else {
        &["--at", "2026-12-03"]
    };
    let args = [args, at, &["--actor", "ada"]].concat();
    let refused = answer(root, &args).expect_err("a refusal");
    assert!(refused.contains(words), "{args:?}: {refused}");
}

#[test]
fn a_link_that_no_number_of_the_plan_holds_is_refused() {
    let root = store();
    let before = answer(&root, &["verify"]).expect("the store verifies");
    for (args, words) in [
        (&["link", "t1", "g0"][..], "give --now LEVEL"),
        (&["link", "t1", "all", "--done", "0.9"], "all is a group"),
        (&["link", "all", "g2", "--done", "0.9"], "all is a group"),
        (
            &["link", "t1", "t1", "--done", "0.9"],
            "t1 is the todo and the goal",
        ),
        (
            &["link", "t1", "g0", "--done", "0.9", "--missed", "0.1"],
            "t1 has no one deadline",
        ),
        (
            &["link", "t0", "g0", "--done", "0.9", "--missed", "0.6"],
            "once the deadline has passed is above its level 0.500 now",
        ),
        (
            &["link", "t1", "g0", "--done", "0.4"],
            "is above its level 0.400 with the todo done",
        ),
        (
            &["link", "t1", "g0", "--now", "0.0001"],
            "say at least 0.001",
        ),
        (&["link", "t2", "g0", "--done", "0.9"], "t2 is not open"),
        (
            &[
                "link",
                "t0",
                "g0",
                "--done",
                "0.9",
                "--missed",
                "0.1",
                "--at",
                "2026-12-09",
            ],
            "the deadline of t0 has passed",
        ),
        (&["link", "t1", "g0", "--done", "1.5"], "1.5"),
        (&["link", "t1", "g9", "--done", "0.9"], "g9"),
    ] {
        refuses(&root, args, words);
    }
    assert_eq!(
        answer(&root, &["verify"]).expect("the store verifies"),
        before
    );
    std::fs::remove_dir_all(&root).expect("the store goes");
}

/// A cancel of a todo that holds a goal down asks its one question, and it
/// writes nothing before the answer. A todo that holds nothing down has no
/// question.
#[test]
fn a_cancel_asks_why_where_the_todo_holds_a_goal_down() {
    let root = store();
    let link = ["link", "t1", "g0", "--done", "0.8"];
    write(&root, "2026-12-03", &link);
    let before = answer(&root, &["verify"]).expect("the store verifies");
    refuses(&root, &["cancel", "t1"], "--why");
    assert_eq!(
        answer(&root, &["verify"]).expect("the store verifies"),
        before
    );
    write(&root, "2026-12-04", &["cancel", "t1", "--why", "no-fault"]);
    write(&root, "2026-12-04", &["cancel", "t0"]);
    let shown = answer(&root, &["show", "g0", "--at", "2026-12-05"]).expect("the goal");
    assert!(shown.contains("0.800"), "{shown}");
    std::fs::remove_dir_all(&root).expect("the store goes");
}

/// What the write `args` of `ada` at `at` says on the standard error.
fn says(root: &std::path::Path, at: &str, args: &[&str]) -> Vec<String> {
    let store = root.display().to_string();
    let end = ["--actor", "ada", "--at", at, "--store", &store];
    let argv = [&["prodrome"][..], args, &end].concat();
    let cli = Cli::try_parse_from(argv).expect("the arguments parse");
    run(&cli).expect("the verb answers").warnings
}

/// A cancel of a todo whose every goal is done asks nothing, and a write names
/// each goal that a todo no longer holds down.
#[test]
fn a_write_says_which_goal_a_todo_no_longer_holds_down() {
    let root = store();
    write(
        &root,
        "2026-12-03",
        &["link", "t1", "g0", "--done", "0.8", "--now", "0.4"],
    );
    write(&root, "2026-12-03", &["link", "t1", "g1", "--done", "0.8"]);
    assert_eq!(
        says(
            &root,
            "2026-12-04",
            &["link", "t1", "g0", "--now", "0.8", "--done", "0.8"]
        ),
        ["t1 no longer holds down g0"]
    );
    write(&root, "2026-12-05", &["done", "g1"]);
    write(&root, "2026-12-06", &["cancel", "t1"]);
    std::fs::remove_dir_all(&root).expect("the store goes");
}

/// A goal that nothing costs any more can have a deadline again.
#[test]
fn a_todo_whose_costs_are_gone_can_have_a_deadline() {
    let root = store();
    write(&root, "2026-12-03", &["link", "t1", "g0", "--now", "0.4"]);
    write(&root, "2026-12-03", &["link", "g0", "g2", "--now", "0.4"]);
    let dated = ["revise", "g0", "--deadline", "2026-12-20"];
    refuses(&root, &dated, "g0 is held down by other todos");
    write(
        &root,
        "2026-12-04",
        &["link", "t1", "g0", "--now", "0.5", "--done", "0.5"],
    );
    write(&root, "2026-12-05", &dated);
    write(
        &root,
        "2026-12-06",
        &["revise", "g0", "--deadline", "2026-12-24"],
    );
    std::fs::remove_dir_all(&root).expect("the store goes");
}

/// A rhythm decides what is felt of a todo, so a level now that is too low is
/// refused with the level to say in its place. A call that recurs is refused
/// on a todo that holds a goal down.
#[test]
fn a_rhythm_refuses_a_level_that_it_cannot_give() {
    let root = store();
    let body = "Recur(todo=Arg(index=1, sort='entity'), anchor=datetime(2026, 12, 1, 0, 0, 0), term=Decay(start=0.98, end=0.0, end_date=datetime(2026, 12, 11, 0, 0, 0), lead_up=timedelta(days=10), start_date=None), pending=Flat(value=Arg(index=0, sort='unit')))";
    write(
        &root,
        "2026-12-02",
        &["define", "often", body, "--start-definitions"],
    );
    let call = [
        "revise", "t1", "--call", "often", "--arg", "0.5", "--arg", "t1",
    ];
    write(&root, "2026-12-02", &call);
    let low = ["link", "t1", "g0", "--now", "0.1"];
    refuses(&root, &low, "(--missed without --now)");
    write(
        &root,
        "2026-12-03",
        &["link", "t1", "g0", "--missed", "0.1"],
    );
    refuses(&root, &call, "write the recurrence without the call");
    std::fs::remove_dir_all(&root).expect("the store goes");
}

/// The levels after a write read the other stores that the levels before it
/// read.
#[test]
fn a_write_reads_the_other_stores_before_and_after() {
    let (root, other) = (store(), store());
    write(&root, "2026-12-03", &["link", "t1", "g0", "--now", "0.4"]);
    let away = format!("{}/g2", other.display());
    let said = says(&root, "2026-12-04", &["revise", "g0", "--as", &away]);
    assert!(!said.iter().any(|line| line.contains("absent")), "{said:?}");
    assert!(
        said.iter()
            .any(|line| line.starts_with("t1 holds down g0: now 0.5")),
        "{said:?}"
    );
    std::fs::remove_dir_all(&root).expect("the store goes");
    std::fs::remove_dir_all(&other).expect("the store goes");
}
