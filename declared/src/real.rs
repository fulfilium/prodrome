//! A real number of a declared schema: the value of a `Real()` field.

use std::cmp::Ordering;
use std::fmt;

use prodrome_data::literal::{Finite, ProdromeError, Value};

/// A finite 64-bit float that is not `-0.0`.
///
/// The print is the float literal of SPEC §2, the one that a term's numbers
/// use, so a real adds no spelling of a number. Each real has one print,
/// because `-0.0` is not a real: the zero of the reals prints `0.0`. So two
/// reals are equal exactly when their prints are equal, and the total order
/// of the reals is the order of the numbers, with no question of where
/// `-0.0` stands beside `0.0`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Real(Finite);

impl Real {
    /// The real `value`. The function takes `-0.0` as `0.0`, because the two
    /// are one number.
    ///
    /// # Errors
    ///
    /// `value` is infinite or not a number.
    pub fn new(value: f64) -> Result<Real, ProdromeError> {
        let zero_is_positive = if value == 0.0 { 0.0 } else { value };
        Finite::new(zero_is_positive).map(Real)
    }

    /// The real that a float literal holds. A literal is the stored form of
    /// a real, and the stored form of zero is `0.0`, so the function refuses
    /// `-0.0`. The parser of SPEC §2 refuses a literal that is not finite,
    /// such as `1e999`, before this function sees it.
    ///
    /// # Errors
    ///
    /// The literal is `-0.0`.
    pub(crate) fn of_literal(value: Finite) -> Result<Real, ProdromeError> {
        if value.get() == 0.0 && value.get().is_sign_negative() {
            return Err(ProdromeError::invalid(
                "-0.0 is not the print of a real: write 0.0",
            ));
        }
        Ok(Real(value))
    }

    #[must_use]
    pub fn get(self) -> f64 {
        self.0.get()
    }

    /// The real as a float literal, which prints in the canonical form of
    /// SPEC §2.
    pub(crate) fn to_value(self) -> Value {
        Value::Float(self.0)
    }
}

/// The order of the numbers. With no `-0.0` and no NaN, `total_cmp` is the
/// order of the numbers, and it calls two reals equal exactly when `==` does.
impl Ord for Real {
    fn cmp(&self, other: &Self) -> Ordering {
        self.get().total_cmp(&other.get())
    }
}

impl PartialOrd for Real {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Debug for Real {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Real({})", self.get())
    }
}
