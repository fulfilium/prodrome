//! An action, and the actions of an objective (`docs/design-plan-value.md`,
//! section 12).
//!
//! An action has moves. Each move names one situation and gives a bound and
//! a likelihood. A gain raises the situation to a level, and a cost holds it
//! at or below a level. An action with a deadline gives, for each
//! move, a second level: the level at or below which the action holds the
//! situation after the deadline, if the action is not done by then.

use std::collections::BTreeMap;

use crate::course::Course;
use crate::fpl::{fulfillment, Env, FplError, Instant};
use crate::plan::{after, Key};
use crate::world::Holds;
use prodrome_data::level::{Level, Likelihood};
use prodrome_data::moves::{mk_outcome, Bound, Move, Outcome};
use prodrome_term::term::Closed;

/// What an action does: the situations that it moves, and how.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// An action with no deadline, and its move for each situation.
    Open(BTreeMap<Key, Move>),
    /// An action that is done only if it is done at or before `deadline`.
    Due {
        deadline: Instant,
        moves: BTreeMap<Key, Outcome>,
    },
}

impl Action {
    /// The action that raises the situation `key` to the level 1 with the
    /// likelihood 1: the action of a todo that is its own situation. Where
    /// the course is `Missable`, the action has the deadline of the course
    /// and the missed level 1, so the course alone holds the missed reading.
    ///
    /// # Errors
    ///
    /// A missed level that `mk_outcome` refuses. It is the level 1, so no
    /// course gives one.
    pub fn raising(key: &Key, course: &Course) -> Result<Action, FplError> {
        match course {
            Course::Open(_) => Action::Open(BTreeMap::new()),
            Course::Missable { deadline, .. } => Action::Due {
                deadline: *deadline,
                moves: BTreeMap::new(),
            },
        }
        .and_raising(key)
    }

    /// The action that does what this action does and raises the situation
    /// `key` to the level 1 with the likelihood 1. Where the action has a
    /// deadline, the missed level of `key` is 1.
    ///
    /// # Errors
    ///
    /// The refusal of [`Action::raising`].
    pub fn and_raising(self, key: &Key) -> Result<Action, FplError> {
        let raise = Move {
            bound: Bound::AtLeast { level: Level::ONE },
            likelihood: Likelihood::CERTAIN,
        };
        match self {
            Action::Open(mut moves) => {
                moves.insert(key.clone(), raise);
                Ok(Action::Open(moves))
            }
            Action::Due {
                deadline,
                mut moves,
            } => {
                moves.insert(key.clone(), mk_outcome(raise, Level::ONE)?);
                Ok(Action::Due { deadline, moves })
            }
        }
    }

    /// The situations that the action moves.
    fn situations(&self) -> Vec<&Key> {
        match self {
            Action::Open(moves) => moves.keys().collect(),
            Action::Due { moves, .. } => moves.keys().collect(),
        }
    }

    /// The move of the action to `situation`, once the action is done, where
    /// it moves the situation.
    pub(crate) fn done_move(&self, situation: &Key) -> Option<Move> {
        match self {
            Action::Open(moves) => moves.get(situation).copied(),
            Action::Due { moves, .. } => moves.get(situation).map(|outcome| outcome.done()),
        }
    }

    /// The deadline of the action, and the level at or below which it holds
    /// `situation` after the deadline if it is not done, where the action has
    /// a deadline and moves the situation.
    pub(crate) fn missed_level(&self, situation: &Key) -> Option<(Instant, f64)> {
        match self {
            Action::Open(_) => None,
            Action::Due { deadline, moves } => moves
                .get(situation)
                .map(|outcome| (*deadline, outcome.missed().get())),
        }
    }

    /// The likelihoods of the moves of the action, each once, from the
    /// highest to the lowest.
    fn likelihoods(&self) -> Vec<Likelihood> {
        let mut likelihoods: Vec<Likelihood> = match self {
            Action::Open(moves) => moves.values().map(|done| done.likelihood).collect(),
            Action::Due { moves, .. } => moves
                .values()
                .map(|outcome| outcome.done().likelihood)
                .collect(),
        };
        likelihoods.sort_by(|a, b| b.get().total_cmp(&a.get()));
        likelihoods.dedup();
        likelihoods
    }

