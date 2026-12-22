//! The history that the level of a situation reads (SPEC §7.6): when each
//! situation was judged, when each action was stated, and what is done.

use std::collections::BTreeMap;

use crate::action::Fulfillment;
use crate::fpl::Instant;
use crate::plan::Key;

/// The history that the levels of an objective read. Each of its instants is
/// at or before the instant now of the objective.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Anchors {
    /// The instant of the latest judgment of each situation. A situation that
    /// the map does not hold was judged before everything else that happened.
    pub judged: BTreeMap<Key, Instant>,
    /// The instant at which the moves of each action were written. The moves
    /// of an action that the map does not hold were written before each
    /// judgment.
    pub stated: BTreeMap<Key, Instant>,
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

    /// The instant at which the move of `action` to `situation` says a level:
    /// the later of the write of the move and the latest judgment, because a
    /// judgment restates each move that is older. `None` is before every
    /// instant. A move that somebody writes again after its action is done
    /// speaks from the instant at which the action was done.
    pub(crate) fn statement(&self, action: &Key, situation: &Key) -> Option<Instant> {
        let written = self.stated.get(action).copied();
        let written = match self.fulfillment(action, situation) {
            Fulfillment::Done { at } => written.min(Some(*at)),
            Fulfillment::Once | Fulfillment::Recurring { .. } => written,
        };
        written.max(self.judged.get(situation).copied())
    }
}
