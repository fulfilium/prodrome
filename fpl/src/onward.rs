//! A closed term cut to the instants from one on (SPEC §7, "From an instant
//! on"; law 229).
//!
//! An application keeps the term of an item as a `Piecewise` of the item's
//! whole history, and each rewrite of the item adds a piece. A reader that
//! asks about the instants from `now` on reads no piece that ends at or
//! before `now`, unless a layer above the piece reads its child at an earlier
//! instant. [`onward`] leaves out each piece that no instant from `now` on
//! reads, so that the cost of the reader depends on the present and the
//! future of the term, and not on its past.

use prodrome_term::term::KernelF;

use crate::fpl::{Closed, Instant};
use crate::reach::{reaches, Reads};

/// `term` cut to the instants from `from` on: at each instant at or after
/// `from`, and against each environment, the result reads what `term` reads
/// (law 229).
///
/// The function walks down from the root, and it carries the first instant
/// at which each subterm can be read: the same instant beneath a pointwise
/// layer and beneath the `pending` branch of `After` and `Recur`, the
/// instant moved by `δ` beneath `Shift`, the first sample of the window
/// beneath `Within`, and the anchor beneath `Periodic` and beneath the
/// `term` branch of `After` and `Recur`.
/// A `Piecewise` keeps the piece in force at that instant and each later
/// piece, and it reads each piece from its own start. A `Piecewise` left with
/// one piece is that piece. The function does not visit a piece that it
/// leaves out, so its cost depends only on what it keeps.
///
/// The cut of a cut is the cut at the later instant: for `from <= t`,
/// `onward(&onward(term, from), t) == onward(term, t)`. So a reader that
/// cuts its term first answers for a cut term what it answers for the term.
#[must_use]
pub fn onward(term: &Closed, from: Instant) -> Closed {
    match reaches(term.out()) {
        Reads::Pieces(schedule) => {
            let kept = schedule
                .onward(from)
                .map(|(start, piece)| onward(piece, start));
            if kept.knots().is_empty() {
                kept.into_parts().0
            } else {
                Closed::new(KernelF::Piecewise(kept))
            }
        }
        Reads::Children(layer) => {
            Closed::new(layer.map(|(child, reach)| onward(child, reach.reads_from(from))))
        }
    }
}