    /// The worlds of the action that have a weight above 0, each with its
    /// weight. See [`World::mix`](crate::world::World::mix).
    pub(crate) fn worlds(&self) -> Vec<(Holds, f64)> {
        let likelihoods = self.likelihoods();
        let upper = std::iter::once(1.0).chain(likelihoods.iter().map(|q| q.get()));
        let lower = likelihoods
            .iter()
            .map(|q| q.get())
            .chain(std::iter::once(0.0));
        let holds =
            std::iter::once(Holds::Nothing).chain(likelihoods.iter().map(|q| Holds::AtLeast(*q)));
        holds
            .zip(upper.zip(lower))
            .map(|(holds, (upper, lower))| (holds, upper - lower))
            .filter(|(_, weight)| *weight > 0.0)
            .collect()
    }

    /// The instant at which the action is done: the instant of its
    /// `fulfillment` where it is finished, else the day `day` after `now` on
    /// which a plan does it. An action with a deadline that is done after the
    /// deadline is not done.
    pub(crate) fn done_at(
        &self,
        fulfillment: &Fulfillment,
        now: Instant,
        day: Option<u32>,
    ) -> Option<Instant> {
        let done = match fulfillment {
            Fulfillment::Done { at } => *at,
            Fulfillment::Once | Fulfillment::Recurring { .. } => after(now, day?),
        };
        match self {
            Action::Open(_) => Some(done),
            Action::Due { deadline, .. } => (done <= *deadline).then_some(done),
        }
    }
}

/// How the fulfillment of an action moves with time: the number in `[0, 1]`
/// that says how much of the action is done. The factor of a link
/// reads it (SPEC §7.6).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Fulfillment {
    /// An action that is done once and is not done yet: 0 until the plan does
    /// it, and 1 from then.
    #[default]
    Once,
    /// An action that was done at `at`: 0 before `at`, and 1 from then. No
    /// plan does it again.
    Done { at: Instant },
    /// An action that recurs. The term is its function, a `Recur` that reads
    /// the passes of the todo `todo`. A pass of the plan is one more pass.
    Recurring { todo: String, term: Closed },
}

impl Fulfillment {
    /// The fulfillment at `at`, where the action has the passes of `env` and
    /// is done at `done` ([`Action::done_at`]). `None` is `∅`.
    pub(crate) fn at(&self, at: Instant, done: Option<Instant>, env: &Env) -> Option<f64> {
        match (self, done) {
            (Fulfillment::Once | Fulfillment::Done { .. }, done) => {
                Some(f64::from(done.is_some_and(|done| done <= at)))
            }
            (Fulfillment::Recurring { term, .. }, None) => fulfillment(term, at, env),
            (Fulfillment::Recurring { todo, term }, Some(done)) => {
                let mut passed = env.clone();
                passed.tended.entry(todo.clone()).or_default().insert(done);
                fulfillment(term, at, &passed)
            }
        }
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

    /// The action with the key `key`.
    pub(crate) fn get(&self, key: &Key) -> Option<&Action> {
        self.by_key.get(key)
    }

    /// Whether the action `key` moves `situation`.
    #[must_use]
    pub fn moves(&self, key: &Key, situation: &Key) -> bool {
        self.moving
            .get(situation)
            .is_some_and(|actions| actions.contains(key))
    }

    /// The actions with `action` in the place of the action `key`.
    #[must_use]
    pub fn replacing(&self, key: &Key, action: Action) -> Actions {
        self.iter()
            .map(|(other, was)| {
                let action = if other == key { &action } else { was };
                (other.clone(), action.clone())
            })
            .collect()
    }

    /// The actions that move `situation`, each with its key and its move.
    pub(crate) fn moving<'a, 's>(
        &'a self,
        situation: &'s Key,
    ) -> impl Iterator<Item = (&'a Key, &'a Action, Move)> + use<'a, 's> {
        self.moving
            .get(situation)
            .into_iter()
            .flatten()
            .filter_map(|key| {
                let (key, action) = self.by_key.get_key_value(key)?;
                Some((key, action, action.done_move(situation)?))
            })
    }
}
