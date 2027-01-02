//! What `--json` prints: the answer that the WebAssembly module's `entries`
//! prints, through the same function ([`prodrome_wire::json_entries`]).
//!
//! Like [`crate::render`], every function here returns a `String`, so a test
//! reads the answer of a verb.

use std::collections::BTreeMap;

use prodrome::event::TodoId;
use prodrome::groups::{Moved, Plan, Root};
use prodrome_wire::{json_entries, Ambiguous, Select};
use serde_json::Value;

use crate::price::iso;
use crate::render::{listed, worked};
use crate::waits::Waits;
use crate::Reading;

/// The answer of `json_entries`, with the key `level` on each row whose level
/// other todos hold down ([`worked`]). Where the plan reads the
/// store against one root, each row also has its `price`: the number that
/// `list` prints in its price column, at full precision, or `null` where the
/// row has no number. In a store with no root, or with several, that number
/// is the row's `level`, and its `value` where the row has no such key.
fn print(reading: &Reading, plan: &Plan, select: &Select) -> Result<Value, Ambiguous> {
    let mut answer = json_entries(&reading.rows, select)?;
    let entries = reading.rows.entries();
    let root = plan.root(&reading.home());
    for row in answer["entries"].as_array_mut().into_iter().flatten() {
        let entry = entries
            .iter()
            .find(|entry| row["todo"] == entry.key.as_str());
        if let Some(level) = entry.and_then(|entry| worked(plan, entry)) {
            row["level"] = Value::from(level);
        }
        if let Root::One(_) = root {
            row["price"] = entry
                .and_then(|entry| listed(plan, entry))
                .map_or(Value::Null, Value::from);
        }
    }
    Ok(answer)
}

/// The open todos at the reading's instant, as `list` selects them.
///
/// # Errors
///
/// Returns [`Ambiguous`] where two prodromes hold a todo with one id.
pub fn list(reading: &Reading, plan: &Plan) -> Result<String, Ambiguous> {
    Ok(print(reading, plan, &Select::Open)?.to_string())
}

/// One todo, `None` when the DAG has never mentioned it: the answer of
/// `entries` with this todo as its only row (with its `level`, and its `price`
/// where [`list`] adds one), and the key `priced_by`, the
/// writes that the reading of the todo's spec register names under the
/// policy at the instant ([`Waits::priced`]), each with its `actor`, its
/// `at` and its `note`: one write, or each candidate of a conflict. The key
/// `holds_down` holds each open goal that the todo holds down, with its levels
/// `now` and `done`, and `missed` where the todo has a deadline or recurs.
///
/// # Errors
///
/// Returns [`Ambiguous`] where two prodromes hold a todo with this id.
pub fn show(
    reading: &Reading,
    plan: &Plan,
    moved: &BTreeMap<TodoId, Moved>,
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
    let mut answer = print(reading, plan, &Select::One(todo.clone()))?;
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
    // `json_entries` answers an object, whose keys this adds two to.
    answer["priced_by"] = serde_json::Value::Array(priced);
    answer["holds_down"] = moved
        .iter()
        .map(|(goal, moved)| {
            let mut levels = serde_json::json!({"now": moved.now, "done": moved.done});
            if let Some(missed) = moved.missed {
                levels["missed"] = missed.into();
            }
            (goal.as_str().to_owned(), levels)
        })
        .collect();
    Ok(Some(answer.to_string()))
}
