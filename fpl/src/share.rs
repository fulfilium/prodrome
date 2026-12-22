//! The share that a link must hold for a level that a person says (SPEC §7.6).
//!
//! A person says the level that a situation has once an action is done. A link
//! holds a share of the shortfall. The writer of a link turns the level into
//! the share once, against the level that the situation has at the write.

use prodrome_data::level::{Level, Share};

use crate::fpl::FplError;
use crate::plan::{Actions, Key, Objective};
use crate::shortfall::{level, share};
use crate::timeline::Timeline;

/// Why no share takes a situation to a level.
#[derive(Debug, Clone, PartialEq)]
pub enum Unshared {
    /// The situation has the level `now` without the action, and the level
    /// that the person says is not above it.
    NotAbove { now: f64 },
    /// The action recurs, and the latest judgment of the situation counts it
    /// as done. One more pass adds nothing to that level.
    Counted,
    /// A number that is not a share.
    Refused(FplError),
}

impl Objective<'_> {
    /// The share of the link that takes `situation` to the level `to` when
    /// `action` is done now, whatever `action` does to `situation` in
    /// `self.actions`. A situation without a reading counts as 0.
    ///
    /// # Errors
    ///
    /// See [`Unshared`].
    pub fn share(&self, action: &Key, situation: &Key, to: Level) -> Result<Share, Unshared> {
        let others: Actions = self
            .actions
            .iter()
            .filter(|(key, _)| *key != action)
            .map(|(key, action)| (key.clone(), action.clone()))
            .collect();
        let objective = Objective {
            actions: &others,
            ..*self
        };
        let from = Timeline::new(&objective, situation, self.now)
            .map_or(1.0, |timeline| timeline.shortfall());
        let now = level(0.0, from);
        if to.get() <= now {
            return Err(Unshared::NotAbove { now });
        }
        let phi = self.anchors.counted(action, situation, self.env_of(action));
        let part = share(from, 1.0 - to.get(), phi).ok_or(Unshared::Counted)?;
        Share::new(part.min(1.0)).map_err(Unshared::Refused)
    }
}
