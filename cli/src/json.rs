//! What `--json` prints: the answer that the WebAssembly module's `entries`
//! prints, through the same function ([`prodrome_wire::json_entries`]).
//!
//! Like [`crate::render`], every function here returns a `String`, so a test
//! reads the answer of a verb.

use prodrome::event::TodoId;
use prodrome_wire::{json_entries, Ambiguous, Select};

use crate::price::iso;
use crate::waits::Waits;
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

/// One todo, `None` when the DAG has never mentioned it: the answer of
/// `entries` with this todo as its only row, and the key `priced_by`, the
/// writes that the reading of the todo's spec register names under the
/// policy at the instant ([`Waits::priced`]), each with its `actor`, its
/// `at` and its `note`: one write, or each candidate of a conflict.
///
/// # Errors
///
/// Returns [`Ambiguous`] where two prodromes hold a todo with this id.
pub fn show(
    reading: &Reading,
    waits: &Waits<'_>,
    todo: &TodoId,
) -> Result<Option<String>, Ambiguous> {
    let Some(row) = reading
        .rows
        .entries()
        .iter()
        .find(|entry| &entry.key == todo)
    else {
        return Ok(None);
    };
    let mut answer = json_entries(&reading.rows, &Select::One(todo.clone()))?;
    let priced: Vec<serde_json::Value> = waits
        .priced(row)
        .iter()
        .map(|priced| {
            serde_json::json!({
                "actor": priced.actor,
                "at": iso(priced.at),
                "note": priced.note,
            })
        })
        .collect();
    // `json_entries` answers an object, whose keys this adds one to.
    answer["priced_by"] = serde_json::Value::Array(priced);
    Ok(Some(answer.to_string()))
}
