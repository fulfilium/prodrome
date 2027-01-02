//! What `link` and `cancel` refuse, and the words that they print: a write that
//! no number of the plan can hold is refused, and the store stays as it is
//! (SPEC §7.6, "The writers").

mod stores;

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
