//! An action, and the actions of an objective (`docs/design-plan-value.md`,
//! section 12).
//!
//! An action has moves. Each move names one situation and gives a bound and
//! a likelihood. A gain holds the situation at or above a level, and a cost
//! holds it at or below a level. An action with a deadline gives, for each
//! move, a second level: the level at or below which the action holds the
//! situation after the deadline, if the action is not done by then.

use std::collections::BTreeMap;

use crate::extreme::lesser;
use crate::fpl::Instant;
use crate::plan::{after, Key};
use crate::pull::Pulls;
use crate::world::Holds;
use prodrome_data::level::Likelihood;
use prodrome_data::moves::{Bound, Move, Outcome};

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

    /// What the action gives the level of `situation` at `at`, where it moves
    /// the situation with the move `done`, `now` is the instant now, the plan
    /// does the action `day` days after now (`None` where it does not), and
    /// its moves hold where `holds` is true.
    ///
    /// A move that holds and is done by `at` gives its bound: a floor for a
    /// gain, a ceiling for a cost. An action whose deadline is before `at`
    /// gives its missed level as a ceiling, unless a move that holds is done
    /// by the deadline.
    pub(crate) fn pulls(
        &self,
        situation: &Key,
        done: Move,
        now: Instant,
        day: Option<u32>,
        holds: bool,
        at: Instant,
    ) -> Pulls {
        let mut pulls = Pulls::default();
        if holds && self.done_by(now, day, at) {
            match done.bound {
                Bound::AtLeast { level } => pulls.floor = Some(level.get()),
                Bound::AtMost { level } => pulls.ceiling = Some(level.get()),
            }
        }
        if let Some((deadline, level)) = self.missed_level(situation) {
            if deadline < at && !(holds && self.done_by(now, day, deadline)) {
                pulls.ceiling = lesser(pulls.ceiling, Some(level));
            }
        }
        pulls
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

    /// The action with the key `key`.
    pub(crate) fn get(&self, key: &Key) -> Option<&Action> {
        self.by_key.get(key)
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
