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
    /// `layer` with each child paired with the mode in which a walk in mode
    /// `self` reads it (`docs/design-loops-heal.md`, section 1.2). The child
    /// of `Shift`, `Within` and `Periodic`, and the `term` branch of `After`
    /// and `Recur`, are read in mode every piece. The `pending` branch of
    /// `After` and `Recur` is read at the instant of its parent, so it keeps
    /// the parent's mode, as every other child does. A `Piecewise` is the
    /// caller's to read, because the mode decides which of its branches
    /// count; here each branch keeps the parent's mode.
    pub(crate) fn modes(self, layer: &TermF<Term>) -> TermF<(&Term, Read)> {
        match layer {
            TermF::Shift { delta, term } => TermF::Shift {
                delta: *delta,
                term: (term, Read::Moved),
            },
            TermF::Within { window, p, term } => TermF::Within {
                window: *window,
                p: *p,
                term: (term, Read::Moved),
            },
            TermF::Periodic {
                period,
                anchor,
                term,
            } => TermF::Periodic {
                period: *period,
                anchor: *anchor,
                term: (term, Read::Moved),
            },
            TermF::After {
                event,
                anchor,
                term,
                pending,
                needs,
            } => TermF::After {
                event: event.clone(),
                anchor: *anchor,
                term: (term, Read::Moved),
                pending: (pending, self),
                needs: *needs,
            },
            TermF::Recur {
                todo,
                anchor,
                term,
                pending,
            } => TermF::Recur {
                todo: todo.clone(),
                anchor: *anchor,
                term: (term, Read::Moved),
                pending: (pending, self),
            },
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
            | TermF::Piecewise(_)
            | TermF::Ref { .. }) => layer.map(|child| (child, self)),
        }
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
                .modes(layer)
                .children()
                .into_iter()
                .try_for_each(|(child, read)| self.term(child, home, *read)),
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

#[cfg(test)]
mod tests {
    //! The mode rule of `docs/design-loops-heal.md`, section 1.2, written
    //! from the note's text and not from the code: for each constructor of
    //! `TermF`, the mode of each child under each mode of the parent. The walk
    //! of the definition and the link both read the rule through
    //! `Read::modes`, so law 94 cannot see a wrong mode in it; this table can.

    use super::Read::{self, Moved, SameInstant};
    use chrono::NaiveDate;
    use prodrome_term::schedule::Schedule;
    use prodrome_term::term::{CurvePoint, Term, TermF};

    /// A leaf that names its place: `Flat(n / 10)`.
    fn leaf(n: u8) -> Term {
        Term::new(TermF::Flat {
            value: f64::from(n) / 10.0,
        })
    }

    /// The children of `layer`, each as the number of its leaf, with the
    /// mode that `parent` gives it.
    fn modes(layer: &TermF<Term>, parent: Read) -> Vec<(u8, Read)> {
        parent
            .modes(layer)
            .children()
            .into_iter()
            .map(|(child, read)| {
                let TermF::Flat { value } = child.out() else {
                    panic!("the table's children are leaves, not {child:?}");
                };
                // The leaves of this table are tenths from 0.1 to 0.9.
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                let n = (value * 10.0).round() as u8;
                (n, *read)
            })
            .collect()
    }

