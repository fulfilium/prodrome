//! A snapshot (SPEC §7.2, "A snapshot"): the function of one node over all
//! of time, as one reading links it, written as a term with no reference
//! and no call.
//!
//! The link of a node is a schedule of standings over all instants
//! ([`Linked`]). Where every stretch of the schedule is a closed term, the
//! snapshot is that schedule as one `Piecewise`, with each stretch compiled
//! against the environment of the node's member (SPEC §7.1). So the
//! snapshot, read against no environment, reads at every instant what the
//! node reads in that reading (law 104). A stretch on a loop or a stretch
//! that does not link has no closed term, so the node has no snapshot, and
//! the refusal names the stretch.
//!
//! A qualified reference that names no node of the set, because the set
//! holds no member of its store or the member holds no such entity, reads
//! `∅` (law 41), in the link and so in the snapshot. The snapshot reports
//! each such reference that the walk of the node meets at any instant
//! ([`Taken::lacks`]), beside the term, so that a writer that can read the
//! store first knows of it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use prodrome_data::literal::{self, MAX_DEPTH};
use prodrome_term::schedule::Schedule;
use prodrome_term::term::{Expanded, ExpandedF, KernelF, Term, DEPTH};

use crate::chain;
use crate::fpl::{iso, piecewise, Closed, Env, FplError, Instant, FIRST};
use crate::lack::Lack;
use crate::link::{Links, Standing};
use crate::node::Node;
use crate::unknown::Unknown;

/// The greatest nesting (SPEC §2) of the print of a term in a field of a
/// stored event: the parse reads [`MAX_DEPTH`] levels, and an object writes
/// two levels above the term of its event, `Change(event=SpecRevised(spec=…))`
/// or `Change(event=E(field=…))` for a declared event. The store refuses to
/// write an object that nests deeper (law 126), and the command line and
/// [`snapshot`] read this bound to refuse such a term first, with its
/// nesting. Each layer of a term holds its children one level or more
/// deeper in its print, so a term within this bound is within [`DEPTH`].
pub const TERM_NESTING: usize = MAX_DEPTH - 2;

/// The nesting of the print of `term` (SPEC §2), which a stored event can
/// hold where it is at most [`TERM_NESTING`].
#[must_use]
pub fn nesting(term: &Term) -> usize {
    literal::nesting(&term.to_value())
}

/// The instants of one stretch of a link: from `from`, which is
/// [`FIRST`] for the first stretch, until `until`, or for ever where
/// `until` is `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stretch {
    pub from: Instant,
    pub until: Option<Instant>,
}

/// The stretch as a reader says it: `from A until B`, `before B`, `from A
/// on`, or `at every instant`.
impl fmt::Display for Stretch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.from == FIRST, self.until) {
            (true, None) => f.write_str("at every instant"),
            (true, Some(until)) => write!(f, "before {}", iso(until)),
            (false, None) => write!(f, "from {} on", iso(self.from)),
            (false, Some(until)) => write!(f, "from {} until {}", iso(self.from), iso(until)),
        }
    }
}

/// Why a node has no snapshot. A writer refuses the write with this
/// reason, before it writes anything.
#[derive(Debug, Clone, PartialEq)]
pub enum Unsnapped {
    /// The node is on a loop on the stretch, the first such stretch. A loop
    /// reads `∅` where a reader shows the loop, and a term holds no loop.
    OnLoop(Stretch),
    /// The node does not link on the stretch, the first such stretch, with
    /// what its walk meets there.
    Unlinked(Stretch, Unknown),
    /// The term nests deeper than [`DEPTH`], with its depth.
    TooDeep(usize),
    /// A smart constructor refuses a field of the term: an instant outside
    /// the years that the grammar prints, which the link of a node of
    /// another member can hold after its normal form.
    Unprintable(FplError),
    /// The print of the term nests deeper than [`TERM_NESTING`], with its
    /// nesting: the store refuses to write an event that holds it (law 126).
    Nests(usize),
}

/// A snapshot: the term, and what the walk of the node met to build it.
#[derive(Debug, Clone, PartialEq)]
pub struct Taken {
    term: Term,
    lacks: Vec<(Instant, Lack)>,
    reads: BTreeSet<Node>,
}

impl Taken {
    /// The term: no reference, no call, no `After` and no `Recur`.
    #[must_use]
    pub fn term(&self) -> &Term {
        &self.term
    }

