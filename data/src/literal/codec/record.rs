//! The reads of a call's fields that a derived [`Literal`] impl makes.
//!
//! A missing field is refused as `C(...) is missing f`, and a field that does
//! not read is refused in the context `C.f`: the messages of the core's own
//! kinds and of the reference payload (SPEC §4).

#![warn(clippy::pedantic)]

use std::fmt::{self, Display};

use super::{Constructor, Literal};
use crate::literal::{Call, ProdromeError, Value};

/// A type whose literal is a call of one constructor. `Literal::CONSTRUCTORS`
/// lists that constructor, as the derive writes it: a variant that holds the
/// type reads a call by looking for its name there.
pub trait Record: Literal {
    const CONSTRUCTOR: Constructor;

    /// The values of the fields, in the order of [`Record::CONSTRUCTOR`].
    fn values(&self) -> Vec<Value>;

    /// Reads the fields of `call` by name, whatever its name, and ignores a
    /// field that the constructor does not name. Each read removes its field
    /// from `call`.
    ///
    /// # Errors
    ///
    /// A field is missing or does not read, or the smart constructor refuses.
    fn from_call(call: &mut Call) -> Result<Self, ProdromeError>;

    fn fields(&self) -> Vec<(&'static str, Value)> {
        Self::CONSTRUCTOR
            .1
            .iter()
            .copied()
            .zip(self.values())
            .collect()
    }
}

/// For this library's own code; no promise. The context `C.f` in a refusal.
#[doc(hidden)]
#[derive(Debug, Clone, Copy)]
pub struct Site<'a> {
    constructor: &'a str,
    field: &'a str,
}

impl Display for Site<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.constructor, self.field)
    }
}

/// For this library's own code; no promise. How a derived field is read.
#[doc(hidden)]
pub type Reader<T> = fn(Value, &dyn Display) -> Result<T, ProdromeError>;

/// Removes the field `name` from `call` and answers its value.
///
/// # Errors
///
/// `call` lacks the field.
pub(crate) fn required(call: &mut Call, name: &str) -> Result<Value, ProdromeError> {
    call.take(name)
        .ok_or_else(|| ProdromeError::invalid(format!("{}(...) is missing {name}", call.name)))
}

/// For this library's own code; no promise. Reads a required field.
#[doc(hidden)]
pub fn read<T>(call: &mut Call, name: &str, reader: Reader<T>) -> Result<T, ProdromeError> {
    let value = required(call, name)?;
    reader(value, &site(call, name))
}

/// For this library's own code; no promise. Reads a field that may be absent.
#[doc(hidden)]
pub fn read_or_default<T: Default>(
    call: &mut Call,
    name: &str,
    reader: Reader<T>,
) -> Result<T, ProdromeError> {
    match call.take(name) {
        Some(value) => reader(value, &site(call, name)),
        None => Ok(T::default()),
    }
}

fn site<'a>(call: &'a Call, field: &'a str) -> Site<'a> {
    Site {
        constructor: &call.name,
        field,
    }
}

/// # Errors
///
/// `value` is not a call.
pub fn call(value: Value) -> Result<Call, ProdromeError> {
    match value {
        Value::Call(call) => Ok(call),
        other => Err(not_a_call(&other)),
    }
}

/// The refusal of a `value` that is not a call.
pub(crate) fn not_a_call(value: &Value) -> ProdromeError {
    ProdromeError::invalid(format!("expected a constructor call, got {value:?}"))
}

/// For this library's own code; no promise. The call of `name` in `value`.
#[doc(hidden)]
pub fn call_of(value: Value, name: &str) -> Result<Call, ProdromeError> {
    match value {
        Value::Call(call) if call.name == name => Ok(call),
        other => Err(ProdromeError::invalid(format!(
            "expected a {name}(...), got {:?}",
            other.as_call()
        ))),
    }
}
