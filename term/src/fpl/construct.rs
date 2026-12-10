//! The smart constructors of a term: the only path to a term that keeps
//! the bounds of SPEC §7 (SPEC §1: records are dumb data).

use chrono::Duration;

use prodrome_data::event::TodoId;
use prodrome_data::segment::Segment;

use super::{admit_span, datetime_of, err, iso, Delta, FplError, Instant, PRIORITY_POWER};
use crate::schedule::Schedule;
use crate::term::schema::Written;
use crate::term::{CurvePoint, Given, KernelF, Member, Stage, Term, TermF, DEPTH};

/// The instant, if the grammar can print it: a year in 1..=9999 (SPEC §2).
/// The literal reader accepts an instant only under this rule, so a term never
/// holds an instant that it cannot print.
pub(crate) fn admit_instant(name: &str, at: Instant) -> Result<Instant, FplError> {
    datetime_of(at).map(|_| at).map_err(|_| {
        FplError(format!(
            "{name} must be a year in 1..=9999, got {}",
            iso(at)
        ))
    })
}

fn unit(name: &str, v: f64) -> Result<f64, FplError> {
    if !(0.0..=1.0).contains(&v) {
        return err(format!("{name} must be in [0, 1], got {v}"));
    }
    Ok(v)
}

pub fn mk_flat(value: f64) -> Result<Term, FplError> {
    made(KernelF::Flat { value })
}

pub fn mk_decay(
    start: f64,
    end: f64,
    end_date: Instant,
    lead_up: Delta,
    start_date: Option<Instant>,
) -> Result<Term, FplError> {
    made(KernelF::Decay {
        start,
        end,
        end_date,
        lead_up,
        start_date,
    })
}

pub fn mk_curve(points: Vec<CurvePoint>) -> Result<Term, FplError> {
    made(KernelF::Curve { points })
}

pub fn mk_conj(terms: Vec<Term>, p: f64) -> Result<Term, FplError> {
    made(KernelF::Conj { terms, p })
}

/// It refuses an empty `terms`, so that a term reads `∅` only where it holds
/// an `Absent`.
pub fn mk_least(terms: Vec<Term>) -> Result<Term, FplError> {
    made(KernelF::Least { terms })
}

/// `Least` of the distinct `terms`, or the one term where all are equal, so
/// that a reading without a conflict keeps its form.
pub fn least_of<T: Stage>(terms: Vec<T>) -> Result<T, FplError> {
    let mut distinct: Vec<T> = Vec::with_capacity(terms.len());
    for term in terms {
        if !distinct.contains(&term) {
            distinct.push(term);
        }
    }
    match <[T; 1]>::try_from(distinct) {
        Ok([one]) => Ok(one),
        Err(many) => made(KernelF::Least { terms: many }),
    }
}

/// The weighted power mean of `members` with the exponent `p`. It refuses
/// an empty `members`, as `mk_least` does, a weight that is not finite and
/// greater than 0, and a `p` outside `[-32, 0]`, as `mk_conj` does.
pub fn mk_mean(members: Vec<Member<Term>>, p: f64) -> Result<Term, FplError> {
    made(KernelF::Mean { members, p })
}

pub fn mk_offset(delta: f64, term: Term) -> Result<Term, FplError> {
    made(KernelF::Offset { delta, term })
}

pub fn mk_gate(gate: Term, body: Term) -> Result<Term, FplError> {
    made(KernelF::Gate { gate, body })
}

/// `term` read `delta` later. It refuses a `delta` of more than 64 bits of
/// microseconds, which the grammar cannot print. A shift that leaves the time
/// axis when it is read stops at the axis's end (SPEC §7, "The time axis").
pub fn mk_shift(delta: Delta, term: Term) -> Result<Term, FplError> {
    made(KernelF::Shift { delta, term })
}

pub fn mk_within(window: Delta, p: f64, term: Term) -> Result<Term, FplError> {
    made(KernelF::Within { window, p, term })
}

pub fn mk_importance(w: f64, term: Term) -> Result<Term, FplError> {
    made(KernelF::Importance { w, term })
}