    /// A row of the table: the constructor, a layer of it, the leaves of
    /// its children, and their modes under a parent read at `s` and under a
    /// parent read in every piece.
    type Row = (&'static str, TermF<Term>, Vec<u8>, Vec<Read>, Vec<Read>);

    #[test]
    fn each_child_has_the_mode_of_section_1_2() {
        let at = NaiveDate::from_ymd_opt(2026, 9, 1)
            .and_then(|day| day.and_hms_opt(0, 0, 0))
            .expect("an instant");
        let day = chrono::Duration::days(1);
        // Each constructor, the mode of each child where the parent is read
        // at `s`, and where it is read in every piece.
        let table: Vec<Row> = vec![
            ("Flat", TermF::Flat { value: 0.5 }, vec![], vec![], vec![]),
            ("Absent", TermF::Absent, vec![], vec![], vec![]),
            (
                "Decay",
                TermF::Decay {
                    start: 0.9,
                    end: 0.1,
                    end_date: at,
                    lead_up: day,
                    start_date: None,
                },
                vec![],
                vec![],
                vec![],
            ),
            (
                "Curve",
                TermF::Curve {
                    points: vec![CurvePoint {
                        at,
                        value: 0.5,
                        label: String::new(),
                    }],
                },
                vec![],
                vec![],
                vec![],
            ),
            (
                "Ref",
                TermF::Ref {
                    store: None,
                    entity: "a".to_owned(),
                },
                vec![],
                vec![],
                vec![],
            ),
            (
                "Conj",
                TermF::Conj {
                    terms: vec![leaf(1), leaf(2)],
                    p: -1.0,
                },
                vec![1, 2],
                vec![SameInstant, SameInstant],
                vec![Moved, Moved],
            ),
            (
                "Least",
                TermF::Least {
                    terms: vec![leaf(1), leaf(2)],
                },
                vec![1, 2],
                vec![SameInstant, SameInstant],
                vec![Moved, Moved],
            ),
            (
                "Offset",
                TermF::Offset {
                    delta: 0.5,
                    term: leaf(1),
                },
                vec![1],
                vec![SameInstant],
                vec![Moved],
            ),
            (
                "Importance",
                TermF::Importance {
                    w: 2.0,
                    term: leaf(1),
                },
                vec![1],
                vec![SameInstant],
                vec![Moved],
            ),
            (
                "Gate",
                TermF::Gate {
                    gate: leaf(1),
                    body: leaf(2),
                },
                vec![1, 2],
                vec![SameInstant, SameInstant],
                vec![Moved, Moved],
            ),
            (
                "OffsetBy",
                TermF::OffsetBy {
                    delta: leaf(1),
                    term: leaf(2),
                },
                vec![1, 2],
                vec![SameInstant, SameInstant],
                vec![Moved, Moved],
            ),
            // The constructors that move time: their child is a moved read.
            (
                "Shift",
                TermF::Shift {
                    delta: day,
                    term: leaf(1),
                },
                vec![1],
                vec![Moved],
                vec![Moved],
            ),
            (
                "Within",
                TermF::Within {
                    window: day,
                    p: -1.0,
                    term: leaf(1),
                },
                vec![1],
                vec![Moved],
                vec![Moved],
            ),
            (
                "Periodic",
                TermF::Periodic {
                    period: day,
                    anchor: at,
                    term: leaf(1),
                },
                vec![1],
                vec![Moved],
                vec![Moved],
            ),
            // `term` is moved; `pending` is read at the parent's instant.
            (
                "After",
                TermF::After {
                    event: "e".to_owned(),
                    anchor: at,
                    term: leaf(1),
                    pending: leaf(2),
                    needs: None,
                },
                vec![1, 2],
                vec![Moved, SameInstant],
                vec![Moved, Moved],
            ),
            (
                "Recur",
                TermF::Recur {
                    todo: "e".to_owned(),
                    anchor: at,
                    term: leaf(1),
                    pending: leaf(2),
                },
                vec![1, 2],
                vec![Moved, SameInstant],
                vec![Moved, Moved],
            ),
            // The caller decides which branches count; each keeps the mode.
            (
                "Piecewise",
                TermF::Piecewise(Schedule::of(leaf(1), [(at, leaf(2))].into())),
                vec![1, 2],
                vec![SameInstant, SameInstant],
                vec![Moved, Moved],
            ),
        ];
        assert_eq!(table.len(), 17, "a row for each constructor of TermF");
        for (name, layer, leaves, at_s, every_piece) in table {
            for (parent, expected) in [(SameInstant, at_s), (Moved, every_piece)] {
                let expected: Vec<(u8, Read)> = leaves.iter().copied().zip(expected).collect();
                assert_eq!(modes(&layer, parent), expected, "{name} read in {parent:?}");
            }
        }
    }
}
