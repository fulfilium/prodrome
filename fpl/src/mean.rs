//! The weighted power mean: the one mean of the evaluator. `Conj` and
//! `Within` take it with equal weights, through [`power_mean`], and the
//! value of a plan takes it over the days of its horizon
//! (`docs/design-plan-value.md`).
//!
//! [`power_mean`]: crate::fpl::power_mean

/// The power mean of `members`, each a weight and a value, with exponent
/// `p`: `(Σ wᵢ·xᵢᵖ / Σ wᵢ)^(1/p)`, and the weighted geometric mean
/// `exp(Σ wᵢ·ln xᵢ / Σ wᵢ)` at `p = 0`. It returns `None` where the weights
/// do not sum to more than 0, as for no member.
///
/// The function adds the members in their order. With every weight 1, each
/// product `1·xᵢᵖ` is exact and the sum of the weights is the number of
/// members, so the result is bit for bit the unweighted mean of the
/// reference.
///
/// A member of value 0 makes the mean 0 where `p ≤ 0`: its power is
/// infinite, or its logarithm is minus infinity.
pub fn weighted_power_mean(members: impl IntoIterator<Item = (f64, f64)>, p: f64) -> Option<f64> {
    let mut sum = 0.0;
    let mut total = 0.0;
    for (weight, value) in members {
        sum += weight * if p == 0.0 { value.ln() } else { value.powf(p) };
        total += weight;
    }
    (total > 0.0).then(|| {
        let mean = sum / total;
        if p == 0.0 {
            mean.exp()
        } else {
            mean.powf(1.0 / p)
        }
    })
}
