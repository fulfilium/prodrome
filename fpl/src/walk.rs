//! The walk of `docs/design-loops-heal.md`, section 1.2, at one instant, and
//! the two functions built on it: `returns` (is a node on a loop) and
//! `loop_path` (section 1.4).

use std::collections::BTreeSet;
use std::ops::ControlFlow;

use prodrome_term::schedule::Schedule;
use prodrome_term::term::{expand, Expanded, ExpandedF, KernelF, Term, Unexpanded};

use crate::fpl::Instant;
use crate::lack::Lack;
use crate::link::Links;
use crate::node::{Node, Prodrome};
use crate::stores::Stores;
#[cfg(feature = "oracle")]
use crate::unknown::Unknown;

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

/// A layer of the kernel as a walk reads it: the schedule of a `Piecewise`,
/// whose branches the caller reads, or the layer with each child paired
/// with its mode.
pub(crate) enum Modes<'a, A> {
    /// A `Piecewise`. The mode decides which of its branches count, so the
    /// caller reads them, and each branch keeps the parent's mode.
    Pieces(&'a Schedule<A>),
    /// Any other layer, with each child paired with the mode in which the
    /// walk reads it.
    Children(KernelF<(&'a A, Read)>),
}

impl Read {
    /// `layer` as a walk in mode `self` reads it
    /// (`docs/design-loops-heal.md`, section 1.2). The child of `Shift`,
    /// `Within` and `Periodic`, and the `term` branch of `After` and `Recur`,
    /// are read in mode every piece. The `pending` branch of `After` and
    /// `Recur` is read at the instant of its parent, so it keeps the parent's
    /// mode, as every other child does. A `Piecewise` is the caller's to
    /// read.
    pub(crate) fn modes<A>(self, layer: &KernelF<A>) -> Modes<'_, A> {
        Modes::Children(match layer {
            KernelF::Piecewise(schedule) => return Modes::Pieces(schedule),
            KernelF::Shift { delta, term } => KernelF::Shift {
                delta: *delta,
                term: (term, Read::Moved),
            },
            KernelF::Within { window, p, term } => KernelF::Within {
                window: *window,
                p: *p,
                term: (term, Read::Moved),
            },
            KernelF::Periodic {
                period,
                anchor,
                term,
            } => KernelF::Periodic {
                period: *period,
                anchor: *anchor,
                term: (term, Read::Moved),
            },
            KernelF::After {
                event,
                anchor,
                term,
                pending,
                needs,
            } => KernelF::After {
                event: event.clone(),
                anchor: *anchor,
                term: (term, Read::Moved),
                pending: (pending, self),
                needs: *needs,
            },
            KernelF::Recur {
                todo,
                anchor,
                term,
                pending,
            } => KernelF::Recur {
                todo: todo.clone(),
                anchor: *anchor,
                term: (term, Read::Moved),
                pending: (pending, self),
            },
            layer @ (KernelF::Flat { .. }
            | KernelF::Decay { .. }
            | KernelF::Curve { .. }
            | KernelF::Absent
            | KernelF::Conj { .. }
            | KernelF::Least { .. }
            | KernelF::Mean { .. }
            | KernelF::Offset { .. }
            | KernelF::Importance { .. }
            | KernelF::Gate { .. }
            | KernelF::OffsetBy { .. }) => layer.map(|child| (child, self)),
        })
    }

    /// The branches of `schedule` that a walk in mode `self` at `at` reads:
    /// the branch in force at `at`, or every branch.
    pub(crate) fn branches<A>(self, schedule: &Schedule<A>, at: Instant) -> Vec<&A> {
        match self {
            Read::SameInstant => vec![schedule.at(at)],
            Read::Moved => schedule.pieces().collect(),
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

/// What the walk of a term meets first at a reference of the piece in
/// force, or beneath a constructor that moves time ([`steps`]): a step to
/// the node that the reference names, or a qualified reference that the set
/// does not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum First {
    Step(Step),
    Lack(Lack),
}

/// What a walk looks for. The walk interprets it in [`Walk::step`].
enum Goal<'w, 's> {
    /// The walk of `returns`: stop at the first step to the node, and enter
    /// every node that the set holds.
    Return(Node),
    /// The walk of `standing` and of `lacks`: do not enter by a
    /// same-instant read a node on a loop at the walk's instant, and keep
    /// what the walk meets.
    Meet(Loops<'w, 's>),
}

/// How the walk of `standing` and of `lacks` finds that a node is on a loop
/// at the walk's instant.
enum Loops<'w, 's> {
    /// By the walk of [`returns`], which is the definition that the oracle
    /// reads.
    #[cfg(feature = "oracle")]
    Walked,
    /// By the link of the node, which reads `OnLoop` exactly where that walk
    /// comes back to the node (law 94). The links keep what they built for
    /// the next question.
    Linked(&'w mut Links<'s>),
}

impl Loops<'_, '_> {
    /// Whether `node`, a node of `stores`, is on a loop at `at`.
    fn on_loop(&mut self, _stores: &Stores, node: &Node, at: Instant) -> bool {
        match self {
            #[cfg(feature = "oracle")]
            Loops::Walked => returns(_stores, node, at),
            Loops::Linked(links) => links.on_loop(node, at),
        }
    }
}

struct Walk<'w, 's> {
    stores: &'s Stores,
    at: Instant,
    goal: Goal<'w, 's>,
    /// The pairs that the walk has entered. The walk enters each pair once.
    seen: BTreeSet<(Node, Read)>,
    /// The steps to the nodes that the walk has entered and not yet left.
    chain: Vec<Step>,
    /// The qualified references that the set does not hold, in the order in
    /// which the walk meets them, each once.
    lacked: Vec<Lack>,
    /// The nodes that the walk stepped to and that the set does not hold,
    /// and the calls that did not expand that it reached.
    #[cfg(feature = "oracle")]
    unknown: Unknown,
}

impl<'w, 's> Walk<'w, 's> {
    fn new(stores: &'s Stores, at: Instant, goal: Goal<'w, 's>) -> Walk<'w, 's> {
        Walk {
            stores,
            at,
            goal,
            seen: BTreeSet::new(),
            chain: Vec::new(),
            lacked: Vec::new(),
            #[cfg(feature = "oracle")]
            unknown: Unknown::default(),
        }
    }
}

/// What a walk meets in a term: a step, a qualified reference that the set
/// does not hold, or the leaf of a call that did not expand. The walk stops
/// at a leaf, as at a node that the set does not hold.
enum Met<'a> {
    Step(Step),
    Lack(Lack),
    Call(&'a Unexpanded),
}

/// Each step that a walk in mode `read` at `at` takes in `term`, a function
/// of `home` expanded, and each leaf of a call that did not expand that it
/// reaches, given to `visit` in declaration order of the children and in the
/// order of the instants of a schedule's pieces. A step is a reference that
/// names a node of `stores`, and a qualified reference that names none is a
/// lack. The walk does not enter the node: `visit` decides what a step
/// does. The traversal stops where `visit` breaks.
fn each_step<'a, B>(
    stores: &Stores,
    term: &'a Expanded,
    home: &Prodrome,
    read: Read,
    at: Instant,
    visit: &mut impl FnMut(Met<'a>) -> ControlFlow<B>,
) -> ControlFlow<B> {
    match term.out() {
        ExpandedF::Kernel(layer) => match read.modes(layer) {
            Modes::Pieces(schedule) => read
                .branches(schedule, at)
                .into_iter()
                .try_for_each(|piece| each_step(stores, piece, home, read, at, visit)),
            Modes::Children(layer) => layer
                .children()
                .into_iter()
                .try_for_each(|(child, read)| each_step(stores, child, home, *read, at, visit)),
        },
        ExpandedF::Ref { store, entity } => match stores.reach(home, store.as_deref(), entity) {
            Ok(to) => visit(Met::Step(Step { to, read })),
            Err(lack) => visit(Met::Lack(lack)),
        },
        ExpandedF::Unexpanded(finding) => visit(Met::Call(finding)),
    }
}

impl<'s> Walk<'_, 's> {
    /// The steps of `term`, a term of a function of `home`, read in `read`,
    /// with each child in declaration order, and the steps of each node that
    /// a step enters, depth first. The walk breaks with the steps of the path
    /// where its goal is found.
    ///
    /// The walk keeps its own stack: one frame for each term that it has
    /// entered and not yet left, with what the walk met in that term and has
    /// not yet taken. So a long chain of references costs no depth of the
    /// call stack, and the walk takes the steps in the order that a walk by
    /// recursion takes them.
    fn term<'a>(
        &mut self,
        term: &'a Expanded,
        home: &Prodrome,
        read: Read,
    ) -> ControlFlow<Vec<Step>>
    where
        's: 'a,
    {
        let mut frames: Vec<Frame<'a>> = vec![Frame {
            met: self.met(term, home, read).into_iter(),
            entered: Entered::Root,
        }];
        while let Some(frame) = frames.last_mut() {
            match frame.met.next() {
                None => {
                    match frame.entered {
                        Entered::Root => {}
                        Entered::Step => {
                            self.chain.pop();
                        }
                    }
                    frames.pop();
                }
                Some(Met::Step(step)) => {
                    if let Some((function, home, read)) = self.step(step)? {
                        frames.push(Frame {
                            met: self.met(function, &home, read).into_iter(),
                            entered: Entered::Step,
                        });
                    }
                }
                Some(Met::Lack(lack)) => {
                    if !self.lacked.contains(&lack) {
                        self.lacked.push(lack);
                    }
                }
                Some(Met::Call(_finding)) => {
                    #[cfg(feature = "oracle")]
                    self.unknown.calls.insert(_finding.clone());
                }
            }
        }
        ControlFlow::Continue(())
    }

    /// What the walk meets in `term`, in the order of [`each_step`].
    fn met<'a>(&self, term: &'a Expanded, home: &Prodrome, read: Read) -> Vec<Met<'a>> {
        let mut met = Vec::new();
        let ControlFlow::Continue(()) =
            each_step(self.stores, term, home, read, self.at, &mut |one| {
                met.push(one);
                ControlFlow::<std::convert::Infallible>::Continue(())
            });
        met
    }

    /// A step to a node, and the function that the walk enters next, with
    /// its home and its mode, where it enters one. A pair that the walk has
    /// entered is a step, and the walk does not enter it again. A node that
    /// the set does not hold has no function: the walk steps to it and stops
    /// there. Where the walk enters the node, the step is on the chain until
    /// the walk leaves the node's function.
    fn step(
        &mut self,
        step: Step,
    ) -> ControlFlow<Vec<Step>, Option<(&'s Expanded, Prodrome, Read)>> {
        if let Goal::Return(from) = &self.goal {
            if *from == step.to {
                let mut path = self.chain.clone();
                path.push(step);
                return ControlFlow::Break(path);
            }
        }
        let Some((function, _)) = self.stores.expanded(&step.to) else {
            #[cfg(feature = "oracle")]
            self.unknown.nodes.insert(step.to);
            return ControlFlow::Continue(None);
        };
        if !self.seen.insert((step.to.clone(), step.read)) {
            return ControlFlow::Continue(None);
        }
        let stops = match (&mut self.goal, step.read) {
            (Goal::Meet(loops), Read::SameInstant) => loops.on_loop(self.stores, &step.to, self.at),
            (Goal::Meet(_), Read::Moved) | (Goal::Return(_), _) => false,
        };
        if stops {
            return ControlFlow::Continue(None);
        }
        let (home, read) = (step.to.prodrome.clone(), step.read);
        self.chain.push(step);
        ControlFlow::Continue(Some((function, home, read)))
    }
}

