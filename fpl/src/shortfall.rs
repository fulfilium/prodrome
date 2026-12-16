//! The level that the actions of a situation give it, as a product of
//! shortfalls (SPEC §7.6, the link reading).
//!
//! A link `x → g` holds `D`, the level of the situation `g` with the action
//! `x` fully done. The fulfillment `f` of `x` is a number in `[0, 1]`. The
//! situation `g` was judged at the level `B` when `x` had the fulfillment
//! `φ < 1`. A shortfall is `1 − level`. Over the links of one judgment, the
//! shortfall of `g` is the shortfall `1 − B` times one factor for each link:
//!
//! ```text
//! factor(f) = (1 − δ f) / (1 − δ φ)       δ = (D − B) / ((1 − B) − φ (1 − D))
//! ```
//!
//! A link with `D ≥ B` has `δ` in `[0, 1)`. The factor is 1 at `f = φ`, so the
//! level is `B` there. It is `(1 − D) / (1 − B)` at `f = 1`, so the level of a
//! lone link is `D` there. The level of a lone link is a line in `f`, cut at 0.

/// One link of a situation, at the judgment that anchors it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    delta: f64,
    phi: f64,
}

impl Link {
    /// The link to the level `d` of a situation that was judged at the level
    /// `b` while its action had the fulfillment `phi`. It is `None` where the
    /// link has no effect: `phi` is 1, so the judgment gives no anchor, or `d`
    /// is not above `b`, so the action adds nothing to the judged level.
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
    fn factor(self, f: f64) -> f64 {
        (1.0 - self.delta * f) / (1.0 - self.delta * self.phi)
    }
}

/// The level of a situation that was judged at the level `b`, with each of
/// `links` at its fulfillment, cut at 0:
/// `max(0, 1 − (1 − b) · ∏ factor)`. Without a link it is `b`.
#[must_use]
pub fn level(b: f64, links: impl IntoIterator<Item = (Link, f64)>) -> f64 {
    let shortfall = links
        .into_iter()
        .fold(1.0 - b, |shortfall, (link, f)| shortfall * link.factor(f));
    (1.0 - shortfall).max(0.0)
}
