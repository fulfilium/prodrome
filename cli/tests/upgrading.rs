//! The worked example of `docs/UPGRADING.md`, run on a store written in the
//! todo-tree form that #213 deleted.
//!
//! `fixtures/tree-form/` holds the objects of a store that the build of
//! #212 wrote with three todos: the group `release`, and the todos `docs` and
//! `tests` that it names. The test copies the store to a fresh directory and
//! runs each command of the page in it (see `console/mod.rs`). So each command
//! of the page prints what the page shows, on the fixture store.
//!
//! This file holds one test, because the test changes the process's working
//! directory, so that the commands name the copy.

mod console;

use std::path::PathBuf;
use std::process::Command;

const PAGE: &str = include_str!("../../docs/UPGRADING.md");

#[test]
fn every_command_of_the_page_prints_what_the_page_shows_on_the_tree_store() {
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

    let steps = console::steps(before_entry_10());
    assert!(steps.len() >= 8, "the commands of the page are read");
    console::check(&dir, &steps);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The text of the page before entry 10 starts.
fn before_entry_10() -> &'static str {
    PAGE.split("\n## 10. ").next().expect("a page has a start")
}
