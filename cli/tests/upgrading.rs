//! The worked example of `docs/UPGRADING.md`, run on a store written in the
//! todo-tree form that #213 deleted.
//!
//! `fixtures/tree-form/` holds the objects of a store that the build of
//! #212 wrote with three todos: the group `release`, and the todos `docs` and
//! `tests` that it names. The test copies the store to a fresh directory and
//! runs each command of the page in it (see `console/mod.rs`). So the page
//! shows what this build prints for the store, and the effects that the page
//! writes give the todos prices that are not all 1.
//!
//! This file holds one test, because the test changes the process's working
//! directory, so that the commands name the copy.

mod console;

use std::path::PathBuf;
use std::process::Command;

const PAGE: &str = include_str!("../../docs/UPGRADING.md");

/// The prices that a `list` at the instant of the page prints, in order.
fn prices(dir: &std::path::Path) -> Vec<f64> {
    let (text, ok) = console::perform(dir, "prodrome list --at 2026-12-12T12:00:00");
    assert!(ok, "list failed: {text}");
    text.lines()
        .skip(1)
        .map(|line| {
            let price = line.split_whitespace().next().expect("a price");
            price.parse().expect("a number")
        })
        .collect()
}

#[test]
fn the_effects_of_the_page_give_the_todos_of_a_tree_store_prices_that_are_not_all_1() {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("prodrome-upgrading-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tree-form");
    let copied = Command::new("cp")
        .args(["-r", fixture])
        .arg(&dir)
        .status()
        .expect("cp starts");
    assert!(copied.success(), "the fixture is copied");
    std::env::set_current_dir(&dir).expect("the copy");

    let steps = console::steps(PAGE);
    assert!(steps.len() >= 8, "the commands of the page are read");
    let (before, after) = steps.split_at(2);

    console::check(&dir, before);
    let read = prices(&dir);
    assert_eq!(read[..2], [1.0, 1.0], "a store with no effects prices at 1");

    console::check(&dir, after);
    let read = prices(&dir);
    assert!(
        read.iter().any(|price| *price < 1.0),
        "a todo has a price below 1: {read:?}"
    );
    assert!(
        read.iter().filter(|price| **price == 1.0).count() == 0,
        "no todo prices at 1: {read:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
