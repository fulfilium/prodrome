//! A situation of a plan, and the product rule of a goal (SPEC §7.6): the
//! level of a goal is its level with its open work done, times what each open
//! todo leaves of the goal.

use std::collections::BTreeMap;

use crate::course::Fulfillment;
use crate::extreme::lesser;
use crate::fpl::{fulfillment, Env, Instant};
use crate::plan::{after, Key, Objective, Plan};
use prodrome_term::term::Closed;

/// The least number that a reading of a goal counts as. It is the floor that
/// a `Mean` puts under each of its members (SPEC §7).
pub const FLOOR: f64 = 0.001;

/// What a reference of a tree names.
#[derive(Debug, Clone, PartialEq)]
pub enum Situation {
    /// A todo that is completed or cancelled. It reads 1.
    Settled,
    /// An open todo that no cost names. It reads its own function.
    Todo(Closed),
    Goal(Goal),
}

/// An open todo that a cost names.
#[derive(Debug, Clone, PartialEq)]
pub struct Goal {
    seen: Vec<Seen>,
    costs: BTreeMap<Key, f64>,
}

/// One reading of a goal: what somebody saw, as a term, and the product of
/// what each todo left of the goal then.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Seen {
    pub term: Closed,
    pub over: f64,
}

impl Seen {
    /// The goal at `at` without the cost of its open work, before the limit 1,
    /// where the cancelled todos leave `cancelled`.
    pub fn full(&self, at: Instant, cancelled: f64, env: &Env) -> Option<f64> {
        Some(fulfillment(&self.term, at, env)?.max(FLOOR) * cancelled / self.over)
    }
}

impl Goal {
    /// The goal with the readings `readings` that stand, each a term with what
    /// each todo left of the goal then, and with what each todo leaves of the
    /// goal in `costs`.
    ///
    /// A todo that one reading holds and another does not is a todo that the
    /// second writer did not know. So the second reading also counts the
    /// number that the other holds, and the greatest one where several hold
    /// one.
    #[must_use]
    pub fn new(readings: Vec<(Closed, BTreeMap<Key, f64>)>, costs: BTreeMap<Key, f64>) -> Goal {
        let mut known: BTreeMap<&Key, f64> = BTreeMap::new();
        for (key, left) in readings.iter().flat_map(|(_, over)| over) {
            known
                .entry(key)
                .and_modify(|most| *most = most.max(*left))
                .or_insert(*left);
        }
        let over: Vec<f64> = readings
            .iter()
            .map(|(_, over)| {
                known
                    .iter()
                    .map(|(key, most)| over.get(*key).unwrap_or(most))
                    .product()
            })
            .collect();
        Goal {
            seen: readings
                .into_iter()
                .zip(over)
                .map(|((term, _), over)| Seen { term, over })
                .collect(),
            costs,
        }
    }

    pub(crate) fn seen(&self) -> &[Seen] {
        &self.seen
    }

    pub(crate) fn costs(&self) -> &BTreeMap<Key, f64> {
        &self.costs
    }
}

/// How the level of a situation at an instant comes about: the level without
/// the cost of its open work, and what each todo leaves of it. The level is
/// the product of all of them, so the factors have no order.
#[derive(Debug, Clone, PartialEq)]
pub struct Account<K> {
    /// The level with every open todo done. What it is below 1 is what no
    /// todo explains.
    pub full: f64,
    /// What each todo leaves, for each open todo with a cost. A todo that is
    /// done leaves 1.
    pub factors: Vec<(K, f64)>,
}

impl<K> Account<K> {
    /// The level.
    #[must_use]
    pub fn level(&self) -> f64 {
        self.factors
            .iter()
            .fold(self.full, |level, (_, left)| level * left)
    }

    /// The account with each key read by `name`.
    ///
    /// # Errors
    ///
    /// The first error of `name`.
    pub fn try_map<T, E>(self, mut name: impl FnMut(K) -> Result<T, E>) -> Result<Account<T>, E> {
        Ok(Account {
            full: self.full,
            factors: self
                .factors
                .into_iter()
                .map(|(key, left)| Ok((name(key)?, left)))
                .collect::<Result<_, E>>()?,
        })
    }
}

impl<'o> Objective<'o> {
    /// The fulfillment of `todo` at `at` under `plan`. A todo that
    /// `self.todos` does not hold has the fulfillment 0.
    #[must_use]
    pub fn fulfilled(&self, plan: &Plan, todo: &Key, at: Instant) -> f64 {
        self.todos.get(todo).map_or(0.0, |work| {
            work.at(at, self.done(plan, todo), self.env_of(todo))
        })
    }

    /// The instant at which `plan` does `todo`.
    pub(crate) fn done(&self, plan: &Plan, todo: &Key) -> Option<Instant> {
        plan.get(todo).map(|day| after(self.now, *day))
    }

    /// What a todo with the number `left` leaves at `at` under `plan`.
    pub(crate) fn leaves(&self, plan: &Plan, todo: &Key, left: f64, at: Instant) -> f64 {
        left + (1.0 - left) * self.fulfilled(plan, todo, at)
    }

    /// Whether nobody will do `todo`.
    pub(crate) fn cancelled(&self, todo: &Key) -> bool {
        matches!(self.todos.get(todo), Some(Fulfillment::Cancelled(_)))
    }

    /// The product of what the cancelled todos leave of `goal` at `at`.
    pub(crate) fn given_up(&self, goal: &Goal, at: Instant) -> f64 {
        goal.costs
            .iter()
            .filter(|(todo, _)| self.cancelled(todo))
            .map(|(todo, left)| self.leaves(&Plan::new(), todo, *left, at))
            .product()
    }

    /// The account of `situation` at `at` under `plan`, `None` where the
    /// situation is not one of `self.situations` and where it reads `∅`.
    pub(crate) fn account_by(
        &self,
        plan: &Plan,
        situation: &Key,
        at: Instant,
    ) -> Option<Account<&'o Key>> {
        let whole = |full: f64| Account {
            full,
            factors: Vec::new(),
        };
        let state = self.situations.get(situation)?;
        if self.done(plan, situation).is_some_and(|done| done <= at) {
            return Some(whole(1.0));
        }
        let env = self.env_of(situation);
        match state {
            Situation::Settled => Some(whole(1.0)),
            Situation::Todo(term) => fulfillment(term, at, env).map(whole),
            Situation::Goal(goal) => {
                let cancelled = self.given_up(goal, at);
                let full = goal
                    .seen
                    .iter()
                    .map(|seen| seen.full(at, cancelled, env))
                    .fold(None, lesser)?;
                Some(Account {
                    full: full.min(1.0),
                    factors: goal
                        .costs
                        .iter()
                        .filter(|(todo, _)| !self.cancelled(todo))
                        .map(|(todo, left)| (todo, self.leaves(plan, todo, *left, at)))
                        .collect(),
                })
            }
        }
    }

    /// How [`Objective::level`] at `at` comes about, under the empty plan. A
    /// todo that leaves everything, such as a todo that is done, is not listed.
    #[must_use]
    pub fn account(&self, situation: &Key, at: Instant) -> Option<Account<Key>> {
        let account = self.account_by(&Plan::new(), situation, at)?;
        Some(Account {
            full: account.full,
            factors: account
                .factors
                .into_iter()
                .filter(|(_, left)| *left < 1.0)
                .map(|(todo, left)| (todo.clone(), left))
                .collect(),
        })
    }
}
