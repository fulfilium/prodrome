//! An action, and the actions of an objective (`docs/design-plan-value.md`,
//! section 12).
//!
//! An action has moves. Each move names one situation and gives a bound and
//! a likelihood. A gain holds the situation at or above a level, and a cost
//! holds it at or below a level. An action with a deadline gives, for each
//! move, a second level: the level at or below which the action holds the
//! situation after the deadline, if the action is not done by then.

use std::collections::BTreeMap;

use crate::course::Course;
use crate::extreme::lesser;
use crate::fpl::{fulfillment, Env, FplError, Instant};
use crate::plan::{after, Key};
use crate::pull::Pulls;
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
        let raise = Move {
            bound: Bound::AtLeast { level: Level::ONE },
            likelihood: Likelihood::CERTAIN,
        };
        match course {
            Course::Open(_) => Ok(Action::Open(BTreeMap::from([(key.clone(), raise)]))),
            Course::Missable { deadline, .. } => Ok(Action::Due {
                deadline: *deadline,
                moves: BTreeMap::from([(key.clone(), mk_outcome(raise, Level::ONE)?)]),
            }),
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

    /// The instant at which the action is done, in a plan that does it `day`
    /// days after `now`, or does not do it. An action with a deadline that is
    /// done after the deadline is not done.
    pub(crate) fn done_at(&self, now: Instant, day: Option<u32>) -> Option<Instant> {
        let done = after(now, day?);
        match self {
            Action::Open(_) => Some(done),
            Action::Due { deadline, .. } => (done <= *deadline).then_some(done),
        }
    }

    /// Whether the action is done at or before `by`, in a plan that does it
    /// `day` days after `now`, or does not do it.
    pub(crate) fn done_by(&self, now: Instant, day: Option<u32>, by: Instant) -> bool {
        self.done_at(now, day).is_some_and(|done| done <= by)
    }
}

/// How the fulfillment of an action moves with time: the number in `[0, 1]`
/// that says how much of the action is done. The link reading of a gain
/// reads it (SPEC §7.6).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Fulfillment {
    /// An action that is done once: 0 until it is done, and 1 after.
    #[default]
    Once,
    /// An action that recurs. The term is its function, a `Recur` that reads
    /// the passes of the todo `todo`. A pass of the plan is one more pass.
    Recurring { todo: String, term: Closed },
}

impl Fulfillment {
    /// The fulfillment at `at`, where the action has the passes of `env` and
    /// the plan does it at `done`. `None` is `∅`.
    pub(crate) fn at(&self, at: Instant, done: Option<Instant>, env: &Env) -> Option<f64> {
        match (self, done) {
            (Fulfillment::Once, done) => Some(f64::from(done.is_some_and(|done| done <= at))),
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