/// A term that the walk has entered and not yet left: what the walk met in
/// it and has not yet taken, and how the walk entered it.
struct Frame<'a> {
    met: std::vec::IntoIter<Met<'a>>,
    entered: Entered,
}

/// How the walk entered a term: as the term that it walks, or by a step,
/// which is on the chain until the walk leaves the term.
enum Entered {
    Root,
    Step,
}

/// The path of a loop through `from` at `at`: the walk of [`returns`], depth
/// first, stopped at its first step back to `from`. `None` where `from` is on
/// no loop at `at`, or where the set does not hold `from`.
#[must_use]
pub fn loop_path(stores: &Stores, from: &Node, at: Instant) -> Option<Path> {
    let (function, _) = stores.expanded(from)?;
    let mut walk = Walk::new(stores, at, Goal::Return(from.clone()));
    match walk.term(function, &from.prodrome, Read::SameInstant) {
        ControlFlow::Break(steps) => Some(Path {
            from: from.clone(),
            steps,
        }),
        ControlFlow::Continue(()) => None,
    }
}

/// The first steps of the walk of `term`, a term of a function of `home`, at
/// `at` (`docs/design-loops-heal.md`, section 1.2): one for each reference
/// in the piece in force at `at`, and one for each reference beneath a
/// constructor that moves time, in every piece of a schedule there. Each
/// step names the node that the reference names, and the kind of its read.
/// The steps are in declaration order, and a node that two references name
/// has two steps. A `RefIn` to a store or a key that `stores` does not hold
/// is no step, because it reads `∅` (law 41): it is a [`First::Lack`], in its
/// place among the steps. The walk reads `term` expanded with the bodies of
/// `home`, so a reference that a call writes is a step, and a call that does
/// not expand is none. A reader names with these the todos that a todo
/// reads at `at`, and the stores that the set lacks.
#[must_use]
pub fn steps(stores: &Stores, term: &Term, home: &Prodrome, at: Instant) -> Vec<First> {
    let expanded = expand(term, stores.bodies(home), stores.limit());
    let mut firsts = Vec::new();
    let ControlFlow::Continue(()) =
        each_step(stores, &expanded, home, Read::SameInstant, at, &mut |met| {
            match met {
                Met::Step(step) => firsts.push(First::Step(step)),
                Met::Lack(lack) => firsts.push(First::Lack(lack)),
                Met::Call(_) => {}
            }
            ControlFlow::<std::convert::Infallible>::Continue(())
        });
    firsts
}

