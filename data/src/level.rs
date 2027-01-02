//! A level, and what a todo leaves of one: the numbers that a person gives a
//! goal (SPEC §7.6).

use crate::instant::FplError;
use crate::literal::codec::Literal;
use crate::literal::{Finite, ProdromeError, Value};

/// The float in `value`, as a stored value.
fn float_of(value: Value, what: &str) -> Result<f64, ProdromeError> {
    match value {
        Value::Float(number) => Ok(number.get()),
        other => Err(ProdromeError::invalid(format!(
            "{what} must be a float, got {other:?}"
        ))),
    }
}

/// A number in `[0, 1]`. The constructor refuses any other number, as
/// `mk_flat` does. The literal of a level is that number as a float.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Level(Finite);

impl Level {
    /// The level 1.
    pub const ONE: Level = Level(Finite::ONE);

    /// The level `value`.
    ///
    /// # Errors
    ///
    /// Refuses a `value` outside `[0, 1]`, and NaN.
    pub fn new(value: f64) -> Result<Level, FplError> {
        if (0.0..=1.0).contains(&value) {
            Ok(Level(Finite::new(value)?))
        } else {
            Err(FplError(format!("a level must be in [0, 1], got {value}")))
        }
    }

    /// The number of the level.
    #[must_use]
    pub fn get(self) -> f64 {
        self.0.get()
    }
}

impl PartialOrd for Level {
    fn partial_cmp(&self, other: &Level) -> Option<std::cmp::Ordering> {
        self.get().partial_cmp(&other.get())
    }
}

impl Literal for Level {
    fn to_value(&self) -> Value {
        Value::Float(self.0)
    }

    fn from_value(value: Value) -> Result<Level, ProdromeError> {
        Ok(Level::new(float_of(value, "a level")?)?)
    }
}

/// A number in `(0, 1]`: what a todo leaves of the level of a goal while
/// nothing of the todo is done. The constructor refuses 0, a negative number,
/// a number above 1 and NaN. The literal is that number as a float.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Left(Finite);

impl Left {
    /// The number 1: the todo costs the goal nothing.
    pub const ALL: Left = Left(Finite::ONE);

    /// The number `value`.
    ///
    /// # Errors
    ///
    /// Refuses a `value` that is not in `(0, 1]`, and NaN.
    pub fn new(value: f64) -> Result<Left, FplError> {
        if value > 0.0 && value <= 1.0 {
            Ok(Left(Finite::new(value)?))
        } else {
            Err(FplError(format!(
                "what a todo leaves must be in (0, 1], got {value}"
            )))
        }
    }

    /// The number.
    #[must_use]
    pub fn get(self) -> f64 {
        self.0.get()
    }
}

impl PartialOrd for Left {
    fn partial_cmp(&self, other: &Left) -> Option<std::cmp::Ordering> {
        self.get().partial_cmp(&other.get())
    }
}

impl Literal for Left {
    fn to_value(&self) -> Value {
        Value::Float(self.0)
    }

    fn from_value(value: Value) -> Result<Left, ProdromeError> {
        Ok(Left::new(float_of(value, "what a todo leaves")?)?)
    }
}
