//! The commands of entries 10 and 11 of `docs/UPGRADING.md`, run on a store that the
//! build of the last release wrote with effects (`fixtures/effects-form/`).
//! Entry 11 continues in the store of entry 10.
//!
//! This file holds one test, because the test changes the process's working
//! directory, so that the commands name the copy.

mod console;

use std::path::PathBuf;
use std::process::Command;

const PAGE: &str = include_str!("../../docs/UPGRADING.md");

#[test]
fn every_command_of_entries_10_and_11_prints_what_the_page_shows_on_the_effects_store() {
    let dir: PathBuf =
        std::env::temp_dir().join(format!("prodrome-upgrading-links-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/effects-form");
    let copied = Command::new("cp")
        .args(["-r", fixture])
        .arg(&dir)
        .status()
        .expect("cp starts");
    assert!(copied.success(), "the fixture is copied");
    std::env::set_current_dir(&dir).expect("the copy");
    let entry = PAGE.split("\n## 10. ").nth(1).expect("entry 10 exists");
    let entry = entry
        .split("\n## What did not break")
        .next()
        .expect("a start");
    let steps = console::steps(entry);
    assert!(steps.len() >= 3, "the commands of the entries are read");
    console::check(&dir, &steps);
    let _ = std::fs::remove_dir_all(&dir);
}
