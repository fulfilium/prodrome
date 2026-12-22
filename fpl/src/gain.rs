//! The anchors of the links of a situation, and what one action gives to
//! the level of a situation (SPEC §7.6).
//!
//! The level of a situation starts from the reading of its course. The latest
//! judgment of the situation already counts the work that was done by then.
//! So an action changes the level only by what it did after the judgment.

use std::collections::BTreeMap;

use prodrome_data::moves::{Bound, Move};

use crate::action::{Action, Fulfillment};
use crate::extreme::lesser;
use crate::fpl::Instant;
use crate::plan::{Key, Objective};
use crate::pull::Pulls;
use crate::shortfall::Link;

/// The history that the levels of an objective read: the judgment of each
/// situation, and the fulfillment of each action.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Anchors {
    /// The instant of the latest judgment of each situation. The level of a
    /// situation that the map does not hold counts no work, so each
    /// fulfillment is 0 at its anchor and each deadline is after it.
    pub judged: BTreeMap<Key, Instant>,
    /// The fulfillment of each action. An action that the map does not hold
    /// is done once, and is not done yet.
    pub fulfillments: BTreeMap<Key, Fulfillment>,
}

impl Anchors {
    /// The fulfillment of `action` as an action that moves `situation`. The
    /// course of a todo reads the passes of the todo, so an action that moves
    /// itself is done once.
    fn fulfillment(&self, action: &Key, situation: &Key) -> &Fulfillment {
        match self.fulfillments.get(action) {
            Some(fulfillment) if action != situation => fulfillment,
            Some(_) | None => &Fulfillment::Once,
        }
    }
}

impl Objective<'_> {
    /// What the action `key` gives the level of `situation` at `at`, where
    /// it moves the situation with the move `done`, the plan does it `day`
    /// days after now, and the course of the situation reads `reading`.
    ///
    /// A gain gives the factor of its link. It gives none where the
    /// fulfillment at `at` is the fulfillment at the judgment. A cost gives
    /// its level as a ceiling from the instant at which it is done, where
    /// that is after the judgment. A deadline after the judgment and before
    /// `at` gives the missed level as a ceiling, where the action is not done
    /// by the deadline.
    pub(crate) fn pulls(
        &self,
        (key, action, done): (&Key, &Action, Move),
        situation: &Key,
        day: Option<u32>,
        at: Instant,
        reading: Option<f64>,
    ) -> Pulls {
        let judged = self.anchors.judged.get(situation).copied();
        let since = |instant: Instant| judged.is_none_or(|judged| judged < instant);
        let fulfillment = self.anchors.fulfillment(key, situation);
        let done_at = action.done_at(fulfillment, self.now, day);
        let mut pulls = Pulls::default();
        match done.bound {
            Bound::AtLeast { level } => {
                let env = self.env_of(key);
                let before = action.done_at(fulfillment, self.now, None);
                let phi = judged.map_or(Some(0.0), |judged| fulfillment.at(judged, before, env));
                if let (Some(phi), Some(f)) = (phi, fulfillment.at(at, done_at, env)) {
                    pulls.factor = (f != phi)
                        .then(|| Link::new(reading.unwrap_or(0.0), level.get(), phi))
                        .flatten()
                        .map(|link| link.factor(f));
                }
            }
            Bound::AtMost { level } => {
                pulls.ceiling = done_at
                    .filter(|done| since(*done) && *done <= at)
                    .map(|_| level.get());
            }
        }
        if let Some((deadline, level)) = action.missed_level(situation) {
            if since(deadline) && deadline < at && done_at.is_none() {
                pulls.ceiling = lesser(pulls.ceiling, Some(level));
            }
        }
        pulls
    }
}
