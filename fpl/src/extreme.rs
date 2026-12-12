//! The least and the greatest of two readings, where `∅` is the identity of
//! both (SPEC §7, `Least`, and §7.6, the level of a situation).

/// The lesser of `a` and `b` where both are numbers, and the one that is a
/// number where only one is, and `∅` where neither is.
pub(crate) fn lesser(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

/// The greater of `a` and `b` where both are numbers, and the one that is a
/// number where only one is, and `∅` where neither is.
pub(crate) fn greater(a: Option<f64>, b: Option<f64>) -> Option<f64> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.max(b)),
        (a, b) => a.or(b),
    }
}
