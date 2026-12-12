//! The value of a plan over a tree of situations, and the price of each
//! action by it (`docs/design-plan-value.md`, section 12).
//!
//! A tree is an [`Expanded`] term. Each reference of the tree names a
//! situation, and each situation has a [`Course`]. An action moves
//! situations. A plan holds a day for each action that is done in the plan.
//! The value of a plan is a weighted power mean of the readings of the tree
//! at seven instants: now, and 1, 2, 4, 8, 16 and 32 days after now.
//!
//! The module evaluates each layer of the tree with the evaluator of SPEC
//! §7, and reads each situation by the rule of [`Objective::level`]. A tree
//! of todos is the case where each todo is a situation and an action that
//! moves itself ([`leaves`]).

use std::collections::BTreeMap;
use std::convert::Infallible;

use prodrome_data::instant::FplError;
use prodrome_term::term::{Expanded, ExpandedF};

pub use crate::action::{Action, Actions};
pub use crate::course::{due, progress, Answer, Course, Leaf};
use crate::extreme::{greater, lesser};
use crate::fpl::{advance, eval_layer, weighted_power_mean, Delta, Env, Instant};
pub use crate::translate::translate;
pub use prodrome_data::level::{Level, Outcome};

/// The days after now at which a plan reads the tree.
pub const HORIZON: [u32; 7] = [0, 1, 2, 4, 8, 16, 32];

/// The exponent of the mean over the days of [`HORIZON`] that the design
/// note gives as the default.
pub const PLAN_EXPONENT: f64 = 0.5;

/// A situation or an action as a reference of the tree names it: the store
/// that a `RefIn` names, or `None` for a `Ref`, and the entity.
pub type Key = (Option<String>, String);

/// The course of each situation that the tree can name.
pub type Situations = BTreeMap<Key, Course>;

/// The actions that are done in a plan, each with the number of days after
/// now at which it is done.
pub type Plan = BTreeMap<Key, u32>;

/// The plan that a price takes as its base.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Against {
    /// Every action is done now, except the actions that are priced: they
    /// are as they are in the plan.
    EveryOtherDone,
    /// The plan as it is. Two actions that raise the same situation then
    /// each have the gain of doing it next.
    ThePlan,
}

/// The situations and the actions of a tree of todos: each todo is a
/// situation, and each todo that is not done is also an action that moves
/// itself.
///
/// A todo that is done has the course `Open(Flat(1))`. A live todo has its
/// own course, and its action gives it the level 1 when done. Where the
/// course is `Missable`, the action has the deadline of the course and the
/// missed level 1, so the course alone holds the missed reading. An action
/// that is done after its deadline is not done, as a done day counts only
/// where the course answers ongoing. So each reading, and the value and the
/// price against [`Against::EveryOtherDone`], are what a todo has when the
/// objective reads the course of the todo directly (law 160), where each
/// missable course reads a number at its deadline.
///
/// # Errors
///
/// A term that a smart constructor refuses. The terms are built from the
/// constant 1, so no input gives one.
pub fn leaves(
    todos: impl IntoIterator<Item = (Key, Leaf)>,
) -> Result<(Situations, Actions), FplError> {
    let mut situations = Situations::new();
    let mut actions = Vec::new();
    for (key, leaf) in todos {
        match leaf {
            Leaf::Done => {
                situations.insert(key, progress(1.0)?);
            }
            Leaf::Live(course) => {
                let action = match &course {
                    Course::Open(_) => Action::Open(BTreeMap::from([(key.clone(), Level::ONE)])),
                    Course::Missable { deadline, .. } => Action::Due {
                        deadline: *deadline,
                        moves: BTreeMap::from([(
                            key.clone(),
                            Outcome::new(Level::ONE, Level::ONE)?,
                        )]),
                    },
                };
                actions.push((key.clone(), action));
                situations.insert(key, course);
            }
        }
    }
    Ok((situations, actions.into_iter().collect()))
}

/// The weight of the reading `day` days after now: `0.1^(day/32)`, which is
/// `discount^day` for the discount `0.1^(1/32)` of one day. Day 32 weighs
/// 0.1.
fn weight(day: u32) -> f64 {
    0.1f64.powf(f64::from(day) / 32.0)
}

/// The instant `day` days after `now`.
pub(crate) fn after(now: Instant, day: u32) -> Instant {
    advance(now, Delta::days(i64::from(day)))
}

/// The state against which a program values a plan: the tree, the
/// situations that its references name, the actions that move them, the
/// environment of the tree and of each course, the instant now, and the
/// exponent of the mean over the days.
///
/// A reference reads `∅`, which is "not counted", where it names no
/// situation of `situations`, and a call that did not expand reads `∅`.
/// Otherwise it reads the level of the situation ([`Objective::level`]).
#[derive(Debug, Clone, Copy)]
pub struct Objective<'a> {
    pub tree: &'a Expanded,
    pub situations: &'a Situations,
    pub actions: &'a Actions,
    pub env: &'a Env,
    pub now: Instant,
    pub exponent: f64,
}