    /// The term, by value.
    #[must_use]
    pub fn into_term(self) -> Term {
        self.term
    }

    /// Each qualified reference that the walk of the node meets at some
    /// instant and that names no node of the set, once, with the first
    /// instant at which the walk meets it, in the order of those instants.
    /// The term reads `∅` in its place (law 41).
    #[must_use]
    pub fn lacks(&self) -> &[(Instant, Lack)] {
        &self.lacks
    }

    /// The node and every node of the set that its function reads, in any
    /// piece: the entities whose later writes the reading did not hold.
    #[must_use]
    pub fn reads(&self) -> &BTreeSet<Node> {
        &self.reads
    }
}

/// The snapshot of `node` in the set of `links`: the term that reads, at
/// every instant and against no environment, what the link of `node` in
/// that set reads under the environment of its member.
///
/// The term holds no `Ref`, no `RefIn` and no `Call`, and no `After` or
/// `Recur`: the compiler resolves them against the member's environment
/// (SPEC §7.1), without the final normal form of [`chain::compile`], which
/// can move a knot outside the years that the grammar prints. Each layer is
/// rebuilt by its smart constructor ([`Closed::printable`]), and the
/// nesting of the print is at most [`TERM_NESTING`], so the term prints,
/// its print parses to the same term, and a stored event can hold it.
///
/// The walk of the node takes the same steps between two knots of the
/// schedules of the functions that it reaches, so the snapshot asks it for
/// the lacks at the first instant and at each such knot.
///
/// # Errors
///
/// The first stretch, in time, on which the node is on a loop or does not
/// link; else a term deeper than [`DEPTH`]; else the refusal of a smart
/// constructor; else a print that nests deeper than [`TERM_NESTING`].
pub fn snapshot(links: &mut Links<'_>, node: &Node) -> Result<Taken, Unsnapped> {
    let linked = links.link(node);
    let none = Env::new();
    let env = links
        .stores()
        .member(&node.prodrome)
        .map_or(&none, |member| &member.env);
    let schedule = linked.schedule();
    let knots = schedule.knots();
    // The stretch `index`: the head for 0, and the knot `index − 1` after.
    let close = |index: usize, standing: &Standing| -> Result<Closed, Unsnapped> {
        let stretch = Stretch {
            from: index.checked_sub(1).map_or(FIRST, |knot| knots[knot].0),
            until: knots.get(index).map(|(at, _)| *at),
        };
        match standing {
            Standing::Term(closed) => Ok(chain::resolved(closed, env)),
            Standing::OnLoop => Err(Unsnapped::OnLoop(stretch)),
            Standing::Unknown(unknown) => Err(Unsnapped::Unlinked(stretch, unknown.clone())),
        }
    };
    let head = close(0, schedule.head())?;
    let pieces = knots
        .iter()
        .enumerate()
        .map(|(index, (at, standing))| Ok((*at, close(index + 1, standing)?)))
        .collect::<Result<BTreeMap<Instant, Closed>, Unsnapped>>()?;
    let whole = piecewise(Schedule::of(head, pieces));
    if whole.depth() > DEPTH {
        return Err(Unsnapped::TooDeep(whole.depth()));
    }
    let term = whole.printable().map_err(Unsnapped::Unprintable)?;
    let nests = nesting(&term);
    if nests > TERM_NESTING {
        return Err(Unsnapped::Nests(nests));
    }
    let reached = links.reached(node);
    let mut instants = BTreeSet::from([FIRST]);
    instants.extend(knots.iter().map(|(at, _)| *at));
    for function in reached.values() {
        knots_of(function, &mut instants);
    }
    let mut lacks: Vec<(Instant, Lack)> = Vec::new();
    for at in instants {
        for lack in links.lacks(node, at) {
            if lacks.iter().all(|(_, held)| *held != lack) {
                lacks.push((at, lack));
            }
        }
    }
    Ok(Taken {
        term,
        lacks,
        reads: reached.into_keys().collect(),
    })
}

/// Adds to `knots` the knots of every `Piecewise` of `term`, at any depth.
fn knots_of(term: &Expanded, knots: &mut BTreeSet<Instant>) {
    term.cata(|layer: ExpandedF<()>| {
        if let ExpandedF::Kernel(KernelF::Piecewise(schedule)) = &layer {
            knots.extend(schedule.knots().iter().map(|(at, _)| *at));
        }
    });
}
