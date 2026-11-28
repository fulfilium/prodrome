//! What `--json` prints: the answer that the WebAssembly module's `entries`
//! prints, through the same function ([`prodrome_wire::json_entries`]).
//!
//! Like [`crate::render`], every function here is total and returns a
//! `String`, so a test reads the answer of a verb.

use prodrome::event::TodoId;
use prodrome_wire::{json_entries, Select};

use crate::Reading;

fn print(reading: &Reading, select: &Select) -> String {
    json_entries(
        &reading.dag,
        &reading.nodes,
        reading.at,
        &reading.entries,
        select,
    )
    .to_string()
}

/// The open todos at the reading's instant, as `list` selects them.
pub fn list(reading: &Reading) -> String {
    print(reading, &Select::Open)
}

/// One todo, `None` when the DAG has never mentioned it.
pub fn show(reading: &Reading, todo: &TodoId) -> Option<String> {
    reading
        .entries
        .iter()
        .any(|entry| &entry.key == todo)
        .then(|| print(reading, &Select::One(todo.clone())))
}
