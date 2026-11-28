//! A §2 literal as JSON.

use prodrome_data::literal;
use prodrome_fpl::fpl;
use serde_json::{json, Map, Value};

/// A §2 literal as JSON, by the obvious mapping — the ONE reading of a
/// payload's fields this crate has.
///
/// `None` is `null`, a bool is a bool, a string is a string; an integer is a
/// number where one fits and its print where it does not (§2's integers are
/// unbounded and JSON's are not); a float is a number; a datetime is
/// [`fpl::iso`], the one instant shape this crate speaks; a timedelta is
/// its three components, which is what it IS; a tuple is an array; and a
/// constructor call is an object of its fields with its name under `"kind"`.
///
/// A nested call whose own field is named `kind` keeps the FIELD and loses the
/// tag, because a reader is after the value; the core kinds and the reference
/// payload have no such field, and a host that adds one should expect it.
///
/// A TERM ARRIVES AS ITS LITERAL SHAPE HERE, not as `to_json`'s — this
/// mapping is a payload's, and a payload's fields are opaque to this crate. A
/// caller that wants a term as `to_json` reads `fold`'s `specs`/`flatten`, or
/// hands the print to `term_json`.
pub fn json_literal(value: &literal::Value) -> Value {
    match value {
        literal::Value::None => Value::Null,
        literal::Value::Bool(flag) => Value::Bool(*flag),
        literal::Value::Int(int) => int
            .as_i64()
            .map_or_else(|| Value::String(literal::print_literal(value)), Value::from),
        literal::Value::Float(float) => Value::from(float.get()),
        literal::Value::Str(text) => Value::String(text.clone()),
        literal::Value::Datetime(at) => Value::String(fpl::iso(fpl::instant_of(*at))),
        literal::Value::Timedelta(delta) => json!({
            "days": delta.days(),
            "seconds": delta.seconds(),
            "microseconds": delta.microseconds(),
        }),
        literal::Value::Tuple(items) => Value::Array(items.iter().map(json_literal).collect()),
        literal::Value::Call(call) => {
            let mut out = Map::new();
            out.insert("kind".to_owned(), Value::String(call.name.clone()));
            for (name, field) in &call.fields {
                out.insert(name.clone(), json_literal(field));
            }
            Value::Object(out)
        }
    }
}
