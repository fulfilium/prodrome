//! The levels that the prices of many actions share (SPEC §7.6, law 199).
//!
//! Each price reads the tree under the plan with some actions done now. The
//! level of a situation under that plan differs from the level under the
//! plan alone only through the actions that are done now. [`Base`] holds,
//! for each situation and instant that a price reads, the fold over the
//! history and the level under the plan, so that a price composes only what
//! comes from now on, and only for the situations that its actions move.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::fpl::Instant;
use crate::plan::{Key, Objective, Plan};
use crate::timeline::Timeline;
use crate::world::World;

/// The timeline of one situation at one instant, and its level under the plan
/// of the [`Base`] in the world where every move holds.
struct Standing<'o> {
    timeline: Timeline<'o>,
    level: Option<f64>,
}

/// The standings of the situations that an objective reads under one plan.
/// A standing is built when a price first reads its situation and instant.
pub(crate) struct Base<'o> {
    objective: &'o Objective<'o>,
    plan: &'o Plan,
    standings: RefCell<BTreeMap<Instant, BTreeMap<&'o Key, Rc<Standing<'o>>>>>,
}

impl<'o> Base<'o> {
    pub fn new(objective: &'o Objective<'o>, plan: &'o Plan) -> Self {
        Base {
            objective,
            plan,
            standings: RefCell::default(),
        }
    }

    /// The level of `situation` at `at` in `world` under the plan with each
    /// action of `left` done now. It is
    /// [`Objective::level_in`] of that plan, `∅` where `situation` is not
    /// one of the situations of the objective.
    pub fn level(&self, left: &[Key], situation: &Key, at: Instant, world: &World) -> Option<f64> {
        let standing = self.standing(situation, at)?;
        let moves = |key: &Key| self.objective.actions.get(key)?.done_move(situation);
        if !left.iter().any(|key| moves(key).is_some()) {
            return standing.level;
        }
        let timeline = &standing.timeline;
        timeline.level(|mover| {
            let day = if left.contains(mover.key) {
                world.holds(mover.key, mover.done.likelihood).then_some(0)
            } else {
                self.plan.get(mover.key).copied()
            };
            timeline.gift(mover, day)
        })
    }

    fn standing(&self, situation: &Key, at: Instant) -> Option<Rc<Standing<'o>>> {
        let mut standings = self.standings.borrow_mut();
        let at_instant = standings.entry(at).or_default();
        if let Some(standing) = at_instant.get(situation) {
            return Some(Rc::clone(standing));
        }
        let (key, _) = self.objective.situations.get_key_value(situation)?;
        let timeline = Timeline::new(self.objective, situation, at)?;
        let level = timeline.level(|mover| timeline.gift(mover, self.plan.get(mover.key).copied()));
        let standing = Rc::new(Standing { timeline, level });
        at_instant.insert(key, Rc::clone(&standing));
        Some(standing)
    }
}
