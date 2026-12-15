//! The terms of FPL as data (SPEC §7): a term, its smart constructors, its
//! canonical print and its parse, and the environment that a term reads.
//! This crate evaluates nothing; `prodrome-fpl` holds the evaluator.
//!
//! - Build: the `mk_*` functions of [`fpl`] check the bounds of SPEC §7.
//! - Stages: a store holds a [`term::Term`], whose layer
//!   [`term::TermF`] is a layer of the kernel, [`term::KernelF`], or a
//!   reference. `prodrome-fpl` links a term into a [`term::Closed`], a term
//!   over the kernel alone.
//! - Print and parse: [`fpl::print_term`] and [`fpl::parse_term`]. A term is
//!   a [`literal::codec::Literal`](prodrome_data::literal::codec::Literal),
//!   so a stored type can hold one in a field.
//!
//! - Define: [`definitions`] is the schema of the events that give a body
//!   a name, `Defined(name, at, actor, body, note)`.
//!
//! `prodrome-core` re-exports [`term`], [`schedule`] and [`definitions`] at
//! the same paths, and each item of [`fpl`] at `prodrome::fpl`.

pub mod definitions;
pub mod fpl;
pub mod schedule;
pub mod term;
pub mod word;

// The property tests' case counts, one rule with the core's tests.
#[cfg(test)]
#[path = "../../core/tests/common/cases.rs"]
mod cases;

/// The Rust example of `docs/kernel.md`, which `cargo test` runs as a
/// documentation test, so that the page cannot drift from the API. The item
/// exists only when rustdoc collects the tests.
#[cfg(doctest)]
#[doc = include_str!("../../docs/kernel.md")]
struct KernelPage;
