//! The commands of entries 10 and 11 of `docs/UPGRADING.md`, each run on a store that the
//! build of the last release wrote with effects (`fixtures/effects-form/`).
//!
//! This file holds one test, because the test changes the process's working
//! directory, so that the commands name the copy.

mod console;

use std::path::PathBuf;
use std::process::Command;

const PAGE: &str = include_str!("../../docs/UPGRADING.md");

#[test]
fn every_command_of_entries_10_and_11_prints_what_the_page_shows_on_the_effects_store() {
    check_entry("10", "11. ");
    check_entry("11", "What did not break");
}

/// Run the commands of the entry `number`, which ends before the heading
/// `next`, on a new copy of the fixture.
fn check_entry(number: &str, next: &str) {
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "prodrome-upgrading-links-{number}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/effects-form");
    let copied = Command::new("cp")
        .args(["-r", fixture])
        .arg(&dir)
        .status()
        .expect("cp starts");
    assert!(copied.success(), "the fixture is copied");
    std::env::set_current_dir(&dir).expect("the copy");
    let entry = PAGE
        .split(&format!("\n## {number}. "))
        .nth(1)
        .expect("the entry exists");
    let entry = entry
        .split(&format!("\n## {next}"))
        .next()
        .expect("a start");
    let steps = console::steps(entry);
    assert!(steps.len() >= 3, "the commands of the entry are read");
    console::check(&dir, &steps);
    let _ = std::fs::remove_dir_all(&dir);
}
