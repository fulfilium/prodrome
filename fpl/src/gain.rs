//! The two readings of the gains of a situation, and the anchors of the link
//! reading (SPEC §7.6).
//!
//! The floor reading gives a situation the greatest level of the gains that
//! are done. The link reading gives it the level that the links of its gains
//! imply ([`crate::shortfall`]). A link needs an anchor: a judgment of the
//! situation, the level `B` that the situation had at an instant, and the
//! fulfillment `φ` of the action at that instant.

use std::collections::BTreeMap;

use prodrome_data::moves::Bound;

use crate::action::Fulfillment;
use crate::fpl::{Env, Instant};
use crate::plan::{Key, Objective, Plan};
use crate::shortfall::{level, Link};
use crate::world::World;

/// A judgment of a situation: the level that it had at an instant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Judgment {
    pub at: Instant,
    pub level: f64,
}

/// What the link reading reads beside the objective: the judgments of each
/// situation, and the fulfillment of each action.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Anchors {
    /// The judgments of each situation up to now, from the earliest to the
    /// latest.
    pub judged: BTreeMap<Key, Vec<Judgment>>,
    /// The fulfillment of each action. An action that the map does not hold
    /// is done once.
    pub fulfillments: BTreeMap<Key, Fulfillment>,
}

/// How a reading gives the level of a gain to a situation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gains<'a> {
    /// The greatest level of the gains that are done, which holds the
    /// situation at or above it.
    Floor,
    /// The level that the links of the gains imply, which the costs and the
    /// missed levels still cap.
    Link(&'a Anchors),
}

/// A gain that holds, with the fulfillment of its action.
struct Gain<'a> {
    done_level: f64,
    fulfillment: &'a Fulfillment,
    env: &'a Env,
    /// The instant at which the plan does the action, where it does.
    done: Option<Instant>,
}

impl Gain<'_> {
    /// The fulfillment of the action at `at` in the history of the action,
    /// without the pass of the plan.
    fn before(&self, at: Instant) -> Option<f64> {
        self.fulfillment.at(at, None, self.env)
    }

    /// The fulfillment of the action at `at`, with the pass of the plan.
    fn under_plan(&self, at: Instant) -> Option<f64> {
        self.fulfillment.at(at, self.done, self.env)
    }
}

impl Anchors {
    /// The level that the gains of `situation` give it at `at` under `plan`
    /// in `world`, `None` where no gain has an effect.
    ///
    /// The anchor is the latest judgment of the situation at which some gain
    /// that holds has a fulfillment below 1. A gain that is 1 at the anchor,
    /// and a gain at or below the judged level, have no effect.
    pub(crate) fn gained(
        &self,
        objective: &Objective,
        plan: &Plan,
        situation: &Key,
        at: Instant,
        world: &World,
    ) -> Option<f64> {
        let gains: Vec<Gain> = objective
            .actions
            .moving(situation)
            .filter(|(key, _, done)| world.holds(key, done.likelihood))
            .filter_map(|(key, action, done)| match done.bound {
                Bound::AtLeast { level } => Some(Gain {
                    done_level: level.get(),
                    fulfillment: self.fulfillments.get(key).unwrap_or(&Fulfillment::Once),
                    env: objective.env_of(key),
                    done: action.done_at(objective.now, plan.get(key).copied()),
                }),
                Bound::AtMost { .. } => None,
            })
            .collect();
        let anchor = self.judged.get(situation)?.iter().rev().find(|judgment| {
            gains
                .iter()
                .any(|gain| gain.before(judgment.at).is_some_and(|phi| phi < 1.0))
        })?;
        let links: Vec<(Link, f64)> = gains
            .iter()
            .filter_map(|gain| {
                let link = Link::new(anchor.level, gain.done_level, gain.before(anchor.at)?)?;
                Some((link, gain.under_plan(at)?))
            })
            .collect();
        (!links.is_empty()).then(|| level(anchor.level, links))
    }
}
