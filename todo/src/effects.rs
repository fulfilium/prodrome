//! What doing a todo does (SPEC §4, `EffectsRevised`): the situations that it
//! moves, the level of each, and its deadline where it has one.

use std::collections::BTreeMap;

use prodrome_data::event::{Actor, TodoId};
use prodrome_data::literal::codec::Literal;
use prodrome_data::literal::Datetime;
use prodrome_data::moves::{Move, Outcome};

/// `EffectsRevised(todo, at, actor, effects, note)`: what doing the todo
/// does, from `at`.
#[derive(Debug, Clone, PartialEq)]
pub struct EffectsRevised {
    pub todo: TodoId,
    pub at: Datetime,
    pub actor: Actor,
    pub effects: Effects,
    pub note: String,
}

/// What doing a todo does to the situations that it moves. A situation is a
/// todo. A map gives each situation at most one move.
///
/// The literal of a map is a tuple of `(todo, move)` pairs sorted by todo. The
/// literal of a move always holds its bound and its likelihood, so a move has
/// one print.
#[derive(Debug, Clone, PartialEq, Literal)]
#[literal(crate = prodrome_data)]
pub enum Effects {
    /// A todo with no deadline: for each situation, its move once the todo
    /// is done.
    Open { moves: BTreeMap<TodoId, Move> },
    /// A todo with a deadline: for each situation, its move once the todo is
    /// done by the deadline, and its level once the deadline has passed with
    /// the todo not done.
    Due {
        deadline: Datetime,
        moves: BTreeMap<TodoId, Outcome>,
    },
}

impl Effects {
    /// The situations that the todo moves, in order.
    #[must_use]
    pub fn situations(&self) -> Vec<&TodoId> {
        match self {
            Effects::Open { moves } => moves.keys().collect(),
            Effects::Due { moves, .. } => moves.keys().collect(),
        }
    }

    /// These effects with no move of a goal of `goals`. A deadline stays.
    #[must_use]
    pub fn without_goals(mut self, goals: &[TodoId]) -> Effects {
        match &mut self {
            Effects::Open { moves } => moves.retain(|goal, _| !goals.contains(goal)),
            Effects::Due { moves, .. } => moves.retain(|goal, _| !goals.contains(goal)),
        }
        self
    }

    /// These effects with no deadline: each goal keeps the move that the todo
    /// makes once it is done, and loses its missed level.
    #[must_use]
    pub fn without_deadline(self) -> Effects {
        match self {
            Effects::Open { moves } => Effects::Open { moves },
            Effects::Due { moves, .. } => Effects::Open {
                moves: moves
                    .into_iter()
                    .map(|(goal, outcome)| (goal, outcome.done()))
                    .collect(),
            },
        }
    }
}

impl Default for Effects {
    /// The effects of a todo with no `EffectsRevised`: it moves no situation.
    fn default() -> Effects {
        Effects::Open {
            moves: BTreeMap::new(),
        }
    }
}
