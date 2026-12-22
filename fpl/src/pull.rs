//! What actions do to the level of a situation at one instant
//! (SPEC §7.6, the level of a situation).

use crate::extreme::lesser;
use crate::shortfall::level;

/// What some actions give a situation at one instant: the product of the
/// factors of the shortfall that their gains give, and the least level that
/// they hold the situation at or below. `None` is the identity of both.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Pulls {
    pub factor: Option<f64>,
    pub ceiling: Option<f64>,
}

impl Pulls {
    /// The pulls of the actions of `self` and of the actions of `other`
    /// together. A product of floats is exact only up to rounding, so two
    /// folds give the same bits only where they take the actions in one order.
    pub fn and(self, other: Pulls) -> Pulls {
        Pulls {
            factor: match (self.factor, other.factor) {
                (Some(a), Some(b)) => Some(a * b),
                (a, b) => a.or(b),
            },
            ceiling: lesser(self.ceiling, other.ceiling),
        }
    }

    /// The level of a situation whose course reads `reading`: the lesser of
    /// the ceiling and of the level that the factor gives. A course that reads
    /// `∅` counts as the level 0 for the factor.
    pub fn level(self, reading: Option<f64>) -> Option<f64> {
        let risen = match self.factor {
            None => reading,
            Some(factor) => Some(level(reading.unwrap_or(0.0), factor)),
        };
        lesser(risen, self.ceiling)
    }
}
