//! The value of a plan over a tree of situations, and the price of each
//! action by it (`docs/design-plan-value.md`, section 12).
//!
//! A tree is an [`Expanded`] term. Each reference of the tree names a
//! situation, and each situation has a [`Course`]. An action moves
//! situations. A plan holds a day for each action that is done in the plan.
//! The value of a plan is a weighted power mean of the readings of the tree
//! at seven instants: now, and 1, 2, 4, 8, 16 and 32 days after now.
//!
//! [`Objective::gaps`] reads, for each situation, how much a rise of its
//! level is worth and how much of that rise the actions already claim.
//!
//! The module evaluates each layer of the tree with the evaluator of SPEC
//! §7, and reads each situation by the rule of [`Objective::level_in`].

use std::collections::BTreeMap;
use std::convert::Infallible;

use prodrome_data::event::Hash;
use prodrome_term::term::{Expanded, ExpandedF, Term};

pub use crate::action::{Action, Actions, Fulfillment};
use crate::batch::Base;
pub use crate::course::{due, progress, Answer, Course};
use crate::extreme::greater;
use crate::fpl::{
    advance, eval_layer, mk_ref, mk_ref_in, weighted_power_mean, Delta, Env, FplError, Instant,
};
pub use crate::gain::{Anchors, Gains, Judgment};
pub use crate::gap::{Gap, Step};
use crate::node::{Node, Prodrome};
use crate::pull::Pulls;
pub use crate::shortfall::{level as linked_level, Link};
pub use crate::translate::translate;
pub use crate::world::{Holds, World};
pub use prodrome_data::level::{Level, Likelihood};
pub use prodrome_data::moves::{mk_outcome, Bound, Move, Outcome};

/// The days after now at which a plan reads the tree.
pub const HORIZON: [u32; 7] = [0, 1, 2, 4, 8, 16, 32];

/// The instants at which a plan at `now` reads the tree: one for each day of
/// [`HORIZON`], in its order.
#[must_use]
pub fn horizon(now: Instant) -> [Instant; HORIZON.len()] {
    HORIZON.map(|day| after(now, day))
}

/// The exponent of the mean over the days of [`HORIZON`] that the design
/// note gives as the default.
pub const PLAN_EXPONENT: f64 = 0.5;

/// A situation or an action as a tree names it: the prodrome that holds it,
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
fn key_of_leaf(store: Option<&str>, entity: &str) -> Option<Key> {
    let prodrome = match store {
        None => Prodrome::Legacy,
        Some(store) => Prodrome::Genesis(Hash::new(store).ok()?),
    };
    Some(Node::new(prodrome, entity))
}

/// The course of each situation that the tree can name.
pub type Situations = BTreeMap<Key, Course>;

/// The actions that are done in a plan, each with the number of days after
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
/// situations that its references name, the actions that move them, the
/// environment of the tree and of each course, the instant now, and the
/// exponent of the mean over the days.
///
/// A course reads against the environment that `envs` lists for the prodrome
/// of its situation, and against `env` where `envs` lists none. The tree
/// reads against `env`.
///
/// A reference reads `∅`, which is "not counted", where it names no
/// situation of `situations`, and a call that did not expand reads `∅`.
/// Otherwise it reads the level of the situation ([`Objective::level`]).
/// A reference names the key of [`leaf`]: a `Ref` names the legacy chain.
#[derive(Debug, Clone, Copy)]
pub struct Objective<'a> {
    pub tree: &'a Expanded,
    pub situations: &'a Situations,
    pub actions: &'a Actions,
    pub env: &'a Env,
    pub envs: &'a [(Prodrome, &'a Env)],
    pub now: Instant,
    pub exponent: f64,
}

