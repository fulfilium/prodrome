//! The value of a plan over a tree of todos, and the price of each todo by
//! it (`docs/design-plan-value.md`).
//!
//! A tree is an [`Expanded`] term. Each reference of the tree names a todo.
//! A plan holds a day for each todo that is done in the plan. The value of
//! a plan is a weighted power mean of the readings of the tree at seven instants: now,
//! and 1, 2, 4, 8, 16 and 32 days after now.
//!
//! The module evaluates each layer of the tree with the evaluator of SPEC
//! §7, and reads each todo by the rule of [`Objective`].

use std::collections::BTreeMap;
use std::convert::Infallible;

use prodrome_term::term::{Expanded, ExpandedF};

pub use crate::course::{due, progress, Answer, Course, Todo};
use crate::fpl::{advance, eval_layer, weighted_power_mean, Delta, Env, Instant};
pub use crate::translate::translate;

/// The days after now at which a plan reads the tree.
pub const HORIZON: [u32; 7] = [0, 1, 2, 4, 8, 16, 32];

/// The exponent of the mean over the days of [`HORIZON`] that the design
/// note gives as the default.
pub const PLAN_EXPONENT: f64 = 0.5;

/// A todo as a reference of the tree names it: the store that a `RefIn`
/// names, or `None` for a `Ref`, and the entity.
pub type Key = (Option<String>, String);

/// The state of each todo that the tree can name.
pub type Todos = BTreeMap<Key, Todo>;

/// The todos that are done in a plan, each with the number of days after
/// now at which it is done.
pub type Plan = BTreeMap<Key, u32>;

/// The weight of the reading `day` days after now: `0.1^(day/32)`, which is
/// `discount^day` for the discount `0.1^(1/32)` of one day. Day 32 weighs
/// 0.1.
fn weight(day: u32) -> f64 {
    0.1f64.powf(f64::from(day) / 32.0)
}

/// The instant `day` days after `now`.
fn after(now: Instant, day: u32) -> Instant {
    advance(now, Delta::days(i64::from(day)))
}

/// The state against which a program values a plan: the tree, the todos
/// that its references name, the environment of the tree and of each
/// course, the instant now, and the exponent of the mean over the days.
///
/// A reference to a todo that is done reads 1 at every instant. A
/// reference reads `∅`, which is "not counted", where it names no todo of
/// `todos`, and a call that did not expand reads `∅`.
///
/// Otherwise the reference reads 1 at each instant from the instant at
/// which the todo is done in the plan, if the course answers ongoing at
/// that instant. At each other instant it reads the reading of the
/// course's answer. So a todo whose course answers missed now reads the
/// missed reading of its course at every instant.
#[derive(Debug, Clone, Copy)]
pub struct Objective<'a> {
    pub tree: &'a Expanded,
    pub todos: &'a Todos,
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
            let reading = self.read(self.tree, after(self.now, day), plan)?;
            Some((weight(day), reading))
        });
        weighted_power_mean(readings, self.exponent)
    }

    /// The price of `todo` under `plan`: the value with every other todo of
    /// `self.todos` done now and `todo` as it is in `plan`, divided by the
    /// value with every todo done now. A low price means that the todo is
    /// urgent.
    ///
    /// The price is 1 where the value with every todo done is not counted
    /// or is 0, and where the value without `todo` done is not counted.
    /// Where doing a todo never lowers the value, the price lies in
    /// `[0, 1]` and is at least the value of `plan` (laws 149 and 150).
    /// Its negative logarithm is the unbounded form of the price.
    #[must_use]
    pub fn price(&self, plan: &Plan, todo: &Key) -> f64 {
        self.price_of(plan, std::slice::from_ref(todo))
    }

    /// The price of the todos `left` together: the value with every todo of
    /// `self.todos` done now, except that each of `left` is as it is in
    /// `plan`, divided by the value with every todo done. The price of one
    /// todo is the price of the slice of that todo. A program prices a group
    /// by the todos under it, and a todo that no part of the tree names has
    /// the price 1, as it changes no value.
    #[must_use]
    pub fn price_of(&self, plan: &Plan, left: &[Key]) -> f64 {
        let mut done: Plan = self.todos.keys().map(|key| (key.clone(), 0)).collect();
        let full = self.value(&done);
        for todo in left {
            match plan.get(todo) {
                Some(day) => done.insert(todo.clone(), *day),
                None => done.remove(todo),
            };
        }
        match (self.value(&done), full) {
            (Some(left), Some(full)) if full > 0.0 => left / full,
            _ => 1.0,
        }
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
                let key = (store.clone(), entity.clone());
                let todo = self.todos.get(&key)?;
                self.todo(todo, plan.get(&key).copied(), at)
            }
            ExpandedF::Unexpanded(_) => None,
        }
    }

    /// The reading at `at` of `todo`, which is done in the plan `day` days
    /// after now, or is not done in it.
    fn todo(&self, todo: &Todo, day: Option<u32>, at: Instant) -> Option<f64> {
        let course = match todo {
            Todo::Done => return Some(1.0),
            Todo::Live(course) => course,
        };
        let done = day.map(|day| after(self.now, day)).filter(|done| {
            *done <= at && matches!(course.answer(*done, self.env), Answer::Ongoing(_))
        });
        match done {
            Some(_) => Some(1.0),
            None => course.answer(at, self.env).reading(),
        }
    }
}
