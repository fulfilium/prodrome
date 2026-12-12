//! What doing a todo does (SPEC §4, `EffectsRevised`): the situations that it
//! moves, the level of each, and its deadline where it has one.

use std::collections::BTreeMap;

use prodrome_data::event::{Actor, TodoId};
use prodrome_data::level::{Level, Outcome};
use prodrome_data::literal::codec::Literal;
use prodrome_data::literal::Datetime;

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
/// todo, and a level is a number in `[0, 1]`.
///
/// The literal of a map is a tuple of `(todo, level)` pairs sorted by todo,
/// and the literal of an outcome is the pair `(done, missed)`.
#[derive(Debug, Clone, PartialEq, Literal)]
#[literal(crate = prodrome_data)]
pub enum Effects {
    /// A todo with no deadline: for each situation, its level once the todo
    /// is done.
    Open { moves: BTreeMap<TodoId, Level> },
    /// A todo with a deadline: for each situation, its level once the todo
    /// is done by the deadline, and its level once the deadline has passed
    /// with the todo not done.
    Due {
        deadline: Datetime,
        moves: BTreeMap<TodoId, Outcome>,
    },
}

impl Default for Effects {
    /// The effects of a todo with no `EffectsRevised`: it moves no situation.
    fn default() -> Effects {
        Effects::Open {
            moves: BTreeMap::new(),
        }
    }
}
