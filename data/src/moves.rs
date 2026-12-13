//! What doing a todo does to one situation: a move, and the outcome of a move
//! of a todo that has a deadline (SPEC §4, `EffectsRevised`).

use crate::instant::FplError;
use crate::level::{Level, Likelihood};
use crate::literal::codec::Literal;
use crate::literal::ProdromeError;

/// Where doing a todo holds a situation. Each value has one meaning on its
/// own: it does not depend on the level that the situation has when the todo
/// is done.
#[derive(Debug, Clone, Copy, PartialEq, Literal)]
#[literal(crate = crate)]
pub enum Bound {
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
/// deadline. For an `AtMost` bound the two levels have no order, and the
/// constructor admits every `missed`.
pub fn mk_outcome(done: Move, missed: Level) -> Result<Outcome, FplError> {
    match done.bound {
        Bound::AtLeast { level } if missed > level => Err(FplError(format!(
            "the missed level {} must not be above the done level {}",
            missed.get(),
            level.get()
        ))),
        Bound::AtLeast { .. } | Bound::AtMost { .. } => Ok(Outcome { done, missed }),
    }
}

/// The read of an outcome: [`mk_outcome`] with the error of a literal.
fn read_outcome(done: Move, missed: Level) -> Result<Outcome, ProdromeError> {
    Ok(mk_outcome(done, missed)?)
}
