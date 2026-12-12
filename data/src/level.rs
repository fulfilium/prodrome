//! A level, and the outcome of a move: the readings that an action gives to a
//! situation (`docs/design-plan-value.md`, section 12).
//!
//! The two types are here, in the crate that defines the literal codec, so
//! that the plan and the todo schema's effects register use the same types and
//! the same stored form.

use crate::instant::FplError;
use crate::literal::codec::Literal;
use crate::literal::{Finite, ProdromeError, Value};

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
        match value {
            Value::Float(number) => Ok(Level::new(number.get())?),
            other => Err(ProdromeError::invalid(format!(
                "a level must be a float, got {other:?}"
            ))),
        }
    }
}

/// The levels of a move of an action that has a deadline. The constructor
/// keeps `missed ≤ done`. The literal of an outcome is the pair
/// `(done, missed)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outcome {
    done: Level,
    missed: Level,
}

impl Outcome {
    /// The outcome with the levels `done` and `missed`.
    ///
    /// # Errors
    ///
    /// Refuses a `missed` that is above `done`.
    pub fn new(done: Level, missed: Level) -> Result<Outcome, FplError> {
        if missed > done {
            return Err(FplError(format!(
                "the missed level {} must not be above the done level {}",
                missed.get(),
                done.get()
            )));
        }
        Ok(Outcome { done, missed })
    }

    /// The level of the situation once the action is done by its deadline.
    #[must_use]
    pub fn done(self) -> Level {
        self.done
    }

    /// The level of the situation once the deadline has passed and the action
    /// is not done.
    #[must_use]
    pub fn missed(self) -> Level {
        self.missed
    }
}

impl Literal for Outcome {
    fn to_value(&self) -> Value {
        Value::Tuple(vec![self.done.to_value(), self.missed.to_value()])
    }

    fn from_value(value: &Value) -> Result<Outcome, ProdromeError> {
        match value.as_tuple() {
            Some([done, missed]) => Ok(Outcome::new(
                Level::from_value(done)?,
                Level::from_value(missed)?,
            )?),
            _ => Err(ProdromeError::invalid(format!(
                "an outcome must be a pair (done, missed), got {value:?}"
            ))),
        }
    }
}
