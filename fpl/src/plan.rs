//! The value of a plan over a tree of goals and todos, and the price of each
//! todo by it (SPEC §7.6).
//!
//! A tree is an [`Expanded`] term. Each reference of the tree names a
//! [`Situation`]. The level of a goal is its level with its open work done, times
//! what each open todo leaves of the goal. A plan holds a day for each todo that is done
//! in the plan. The value of a plan is a weighted power mean of the readings of
//! the tree at seven instants: now, and 1, 2, 4, 8, 16 and 32 days after now.
//!
//! [`Objective::gaps`] reads, for each situation, how much a rise of its
//! level is worth and how much of that rise the open todos explain.
//!
//! The module evaluates each layer of the tree with the evaluator of SPEC
//! §7, and reads each situation by the rule of [`Objective::level`].

use std::collections::BTreeMap;
use std::convert::Infallible;

use prodrome_data::event::Hash;
use prodrome_term::term::{Expanded, ExpandedF, Term};

use crate::batch::Base;
pub use crate::course::{Course, Fulfillment};
use crate::fpl::{
    advance, eval_layer, mk_ref, mk_ref_in, weighted_power_mean, Delta, Env, FplError, Instant,
};
pub use crate::gap::{Gap, Step};
pub use crate::goal::{Account, Goal, Situation, FLOOR};
use crate::node::{Node, Prodrome};
pub use crate::translate::translate;
pub use prodrome_data::level::{Left, Level};

/// The days after now at which a plan reads the tree.
pub const HORIZON: [u32; 7] = [0, 1, 2, 4, 8, 16, 32];

/// The exponent of the mean over the days of [`HORIZON`] that the design
/// note gives as the default.
pub const PLAN_EXPONENT: f64 = 0.5;

/// A goal or a todo as a tree names it: the prodrome that holds it,
/// a genesis or the legacy chain, and its key.
pub type Key = Node;

/// The leaf of a tree that names `key`: a `RefIn` to the genesis of a
/// prodrome with one, and a `Ref` in the legacy chain, which no `RefIn` names.
///
/// # Errors
///
/// A term that a smart constructor refuses: a key that is not a todo id.
pub fn leaf(key: &Key) -> Result<Term, FplError> {
    match &key.prodrome {
        Prodrome::Legacy => mk_ref(key.key.clone()),
        Prodrome::Genesis(genesis) => mk_ref_in(genesis.to_hex(), key.key.clone()),
    }
}

/// The key that a leaf of a tree names, the inverse of [`leaf`]: a `Ref`
/// names a key of the legacy chain, and a `RefIn` names a key of the
/// prodrome whose genesis it holds. A `RefIn` whose store is no genesis
/// names no key.
pub(crate) fn key_of_leaf(store: Option<&str>, entity: &str) -> Option<Key> {
    let prodrome = match store {
        None => Prodrome::Legacy,
        Some(store) => Prodrome::Genesis(Hash::new(store).ok()?),
    };
    Some(Node::new(prodrome, entity))
}

/// What each reference of the tree can name.
pub type Situations = BTreeMap<Key, Situation>;

/// The fulfillment of each todo that costs a goal.
pub type Todos = BTreeMap<Key, Fulfillment>;

/// The todos that are done in a plan, each with the number of days after
/// now at which it is done.
pub type Plan = BTreeMap<Key, u32>;

/// The weight of the reading `day` days after now: `0.1^(day/32)`, which is
/// `discount^day` for the discount `0.1^(1/32)` of one day. Day 32 weighs
/// 0.1.
fn weight(day: u32) -> f64 {
    0.1f64.powf(f64::from(day) / 32.0)
}

/// The instant `day` days after `now`.
pub(crate) fn after(now: Instant, day: u32) -> Instant {
    advance(now, Delta::days(i64::from(day)))
}

/// The state against which a program values a plan: the tree, the
/// situations that its references name, the todos that cost a goal, the
/// environments, the instant now, and the exponent of the mean over the days.
///
/// A term of a todo or of a goal reads against the environment that `envs`
/// lists for the prodrome of the todo, and against `env` where `envs` lists
/// none. The tree reads against `env`.
///
/// A reference reads `∅`, which is "not counted", where it names no
/// situation of `situations`, and a call that did not expand reads `∅`.
/// Otherwise it reads the level of the situation ([`Objective::level`]).
/// A reference names the key of [`leaf`]: a `Ref` names the legacy chain.
#[derive(Debug, Clone, Copy)]
pub struct Objective<'a> {
    pub tree: &'a Expanded,
    pub situations: &'a Situations,
    pub todos: &'a Todos,
    pub env: &'a Env,
    pub envs: &'a [(Prodrome, &'a Env)],
    pub now: Instant,
    pub exponent: f64,
}