pub fn mk_offset_by(delta: Term, term: Term) -> Result<Term, FplError> {
    made(KernelF::OffsetBy { delta, term })
}

pub fn mk_after(
    event: String,
    anchor: Instant,
    term: Term,
    pending: Term,
    needs: Option<Delta>,
) -> Result<Term, FplError> {
    made(KernelF::After {
        event,
        anchor,
        term,
        pending,
        needs,
    })
}

/// `term` re-anchored to the last tending of `todo`. It refuses a `todo` that
/// breaks the rule of [`TodoId`].
pub fn mk_recur(
    todo: String,
    anchor: Instant,
    term: Term,
    pending: Term,
) -> Result<Term, FplError> {
    made(KernelF::Recur {
        todo,
        anchor,
        term,
        pending,
    })
}

/// `term` repeated every `period` from `anchor`, both ways in time. It refuses
/// a `period` that is not positive.
pub fn mk_periodic(period: Delta, anchor: Instant, term: Term) -> Result<Term, FplError> {
    made(KernelF::Periodic {
        period,
        anchor,
        term,
    })
}

/// The layer `layer` at any stage, if its fields keep the bounds of SPEC §7
/// and the term keeps the bound on the depth of its stage: the one smart
/// constructor that every `mk_*` of the kernel calls and the parse of a term
/// calls. A `Piecewise` is in normal form.
pub(crate) fn made<T: Stage>(layer: KernelF<T>) -> Result<T, FplError> {
    rebuilt(admit(layer)?).bounded().map_err(too_deep)
}

/// The refusal of a term that nests `depth` levels, deeper than the bound.
fn too_deep(depth: usize) -> FplError {
    FplError(format!(
        "a term nests at most {DEPTH} levels deep, and this one nests {depth}"
    ))
}

/// For this library's own code; no promise. A layer whose children are
/// rebuilt and whose own fields were checked when it was built: a
/// `Piecewise` in the normal form that `mk_piecewise` keeps, because a
/// rebuilt piece can be a `Piecewise`, and any other layer as it is.
#[doc(hidden)]
pub fn rebuilt<T: Stage>(layer: KernelF<T>) -> T {
    match layer {
        KernelF::Piecewise(schedule) => piecewise(schedule),
        layer => T::layer(layer),
    }
}

/// The term that a literal writes, built by its smart constructor. A call
/// is read in its literal form only, because the reader holds no body to
/// check it against (`docs/design-kernel-definitions.md`, section 2), and
/// within the bound on the depth of a term, as every other layer is.
pub(crate) fn term_of(written: Written<Term, Given>) -> Result<Term, FplError> {
    match written {
        Written::Kernel(layer) => made(layer),
        Written::Ref(todo) => mk_ref(todo),
        Written::RefIn { store, entity } => mk_ref_in(store, entity),
        Written::Call { definition, args } => Term::new(TermF::Call { definition, args })
            .bounded()
            .map_err(too_deep),
    }
}

