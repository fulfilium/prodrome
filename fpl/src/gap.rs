//! Where an objective needs actions that nobody wrote down (SPEC §7.6, the
//! gaps of a plan, laws 202 to 206).
//!
//! A price ranks the actions that exist. This reading ranks the situations.
//! For each situation of an objective, the PULL is how much the value of the
//! plan rises when the level of the situation rises by a fixed step, and the
//! COVER is the share of that step that the gains of the actions already
//! claim. A situation with a high pull and a low cover is a gap.

use prodrome_data::instant::FplError;

use crate::plan::{Key, Levels, Objective, Plan};
use crate::pull::Pulls;
use crate::world::World;

/// The rise of a level that a pull reads: a number in `(0, 1]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step(f64);

impl Step {
    /// The step that the design note gives as the default: 0.2.
    pub const DEFAULT: Step = Step(0.2);

    /// The step `value`.
    ///
    /// # Errors
    ///
    /// Refuses a `value` that is not in `(0, 1]`, and NaN.
    pub fn new(value: f64) -> Result<Step, FplError> {
        if value > 0.0 && value <= 1.0 {
            Ok(Step(value))
        } else {
            Err(FplError(format!("a step must be in (0, 1], got {value}")))
        }
    }

    /// The number of the step.
    #[must_use]
    pub fn get(self) -> f64 {
        self.0
    }
}

impl Default for Step {
    fn default() -> Step {
        Step::DEFAULT
    }
}

/// The pull and the cover of one situation of an objective under a plan.
#[derive(Debug, Clone, PartialEq)]
pub struct Gap {
    /// The situation.
    pub situation: Key,
    /// The value of the plan with the situation raised by the step, divided
    /// by the value of the plan. It is 1 where the rise changes nothing.
    pub pull: f64,
    /// The share of the step that the gains of the actions claim, in
    /// `[0, 1]`.
    pub cover: f64,
}

impl Objective<'_> {
    /// The pull and the cover of each situation of `self.situations` under
    /// `plan`, in the order of the keys, with the rise `step`.
    ///
    /// Let `L` be the level of the situation `s` now under `plan`, and
    /// `to = min(1, L + step)`. The rise of `s` takes the level from `L` to
    /// `to` as new work does: it multiplies the shortfall of `s` by
    /// `(1 − to) / (1 − L)` at every instant from now on, or by 0 where `to`
    /// is 1. The pull of `s` is the value of `plan` with the rise divided by
    /// the value of `plan`. It is 1 where the two values are equal, and where
    /// either is not counted. So it is +∞ where the value of `plan` is 0 and
    /// the rise gives a value above 0.
    ///
    /// The cover of `s` is the expected lift of `s` above `L` under the
    /// gains of the actions that move `s`, each done now, capped at `step` and
    /// divided by `step`. Each gain holds with its likelihood, independently,
    /// and the gains that hold compose as the level of the plan composes
    /// them, under its ceiling. A cost is no cover.
    ///
    /// Where the level of `s` now is not counted, the pull is 1 and the cover
    /// is 0. The reading reads the levels and the value of `plan` once, as
    /// [`Objective::prices_of`] does, and then one value for each situation.
    #[must_use]
    pub fn gaps(&self, plan: &Plan, step: Step) -> Vec<Gap> {
        let (base, value) = self.batch(plan);
        let world = World::default();
        self.situations
            .keys()
            .map(|situation| {
                let Some(level) = base.level(&[], situation, self.now, &world) else {
                    return Gap {
                        situation: situation.clone(),
                        pull: 1.0,
                        cover: 0.0,
                    };
                };
                let to = (level + step.get()).min(1.0);
                let rise = if to < 1.0 {
                    (to - level) / (1.0 - level)
                } else {
                    1.0
                };
                let raised = self.value_by(
                    &Levels::Raised {
                        base: &base,
                        situation,
                        rise,
                    },
                    &world,
                );
                let pull = match (raised, value) {
                    (Some(raised), Some(value)) if raised != value => raised / value,
                    _ => 1.0,
                };
                Gap {
                    situation: situation.clone(),
                    pull,
                    cover: self.cover(plan, situation, level, step),
                }
            })
            .collect()
    }

    /// The cover of `situation` at the level `level` now, with the rise
    /// `step`: the level where each gain has its expected factor, less
    /// `level`.
    ///
    /// The gains hold independently, so the expected product of their factors
    /// is the product of the expected factors.
    fn cover(&self, plan: &Plan, situation: &Key, level: f64, step: Step) -> f64 {
        let reading = self
            .situations
            .get(situation)
            .and_then(|course| self.course_reading(course, situation, self.now));
        let risen = self
            .actions
            .moving(situation)
            .map(|mover| {
                let (key, _, done) = mover;
                let pulls = |day| self.pulls(mover, situation, day, self.now, reading);
                let (idle, now) = (pulls(plan.get(key).copied()), pulls(Some(0)));
                let factor = match (idle.factor, now.factor) {
                    (None, None) => None,
                    (from, to) => {
                        let from = from.unwrap_or(1.0);
                        let share = done.likelihood.get();
                        Some(from + share * (to.unwrap_or(1.0) - from))
                    }
                };
                Pulls { factor, ..idle }
            })
            .fold(Pulls::default(), Pulls::and)
            .level(reading);
        let lift = risen.map_or(0.0, |risen| risen - level);
        (lift / step.get()).clamp(0.0, 1.0)
    }
}
