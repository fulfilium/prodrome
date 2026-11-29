//! The walk of `docs/design-loops-heal.md`, section 1.2, at one instant, and
//! the two functions built on it: `returns` (is a node on a loop) and
//! `loop_path` (section 1.4).

use std::collections::BTreeSet;
use std::ops::ControlFlow;

use prodrome_term::term::{Term, TermF};

use crate::fpl::Instant;
use crate::node::{Node, Prodrome};
use crate::stores::Stores;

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

impl Read {
    /// Each child of `layer` with the mode in which a walk in mode `self`
    /// reads it, in declaration order. The child of `Shift`, `Within` and
    /// `Periodic`, and the `term` branch of `After` and `Recur`, are read in
    /// mode every piece. The `pending` branch of `After` and `Recur` is read
    /// at the instant of its parent, so it keeps the parent's mode, as every
    /// other child does. A `Piecewise` is the caller's to read, because the
    /// mode decides which of its branches count.
    pub(crate) fn children(self, layer: &TermF<Term>) -> Vec<(&Term, Read)> {
        let moves = match layer {
            TermF::Shift { .. }
            | TermF::Within { .. }
            | TermF::Periodic { .. }
            | TermF::After { .. }
            | TermF::Recur { .. } => true,
            TermF::Flat { .. }
            | TermF::Decay { .. }
            | TermF::Curve { .. }
            | TermF::Absent
            | TermF::Conj { .. }
            | TermF::Least { .. }
            | TermF::Offset { .. }
            | TermF::Importance { .. }
            | TermF::Gate { .. }
            | TermF::OffsetBy { .. }
            | TermF::Piecewise(_)
            | TermF::Ref { .. } => false,
        };
        layer
            .children()
            .into_iter()
            .enumerate()
            .map(|(index, child)| match (moves, index) {
                (true, 0) => (child, Read::Moved),
                (true | false, _) => (child, self),
            })
            .collect()
    }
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
    /// a loop at the walk's instant. Only the definition of a standing, under
    /// the feature `oracle`, walks to meet.
    #[cfg(feature = "oracle")]
    Meet,
}

struct Walk<'w> {
    stores: &'w Stores,
    at: Instant,
    goal: Goal,
    /// The pairs that the walk has entered. The walk enters each pair once.
    seen: BTreeSet<(Node, Read)>,
    /// The steps to the nodes that the walk has entered and not yet left.
    chain: Vec<Step>,
    /// The nodes that the walk stepped to and that the set does not hold.
    unknown: BTreeSet<Node>,
}

impl<'w> Walk<'w> {
    fn new(stores: &'w Stores, at: Instant, goal: Goal) -> Walk<'w> {
        Walk {
            stores,
            at,
            goal,
            seen: BTreeSet::new(),
            chain: Vec::new(),
            unknown: BTreeSet::new(),
        }
    }
}

impl Walk<'_> {
    /// The steps of `term`, a term of a function of `home`, read in `read`,
    /// with each child in declaration order. The walk breaks with the steps
    /// of the path where its goal is found.
    fn term(&mut self, term: &Term, home: &Prodrome, read: Read) -> ControlFlow<Vec<Step>> {
        match term.out() {
            layer @ (TermF::Flat { .. }
            | TermF::Decay { .. }
            | TermF::Curve { .. }
            | TermF::Absent
            | TermF::Conj { .. }
            | TermF::Least { .. }
            | TermF::Offset { .. }
            | TermF::Importance { .. }
            | TermF::Gate { .. }
            | TermF::OffsetBy { .. }
            | TermF::Shift { .. }
            | TermF::Within { .. }
            | TermF::Periodic { .. }
            | TermF::After { .. }
            | TermF::Recur { .. }) => read
                .children(layer)
                .into_iter()
                .try_for_each(|(child, read)| self.term(child, home, read)),
            TermF::Piecewise(schedule) => match read {
                Read::SameInstant => self.term(schedule.at(self.at), home, read),
                Read::Moved => std::iter::once(schedule.head())
                    .chain(schedule.knots().iter().map(|(_, piece)| piece))
                    .try_for_each(|piece| self.term(piece, home, read)),
            },
            TermF::Ref { store, entity } => {
                match self.stores.target(home, store.as_deref(), entity) {
                    Some(to) => self.step(Step { to, read }),
                    None => ControlFlow::Continue(()),
                }
            }
        }
    }

    /// A step to a node. A pair that the walk has entered is a step, and the
    /// walk does not enter it again. A node that the set does not hold has no
    /// function: the walk steps to it and stops there.
    // Without the feature `oracle`, a walk has one goal, and the test of the
    // goal always matches.
    #[cfg_attr(not(feature = "oracle"), allow(irrefutable_let_patterns))]
    fn step(&mut self, step: Step) -> ControlFlow<Vec<Step>> {
        if let Goal::Return(from) = &self.goal {
            if *from == step.to {
                let mut path = self.chain.clone();
                path.push(step);
                return ControlFlow::Break(path);
            }
        }
        let Some((function, _)) = self.stores.function(&step.to) else {
            self.unknown.insert(step.to);
            return ControlFlow::Continue(());
        };
        if !self.seen.insert((step.to.clone(), step.read)) {
            return ControlFlow::Continue(());
        }
        let stops = match (&self.goal, step.read) {
            #[cfg(feature = "oracle")]
            (Goal::Meet, Read::SameInstant) => returns(self.stores, &step.to, self.at),
            #[cfg(feature = "oracle")]
            (Goal::Meet, Read::Moved) => false,
            (Goal::Return(_), _) => false,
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
pub fn loop_path(stores: &Stores, from: &Node, at: Instant) -> Option<Path> {
    let (function, _) = stores.function(from)?;
    let mut walk = Walk::new(stores, at, Goal::Return(from.clone()));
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
pub fn returns(stores: &Stores, node: &Node, at: Instant) -> bool {
    loop_path(stores, node, at).is_some()
}

/// The nodes that the set does not hold among the steps of the walk of
/// `function`, the function of a node of `home`, at `at`, which does not
/// enter by a same-instant read a node on a loop at `at`.
#[cfg(feature = "oracle")]
pub(crate) fn met(
    stores: &Stores,
    function: &Term,
    home: &Prodrome,
    at: Instant,
) -> BTreeSet<Node> {
    let mut walk = Walk::new(stores, at, Goal::Meet);
    // A walk that meets never breaks, so either answer leaves what it met.
    let (ControlFlow::Continue(()) | ControlFlow::Break(_)) =
        walk.term(function, home, Read::SameInstant);
    walk.unknown
}