/// The qualified references that the walk of `node`'s function at `at`
/// meets and that the set does not hold, in the order in which the walk
/// meets them, each once: the walk of the standing
/// (`docs/design-loops-heal.md`, section 1.2), which does not enter by a
/// same-instant read a node on a loop at `at`. Each reads `∅` where it
/// stands (law 41), and a reader names it so that a person can give the
/// store. Empty where the set does not hold `node` (law 115).
///
/// The function is [`Links::lacks`] of a value made for this one node.
#[must_use]
pub fn lacks(stores: &Stores, node: &Node, at: Instant) -> Vec<Lack> {
    Links::new(stores).lacks(node, at)
}

impl Links<'_> {
    /// The qualified references that the walk of `node`'s function at `at`
    /// meets and that the set does not hold, as [`lacks`] gives them. The
    /// walk asks the links whether a node is on a loop, so the links keep
    /// what they built for the next question.
    pub fn lacks(&mut self, node: &Node, at: Instant) -> Vec<Lack> {
        let stores = self.stores();
        let Some((function, _)) = stores.expanded(node) else {
            return Vec::new();
        };
        let mut walk = Walk::new(stores, at, Goal::Meet(Loops::Linked(self)));
        // A walk that meets never breaks, so either answer leaves what it met.
        let (ControlFlow::Continue(()) | ControlFlow::Break(_)) =
            walk.term(function, &node.prodrome, Read::SameInstant);
        walk.lacked
    }
}