/// The layer, if its fields keep the bounds of SPEC §7. The children are not
/// read, except to count the members of a `Least` and a `Mean`.
#[allow(clippy::too_many_lines)]
pub(crate) fn admit<A>(layer: KernelF<A>) -> Result<KernelF<A>, FplError> {
    Ok(match layer {
        KernelF::Flat { value } => KernelF::Flat {
            value: unit("Flat.value", value)?,
        },
        KernelF::Decay {
            start,
            end,
            end_date,
            lead_up,
            start_date,
        } => {
            if lead_up <= Duration::zero() {
                return err("Decay.lead_up must be positive");
            }
            let lead_up = admit_span("Decay.lead_up", lead_up)?;
            let end_date = admit_instant("Decay.end_date", end_date)?;
            let start_date = start_date
                .map(|at| admit_instant("Decay.start_date", at))
                .transpose()?;
            if start > 0.98 {
                // The pre-window value IS 0.98; a higher start would make
                // urgency DROP on window entry, breaking
                // slippage-monotonicity.
                return err(format!(
                    "Decay.start must be ≤ 0.98 (pre-window value), got {start}"
                ));
            }
            KernelF::Decay {
                start: unit("Decay.start", start)?,
                end: unit("Decay.end", end)?,
                end_date,
                lead_up,
                start_date,
            }
        }
        KernelF::Curve { points } => {
            if points.is_empty() {
                return err("Curve needs at least one point");
            }
            for pt in &points {
                let name = if pt.label.is_empty() {
                    iso(pt.at)
                } else {
                    pt.label.clone()
                };
                unit(&format!("Curve point {name}"), pt.value)?;
                admit_instant(&format!("Curve point {name}"), pt.at)?;
            }
            for pair in points.windows(2) {
                if pair[1].at <= pair[0].at {
                    return err("Curve points must be strictly increasing in time");
                }
            }
            KernelF::Curve { points }
        }
        KernelF::Conj { terms, p } => KernelF::Conj {
            terms,
            p: conjunctive("Conj.p", p)?,
        },
        KernelF::Mean { members, p } => {
            if members.is_empty() {
                return err("Mean needs a member");
            }
            for member in &members {
                // Stated as what the weight MUST be, so that a NaN is
                // refused, as for `Importance.w`.
                if !(member.weight.is_finite() && member.weight > 0.0) {
                    return err(format!(
                        "Mean member weight must be finite and greater than 0, got {}",
                        member.weight
                    ));
                }
            }
            KernelF::Mean {
                members,
                p: conjunctive("Mean.p", p)?,
            }
        }
        KernelF::Least { terms } => {
            if terms.is_empty() {
                return err("Least needs a member");
            }
            KernelF::Least { terms }
        }
        KernelF::Offset { delta, term } => {
            if !(-1.0..=1.0).contains(&delta) {
                return err(format!("Offset.delta must be in [-1, 1], got {delta}"));
            }
            KernelF::Offset { delta, term }
        }
        KernelF::Shift { delta, term } => KernelF::Shift {
            delta: admit_span("Shift.delta", delta)?,
            term,
        },
        KernelF::Within { window, p, term } => {
            if window <= Duration::zero() {
                return err("Within.window must be positive");
            }
            let window = admit_span("Within.window", window)?;
            if !(-32.0..=32.0).contains(&p) {
                return err(format!(
                    "Within.p must be in [-32, 32] (overflow guard), got {p}"
                ));
            }
            KernelF::Within { window, p, term }
        }
        KernelF::Importance { w, term } => {
            // Stated as what `w` MUST be rather than what it must not: `w <=
            // 0.0` is false for a NaN, which would have admitted the one
            // unprintable float a term can hold (§2: `inf`/`nan` are not
            // storable).
            if !(w.is_finite() && w > 0.0) {
                return err(format!("Importance.w must be positive, got {w}"));
            }
            KernelF::Importance { w, term }
        }
        KernelF::After {
            event,
            anchor,
            term,
            pending,
            needs,
        } => {
            if event.is_empty() {
                return err("After.event must name a completion event");
            }
            if let Some(n) = needs {
                if n <= Duration::zero() {
                    return err("After.needs must be positive");
                }
                admit_span("After.needs", n)?;
            }
            KernelF::After {
                event,
                anchor: admit_instant("After.anchor", anchor)?,
                term,
                pending,
                needs,
            }
        }
        KernelF::Recur {
            todo,
            anchor,
            term,
            pending,
        } => {
            TodoId::new(todo.as_str()).map_err(|e| FplError(format!("Recur.todo: {e}")))?;
            KernelF::Recur {
                todo,
                anchor: admit_instant("Recur.anchor", anchor)?,
                term,
                pending,
            }
        }
        KernelF::Periodic {
            period,
            anchor,
            term,
        } => {
            if period <= Duration::zero() {
                return err("Periodic.period must be positive");
            }
            let period = admit_span("Periodic.period", period)?;
            KernelF::Periodic {
                period,
                anchor: admit_instant("Periodic.anchor", anchor)?,
                term,
            }
        }
        KernelF::Piecewise(schedule) => {
            let (head, pieces) = schedule.into_parts();
            for (at, _) in &pieces {
                admit_instant("Piecewise instant", *at)?;
            }
            KernelF::Piecewise(Schedule::new(head, pieces).map_err(|unordered| {
                FplError(format!(
                    "piecewise instants must strictly increase: {} then {}",
                    iso(unordered.before),
                    iso(unordered.after)
                ))
            })?)
        }
        layer @ (KernelF::Gate { .. } | KernelF::OffsetBy { .. } | KernelF::Absent) => layer,
    })
}

