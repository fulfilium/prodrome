//! The commands of entries 10, 11 and 13 of `docs/UPGRADING.md`. Entry 10 runs on a
//! store that `migrate-links` of an earlier build moved
//! (`fixtures/links-form/`), entry 11 on a store that the build of release
//! 0.13.0 wrote with effects (`fixtures/effects-form/`), and entry 13 on a store
//! with a loop that starts at an instant, which the build before entry 13 wrote
//! (`fixtures/loops-form/`).
//!
//! This file holds one test, because the test changes the process's working
//! directory, so that the commands name the copy.

mod console;

use std::path::{Path, PathBuf};
use std::process::Command;

const PAGE: &str = include_str!("../../docs/UPGRADING.md");

#[test]
fn every_command_of_entries_10_11_and_13_prints_what_the_page_shows() {
    check_entry("10", "11. ", "links-form");
    check_entry("11", "12. ", "effects-form");
    check_entry("13", "What did not break", "loops-form");
}

/// Run the commands of the entry `number`, which ends before the heading
/// `next`, on a new copy of the fixture `store`.
fn check_entry(number: &str, next: &str, store: &str) {
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "prodrome-upgrading-links-{number}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(store);
    let copied = Command::new("cp")
        .arg("-r")
        .arg(fixture)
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
    console::check(&steps);
    let _ = std::fs::remove_dir_all(&dir);
}
