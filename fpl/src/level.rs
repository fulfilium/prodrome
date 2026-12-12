//! A level: a number in `[0, 1]`, the reading that an action gives to a
//! situation (`docs/design-plan-value.md`, section 12).

use prodrome_data::instant::FplError;

/// A number in `[0, 1]`. The constructor refuses any other number, as
/// `mk_flat` does.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Level(f64);

impl Level {
    /// The level 1.
    pub const ONE: Level = Level(1.0);

    /// The level `value`.
    ///
    /// # Errors
    ///
    /// Refuses a `value` outside `[0, 1]`, and NaN.
    pub fn new(value: f64) -> Result<Level, FplError> {
        if (0.0..=1.0).contains(&value) {
            Ok(Level(value))
        } else {
            Err(FplError(format!("a level must be in [0, 1], got {value}")))
        }
    }

    /// The number of the level.
    #[must_use]
    pub fn get(self) -> f64 {
        self.0
    }
}
