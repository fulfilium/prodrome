//! A level and a likelihood: two numbers that an action gives to a situation
//! (`docs/design-plan-value.md`, section 12).
//!
//! The plan and the todo schema's effects register use these two types, so
//! they have one stored form.

use crate::instant::FplError;
use crate::literal::codec::Literal;
use crate::literal::{Finite, ProdromeError, Value};

/// The float in `value`, as a stored value.
fn float_of(value: &Value, what: &str) -> Result<f64, ProdromeError> {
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

    fn from_value(value: &Value) -> Result<Level, ProdromeError> {
        Ok(Level::new(float_of(value, "a level")?)?)
    }
}

/// A number in `(0, 1]`: how likely it is that a move holds. The constructor
/// refuses 0, a negative number, a number above 1 and NaN. The literal of a
/// likelihood is that number as a float.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Likelihood(Finite);

impl Likelihood {
    /// The likelihood 1.
    pub const CERTAIN: Likelihood = Likelihood(Finite::ONE);

    /// The likelihood `value`.
    ///
    /// # Errors
    ///
    /// Refuses a `value` that is not in `(0, 1]`, and NaN.
    pub fn new(value: f64) -> Result<Likelihood, FplError> {
        if value > 0.0 && value <= 1.0 {
            Ok(Likelihood(Finite::new(value)?))
        } else {
            Err(FplError(format!(
                "a likelihood must be in (0, 1], got {value}"
            )))
        }
    }

    /// The number of the likelihood.
    #[must_use]
    pub fn get(self) -> f64 {
        self.0.get()
    }
}

impl Literal for Likelihood {
    fn to_value(&self) -> Value {
        Value::Float(self.0)
    }

    fn from_value(value: &Value) -> Result<Likelihood, ProdromeError> {
        Ok(Likelihood::new(float_of(value, "a likelihood")?)?)
    }
}
