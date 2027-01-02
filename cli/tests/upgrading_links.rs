//! The commands of entries 16, 17, 24 and 31 of `docs/UPGRADING.md`, each on a
//! store that the build before the entry wrote. Entry 16 runs on a store with a
//! loop that starts at an instant (`fixtures/loops-form/`), and entry 17 on a
//! store in which a later record took the items of a todo away
//! (`fixtures/items-form/`). Entry 24 runs on a store in which two copies added
//! one id with two short texts (`fixtures/short-texts-form/`), and entry 31 on a
//! plan whose todos have effects (`fixtures/moves-form/`).
//!
//! This file holds one test, because the test changes the process's working
//! directory, so that the commands name the copy.

mod console;

use std::path::{Path, PathBuf};
use std::process::Command;

const PAGE: &str = include_str!("../../docs/UPGRADING.md");

#[test]
fn every_command_of_entries_16_17_24_and_31_prints_what_the_page_shows() {
    check_entry("16", "17. ", "loops-form");
    check_entry("17", "18. ", "items-form");
    check_entry("24", "25. ", "short-texts-form");
    check_entry("31", "What did not break", "moves-form");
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
