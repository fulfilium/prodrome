//! The commands of `docs/guide-a-store-you-can-share-later.md`, run in order
//! in one fresh directory, so that the guide cannot drift from the CLI (see
//! `console/mod.rs` for how a block is read).
//!
//! Each new store has a new genesis, so a write prints names that the guide
//! does not show.
//!
//! This file holds one test, because the test changes the process's
//! working directory, so that the guide's relative paths name the fresh
//! directory.

mod console;

use std::path::PathBuf;

const GUIDE: &str = include_str!("../../docs/guide-a-store-you-can-share-later.md");

fn fresh() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("prodrome-guide-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a fresh directory");
    dir
}

#[test]
fn every_command_of_the_guide_prints_what_the_guide_shows() {
    let steps = console::steps(GUIDE);
    assert!(steps.len() > 10, "the guide's commands are read");
    let dir = fresh();
    std::env::set_current_dir(&dir).expect("the fresh directory");
    console::check(&dir, &steps);
    let _ = std::fs::remove_dir_all(&dir);
}
