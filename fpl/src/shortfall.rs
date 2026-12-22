//! The factor by which a link of a situation multiplies its shortfall
//! (SPEC §7.6, the link reading).
//!
//! A link `x → g` holds `D`, the level of the situation `g` with the action
//! `x` fully done. The fulfillment `f` of `x` is a number in `[0, 1]`. When the
//! link was stated, the level of `g` was `B`, and `x` had the fulfillment
//! `φ < 1`. A shortfall is `1 − level`. The link multiplies the shortfall of `g`
//! by the factor
//!
//! ```text
//! factor(f) = (1 − δ f) / (1 − δ φ)       δ = (D − B) / ((1 − B) − φ (1 − D))
//! ```
//!
//! A link with `D ≥ B` has `δ` in `[0, 1)`. The factor is 1 at `f = φ`, so the
//! level is `B` there. It is `(1 − D) / (1 − B)` at `f = 1`, so the level of a
//! lone link is `D` there. The level of a lone link is a line in `f`, cut at 0.

/// One link of a situation, against the level at its statement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    delta: f64,
    phi: f64,
}

impl Link {
    /// The link to the level `d` of a situation that had the level `b` when the
    /// link was stated, while its action had the fulfillment `phi`. It is `None`
    /// where the link has no effect: `phi` is 1, so the level `b` already counts
    /// the action, or `d` is not above `b`, so the action adds nothing to it.
    #[must_use]
    pub fn new(b: f64, d: f64, phi: f64) -> Option<Link> {
        // For `d > b` and `phi < 1`, the divisor is at least `(1 − b)(1 − phi)`,
        // which is above 0 because `b < d ≤ 1`.
        (phi < 1.0 && d > b).then(|| Link {
            delta: (d - b) / ((1.0 - b) - phi * (1.0 - d)),
            phi,
        })
    }

    /// The factor of the shortfall where the action has the fulfillment `f`.
    #[must_use]
    pub fn factor(self, f: f64) -> f64 {
        (1.0 - self.delta * f) / (1.0 - self.delta * self.phi)
    }
}

/// The level of a situation at the level `b` after its shortfall is multiplied
/// by `factor`, cut at 0:
/// `max(0, 1 − (1 − b) · factor)`.
#[must_use]
pub fn level(b: f64, factor: f64) -> f64 {
    (1.0 - (1.0 - b) * factor).max(0.0)
}
