//! The share of a shortfall that a link closes (SPEC §7.6, the level of a
//! goal).
//!
//! A shortfall is `1 − level`. A link holds the share `c` of the shortfall of
//! a situation that its action closes. The fulfillment `f` of the action is a
//! number in `[0, 1]`, and `φ` is the fulfillment that the latest judgment of
//! the situation counts already. The link multiplies the shortfall by
//!
//! ```text
//! factor(c, φ, f) = (1 − c f) / (1 − c φ)
//! ```
//!
//! The factor is 1 at `f = φ`, so a judgment is the level at its instant. For
//! an action that is done once `φ` is 0, and the factor is `1 − c` once the
//! action is done.

/// The factor by which a link of the share `share` multiplies the shortfall,
/// where its action has the fulfillment `f`, and `phi` at the judgment. Where
/// `share · phi` is 1 the judgment counts the whole shortfall as closed, and
/// the factor is 1.
#[must_use]
pub fn factor(share: f64, phi: f64, f: f64) -> f64 {
    let left = 1.0 - share * phi;
    if left > 0.0 {
        (1.0 - share * f) / left
    } else {
        1.0
    }
}

/// The share `c` of a link that takes a situation from the shortfall `from`
/// to the shortfall `to`, below it, when its action goes to the fulfillment 1:
/// `from · factor(c, φ, 1) = to`. It is `None` where `phi` is 1, because the
/// judgment then counts the action as done.
#[must_use]
pub fn share(from: f64, to: f64, phi: f64) -> Option<f64> {
    // For `to < from` and `phi < 1` the divisor is above `from · (1 − phi)`,
    // which is above 0.
    (phi < 1.0).then(|| (from - to) / (from - phi * to))
}

/// The level of a situation at the level `b` after its shortfall is multiplied
/// by `factor`, cut at 0:
/// `max(0, 1 − (1 − b) · factor)`. The number does not fall where `b` rises or
/// `factor` falls. A factor that is at most 1 gives at least `b`, and any
/// other gives at most `b`, also where the arithmetic rounds.
#[must_use]
pub fn level(b: f64, factor: f64) -> f64 {
    let level = 1.0 - (1.0 - b) * factor;
    if factor <= 1.0 {
        level.max(b)
    } else {
        level.min(b).max(0.0)
    }
}
