//! The horizon of law 200: an instant before, at or after the plain answer of
//! a next change, and the check that an answer with that horizon keeps what a
//! caller keeps of the plain answer.

use chrono::Duration;
use prodrome::fpl::Instant;
use prodrome::observe::NextChange;
use proptest::prelude::*;

/// Where a horizon lies against the plain answer.
#[derive(Debug, Clone, Copy)]
pub enum Side {
    Before,
    At,
    After,
}

/// A horizon, drawn as a side of the plain answer and a distance from it.
#[derive(Debug, Clone, Copy)]
pub struct Cut {
    side: Side,
    microseconds: i64,
    /// Where the plain answer is `None`, how far after `now` the horizon is.
    never: i64,
    /// Whether the answer that a caller holds at the horizon is exact.
    held_exact: bool,
}

pub fn a_cut() -> impl Strategy<Value = Cut> {
    (
        prop::sample::select(vec![Side::Before, Side::At, Side::After]),
        prop_oneof![Just(1i64), 1i64..1_000_000, 1i64..7_200_000_000],
        1i64..7_200_000_000_000,
        any::<bool>(),
    )
        .prop_map(|(side, microseconds, never, held_exact)| Cut {
            side,
            microseconds,
            never,
            held_exact,
        })
}

impl Cut {
    /// The horizon for `plain`, the answer from `now`.
    pub fn before(self, plain: NextChange, now: Instant) -> Instant {
        let us = Duration::microseconds(self.microseconds);
        match (plain.at, self.side) {
            (None, _) => now + Duration::microseconds(self.never),
            (Some(at), Side::Before) => at - us,
            (Some(at), Side::At) => at,
            (Some(at), Side::After) => at + us,
        }
    }

    /// Law 200: for the answer `held` at `before`, `held.sooner(answer)` is
    /// `held.sooner(plain)`; an answer before the horizon is the plain
    /// answer; and any other answer is not before the horizon and not after
    /// the plain answer, where `None` is after every instant.
    pub fn agrees(
        self,
        plain: NextChange,
        answer: NextChange,
        before: Instant,
    ) -> Result<(), TestCaseError> {
        let held = NextChange {
            at: Some(before),
            exact: self.held_exact,
        };
        prop_assert_eq!(
            held.sooner(answer),
            held.sooner(plain),
            "held at {}",
            before
        );
        if plain.at.is_some_and(|at| at < before) {
            prop_assert_eq!(answer, plain);
        } else {
            prop_assert!(answer.at.is_none_or(|at| at >= before));
            let not_after = match (answer.at, plain.at) {
                (_, None) => true,
                (Some(answer), Some(plain)) => answer <= plain,
                (None, Some(_)) => false,
            };
            prop_assert!(not_after, "{:?} after {:?}", answer, plain);
        }
        Ok(())
    }
}
