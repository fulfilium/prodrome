//! Reads of the fields of a stored call, for a hand-written read of a
//! constructor.
//!
//! Each helper reads through `literal::codec`, as a derived `Literal` impl
//! does, so that both reads refuse with the same messages.

use crate::literal::codec::{self, Literal};
use crate::literal::{Call, Datetime, ProdromeError, Value};

/// Removes the field `name` from `call` and answers its value. Each helper
/// below removes the field that it reads, so the result owns the field's
/// value.
pub fn required(call: &mut Call, name: &str) -> Result<Value, ProdromeError> {
    codec::required(call, name)
}

pub fn as_string(value: Value, context: &str) -> Result<String, ProdromeError> {
    String::from_field(value, &context)
}

pub fn string_field(call: &mut Call, name: &str) -> Result<String, ProdromeError> {
    codec::read(call, name, String::from_field)
}

/// A string field where `""` means absent. A missing field reads as `""`, so
/// a literal without the trailing defaults parses as the canonical print does.
pub fn string_or_empty(call: &mut Call, name: &str) -> Result<String, ProdromeError> {
    codec::read_or_default(call, name, String::from_field)
}

pub fn datetime_field(call: &mut Call, name: &str) -> Result<Datetime, ProdromeError> {
    codec::read(call, name, Datetime::from_field)
}

pub fn bool_field(call: &mut Call, name: &str) -> Result<bool, ProdromeError> {
    codec::read(call, name, bool::from_field)
}

pub fn tuple_field(call: &mut Call, name: &str) -> Result<Vec<Value>, ProdromeError> {
    let context = format!("{}.{name}", call.name);
    codec::tuple(required(call, name)?, &context)
}

pub fn tuple_or_empty(call: &mut Call, name: &str) -> Result<Vec<Value>, ProdromeError> {
    match call.take(name) {
        None => Ok(Vec::new()),
        Some(value) => codec::tuple(value, &format_args!("{}.{name}", call.name)),
    }
}

pub fn strings(items: Vec<Value>, context: &str) -> Result<Vec<String>, ProdromeError> {
    items
        .into_iter()
        .map(|item| as_string(item, context))
        .collect()
}

pub fn expect_call(value: Value, name: &str) -> Result<Call, ProdromeError> {
    codec::call_of(value, name)
}
