//! A map over the fields of a layer that are not children: from the
//! scalars of one stage to the scalars of another. Filling the parameters of
//! a body with its arguments is such a map
//! (`docs/design-kernel-definitions.md`, section 3).

use super::scalars::Scalars;
use super::{CurvePoint, KernelF, Member};
use crate::schedule::Schedule;

/// A map from each field of `S` to the field of `T` of the same kind, which
/// can fail. The map also builds the schedule of a `Piecewise` from its
/// mapped knots, because only it knows whether the instants of `T` are
/// ordered and must be checked.
pub(crate) trait FieldsMap<S: Scalars, T: Scalars> {
    type Error;

    fn number(&mut self, number: S::Number) -> Result<T::Number, Self::Error>;
    fn at(&mut self, at: S::At) -> Result<T::At, Self::Error>;
    fn span(&mut self, span: S::Span) -> Result<T::Span, Self::Error>;
    fn entity(&mut self, entity: S::Entity) -> Result<T::Entity, Self::Error>;

    /// The schedule of `head` and `knots`, whose instants the map gave.
    fn schedule<A>(
        &mut self,
        head: A,
        knots: Vec<(T::At, A)>,
    ) -> Result<Schedule<A, T>, Self::Error>;
}

impl<A, S: Scalars> KernelF<A, S> {
    /// The layer with each field that is not a child mapped by `map`, in
    /// declaration order; it stops at the first error. The children are
    /// moved as they are.
    pub(crate) fn map_fields<T: Scalars, M: FieldsMap<S, T>>(
        self,
        map: &mut M,
    ) -> Result<KernelF<A, T>, M::Error> {
        Ok(match self {
            KernelF::Flat { value } => KernelF::Flat {
                value: map.number(value)?,
            },
            KernelF::Decay {
                start,
                end,
                end_date,
                lead_up,
                start_date,
            } => KernelF::Decay {
                start: map.number(start)?,
                end: map.number(end)?,
                end_date: map.at(end_date)?,
                lead_up: map.span(lead_up)?,
                start_date: start_date.map(|at| map.at(at)).transpose()?,
            },
            KernelF::Curve { points } => KernelF::Curve {
                points: points
                    .into_iter()
                    .map(|point| {
                        Ok(CurvePoint {
                            at: map.at(point.at)?,
                            value: map.number(point.value)?,
                            label: point.label,
                        })
                    })
                    .collect::<Result<_, _>>()?,
            },
            KernelF::Conj { terms, p } => KernelF::Conj {
                terms,
                p: map.number(p)?,
            },
            KernelF::Least { terms } => KernelF::Least { terms },
            KernelF::Mean { members, p } => KernelF::Mean {
                members: members
                    .into_iter()
                    .map(|member| {
                        Ok(Member {
                            weight: map.number(member.weight)?,
                            term: member.term,
                        })
                    })
                    .collect::<Result<_, _>>()?,
                p: map.number(p)?,
            },
            KernelF::Offset { delta, term } => KernelF::Offset {
                delta: map.number(delta)?,
                term,
            },
            KernelF::Gate { gate, body } => KernelF::Gate { gate, body },
            KernelF::Shift { delta, term } => KernelF::Shift {
                delta: map.span(delta)?,
                term,
            },
            KernelF::Within { window, p, term } => KernelF::Within {
                window: map.span(window)?,
                p: map.number(p)?,
                term,
            },
            KernelF::Importance { w, term } => KernelF::Importance {
                w: map.number(w)?,
                term,
            },
            KernelF::After {
                event,
                anchor,
                term,
                pending,
                needs,
            } => KernelF::After {
                event: map.entity(event)?,
                anchor: map.at(anchor)?,
                term,
                pending,
                needs: needs.map(|span| map.span(span)).transpose()?,
            },
            KernelF::Recur {
                todo,
                anchor,
                term,
                pending,
            } => KernelF::Recur {
                todo: map.entity(todo)?,
                anchor: map.at(anchor)?,
                term,
                pending,
            },
            KernelF::Periodic {
                period,
                anchor,
                term,
            } => KernelF::Periodic {
                period: map.span(period)?,
                anchor: map.at(anchor)?,
                term,
            },
            KernelF::Piecewise(schedule) => {
                let (head, knots) = schedule.into_parts();
                let knots = knots
                    .into_iter()
                    .map(|(at, piece)| Ok((map.at(at)?, piece)))
                    .collect::<Result<_, _>>()?;
                KernelF::Piecewise(map.schedule(head, knots)?)
            }
            KernelF::OffsetBy { delta, term } => KernelF::OffsetBy { delta, term },
            KernelF::Absent => KernelF::Absent,
        })
    }
}