/// Whether `node` is on a loop at `at`: whether the walk of its function at
/// `at`, which stops at no node, comes back to it.
#[must_use]
pub fn returns(stores: &Stores, node: &Node, at: Instant) -> bool {
    loop_path(stores, node, at).is_some()
}

/// The nodes that the set does not hold, and the calls that did not
/// expand, among the steps of the walk of `function`, the function of a
/// node of `home`, at `at`, which does not enter by a same-instant read a
/// node on a loop at `at`.
#[cfg(feature = "oracle")]
pub(crate) fn met(stores: &Stores, function: &Expanded, home: &Prodrome, at: Instant) -> Unknown {
    let mut walk = Walk::new(stores, at, Goal::Meet(Loops::Walked));
    // A walk that meets never breaks, so either answer leaves what it met.
    let (ControlFlow::Continue(()) | ControlFlow::Break(_)) =
        walk.term(function, home, Read::SameInstant);
    walk.unknown
}

#[cfg(test)]
mod tests {
    //! The mode rule of `docs/design-loops-heal.md`, section 1.2, written
    //! from the note's text and not from the code: for each construct of
    //! `KernelF`, the mode of each child under each mode of the parent. The walk
    //! of the definition and the link both read the rule through
    //! `Read::modes`, so law 94 cannot see a wrong mode in it; this table can.

