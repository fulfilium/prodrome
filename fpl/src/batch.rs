//! The levels that the prices of many todos share (SPEC §7.6, law 199).
//!
//! Each price reads the tree under the plan with some todos done now. The
//! level of a situation under that plan differs from the level under the plan
//! alone only through those todos. [`Base`] holds, for each situation and
//! instant that a price reads, the account of the level under the plan, so
//! that a price reads only the todos that it does now.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::fpl::Instant;
use crate::goal::{Account, Situation};
use crate::plan::{Key, Objective, Plan};

/// The account of one situation at one instant under the plan of the
/// [`Base`], and its level.
struct Standing<'o> {
    account: Account<&'o Key>,
    level: f64,
}

/// The standings at one instant, `None` for a situation with no level.
type Standings<'o> = BTreeMap<&'o Key, Option<Rc<Standing<'o>>>>;

/// The standings of the situations that an objective reads under one plan.
/// A standing is built when a price first reads its situation and instant.
pub(crate) struct Base<'o> {
    objective: &'o Objective<'o>,
    plan: &'o Plan,
    standings: RefCell<BTreeMap<Instant, Standings<'o>>>,
}

impl<'o> Base<'o> {
    pub fn new(objective: &'o Objective<'o>, plan: &'o Plan) -> Self {
        Base {
            objective,
            plan,
            standings: RefCell::default(),
        }
    }

    /// The level of `situation` at `at` under the plan, where each todo of
    /// `now` is done on the day that `now` gives and not on the day of the
    /// plan. It is [`Objective::level`] of that plan.
    pub fn level(&self, now: &Plan, situation: &Key, at: Instant) -> Option<f64> {
        let (key, state) = self.objective.situations.get_key_value(situation)?;
        let done = self.objective.done(now, situation);
        if done.is_some_and(|done| done <= at) {
            return Some(1.0);
        }
        let standing = self.standing(key, at)?;
        let Situation::Goal(goal) = state else {
            return Some(standing.level);
        };
        if !standing
            .account
            .factors
            .iter()
            .any(|(todo, _)| now.contains_key(*todo))
        {
            return Some(standing.level);
        }
        let account = Account {
            full: standing.account.full,
            factors: standing
                .account
                .factors
                .iter()
                .map(
                    |(todo, left)| match (now.get(*todo), goal.costs().get(*todo)) {
                        (Some(_), Some(cost)) => {
                            (*todo, self.objective.leaves(now, todo, *cost, at))
                        }
                        _ => (*todo, *left),
                    },
                )
                .collect(),
        };
        Some(account.level())
    }

    fn standing(&self, situation: &'o Key, at: Instant) -> Option<Rc<Standing<'o>>> {
        self.standings
            .borrow_mut()
            .entry(at)
            .or_default()
            .entry(situation)
            .or_insert_with(|| {
                let account = self.objective.account_by(self.plan, situation, at)?;
                let level = account.level();
                Some(Rc::new(Standing { account, level }))
            })
            .clone()
    }
}