/// The exponent `p` of a conjunctive power mean, if it lies in `[-32, 0]`:
/// at most 0, so that the mean is a conjunction, and at least −32, so that a
/// power of a value clamped to 0.001 does not overflow.
fn conjunctive(name: &str, p: f64) -> Result<f64, FplError> {
    if !(-32.0..=0.0).contains(&p) {
        return err(format!("{name} must be in [-32, 0], got {p}"));
    }
    Ok(p)
}

/// A reference to the fulfillment of todo `todo`. It refuses a `todo` that
/// breaks the rule of [`TodoId`].
pub fn mk_ref(todo: String) -> Result<Term, FplError> {
    TodoId::new(todo.as_str()).map_err(|e| FplError(format!("Ref.todo: {e}")))?;
    Ok(Term::new(TermF::Ref {
        store: None,
        entity: todo,
    }))
}

/// A qualified reference to `entity` in the prodrome that `store` names: a
/// genesis's name, or a name that the evaluator's `Stores::named` declares
/// (SPEC §7.2).
///
/// # Errors
///
/// It refuses a `store` that breaks the rule of [`TodoId`], or
/// an `entity` that breaks the rule of [`Segment`] (not empty, no `/`).
pub fn mk_ref_in(store: String, entity: String) -> Result<Term, FplError> {
    TodoId::new(store.as_str()).map_err(|e| FplError(format!("RefIn.store: {e}")))?;
    Segment::new(entity.as_str()).map_err(|e| FplError(format!("RefIn.entity: {e}")))?;
    Ok(Term::new(TermF::Ref {
        store: Some(store),
        entity,
    }))
}

/// The term with no value at any instant. It refuses nothing.
pub fn mk_absent() -> Term {
    Term::layer(KernelF::Absent)
}

/// A todo's fulfillment function from its own spec and the number of items
/// of its checklist (SPEC §6, "The todo schema's registers"). With neither a
/// spec nor an item, it returns `None`.
pub fn checklist(own: Option<Term>, items: usize) -> Result<Option<Term>, FplError> {
    if items == 0 {
        return Ok(own);
    }
    let mut leaves = Vec::with_capacity(items);
    for _ in 0..items {
        leaves.push(mk_flat(0.5)?);
    }
    let aggregate = mk_conj(leaves, PRIORITY_POWER)?;
    Ok(Some(match own {
        None => aggregate,
        Some(o) => mk_offset_by(o, aggregate)?,
    }))
}

/// A schedule of terms in normal form (SPEC §7, "Normal form"), which reads
/// as the raw schedule at every instant.
///
/// Law 5: the normal form is a unit (no pieces is the head) and a join (no
/// `Piecewise` nests), it is idempotent, and it has no two adjacent equal
/// pieces.
///
/// # Errors
///
/// It refuses two pieces whose instants do not strictly increase, and an
/// instant that the grammar cannot print.
pub fn mk_piecewise(head: Term, pieces: Vec<(Instant, Term)>) -> Result<Term, FplError> {
    made(KernelF::Piecewise(Schedule::unchecked(head, pieces)))
}

/// For this library's own code; no promise. The normal-form term of a
/// schedule of terms, at any stage.
#[doc(hidden)]
pub fn piecewise<T: Stage>(schedule: Schedule<T>) -> T {
    let normal = schedule.map(opened).join().normal();
    if normal.knots().is_empty() {
        normal.into_parts().0
    } else {
        T::layer(KernelF::Piecewise(normal))
    }
}

/// A term as the schedule it is: a `Piecewise`'s own, in normal form, and
/// any other term constant.
fn opened<T: Stage>(term: T) -> Schedule<T> {
    match term.into_schedule() {
        Ok(schedule) => piecewise(schedule)
            .into_schedule()
            .unwrap_or_else(Schedule::constant),
        Err(term) => Schedule::constant(term),
    }
}