    use super::Modes;
    use super::Read::{self, Moved, SameInstant};
    use chrono::NaiveDate;
    use prodrome_term::schedule::Schedule;
    use prodrome_term::term::{CurvePoint, KernelF, Stage, Term, TermF};

    /// A leaf that names its place: `Flat(n / 10)`.
    fn leaf(n: u8) -> Term {
        Term::layer(KernelF::Flat {
            value: f64::from(n) / 10.0,
        })
    }

    /// The number of the leaf `child`.
    fn number(child: &Term) -> u8 {
        let TermF::Kernel(KernelF::Flat { value }) = child.out() else {
            panic!("the table's children are leaves, not {child:?}");
        };
        // The leaves of this table are tenths from 0.1 to 0.9.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let n = (value * 10.0).round() as u8;
        n
    }

    /// The children of `layer`, each as the number of its leaf, with the
    /// mode that `parent` gives it. The caller of `modes` reads each branch
    /// of a `Piecewise`, in the parent's mode.
    fn modes(layer: &KernelF<Term>, parent: Read) -> Vec<(u8, Read)> {
        match parent.modes(layer) {
            Modes::Pieces(schedule) => schedule
                .pieces()
                .map(|piece| (number(piece), parent))
                .collect(),
            Modes::Children(layer) => layer
                .children()
                .into_iter()
                .map(|(child, read)| (number(child), *read))
                .collect(),
        }
    }