impl Objective<'_> {
    /// The value of `plan` in the world where every move holds.
    /// See [`Objective::value_in`].
    #[must_use]
    pub fn value(&self, plan: &Plan) -> Option<f64> {
        self.value_in(plan, &World::default())
    }

    /// The value of `plan` in `world`: the weighted power mean, with
    /// exponent `self.exponent`, of the readings of the tree at the days of
    /// [`HORIZON`], each with the weight `0.1^(day/32)`. A day at which the
    /// tree reads `∅` is not counted, and the value is `None` where no day
    /// is counted.
    #[must_use]
    pub fn value_in(&self, plan: &Plan, world: &World) -> Option<f64> {
        self.value_with(Gains::Floor, plan, world)
    }

    /// The value of `plan` in `world`, where `gains` gives the level of a
    /// gain to a situation. See [`Objective::value_in`].
    #[must_use]
    pub fn value_with(&self, gains: Gains, plan: &Plan, world: &World) -> Option<f64> {
        self.value_by(&Levels::Rule(plan, gains), world)
    }

    /// The value in `world` of the plan that `levels` reads.
    pub(crate) fn value_by(&self, levels: &Levels, world: &World) -> Option<f64> {
        let days = HORIZON.into_iter().zip(horizon(self.now));
        let readings = days.filter_map(|(day, at)| {
            let reading = self.read(self.tree, at, levels, world)?;
            Some((weight(day), reading))
        });
        weighted_power_mean(readings, self.exponent)
    }

    /// The price of `action` under `plan`. A low price means that the action
    /// is urgent. See [`Objective::price_of`].
    #[must_use]
    pub fn price(&self, plan: &Plan, action: &Key) -> f64 {
        self.price_of(plan, std::slice::from_ref(action))
    }

    /// The price of the actions `left` together, as a quotient of two values:
    /// the dividend is the value of `plan` in the world where every move
    /// holds, and the divisor is the expected value of `plan` with each of
    /// `left` done now ([`Objective::expected`]).
    ///
    /// The price is 1 where the divisor is not counted or is 0, and where
    /// the dividend is not counted. A program prices a group by the actions
    /// under it. A key of `left` that names no action of `self.actions`
    /// changes no value, and an action that moves no situation that the
    /// tree names has the price 1.
    ///
    /// For any actions the price lies in `[value(plan), 1 / E]`, where `E`
    /// is the divisor (law 169). Where every move of `left` raises, and doing
    /// an action never lowers the value, it lies in `[value(plan), 1]` for
    /// every likelihood (law 165). Its negative logarithm is the unbounded
    /// form of the price.
    #[must_use]
    pub fn price_of(&self, plan: &Plan, left: &[Key]) -> f64 {
        let (base, dividend) = self.batch(plan);
        self.priced(&base, dividend, left)
    }

    /// The price of each of `lefts` under `plan`, as [`Objective::price_of`]
    /// gives it, with the value of `plan` and the level of each situation
    /// read once for all of them (law 199).
    ///
    /// The level of a situation under the plan with no action of `lefts` done
    /// is the same for each price, except for the situations that the actions
    /// of one entry move. So the prices of a plan with `n` actions that move
    /// situations cost time in the order of `n`, and not of `n` squared.
    #[must_use]
    pub fn prices_of(&self, plan: &Plan, lefts: &[&[Key]]) -> Vec<f64> {
        let (base, dividend) = self.batch(plan);
        lefts
            .iter()
            .map(|left| self.priced(&base, dividend, left))
            .collect()
    }

    /// The two things that every reading of a batch shares: the levels of
    /// the situations under `plan`, and the value of `plan` in the world
    /// where every move holds. [`Objective::prices_of`] and
    /// [`Objective::gaps`] each call it once (law 206).
    pub(crate) fn batch<'s>(&'s self, plan: &'s Plan) -> (Base<'s>, Option<f64>) {
        (Base::new(self, plan), self.value(plan))
    }

    /// The quotient of `dividend` by the expected value of the plan of `base`
    /// with each of `left` done now.
    fn priced(&self, base: &Base, dividend: Option<f64>, left: &[Key]) -> f64 {
        match (
            dividend,
            self.expected_by(&Levels::Batch { base, left }, left),
        ) {
            (Some(dividend), Some(divisor)) if divisor > 0.0 => dividend / divisor,
            _ => 1.0,
        }
    }

    /// The expected value of `plan` over the worlds of the actions `left`:
    /// the sum, over the worlds of [`World::mix`], of the weight of the world
    /// times the value of `plan` in it. Every move of an action that is not
    /// in `left` holds. It is `None` where `plan` is not counted in some
    /// world.
    ///
    /// For one action `x` with the moves of one likelihood `p`, it is `p`
    /// times the value of `plan` plus `1 − p` times the value of `plan`
    /// without the moves of `x` (law 172).
    #[must_use]
    pub fn expected(&self, plan: &Plan, left: &[Key]) -> Option<f64> {
        self.expected_with(Gains::Floor, plan, left)
    }

    /// The expected value over the worlds of `left`, where `gains` gives the
    /// level of a gain to a situation. See [`Objective::expected`].
    #[must_use]
    pub fn expected_with(&self, gains: Gains, plan: &Plan, left: &[Key]) -> Option<f64> {
        self.expected_by(&Levels::Rule(plan, gains), left)
    }

    /// The expected value of the plan that `levels` reads, over the worlds of
    /// `left`.
    fn expected_by(&self, levels: &Levels, left: &[Key]) -> Option<f64> {
        World::mix(self.actions, left)
            .into_iter()
            .try_fold(0.0, |sum, (world, weight)| {
                Some(sum + weight * self.value_by(levels, &world)?)
            })
    }

    /// The level of `situation` at `at` under `plan` in the world where every
    /// move holds. See [`Objective::level_in`].
    #[must_use]
    pub fn level(&self, plan: &Plan, situation: &Key, at: Instant) -> Option<f64> {
        self.level_in(plan, situation, at, &World::default())
    }

    /// The level of `situation` at `at` under `plan` in `world`, `∅` (`None`)
    /// where the situation is not one of `self.situations`.
    ///
    /// A move counts where its action is done by `at` in the plan and the
    /// move holds in the world. The floor is the greatest level of the gains
    /// that count. The ceiling is the least of the levels of the costs that
    /// count, and of the missed levels of the actions that move the
    /// situation, whose deadline is before `at`, and whose move does not
    /// count at the deadline. The level is the greater of the floor and the
    /// lesser of the reading of the course and the ceiling. An action that
    /// has a deadline is done by `at` only if its day is at or before the
    /// deadline.
    #[must_use]
    pub fn level_in(
        &self,
        plan: &Plan,
        situation: &Key,
        at: Instant,
        world: &World,
    ) -> Option<f64> {
        self.level_with(Gains::Floor, plan, situation, at, world)
    }

    /// The level of `situation` at `at` under `plan` in `world`, where
    /// `gains` gives the level of a gain to a situation.
    ///
    /// With [`Gains::Floor`] it is [`Objective::level_in`]. With
    /// [`Gains::Link`] the gains that count make no floor. Their links give
    /// the level instead of the reading of the course, and the ceiling
    /// still caps it. A situation with no gain that has an anchor reads its
    /// course under the ceiling.
    #[must_use]
    pub fn level_with(
        &self,
        gains: Gains,
        plan: &Plan,
        situation: &Key,
        at: Instant,
        world: &World,
    ) -> Option<f64> {
        let course = self.situations.get(situation)?;
        let pulls =
            self.actions
                .moving(situation)
                .fold(Pulls::default(), |pulls, (key, action, done)| {
                    let day = plan.get(key).copied();
                    let holds = world.holds(key, done.likelihood);
                    pulls.and(action.pulls(situation, done, self.now, day, holds, at))
                });
        let reading = self.course_reading(course, situation, at);
        match gains {
            Gains::Floor => pulls.level(reading),
            Gains::Link(anchors) => {
                pulls.capped(anchors.gained(self, plan, situation, at, world).or(reading))
            }
        }
    }

    /// The reading of `course`, the course of `situation`, at `at`.
    pub(crate) fn course_reading(
        &self,
        course: &Course,
        situation: &Key,
        at: Instant,
    ) -> Option<f64> {
        course.answer(at, self.env_of(situation)).reading()
    }

    /// The environment that the course of the todo `key` reads against.
    pub(crate) fn env_of(&self, key: &Key) -> &Env {
        self.envs
            .iter()
            .find(|(prodrome, _)| *prodrome == key.prodrome)
            .map_or(self.env, |(_, env)| *env)
    }

    /// The reading of the tree at `at` under `plan` in the world where every
    /// move holds: `∅` (`None`) where the tree is not counted at `at`.
    #[must_use]
    pub fn reading(&self, plan: &Plan, at: Instant) -> Option<f64> {
        self.reading_in(plan, at, &World::default())
    }

    /// The reading of the tree at `at` under `plan` in `world`.
    #[must_use]
    pub fn reading_in(&self, plan: &Plan, at: Instant, world: &World) -> Option<f64> {
        self.read(self.tree, at, &Levels::Rule(plan, Gains::Floor), world)
    }

    /// The reading of `tree` at `at` in `world`, where `levels` gives the
    /// level of each situation.
    fn read(&self, tree: &Expanded, at: Instant, levels: &Levels, world: &World) -> Option<f64> {
        match tree.out() {
            ExpandedF::Kernel(layer) => {
                let read = &mut |child: &Expanded, at: Instant| {
                    Ok::<_, Infallible>(self.read(child, at, levels, world))
                };
                match eval_layer(layer, at, self.env, read) {
                    Ok(reading) => reading,
                    Err(never) => match never {},
                }
            }
            ExpandedF::Ref { store, entity } => {
                let key = key_of_leaf(store.as_deref(), entity)?;
                match levels {
                    Levels::Rule(plan, gains) => self.level_with(*gains, plan, &key, at, world),
                    Levels::Batch { base, left } => base.level(left, &key, at, world),
                    Levels::Raised {
                        base,
                        situation,
                        to,
                    } => {
                        let level = base.level(&[], &key, at, world);
                        if key == **situation && at >= self.now {
                            greater(level, Some(*to))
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
    /// From [`Objective::level_with`], under the plan.
    Rule(&'s Plan, Gains<'s>),
    /// From the levels that `base` holds for its plan, with each action of
    /// `left` done now.
    Batch { base: &'s Base<'o>, left: &'s [Key] },
    /// From the levels that `base` holds for its plan, with `situation` held
    /// at or above `to` at every instant from now on, as a gain to `to` that
    /// is done now and holds.
    Raised {
        base: &'s Base<'o>,
        situation: &'s Key,
        to: f64,
    },
}
