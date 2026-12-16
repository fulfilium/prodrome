//! What actions do to the level of a situation at one instant
//! (SPEC §7.6, the level of a situation).

use crate::extreme::{greater, lesser};

/// The floor and the ceiling that some actions give a situation at one
/// instant. The floor is the greatest level that the actions hold the
/// situation at or above, and the ceiling is the least level that they hold
/// it at or below. `∅` (`None`) is the identity of both.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Pulls {
    pub floor: Option<f64>,
    pub ceiling: Option<f64>,
}

impl Pulls {
    /// The pulls of the actions of `self` and of the actions of `other`
    /// together. The result does not depend on the order, and it is exact.
    pub fn and(self, other: Pulls) -> Pulls {
        Pulls {
            floor: greater(self.floor, other.floor),
            ceiling: lesser(self.ceiling, other.ceiling),
        }
    }

    /// The level of a situation whose course reads `reading`: the greater of
    /// the floor and the lesser of the reading and the ceiling.
    pub fn level(self, reading: Option<f64>) -> Option<f64> {
        greater(self.floor, self.capped(reading))
    }

    /// The lesser of `level` and the ceiling.
    pub fn capped(self, level: Option<f64>) -> Option<f64> {
        lesser(level, self.ceiling)
    }
}
