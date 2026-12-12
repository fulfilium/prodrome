//! An action, and the actions of an objective (`docs/design-plan-value.md`,
//! section 12).
//!
//! An action has moves. Each move names one situation and gives the level
//! that the situation reads once the action is done. An action with a
//! deadline gives, for each move, a second level: the level at or below
//! which the action holds the situation after the deadline, if the action
//! is not done by then.

use std::collections::BTreeMap;

use prodrome_data::instant::FplError;

use crate::fpl::Instant;
use crate::plan::{after, Key};
use prodrome_data::level::Level;

/// The levels of a move of an action that has a deadline. The constructor
/// keeps `missed ≤ done`.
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
}

/// What an action does: the situations that it moves, and the level of
/// each.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// An action with no deadline, and the level of each move once the
    /// action is done.
    Open(BTreeMap<Key, Level>),
    /// An action that is done only if it is done at or before `deadline`.
    Due {
        deadline: Instant,
        moves: BTreeMap<Key, Outcome>,
    },
}

impl Action {
    /// The situations that the action moves.
    fn situations(&self) -> Vec<&Key> {
        match self {
            Action::Open(moves) => moves.keys().collect(),
            Action::Due { moves, .. } => moves.keys().collect(),
        }
    }

    /// The level that the action gives to `situation` once it is done, where
    /// it moves the situation.
    pub(crate) fn done_level(&self, situation: &Key) -> Option<Level> {
        match self {
            Action::Open(moves) => moves.get(situation).copied(),
            Action::Due { moves, .. } => moves.get(situation).map(|outcome| outcome.done),
        }
    }

    /// The deadline of the action, and the level at or below which it holds
    /// `situation` after the deadline if it is not done, where the action has
    /// a deadline and moves the situation.
    pub(crate) fn missed_level(&self, situation: &Key) -> Option<(Instant, Level)> {
        match self {
            Action::Open(_) => None,
            Action::Due { deadline, moves } => moves
                .get(situation)
                .map(|outcome| (*deadline, outcome.missed)),
        }
    }

    /// Whether the action is done at or before `by`, in a plan that does it
    /// `day` days after `now`, or does not do it. An action with a deadline
    /// that is done after the deadline is not done.
    pub(crate) fn done_by(&self, now: Instant, day: Option<u32>, by: Instant) -> bool {
        day.is_some_and(|day| {
            let done = after(now, day);
            done <= by
                && match self {
                    Action::Open(_) => true,
                    Action::Due { deadline, .. } => done <= *deadline,
                }
        })
    }
}

/// The actions of an objective by key, and for each situation the actions
/// that move it. The index lets the reading of a situation visit only its
/// own actions.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Actions {
    by_key: BTreeMap<Key, Action>,
    moving: BTreeMap<Key, Vec<Key>>,
}

impl FromIterator<(Key, Action)> for Actions {
    fn from_iter<I: IntoIterator<Item = (Key, Action)>>(actions: I) -> Actions {
        let by_key: BTreeMap<Key, Action> = actions.into_iter().collect();
        let mut moving: BTreeMap<Key, Vec<Key>> = BTreeMap::new();
        for (key, action) in &by_key {
            for situation in action.situations() {
                moving
                    .entry(situation.clone())
                    .or_default()
                    .push(key.clone());
            }
        }
        Actions { by_key, moving }
    }
}

impl Actions {
    /// The keys of the actions, in order.
    pub fn keys(&self) -> impl Iterator<Item = &Key> {
        self.by_key.keys()
    }

    /// The actions, each with its key, in key order.
    pub fn iter(&self) -> impl Iterator<Item = (&Key, &Action)> {
        self.by_key.iter()
    }

    /// The actions that move `situation`, each with its key.
    pub(crate) fn moving<'a>(
        &'a self,
        situation: &Key,
    ) -> impl Iterator<Item = (&'a Key, &'a Action)> {
        self.moving
            .get(situation)
            .into_iter()
            .flatten()
            .filter_map(|key| self.by_key.get_key_value(key))
    }
}
