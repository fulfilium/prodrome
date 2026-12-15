//! What `--json` prints: the answer that the WebAssembly module's `entries`
//! prints, through the same function ([`prodrome_wire::json_entries`]).
//!
//! Like [`crate::render`], every function here returns a `String`, so a test
//! reads the answer of a verb.

use prodrome::event::TodoId;
use prodrome::groups::{Plan, Root};
use prodrome_wire::{json_entries, Ambiguous, Select};
use serde_json::Value;

use crate::price::iso;
use crate::render::{effects_literal, listed};
use crate::waits::Waits;
use crate::Reading;

/// The answer of `json_entries`, where a plan reads the store against one
/// root with each row's `price` added: the number that `list` prints in its
/// price column, at full precision, or `null` where the row has no number. A
/// store with no root, or with several, adds no key, and the row's `value` is
/// then that number. A row that the plan does not price, such as a group or
/// a situation that an action moves, has its own `value` as its `price`.
fn print(reading: &Reading, plan: &Plan, select: &Select) -> Result<Value, Ambiguous> {
    let mut answer = json_entries(&reading.rows, select)?;
    let entries = reading.rows.entries();
    if let Root::One(_) = plan.root(&reading.home()) {
        for row in answer["entries"].as_array_mut().into_iter().flatten() {
            let priced = entries
                .iter()
                .find(|entry| row["todo"] == entry.key.as_str())
                .and_then(|entry| listed(plan, entry));
            row["price"] = priced.map_or(Value::Null, Value::from);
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
/// `entries` with this todo as its only row (with its `price` where [`list`]
/// adds one), and the key `priced_by`, the
/// writes that the reading of the todo's spec register names under the
/// policy at the instant ([`Waits::priced`]), each with its `actor`, its
/// `at` and its `note`: one write, or each candidate of a conflict. The key
/// `effects` lists the effects in force, each candidate as the literal that
/// `prodrome effects` takes: one literal, or one for each candidate of a
/// conflict. A todo that no `EffectsRevised` wrote has the literal of effects
/// that move nothing.
///
/// # Errors
///
/// Returns [`Ambiguous`] where two prodromes hold a todo with this id.
pub fn show(
    reading: &Reading,
    plan: &Plan,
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
    answer["effects"] = row.reading.effects.iter().map(effects_literal).collect();
    Ok(Some(answer.to_string()))
}
