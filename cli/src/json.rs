//! What `--json` prints: the answer that the WebAssembly module's `entries`
//! prints, through the same function ([`prodrome_wire::json_entries`]).
//!
//! Like [`crate::render`], every function here returns a `String`, so a test
//! reads the answer of a verb.

use prodrome::event::TodoId;
use prodrome_wire::{json_entries, Ambiguous, Select};

use crate::Reading;

fn print(reading: &Reading, select: &Select) -> Result<String, Ambiguous> {
    Ok(json_entries(&reading.rows, select)?.to_string())
}

/// The open todos at the reading's instant, as `list` selects them.
///
/// # Errors
///
/// Returns [`Ambiguous`] where two prodromes hold a todo with one id.
pub fn list(reading: &Reading) -> Result<String, Ambiguous> {
    print(reading, &Select::Open)
}

/// One todo, `None` when the DAG has never mentioned it.
///
/// # Errors
///
/// Returns [`Ambiguous`] where two prodromes hold a todo with this id.
pub fn show(reading: &Reading, todo: &TodoId) -> Result<Option<String>, Ambiguous> {
    reading
        .rows
        .entries()
        .iter()
        .any(|entry| &entry.key == todo)
        .then(|| print(reading, &Select::One(todo.clone())))
        .transpose()
}
