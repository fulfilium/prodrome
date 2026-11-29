use super::{KernelF, Stage, Term, TermF};
use crate::fpl::piecewise;
use crate::schedule::Schedule;

/// The term in Piecewise-outermost normal form (SPEC §7, "Normal form"). A
/// reference is a leaf of the form.
///
/// Law 5: `normalize` preserves every reading and is idempotent.
pub fn normalize(term: &Term) -> Term {
    term.cata(|layer| match layer {
        TermF::Kernel(layer) => self::layer(layer),
        layer @ TermF::Ref { .. } => Term::new(layer),
    })
}

/// One step of the normal form, over a layer whose children are in normal
/// form, at any stage.
pub(crate) fn layer<T: Stage>(layer: KernelF<T>) -> T {
    match layer {
        KernelF::Piecewise(schedule) => piecewise(schedule),
        KernelF::Shift { delta, term } => match term.into_schedule() {
            // ⟦Shift(δ, pw)⟧(now) = ⟦pw⟧(now + δ): the schedule read δ later.
            Ok(schedule) => piecewise(
                schedule
                    .shift(delta)
                    .map(|term| T::layer(KernelF::Shift { delta, term })),
            ),
            Err(term) => T::layer(KernelF::Shift { delta, term }),
        },
        layer @ (KernelF::Conj { .. }
        | KernelF::Least { .. }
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
        | KernelF::Absent) => T::layer(layer),
    }
}

/// A pointwise layer over its children's schedules: the applicative's
/// `sequence` of them, the layer applied at every instant one changes.
fn pointwise<T: Stage>(layer: KernelF<T>) -> T {
    if !layer
        .children()
        .into_iter()
        .any(|child| child.schedule().is_some())
    {
        return T::layer(layer);
    }
    let children = layer
        .children()
        .into_iter()
        .map(|child| match child.schedule() {
            Some(schedule) => schedule.clone(),
            None => Schedule::constant(child.clone()),
        });
    piecewise(Schedule::sequence(children).map(|values| {
        // One value per child, in `children`'s order, which is `map`'s.
        let mut values = values.into_iter();
        T::layer(layer.map(|child| values.next().unwrap_or_else(|| child.clone())))
    }))
}
