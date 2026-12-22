//! The history that the level of a situation reads (SPEC §7.6): when each
//! situation was judged, and what is done.

use std::collections::BTreeMap;

use crate::action::Fulfillment;
use crate::fpl::{Env, Instant};
use crate::plan::Key;

/// The history that the levels of an objective read. Each of its instants is
/// at or before the instant now of the objective.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Anchors {
    /// The instant of the latest judgment of each situation. A situation that
    /// the map does not hold was judged before everything else that happened.
    pub judged: BTreeMap<Key, Instant>,
    /// The fulfillment of each action. An action that the map does not hold
    /// is done once, and is not done yet.
    pub fulfillments: BTreeMap<Key, Fulfillment>,
}

impl Anchors {
    /// The fulfillment of `action` as an action that moves `situation`. The
    /// course of a todo reads the passes of the todo, so an action that moves
    /// itself is done once.
    pub(crate) fn fulfillment(&self, action: &Key, situation: &Key) -> &Fulfillment {
        match self.fulfillments.get(action) {
            Some(fulfillment) if action != situation => fulfillment,
            Some(_) | None => &Fulfillment::Once,
        }
    }

    /// How much of `action` the latest judgment of `situation` counts: the
    /// fulfillment of an action that recurs at that judgment, read against
    /// `env`. It is 0 where nothing judged the situation, and for an action
    /// that is done once, because an action that was done before the judgment
    /// is no event of the history.
    pub(crate) fn counted(&self, action: &Key, situation: &Key, env: &Env) -> f64 {
        match (
            self.fulfillment(action, situation),
            self.judged.get(situation),
        ) {
            (fulfillment @ Fulfillment::Recurring { .. }, Some(judged)) => {
                fulfillment.at(*judged, None, env).unwrap_or(0.0)
            }
            (Fulfillment::Recurring { .. }, None)
            | (Fulfillment::Once | Fulfillment::Done { .. }, _) => 0.0,
        }
    }
}
