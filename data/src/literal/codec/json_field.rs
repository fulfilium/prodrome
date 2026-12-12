//! A field codec for `#[literal(with = json_field)]`: a serde value stored as
//! its JSON text in one string field. The module needs the feature `json`.

#![warn(clippy::pedantic)]

use std::fmt::Display;

use serde::de::DeserializeOwned;
use serde::Serialize;

use super::Literal;
use crate::literal::{ProdromeError, Value};

/// The JSON text of `value`, as a string.
///
/// # Panics
///
/// `T::serialize` fails. `serde_json` refuses a map whose keys are not
/// strings, and a type can refuse in its own `Serialize` impl. A type that
/// derives `Serialize` over fields with string keys never fails.
pub fn to_value<T: Serialize>(value: &T) -> Value {
    Value::str(
        serde_json::to_string(value)
            .expect("a type stored with json_field serializes to JSON without failing"),
    )
}

/// # Errors
///
/// `value` is not a string, or its text is not the JSON of a `T`.
pub fn from_field<T: DeserializeOwned>(
    value: &Value,
    context: &dyn Display,
) -> Result<T, ProdromeError> {
    let text = String::from_field(value, context)?;
    serde_json::from_str(&text)
        .map_err(|refused| ProdromeError::invalid(format!("{context} is not its JSON: {refused}")))
}
