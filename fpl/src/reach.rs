//! Where a layer of the kernel reads each of its children, relative to the
//! instant at which a reader reads the layer (SPEC §7). [`reading`] is the one
//! function that says so. The evaluator, the explanation, the enclosure of
//! [`crate::observe`], the breakpoints, the walk of a link
//! ([`crate::walk::Read::modes`]) and the cut of a term to the instants from
//! one on ([`crate::onward::onward`]) read children through it.

use prodrome_term::schedule::Schedule;
use prodrome_term::term::KernelF;

use crate::fpl::{advance, phase, within_instants, Delta, Instant};

/// The instants at which a layer read at an instant `t` reads one child.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Reach {
    /// At `t` itself: each child of a pointwise layer, the piece of a
    /// `Piecewise`, and the `pending` branch of `After` and `Recur`.
    Same,
    /// At `t` moved by the span: the child of `Shift`.
    Moved(Delta),
    /// At the samples of the window from `t`: the child of `Within`.
    Window(Delta),
    /// At `t` folded onto the cycle that starts at the anchor: the child of
    /// `Periodic`.
    Folded { period: Delta, anchor: Instant },
    /// At `t − (s − anchor)`, where `s`, a completion or a tending, is at or
    /// before `t`: the `term` branch of `After` and `Recur`. [`Reach::slid`]
    /// gives the reach for a known `s`.
    Slid { anchor: Instant },
}

impl Reach {
    /// The first instant at which a layer read at `now` reads the child. A
    /// slide that no `s` binds moves nothing.
    pub(crate) fn first(self, now: Instant) -> Instant {
        match self {
            Reach::Same | Reach::Window(_) | Reach::Slid { .. } => now,
            Reach::Moved(delta) => advance(now, delta),
            Reach::Folded { period, anchor } => phase(period, anchor, now),
        }
    }

    /// Every instant at which a layer read at `now` reads the child, in the
    /// order of the layer's reading.
    pub(crate) fn instants(self, now: Instant) -> impl Iterator<Item = Instant> {
        let samples = match self {
            Reach::Window(window) => Some(within_instants(now, window)),
            Reach::Same | Reach::Moved(_) | Reach::Folded { .. } | Reach::Slid { .. } => None,
        };
        let single = samples.is_none().then(|| self.first(now));
        samples.into_iter().flatten().chain(single)
    }

    /// The reach of a `Slid` child for the completion or tending `since`: a
    /// move by `anchor − since`. Each other reach is its own.
    pub(crate) fn slid(self, since: Instant) -> Reach {
        match self {
            Reach::Slid { anchor } => Reach::Moved(anchor - since),
            Reach::Same | Reach::Moved(_) | Reach::Window(_) | Reach::Folded { .. } => self,
        }
    }

    /// An instant at or before each instant at which a layer read at `from`
    /// or later reads the child. Each motion of an instant stops at the end
    /// of the axis, so it is monotone, and the instant of `from` is the least.
    pub(crate) fn reads_from(self, from: Instant) -> Instant {
        match self {
            Reach::Same => from,
            Reach::Moved(delta) => advance(from, delta),
            Reach::Window(window) => within_instants(from, window).fold(from, Instant::min),
            Reach::Folded { anchor, .. } | Reach::Slid { anchor } => anchor,
        }
    }
}

/// A layer as [`reaches`] gives it: the schedule of a `Piecewise`, whose
/// pieces the caller reads, or the layer with each child paired with `R`.
pub(crate) enum Reads<'a, A, R> {
    /// A `Piecewise`, which reads each piece in its own stretch, at the
    /// instant of the layer.
    Pieces(&'a Schedule<A>),
    /// Any other layer, with each child paired with `R`.
    Children(KernelF<(&'a A, R)>),
}

/// `layer` split as [`Reads`] has it, for a caller that reads the pieces of a
/// `Piecewise` by its own rule.
pub(crate) fn reaches<A>(layer: &KernelF<A>) -> Reads<'_, A, Reach> {
    if let KernelF::Piecewise(schedule) = layer {
        Reads::Pieces(schedule)
    } else {
        Reads::Children(reading(layer))
    }
}

/// `layer` with each child paired with the instants at which the layer reads
/// it.
pub(crate) fn reading<A>(layer: &KernelF<A>) -> KernelF<(&A, Reach)> {
    match layer {
        KernelF::Shift { delta, term } => KernelF::Shift {
            delta: *delta,
            term: (term, Reach::Moved(*delta)),
        },
        KernelF::Within { window, p, term } => KernelF::Within {
            window: *window,
            p: *p,
            term: (term, Reach::Window(*window)),
        },
        KernelF::Periodic {
            period,
            anchor,
            term,
        } => KernelF::Periodic {
            period: *period,
            anchor: *anchor,
            term: (
                term,
                Reach::Folded {
                    period: *period,
                    anchor: *anchor,
                },
            ),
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
            term: (term, Reach::Slid { anchor: *anchor }),
            pending: (pending, Reach::Same),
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
            term: (term, Reach::Slid { anchor: *anchor }),
            pending: (pending, Reach::Same),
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
        | KernelF::OffsetBy { .. }
        | KernelF::Piecewise(_)) => layer.map(|child| (child, Reach::Same)),
    }
}
