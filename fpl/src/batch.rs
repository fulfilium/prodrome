//! The levels that the prices of many actions share (SPEC §7.6, law 199).
//!
//! Each price reads the tree under the plan with some actions done now. The
//! level of a situation under that plan differs from the level under the
//! plan alone only through the actions that are done now. [`Base`] holds,
//! for each situation and instant that a price reads, what every action
//! that moves the situation gives to its level, so that a price
//! replaces only what the actions that it does give.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::fpl::Instant;
use crate::plan::{Key, Objective, Plan};
use crate::pull::Pulls;
use crate::world::World;

/// What each action that moves one situation gives to its level at one
/// instant, in the world where every move holds, for the plan of the
/// [`Base`].
struct Standing<'o> {
    /// The reading of the course of the situation at the instant.
    reading: Option<f64>,
    /// The pulls of each action, in the order of [`Actions::moving`].
    ///
    /// [`Actions::moving`]: crate::action::Actions
    gifts: Vec<(&'o Key, Pulls)>,
    /// The level that the gifts give together.
    level: Option<f64>,
}

impl<'o> Standing<'o> {
    /// The standing of `situation` at `at` under `plan`, where
    /// `objective.situations` holds `situation`.
    fn new(
        objective: &'o Objective<'o>,
        plan: &Plan,
        situation: &Key,
        at: Instant,
    ) -> Option<Self> {
        let course = objective.situations.get(situation)?;
        let reading = objective.course_reading(course, situation, at);
        let gifts: Vec<(&Key, Pulls)> = objective
            .actions
            .moving(situation)
            .map(|mover| {
                let day = plan.get(mover.0).copied();
                (mover.0, objective.pulls(mover, situation, day, at, reading))
            })
            .collect();
        let together = gifts
            .iter()
            .fold(Pulls::default(), |pulls, (_, gift)| pulls.and(*gift));
        Some(Standing {
            reading,
            gifts,
            level: together.level(reading),
        })
    }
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
        let objective = self.objective;
        let moved: Vec<(&Key, Pulls)> = left
            .iter()
            .filter_map(|key| {
                let action = objective.actions.get(key)?;
                let done = action.done_move(situation)?;
                let day = world.holds(key, done.likelihood).then_some(0);
                let mover = (key, action, done);
                Some((
                    key,
                    objective.pulls(mover, situation, day, at, standing.reading),
                ))
            })
            .collect();
        if moved.is_empty() {
            return standing.level;
        }
        // The product of the factors has the bits of [`Objective::level_in`]
        // because each gift stays in its place.
        standing
            .gifts
            .iter()
            .map(|(key, gift)| {
                moved
                    .iter()
                    .find(|(other, _)| other == key)
                    .map_or(*gift, |(_, pulls)| *pulls)
            })
            .fold(Pulls::default(), Pulls::and)
            .level(standing.reading)
    }

    fn standing(&self, situation: &Key, at: Instant) -> Option<Rc<Standing<'o>>> {
        let mut standings = self.standings.borrow_mut();
        let at_instant = standings.entry(at).or_default();
        if let Some(standing) = at_instant.get(situation) {
            return Some(Rc::clone(standing));
        }
        let (key, _) = self.objective.situations.get_key_value(situation)?;
        let standing = Rc::new(Standing::new(self.objective, self.plan, situation, at)?);
        at_instant.insert(key, Rc::clone(&standing));
        Some(standing)
    }
}