    /// A row of the table: the constructor, a layer of it, the leaves of
    /// its children, and their modes under a parent read at `s` and under a
    /// parent read in every piece.
    type Row = (&'static str, KernelF<Term>, Vec<u8>, Vec<Read>, Vec<Read>);

    #[test]
    fn each_child_has_the_mode_of_section_1_2() {
        let at = NaiveDate::from_ymd_opt(2026, 9, 1)
            .and_then(|day| day.and_hms_opt(0, 0, 0))
            .expect("an instant");
        let day = chrono::Duration::days(1);
        // Each constructor, the mode of each child where the parent is read
        // at `s`, and where it is read in every piece.
        let table: Vec<Row> = vec![
            ("Flat", KernelF::Flat { value: 0.5 }, vec![], vec![], vec![]),
            ("Absent", KernelF::Absent, vec![], vec![], vec![]),
            (
                "Decay",
                KernelF::Decay {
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
                KernelF::Curve {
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
                "Conj",
                KernelF::Conj {
                    terms: vec![leaf(1), leaf(2)],
                    p: -1.0,
                },
                vec![1, 2],
                vec![SameInstant, SameInstant],
                vec![Moved, Moved],
            ),
            (
                "Least",
                KernelF::Least {
                    terms: vec![leaf(1), leaf(2)],
                },
                vec![1, 2],
                vec![SameInstant, SameInstant],
                vec![Moved, Moved],
            ),
            (
                "Offset",
                KernelF::Offset {
                    delta: 0.5,
                    term: leaf(1),
                },
                vec![1],
                vec![SameInstant],
                vec![Moved],
            ),
            (
                "Importance",
                KernelF::Importance {
                    w: 2.0,
                    term: leaf(1),
                },
                vec![1],
                vec![SameInstant],
                vec![Moved],
            ),
            (
                "Gate",
                KernelF::Gate {
                    gate: leaf(1),
                    body: leaf(2),
                },
                vec![1, 2],
                vec![SameInstant, SameInstant],
                vec![Moved, Moved],
            ),
            (
                "OffsetBy",
                KernelF::OffsetBy {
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
                KernelF::Shift {
                    delta: day,
                    term: leaf(1),
                },
                vec![1],
                vec![Moved],
                vec![Moved],
            ),
            (
                "Within",
                KernelF::Within {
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
                KernelF::Periodic {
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
                KernelF::After {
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
                KernelF::Recur {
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
                KernelF::Piecewise(Schedule::of(leaf(1), [(at, leaf(2))].into())),
                vec![1, 2],
                vec![SameInstant, SameInstant],
                vec![Moved, Moved],
            ),
        ];
        assert_eq!(table.len(), 16, "a row for each construct of KernelF");
        for (name, layer, leaves, at_s, every_piece) in table {
            for (parent, expected) in [(SameInstant, at_s), (Moved, every_piece)] {
                let expected: Vec<(u8, Read)> = leaves.iter().copied().zip(expected).collect();
                assert_eq!(modes(&layer, parent), expected, "{name} read in {parent:?}");
            }
        }
    }

    /// A walk at an instant reads the branch in force there, and a walk in
    /// every piece reads every branch, head first.
    #[test]
    fn a_walk_reads_the_branches_of_its_mode() {
        let at = |hours| {
            NaiveDate::from_ymd_opt(2026, 9, 1)
                .and_then(|day| day.and_hms_opt(hours, 0, 0))
                .expect("an instant")
        };
        let schedule = Schedule::of(leaf(1), [(at(2), leaf(2)), (at(4), leaf(3))].into());
        let read = |mode: Read, hours| -> Vec<u8> {
            mode.branches(&schedule, at(hours))
                .into_iter()
                .map(number)
                .collect()
        };
        assert_eq!(read(SameInstant, 1), vec![1]);
        assert_eq!(read(SameInstant, 2), vec![2]);
        assert_eq!(read(SameInstant, 5), vec![3]);
        assert_eq!(read(Moved, 1), vec![1, 2, 3]);
        assert_eq!(read(Moved, 5), vec![1, 2, 3]);
    }

    /// The first steps of a walk: the references of the piece in force, and
    /// beneath a `Shift` every piece of a nested schedule, in declaration
    /// order and with the kind of each read. A node named twice has two
    /// steps, and a `RefIn` to a store that the set does not hold is none.
    #[test]
    fn the_first_steps_are_the_references_that_the_walk_reads_first() {
        use super::{steps, First, Step};
        use crate::lack::Lack;
        use crate::node::{Node, Prodrome};
        use crate::stores::Stores;

        let at = |hours| {
            NaiveDate::from_ymd_opt(2026, 9, 1)
                .and_then(|day| day.and_hms_opt(hours, 0, 0))
                .expect("an instant")
        };
        let reference = |key: &str| {
            Term::new(TermF::Ref {
                store: None,
                entity: key.to_owned(),
            })
        };
        let elsewhere = Term::new(TermF::Ref {
            store: Some("a".repeat(64)),
            entity: "x".to_owned(),
        });
        let moved = Term::layer(KernelF::Shift {
            delta: chrono::Duration::hours(1),
            term: Term::layer(KernelF::Piecewise(Schedule::of(
                reference("c"),
                [(at(5), reference("d"))].into(),
            ))),
        });
        let piece = Term::layer(KernelF::Least {
            terms: vec![reference("b"), elsewhere, moved, reference("b")],
        });
        let function = Term::layer(KernelF::Piecewise(Schedule::of(
            reference("a"),
            [(at(2), piece)].into(),
        )));
        let home = Prodrome::Legacy;
        let step = |key: &str, read| {
            First::Step(Step {
                to: Node::new(Prodrome::Legacy, key),
                read,
            })
        };
        let stores = Stores::new();
        assert_eq!(
            steps(&stores, &function, &home, at(1)),
            vec![step("a", SameInstant)]
        );
        assert_eq!(
            steps(&stores, &function, &home, at(3)),
            vec![
                step("b", SameInstant),
                // A store that the set does not hold, in its place.
                First::Lack(Lack::Store {
                    store: "a".repeat(64),
                    entity: "x".to_owned()
                }),
                step("c", Moved),
                step("d", Moved),
                step("b", SameInstant)
            ]
        );
    }
}
