//! Where an objective needs todos that nobody wrote down (SPEC §7.6, the
//! gaps of a plan, laws 202 to 206).
//!
//! A price ranks the todos that exist. This reading ranks the situations.
//! For each situation of an objective, the PULL is how much the value of the
//! plan rises when the level of the situation rises by a fixed step, and the
//! COVER is the share of that step that the open todos explain. A situation
//! with a high pull and a low cover is a gap.

use prodrome_data::instant::FplError;

use crate::batch::Base;
use crate::goal::Situation;
use crate::plan::{Key, Levels, Objective, Plan};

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
    /// The share of the step that the open todos explain, in `[0, 1]`.
    pub cover: f64,
}

impl Objective<'_> {
    /// The pull and the cover of each situation of `self.situations` under
    /// `plan`, in the order of the keys, with the rise `step`.
    ///
    /// Let `L` be the level of the situation `s` now under `plan`, and
    /// `to = min(1, L + step)`. The rise multiplies the level of `s` by
    /// `to / L` at every instant from now on, and the level stays at most 1.
    /// The floor of a goal stands under both levels. The pull of `s` is the
    /// value of `plan` with the rise divided by the value of `plan`. It is 1
    /// where the two values are equal, and where either is not counted. So it
    /// is +∞ where the value of `plan` is 0 and the rise gives a value above
    /// 0.
    ///
    /// The cover of a goal is `(R − L) / step`, at most 1, where `R` is the
    /// level with every open todo done. The cover of a todo that no cost names
    /// is `(1 − L) / step`, at most 1, because to do the todo takes it to 1.
    ///
    /// Where the level of `s` now is not counted, the pull is 1 and the cover
    /// is 0. The reading reads the levels and the value of `plan` once, as
    /// [`Objective::prices_of`] does, and then one value for each situation.
    #[must_use]
    pub fn gaps(&self, plan: &Plan, step: Step) -> Vec<Gap> {
        let (base, value) = self.batch(plan);
        self.situations
            .iter()
            .map(|(situation, state)| {
                let (pull, cover) =
                    self.account_by(plan, situation, self.now)
                        .map_or((1.0, 0.0), |account| {
                            let level = account.level();
                            let full = match state {
                                Situation::Settled | Situation::Todo(_) => 1.0,
                                Situation::Goal(_) => account.full,
                            };
                            (
                                self.pull(&base, value, situation, level, step),
                                ((full - level) / step.get()).clamp(0.0, 1.0),
                            )
                        });
                Gap {
                    situation: situation.clone(),
                    pull,
                    cover,
                }
            })
            .collect()
    }

    /// The pull of `situation`, whose level now is `level`, where the plan of
    /// `base` has the value `value`.
    fn pull(
        &self,
        base: &Base,
        value: Option<f64>,
        situation: &Key,
        level: f64,
        step: Step,
    ) -> f64 {
        let raised = self.value_by(&Levels::Raised {
            base,
            situation,
            from: level,
            to: (level + step.get()).min(1.0),
        });
        match (raised, value) {
            (Some(raised), Some(value)) if raised != value => raised / value,
            _ => 1.0,
        }
    }
}
