//! Where an objective needs actions that nobody wrote down (SPEC §7.6, the
//! gaps of a plan, laws 202 to 206).
//!
//! A price ranks the actions that exist. This reading ranks the situations.
//! For each situation of an objective, the PULL is how much the value of the
//! plan rises when the level of the situation rises by a fixed step, and the
//! COVER is the share of that step that the gains of the actions already
//! claim. A situation with a high pull and a low cover is a gap.

use prodrome_data::instant::FplError;
use prodrome_data::moves::Bound;

use crate::plan::{Key, Levels, Objective, Plan};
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
    /// `to = min(1, L + step)`. The raised plan holds `s` at or above `to`
    /// at every instant from now on, as a gain to `to` that is done now and
    /// holds. The pull of `s` is the value of the raised plan divided by the
    /// value of `plan`. It is 1 where the two values are equal, and where
    /// either is not counted. So it is +∞ where the value of `plan` is 0 and
    /// the rise gives a value above 0.
    ///
    /// The cover of `s` is the expected lift of `s` above `L` under the
    /// gains of the actions that move `s` and can still be done now, capped
    /// at `step` and divided by `step`. Each gain holds with its likelihood,
    /// independently, and the gains that hold compose by the most, as the
    /// level of the plan composes them. A cost is no cover.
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
                let raised = self.value_by(
                    &Levels::Raised {
                        base: &base,
                        situation,
                        to,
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
                    cover: self.cover(situation, level, step),
                }
            })
            .collect()
    }

    /// The cover of `situation` at the level `level` now, with the rise
    /// `step`.
    ///
    /// With the gains to the levels `d_1 ≥ d_2 ≥ …` and the likelihoods
    /// `p_i`, the greatest gain that holds is `d_i` with the chance
    /// `p_i · (1 − p_1) · … · (1 − p_{i−1})`, and it lifts the situation by
    /// `d_i − level`, at least 0 and at most `step`.
    fn cover(&self, situation: &Key, level: f64, step: Step) -> f64 {
        let mut gains: Vec<(f64, f64)> = self
            .actions
            .moving(situation)
            .filter(|(_, action, _)| action.done_by(self.now, Some(0), self.now))
            .filter_map(|(_, _, done)| match done.bound {
                Bound::AtLeast { level: to } => Some((to.get(), done.likelihood.get())),
                Bound::AtMost { .. } => None,
            })
            .collect();
        gains.sort_by(|(a, _), (b, _)| b.total_cmp(a));
        let (lift, _) = gains
            .iter()
            .fold((0.0, 1.0), |(lift, none_above), (to, likelihood)| {
                let gain = (to - level).clamp(0.0, step.get());
                (
                    lift + none_above * likelihood * gain,
                    none_above * (1.0 - likelihood),
                )
            });
        // The chances sum to at most 1, and a rounding can pass 1 by an ulp.
        (lift / step.get()).min(1.0)
    }
}
