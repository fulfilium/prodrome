//! The evaluator of FPL (SPEC §7) on the terms of `prodrome-term`.
//!
//! - Evaluate: [`fpl::link`] binds each `Ref` of a term and returns a
//!   [`fpl::Closed`] term, and [`fpl::fulfillment`] reads it at an instant
//!   against an [`fpl::Env`].
//! - Observe: [`observe::next_change`] gives the first instant at which an
//!   [`observe::Observation`] of the value changes.
//!
//! [`fpl`] re-exports each item of `prodrome_term::fpl`, so a program that
//! uses this crate names a constructor and the evaluator at one path.
//! `prodrome-core` re-exports each module of this crate at the same path.

pub mod breaks;
pub mod chain;
pub mod fpl;
pub mod observe;

/// The standing of a todo at an instant, as `docs/design-loops-heal.md`
/// defines it. The feature `oracle` makes it public for the core's tests,
/// which judge the readings against it.
#[cfg(feature = "oracle")]
pub mod standing;
/// The standing of a todo at an instant, as `docs/design-loops-heal.md`
/// defines it. No function of the crate calls it without the feature
/// `oracle`, which the core's tests turn on.
#[cfg(not(feature = "oracle"))]
#[allow(dead_code)]
mod standing;