impl Objective<'_> {
    /// The value of `plan`: the weighted power mean, with exponent
    /// `self.exponent`, of the readings of the tree at the days of
    /// [`HORIZON`], each with the weight `0.1^(day/32)`. A day at which the
    /// tree reads `∅` is not counted, and the value is `None` where no day
    /// is counted.
    #[must_use]
    pub fn value(&self, plan: &Plan) -> Option<f64> {
        self.value_by(&Levels::Rule(plan))
    }

    /// The value of the plan that `levels` reads.
    pub(crate) fn value_by(&self, levels: &Levels) -> Option<f64> {
        let readings = HORIZON.iter().filter_map(|&day| {
            let reading = self.read(self.tree, after(self.now, day), levels)?;
            Some((weight(day), reading))
        });
        weighted_power_mean(readings, self.exponent)
    }

    /// The price of `todo` under `plan`. A low price means that the todo
    /// is urgent. See [`Objective::price_of`].
    #[must_use]
    pub fn price(&self, plan: &Plan, todo: &Key) -> f64 {
        self.price_of(plan, std::slice::from_ref(todo))
    }

    /// The price of the todos `left` together: the value of `plan`, divided
    /// by the value of `plan` with each of `left` done now.
    ///
    /// The price is 1 where the divisor is not counted or is 0, and where
    /// the dividend is not counted. A program prices a group by the todos
    /// under it. A todo that no goal and no reference of the tree names
    /// changes no value, and has the price 1.
    ///
    /// The price is between the value of `plan` and 1, where no situation is
    /// under the gate of a `Gate` and each rhythm began by now (law 165).
    #[must_use]
    pub fn price_of(&self, plan: &Plan, left: &[Key]) -> f64 {
        let (base, dividend) = self.batch(plan);
        self.priced(&base, dividend, left)
    }

    /// The price of each of `lefts` under `plan`, as [`Objective::price_of`]
    /// gives it, with the value of `plan` and the level of each situation
    /// read once for all of them (law 199).
    ///
    /// The level of a situation under the plan with no todo of `lefts` done
    /// is the same for each price, except for the goals that the todos of one
    /// entry cost. So the prices of a plan with `n` todos cost time in the
    /// order of `n`, and not of `n` squared.
    #[must_use]
    pub fn prices_of(&self, plan: &Plan, lefts: &[&[Key]]) -> Vec<f64> {
        let (base, dividend) = self.batch(plan);
        lefts
            .iter()
            .map(|left| self.priced(&base, dividend, left))
            .collect()
    }

    /// The two things that every reading of a batch shares: the levels of
    /// the situations under `plan`, and the value of `plan`.
    /// [`Objective::prices_of`] and [`Objective::gaps`] each call it once
    /// (law 206).
    pub(crate) fn batch<'s>(&'s self, plan: &'s Plan) -> (Base<'s>, Option<f64>) {
        (Base::new(self, plan), self.value(plan))
    }

    /// The quotient of `dividend` by the value of the plan of `base` with each
    /// of `left` done now.
    fn priced(&self, base: &Base, dividend: Option<f64>, left: &[Key]) -> f64 {
        let now: Plan = left.iter().map(|todo| (todo.clone(), 0)).collect();
        match (dividend, self.value_by(&Levels::Batch { base, now: &now })) {
            (Some(dividend), Some(divisor)) if divisor > 0.0 => dividend / divisor,
            _ => 1.0,
        }
    }

    /// The level of `situation` at `at` under `plan`, `∅` (`None`) where the
    /// situation is not one of `self.situations`.
    ///
    /// A situation that is settled, or that the plan has done by `at`, reads 1.
    /// A todo that no cost names reads its own function. A goal reads `R`
    /// times what each todo leaves of it, where `R` is what the readings of
    /// the goal say of it without the cost of its open work ([`Goal`]). Where
    /// every reading is `∅`, the goal reads `∅`.
    #[must_use]
    pub fn level(&self, plan: &Plan, situation: &Key, at: Instant) -> Option<f64> {
        Some(self.account_by(plan, situation, at)?.level())
    }

    /// The environment that the terms of the todo `key` read against.
    pub(crate) fn env_of(&self, key: &Key) -> &Env {
        self.envs
            .iter()
            .find(|(prodrome, _)| *prodrome == key.prodrome)
            .map_or(self.env, |(_, env)| *env)
    }

    /// The reading of the tree at `at` under `plan`: `∅` (`None`) where the
    /// tree is not counted at `at`.
    #[must_use]
    pub fn reading(&self, plan: &Plan, at: Instant) -> Option<f64> {
        self.read(self.tree, at, &Levels::Rule(plan))
    }

    /// The reading of `tree` at `at`, where `levels` gives the level of each
    /// situation.
    fn read(&self, tree: &Expanded, at: Instant, levels: &Levels) -> Option<f64> {
        match tree.out() {
            ExpandedF::Kernel(layer) => {
                let read = &mut |child: &Expanded, at: Instant| {
                    Ok::<_, Infallible>(self.read(child, at, levels))
                };
                match eval_layer(layer, at, self.env, read) {
                    Ok(reading) => reading,
                    Err(never) => match never {},
                }
            }
            ExpandedF::Ref { store, entity } => {
                let key = key_of_leaf(store.as_deref(), entity)?;
                match levels {
                    Levels::Rule(plan) => self.level(plan, &key, at),
                    Levels::Batch { base, now } => base.level(now, &key, at),
                    Levels::Raised {
                        base,
                        situation,
                        from,
                        to,
                    } => {
                        let level = base.level(&Plan::new(), &key, at);
                        if key == **situation && at >= self.now {
                            level.map(|level| (level.max(FLOOR) * to / from.max(FLOOR)).min(1.0))
                        } else {
                            level
                        }
                    }
                }
            }
            ExpandedF::Unexpanded(_) => None,
        }
    }
}

/// Where a reading of the tree gets the level of a situation.
pub(crate) enum Levels<'s, 'o> {
    /// From [`Objective::level`], under the plan.
    Rule(&'s Plan),
    /// From the levels that `base` holds for its plan, with each todo of
    /// `now` done on the day that `now` gives.
    Batch { base: &'s Base<'o>, now: &'s Plan },
    /// From the levels that `base` holds for its plan, where the level of
    /// `situation` is multiplied by `to / from` at every instant from now on,
    /// with the floor of a goal under both levels, and stays at most 1.
    Raised {
        base: &'s Base<'o>,
        situation: &'s Key,
        from: f64,
        to: f64,
    },
}
