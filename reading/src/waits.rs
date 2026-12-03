//! What a function waits on: the references in force of a term at an
//! instant, read through a set of stores (SPEC §7.2).
//!
//! The references in force of a term at `t` are the nodes that the walk of
//! the term at `t` steps to first ([`fpl::steps`]): the references of the
//! piece in force at `t`, and every reference beneath a constructor that
//! moves time. A qualified reference that the set does not hold is a
//! reference in force too, and the walk names it ([`Lack`]). This module is
//! the one reader of those steps: the command line's `show`, the JSON of a
//! row ([`crate::words::Words::waits`]) and the one list of several stores
//! ([`crate::join`]) read the waits of a todo through [`on`].

use prodrome_fpl::fpl::{self, First, Instant, Lack, Node, Prodrome, Stores};
use prodrome_term::term::Term;

/// What a reference in force names: a node that the set holds, or a
/// qualified reference that the set does not hold.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum On {
    Todo(Node),
    Lacked(Lack),
}

/// The references in force of `term`, a term of a function of `home`, at
/// `at`, read through `stores`: each once, in the order in which the walk
/// meets it first.
#[must_use]
pub fn on(stores: &Stores, term: &Term, home: &Prodrome, at: Instant) -> Vec<On> {
    let mut ons: Vec<On> = Vec::new();
    for first in fpl::steps(stores, term, home, at) {
        let on = match first {
            First::Step(step) => On::Todo(step.to),
            First::Lack(lack) => On::Lacked(lack),
        };
        if !ons.contains(&on) {
            ons.push(on);
        }
    }
    ons
}