impl Objective<'_> {
    /// The value of `plan`: the weighted power mean, with exponent
    /// `self.exponent`, of the readings of the tree at the days of
    /// [`HORIZON`], each with the weight `0.1^(day/32)`. A day at which the
    /// tree reads `∅` is not counted, and the value is `None` where no day
    /// is counted.
    #[must_use]
    pub fn value(&self, plan: &Plan) -> Option<f64> {
        let readings = HORIZON.iter().filter_map(|&day| {
            let reading = self.reading(plan, after(self.now, day))?;
            Some((weight(day), reading))
        });
        weighted_power_mean(readings, self.exponent)
    }

    /// The price of `action` under `plan` against `against`. A low price
    /// means that the action is urgent. See [`Objective::price_of`].
    #[must_use]
    pub fn price(&self, plan: &Plan, action: &Key, against: Against) -> f64 {
        self.price_of(plan, std::slice::from_ref(action), against)
    }

    /// The price of the actions `left` together, as a quotient of two values.
    ///
    /// Against [`Against::EveryOtherDone`], the dividend is the value with
    /// every action of `self.actions` done now, except that each of `left`
    /// is as it is in `plan`, and the divisor is the value with every action
    /// done. Against [`Against::ThePlan`], the dividend is the value of
    /// `plan`, and the divisor is the value of `plan` with each of `left`
    /// done now.
    ///
    /// The price is 1 where the divisor is not counted or is 0, and where
    /// the dividend is not counted. A program prices a group by the actions
    /// under it. A key of `left` that names no action of `self.actions`
    /// changes no value, and an action that moves no situation that the
    /// tree names has the price 1.
    ///
    /// Where doing an action never lowers the value, the price lies in
    /// `[0, 1]` and is at least the value of `plan` (laws 149, 150 and 165).
    /// Its negative logarithm is the unbounded form of the price.
    #[must_use]
    pub fn price_of(&self, plan: &Plan, left: &[Key], against: Against) -> f64 {
        let (dividend, divisor) = match against {
            Against::EveryOtherDone => {
                let mut done: Plan = self.actions.keys().map(|key| (key.clone(), 0)).collect();
                let divisor = self.value(&done);
                for action in left {
                    match plan.get(action) {
                        Some(day) => done.insert(action.clone(), *day),
                        None => done.remove(action),
                    };
                }
                (self.value(&done), divisor)
            }
            Against::ThePlan => {
                let mut done = plan.clone();
                for action in left {
                    done.insert(action.clone(), 0);
                }
                (self.value(plan), self.value(&done))
            }
        };
        match (dividend, divisor) {
            (Some(dividend), Some(divisor)) if divisor > 0.0 => dividend / divisor,
            _ => 1.0,
        }
    }

    /// The level of `situation` at `at` under `plan`, `∅` (`None`) where the
    /// situation is not one of `self.situations`.
    ///
    /// The floor is the greatest done level of the actions that move the
    /// situation and are done by `at` in the plan. The ceiling is the least
    /// missed level of the actions that move the situation, whose deadline
    /// is before `at`, and that are not done by their deadline. The level is
    /// the greater of the floor and the lesser of the reading of the course
    /// and the ceiling. An action that has a deadline is done by `at` only
    /// if its day is at or before the deadline.
    #[must_use]
    pub fn level(&self, plan: &Plan, situation: &Key, at: Instant) -> Option<f64> {
        let course = self.situations.get(situation)?;
        let (mut floor, mut ceiling) = (None, None);
        for (key, action) in self.actions.moving(situation) {
            let day = plan.get(key).copied();
            if let Some(level) = action.done_level(situation) {
                if action.done_by(self.now, day, at) {
                    floor = greater(floor, Some(level.get()));
                }
            }
            if let Some((deadline, level)) = action.missed_level(situation) {
                if deadline < at && !action.done_by(self.now, day, deadline) {
                    ceiling = lesser(ceiling, Some(level.get()));
                }
            }
        }
        greater(
            floor,
            lesser(course.answer(at, self.env).reading(), ceiling),
        )
    }

    /// The reading of the tree at `at` under `plan`: `∅` (`None`) where the
    /// tree is not counted at `at`.
    #[must_use]
    pub fn reading(&self, plan: &Plan, at: Instant) -> Option<f64> {
        self.read(self.tree, at, plan)
    }

    /// The reading of `tree` at `at` under `plan`.
    fn read(&self, tree: &Expanded, at: Instant, plan: &Plan) -> Option<f64> {
        match tree.out() {
            ExpandedF::Kernel(layer) => {
                let read = &mut |child: &Expanded, at: Instant| {
                    Ok::<_, Infallible>(self.read(child, at, plan))
                };
                match eval_layer(layer, at, self.env, read) {
                    Ok(reading) => reading,
                    Err(never) => match never {},
                }
            }
            ExpandedF::Ref { store, entity } => {
                self.level(plan, &(store.clone(), entity.clone()), at)
            }
            ExpandedF::Unexpanded(_) => None,
        }
    }
}
