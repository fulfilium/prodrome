//! The levels that the prices of many actions share (SPEC §7.6, law 199).
//!
//! Each price reads the tree under the plan with some actions done now. The
//! level of a situation under that plan differs from the level under the
//! plan alone only through the actions that are done now. [`Base`] holds,
//! for each situation and instant that a price reads, what every action
//! that moves the situation gives to its level, so that a price takes out the
//! actions that it does and puts them back as it does them.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::fpl::Instant;
use crate::plan::{Key, Objective, Plan};
use crate::pull::Pulls;
use crate::world::World;

/// The gift of each action that moves one situation to its level at one
/// instant, in the world where every move holds, for the plan of the
/// [`Base`].
struct Standing<'o> {
    /// The reading of the course of the situation at the instant.
    reading: Option<f64>,
    /// The floors that the actions give, each with its action, the greatest
    /// first.
    floors: Vec<(f64, &'o Key)>,
    /// The ceilings that the actions give, each with its action, the least
    /// first.
    ceilings: Vec<(f64, &'o Key)>,
}

impl<'o> Standing<'o> {
    /// The standing of `situation` at `at` under `plan`, where
    /// `objective.situations` holds `situation`.
    fn new(objective: &Objective<'o>, plan: &Plan, situation: &Key, at: Instant) -> Option<Self> {
        let course = objective.situations.get(situation)?;
        let (mut floors, mut ceilings) = (Vec::new(), Vec::new());
        for (key, action, done) in objective.actions.moving(situation) {
            let day = plan.get(key).copied();
            let pulls = action.pulls(situation, done, objective.now, day, true, at);
            floors.extend(pulls.floor.map(|level| (level, key)));
            ceilings.extend(pulls.ceiling.map(|level| (level, key)));
        }
        floors.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        ceilings.sort_by(|(a, _), (b, _)| a.total_cmp(b));
        Some(Standing {
            reading: objective.course_reading(course, situation, at),
            floors,
            ceilings,
        })
    }

    /// What the actions give, except the actions `left`: the first floor and
    /// the first ceiling whose action is not in `left`.
    fn without(&self, left: &[Key]) -> Pulls {
        let first = |gifts: &[(f64, &Key)]| {
            gifts
                .iter()
                .find(|(_, key)| !left.contains(key))
                .map(|(level, _)| *level)
        };
        Pulls {
            floor: first(&self.floors),
            ceiling: first(&self.ceilings),
        }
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
        let done = left.iter().filter_map(|key| {
            let action = objective.actions.get(key)?;
            let done = action.done_move(situation)?;
            let holds = world.holds(key, done.likelihood);
            Some(action.pulls(situation, done, objective.now, Some(0), holds, at))
        });
        done.fold(standing.without(left), Pulls::and)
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
