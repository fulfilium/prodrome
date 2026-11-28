//! A content record as JSON.

use prodrome_fpl::fpl;
use prodrome_todo::event::Authored;
use prodrome_todo::payload::Payload;
use serde_json::{Map, Value};

use crate::literal::json_literal;

/// One content record: the three fields §4 gives every event, then the
/// PAYLOAD's own, keyed by the names it stores them under.
///
/// No rendering of a body, and there could not be one: markup is a compiler
/// this core does not carry (nor should — a browser that rendered its own
/// markup would be a second answer to "may this string become nodes"), and a
/// field's meaning is the host's anyway. A caller that renders adds its own
/// keys beside these.
pub fn json_record<P: Payload>(record: &Authored<P>) -> Value {
    let mut out = Map::new();
    out.insert(
        "todo".to_owned(),
        Value::String(record.todo.as_str().to_owned()),
    );
    out.insert(
        "at".to_owned(),
        Value::String(fpl::iso(fpl::instant_of(record.at))),
    );
    out.insert(
        "actor".to_owned(),
        Value::String(record.actor.as_str().to_owned()),
    );
    for (name, value) in record.payload.fields() {
        out.insert(name.to_owned(), json_literal(&value));
    }
    Value::Object(out)
}
