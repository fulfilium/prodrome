//! The evaluator of FPL (SPEC §7) on the terms of `prodrome-term`.
//!
//! - Link: [`fpl::link`] binds each reference of a todo's function and
//!   returns a [`fpl::Linked`], a schedule of standings: a closed term, a
//!   loop, or nodes that the set of stores does not hold.
//! - Evaluate: [`fpl::fulfillment`] reads a [`fpl::Closed`] term at an
//!   instant against an [`fpl::Env`].
//! - Observe: [`observe::next_change`] gives the first instant at which an
//!   [`observe::Observation`] of the value changes, and
//!   [`observe::next_change_before`] stops the search at a horizon.
//! - Plan: [`plan::Objective`] values a plan over a tree whose references
//!   name situations, and prices each action by it. It also values a
//!   sequence of actions with their durations.
//!
//! [`fpl`] re-exports each item of `prodrome_term::fpl`, so a program that
//! uses this crate names a constructor and the evaluator at one path.
//! `prodrome-core` re-exports each module of this crate at the same path.

mod action;
mod batch;
pub mod breaks;
pub mod chain;
mod course;
mod extreme;
pub mod fpl;
mod gap;
mod lack;
mod link;
mod mean;
mod node;
pub mod observe;
pub mod plan;
mod pull;
mod sequence;
mod snapshot;
mod stores;
mod translate;
mod unknown;
mod walk;
mod world;

/// The standing of a todo at an instant, as `docs/design-loops-heal.md`
/// defines it. The feature `oracle` makes it public for the core's tests,
/// which judge the readings against it.
#[cfg(feature = "oracle")]
pub mod standing;
