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

use std::collections::BTreeMap;
use std::fmt;

use prodrome_term::schedule::Schedule;
use prodrome_term::term::{Term, DEPTH};

use crate::chain;
use crate::fpl::{iso, piecewise, Closed, Env, FplError, Instant, FIRST};
use crate::link::{Links, Standing};
use crate::node::Node;
use crate::unknown::Unknown;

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
}

/// The snapshot of `node` in the set of `links`: the term that reads, at
/// every instant and against no environment, what the link of `node` in
/// that set reads under the environment of its member.
///
/// The term holds no `Ref`, no `RefIn` and no `Call`, and no `After` or
/// `Recur`: the compiler resolves them against the member's environment
/// (SPEC §7.1), without the final normal form of [`chain::compile`], which
/// can move a knot outside the years that the grammar prints. Each layer is
/// rebuilt by its smart constructor ([`Closed::printable`]), so the term
/// prints, and its print parses to the same term.
///
/// # Errors
///
/// The first stretch, in time, on which the node is on a loop or does not
/// link; else a term deeper than [`DEPTH`]; else the refusal of a smart
/// constructor.
pub fn snapshot(links: &mut Links<'_>, node: &Node) -> Result<Term, Unsnapped> {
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
    let knots = knots
        .iter()
        .enumerate()
        .map(|(index, (at, standing))| Ok((*at, close(index + 1, standing)?)))
        .collect::<Result<BTreeMap<Instant, Closed>, Unsnapped>>()?;
    let whole = piecewise(Schedule::of(head, knots));
    if whole.depth() > DEPTH {
        return Err(Unsnapped::TooDeep(whole.depth()));
    }
    whole.printable().map_err(Unsnapped::Unprintable)
}
