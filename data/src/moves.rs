//! What doing a todo does to one situation: a move, and the outcome of a move
//! of a todo that has a deadline (SPEC §4, `EffectsRevised`).

use crate::instant::FplError;
use crate::level::{Level, Likelihood, Share};
use crate::literal::codec::Literal;
use crate::literal::ProdromeError;

/// What doing a todo does to the level of a situation. Each value has one
/// meaning on its own: it is a map from the level before to the level after,
/// and it does not depend on when the value was written.
#[derive(Debug, Clone, Copy, PartialEq, Literal)]
#[literal(crate = crate)]
pub enum Bound {
    /// The todo closes the share of the shortfall, `1 − level`: a gain, and
    /// the link that a person states between a todo and a goal.
    Closes { share: Share },
    /// At or above the level: a gain.
    AtLeast { level: Level },
    /// At or below the level: a cost.
    AtMost { level: Level },
}

/// What doing a todo does to one situation, and how likely that is.
#[derive(Debug, Clone, Copy, PartialEq, Literal)]
#[literal(crate = crate)]
pub struct Move {
    pub bound: Bound,
    pub likelihood: Likelihood,
}

/// The move of a todo that has a deadline, for one situation: the move once
/// the todo is done by the deadline, and the level of the situation once the
/// deadline has passed with the todo not done. The constructor [`mk_outcome`]
/// keeps the rule between the two.
#[derive(Debug, Clone, Copy, PartialEq, Literal)]
#[literal(crate = crate, new = read_outcome)]
pub struct Outcome {
    done: Move,
    missed: Level,
}

impl Outcome {
    /// The move once the todo is done by the deadline.
    #[must_use]
    pub fn done(self) -> Move {
        self.done
    }

    /// The level once the deadline has passed with the todo not done.
    #[must_use]
    pub fn missed(self) -> Level {
        self.missed
    }
}

/// The outcome with the move `done` and the level `missed`.
///
/// # Errors
///
/// Refuses a `missed` above the level of an `AtLeast` bound: a miss above
/// the done level would make doing the todo lower the situation after the
/// deadline. A share and an `AtMost` bound have no order with a level, and the
/// constructor admits every `missed` for them.
pub fn mk_outcome(done: Move, missed: Level) -> Result<Outcome, FplError> {
    match done.bound {
        Bound::AtLeast { level } if missed > level => Err(FplError(format!(
            "the missed level {} must not be above the done level {}",
            missed.get(),
            level.get()
        ))),
        Bound::Closes { .. } | Bound::AtLeast { .. } | Bound::AtMost { .. } => {
            Ok(Outcome { done, missed })
        }
    }
}

/// The read of an outcome: [`mk_outcome`] with the error of a literal.
fn read_outcome(done: Move, missed: Level) -> Result<Outcome, ProdromeError> {
    Ok(mk_outcome(done, missed)?)
}
