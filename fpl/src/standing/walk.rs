//! The walk of `docs/design-loops-heal.md`, section 1.2, at one instant, and
//! the two functions built on it: `returns` (is a node on a loop) and
//! `loop_path` (section 1.4).

use std::collections::BTreeSet;
use std::ops::ControlFlow;

use prodrome_term::term::{Term, TermF};

use super::set::{Node, Prodrome, Set};
use crate::fpl::Instant;

/// The two modes of the walk, and so the two kinds of a step of a path. A
/// step in mode at the walk's instant is a same-instant read, and a step in
/// mode every piece is a moved read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Read {
    /// The walk takes only the branch of each `Piecewise` in force at its
    /// instant.
    SameInstant,
    /// The walk takes every branch of every `Piecewise`. The walk enters this
    /// mode beneath `Shift`, `Within`, `Periodic` and the `term` branch of
    /// `After` and `Recur`, and it does not leave it.
    Moved,
}

/// One step of a path: the node that a reference names, and the mode of the
/// walk at the reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub to: Node,
    pub read: Read,
}

/// The path of a loop (section 1.4): the active chain of the walk from `from`
/// when the walk first steps back to `from`. The last step is that step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Path {
    pub from: Node,
    pub steps: Vec<Step>,
}

/// What a walk looks for. The walk interprets it in [`Walk::step`].
enum Goal {
    /// The walk of `returns`: stop at the first step to the node, and enter
    /// every node that the set holds.
    Return(Node),
    /// The walk of `standing`: do not enter by a same-instant read a node on
    /// a loop at the walk's instant.
    Meet,
}

struct Walk<'w, 'a> {
    set: &'w Set<'a>,
    at: Instant,
    goal: Goal,
    /// The pairs that the walk has entered. The walk enters each pair once.
    seen: BTreeSet<(Node, Read)>,
    /// The steps to the nodes that the walk has entered and not yet left.
    chain: Vec<Step>,
    /// The nodes that the walk stepped to and that the set does not hold.
    unknown: BTreeSet<Node>,
}

impl<'w, 'a> Walk<'w, 'a> {
    fn new(set: &'w Set<'a>, at: Instant, goal: Goal) -> Walk<'w, 'a> {
        Walk {
            set,
            at,
            goal,
            seen: BTreeSet::new(),
            chain: Vec::new(),
            unknown: BTreeSet::new(),
        }
    }
}

impl Walk<'_, '_> {
    /// The steps of `term`, a term of a function of `home`, read in `read`,
    /// with each child in declaration order. The walk breaks with the steps
    /// of the path where its goal is found.
    fn term(&mut self, term: &Term, home: &Prodrome, read: Read) -> ControlFlow<Vec<Step>> {
        match term.out() {
            TermF::Flat { .. } | TermF::Decay { .. } | TermF::Curve { .. } | TermF::Absent => {
                ControlFlow::Continue(())
            }
            TermF::Conj { terms, .. } | TermF::Least { terms } => terms
                .iter()
                .try_for_each(|child| self.term(child, home, read)),
            TermF::Offset { term, .. } | TermF::Importance { term, .. } => {
                self.term(term, home, read)
            }
            TermF::Gate { gate, body } => {
                self.term(gate, home, read)?;
                self.term(body, home, read)
            }
            TermF::OffsetBy { delta, term } => {
                self.term(delta, home, read)?;
                self.term(term, home, read)
            }
            TermF::Shift { term, .. }
            | TermF::Within { term, .. }
            | TermF::Periodic { term, .. } => self.term(term, home, Read::Moved),
            // `pending` is read at the instant of its parent, so it keeps the
            // parent's mode.
            TermF::After { term, pending, .. } | TermF::Recur { term, pending, .. } => {
                self.term(term, home, Read::Moved)?;
                self.term(pending, home, read)
            }
            TermF::Piecewise(schedule) => match read {
                Read::SameInstant => self.term(schedule.at(self.at), home, read),
                Read::Moved => std::iter::once(schedule.head())
                    .chain(schedule.knots().iter().map(|(_, piece)| piece))
                    .try_for_each(|piece| self.term(piece, home, read)),
            },
            TermF::Ref { store, entity } => match self.set.target(home, store.as_deref(), entity) {
                Some(to) => self.step(Step { to, read }),
                None => ControlFlow::Continue(()),
            },
        }
    }

    /// A step to a node. A pair that the walk has entered is a step, and the
    /// walk does not enter it again. A node that the set does not hold has no
    /// function: the walk steps to it and stops there.
    fn step(&mut self, step: Step) -> ControlFlow<Vec<Step>> {
        if let Goal::Return(from) = &self.goal {
            if *from == step.to {
                let mut path = self.chain.clone();
                path.push(step);
                return ControlFlow::Break(path);
            }
        }
        let Some((function, _)) = self.set.function(&step.to) else {
            self.unknown.insert(step.to);
            return ControlFlow::Continue(());
        };
        if !self.seen.insert((step.to.clone(), step.read)) {
            return ControlFlow::Continue(());
        }
        let stops = match (&self.goal, step.read) {
            (Goal::Meet, Read::SameInstant) => returns(self.set, &step.to, self.at),
            (Goal::Meet, Read::Moved) | (Goal::Return(_), _) => false,
        };
        if stops {
            return ControlFlow::Continue(());
        }
        let (home, read) = (step.to.prodrome.clone(), step.read);
        self.chain.push(step);
        self.term(function, &home, read)?;
        self.chain.pop();
        ControlFlow::Continue(())
    }
}

/// The path of a loop through `from` at `at`: the walk of [`returns`], depth
/// first, stopped at its first step back to `from`. `None` where `from` is on
/// no loop at `at`, or where the set does not hold `from`.
#[must_use]
pub fn loop_path(set: &Set<'_>, from: &Node, at: Instant) -> Option<Path> {
    let (function, _) = set.function(from)?;
    let mut walk = Walk::new(set, at, Goal::Return(from.clone()));
    match walk.term(function, &from.prodrome, Read::SameInstant) {
        ControlFlow::Break(steps) => Some(Path {
            from: from.clone(),
            steps,
        }),
        ControlFlow::Continue(()) => None,
    }
}

/// Whether `node` is on a loop at `at`: whether the walk of its function at
/// `at`, which stops at no node, comes back to it.
#[must_use]
pub fn returns(set: &Set<'_>, node: &Node, at: Instant) -> bool {
    loop_path(set, node, at).is_some()
}

/// The nodes that the set does not hold among the steps of the walk of
/// `function`, the function of a node of `home`, at `at`, which does not
/// enter by a same-instant read a node on a loop at `at`.
pub(super) fn met(set: &Set<'_>, function: &Term, home: &Prodrome, at: Instant) -> BTreeSet<Node> {
    let mut walk = Walk::new(set, at, Goal::Meet);
    // A walk that meets never breaks, so either answer leaves what it met.
    let (ControlFlow::Continue(()) | ControlFlow::Break(_)) =
        walk.term(function, home, Read::SameInstant);
    walk.unknown
}
