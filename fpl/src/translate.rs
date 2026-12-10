//! The translation of the terms that the command line writes into leaves of
//! a todo's own state under an offset (`docs/design-plan-value.md`, section
//! 10.5). A program applies it to the course of a stored todo, so that the
//! todo keeps its meaning in a plan whose leaves hold only the todo's own
//! state.

use prodrome_term::term::{Closed, KernelF};

/// The leaf of the todo's own state, under the offset of its importance,
/// that reads as the authored term `term`:
///
/// - a priority `Flat(p)` becomes `Offset(p, Flat(0))`, which reads `p` at
///   every instant;
/// - a deadline `Decay(s, e, D, L)` becomes `Offset(e, Decay((s − e)/(1 −
///   e), 0, D, L))`, with the same `start_date`. It reads as the decay, except
///   before the lead-up, where it reads `0.98 + 0.02·e` in place of 0.98
///   (law 154).
///
/// It returns `None` for every other term, and for a decay whose leaf the
/// smart constructors refuse: a decay that rises (`s < e`) or ends at 1.
#[must_use]
pub fn translate(term: &Closed) -> Option<Closed> {
    let offset = |delta: f64, leaf: KernelF<Closed>| {
        let term = Closed::checked(leaf).ok()?;
        Closed::checked(KernelF::Offset { delta, term }).ok()
    };
    match term.out() {
        KernelF::Flat { value } => offset(*value, KernelF::Flat { value: 0.0 }),
        KernelF::Decay {
            start,
            end,
            end_date,
            lead_up,
            start_date,
        } => offset(
            *end,
            KernelF::Decay {
                start: (start - end) / (1.0 - end),
                end: 0.0,
                end_date: *end_date,
                lead_up: *lead_up,
                start_date: *start_date,
            },
        ),
        KernelF::Curve { .. }
        | KernelF::Conj { .. }
        | KernelF::Least { .. }
        | KernelF::Mean { .. }
        | KernelF::Offset { .. }
        | KernelF::Gate { .. }
        | KernelF::Shift { .. }
        | KernelF::Within { .. }
        | KernelF::Importance { .. }
        | KernelF::After { .. }
        | KernelF::Recur { .. }
        | KernelF::Periodic { .. }
        | KernelF::Piecewise(_)
        | KernelF::OffsetBy { .. }
        | KernelF::Absent => None,
    }
}
