use super::{Closed, KernelF, Stage};
use crate::fpl::piecewise;
use crate::schedule::Schedule;

/// One step of the Piecewise-outermost normal form (SPEC §7, "Normal form"),
/// over a layer whose children are in normal form. `Closed::normalize` folds
/// it over a closed term.
///
/// Law 5: the normal form preserves every reading and is idempotent.
pub(crate) fn layer(layer: KernelF<Closed>) -> Closed {
    match layer {
        KernelF::Piecewise(schedule) => piecewise(schedule),
        KernelF::Shift { delta, term } => match term.into_schedule() {
            // ⟦Shift(δ, pw)⟧(now) = ⟦pw⟧(now + δ): the schedule read δ later.
            Ok(schedule) => piecewise(
                schedule
                    .shift(delta)
                    .map(|term| Closed::new(KernelF::Shift { delta, term })),
            ),
            Err(term) => Closed::new(KernelF::Shift { delta, term }),
        },
        layer @ (KernelF::Conj { .. }
        | KernelF::Least { .. }
        | KernelF::Mean { .. }
        | KernelF::Offset { .. }
        | KernelF::Gate { .. }
        | KernelF::Importance { .. }
        | KernelF::OffsetBy { .. }) => pointwise(layer),
        layer @ (KernelF::Flat { .. }
        | KernelF::Decay { .. }
        | KernelF::Curve { .. }
        | KernelF::Within { .. }
        | KernelF::After { .. }
        | KernelF::Recur { .. }
        | KernelF::Periodic { .. }
        | KernelF::Absent) => Closed::new(layer),
    }
}

/// A pointwise layer over its children's schedules: the applicative's
/// `sequence` of them, the layer applied at every instant one changes.
fn pointwise(layer: KernelF<Closed>) -> Closed {
    if !layer
        .children()
        .into_iter()
        .any(|child| schedule_of(child).is_some())
    {
        return Closed::new(layer);
    }
    let children = layer
        .children()
        .into_iter()
        .map(|child| match schedule_of(child) {
            Some(schedule) => schedule.clone(),
            None => Schedule::constant(child.clone()),
        });
    piecewise(Schedule::sequence(children).map(|values| {
        // One value per child, in `children`'s order, which is `map`'s.
        let mut values = values.into_iter();
        Closed::new(layer.map(|child| values.next().unwrap_or_else(|| child.clone())))
    }))
}

/// The schedule of the `Piecewise` at the root of `term`, where the root is
/// one.
fn schedule_of(term: &Closed) -> Option<&Schedule<Closed>> {
    let KernelF::Piecewise(schedule) = term.out() else {
        return None;
    };
    Some(schedule)
}
