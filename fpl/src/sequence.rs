//! The value of a sequence of actions, each with a duration (SPEC §7.6,
//! laws 209 to 211).
//!
//! A plan holds a day for each action. A program that has the actions in an
//! order, and knows how long each takes, does not have the days. This module
//! gives the days, and the expected value of the plan that they make, so that
//! a program can compare two orders of the same actions.

use crate::plan::{Key, Objective, Plan};

/// The number of hours in a day of a plan.
pub const HOURS_PER_DAY: u32 = 24;

/// The plan that does `sequence` one action after the other, from now. Each
/// pair is an action and the whole hours that it takes. The plan does an
/// action on the first day that is not before the end of the action: the
/// end is the sum of the hours up to and including the action, and a day
/// that holds part of an hour past the end counts as a whole day.
///
/// An action that the sequence names twice is done on the day of its first
/// place. The hours of its second place still pass. A sum above `u32::MAX`
/// hours reads as `u32::MAX`.
#[must_use]
pub fn in_sequence(sequence: &[(Key, u32)]) -> Plan {
    let mut plan = Plan::new();
    let mut hours = 0u32;
    for (action, duration) in sequence {
        hours = hours.saturating_add(*duration);
        plan.entry(action.clone())
            .or_insert(hours.div_ceil(HOURS_PER_DAY));
    }
    plan
}

impl Objective<'_> {
    /// The expected value of the plan that does `sequence` ([`in_sequence`]),
    /// over the worlds of every action of the sequence: each action holds
    /// its moves with their likelihoods (`Objective::expected`, with the
    /// actions of the sequence as `left`). It is `None` where the plan is
    /// not counted in a world that is read.
    ///
    /// For the empty sequence it is the value of the empty plan, and for one
    /// action of no hours it is the divisor of the price of that action
    /// under the empty plan (law 210). Where every move of every action
    /// raises, a shorter duration never lowers it (law 211).
    ///
    /// The cost is in the order of the number of worlds, which is the
    /// product, over the actions of the sequence, of the number of distinct
    /// likelihoods of their moves plus one.
    #[must_use]
    pub fn sequence_value(&self, sequence: &[(Key, u32)]) -> Option<f64> {
        let plan = in_sequence(sequence);
        let done: Vec<Key> = plan.keys().cloned().collect();
        self.expected(&plan, &done)
    }
}
