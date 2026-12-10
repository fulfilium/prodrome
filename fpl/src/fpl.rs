//! FPL's one evaluator (SPEC §7). The terms and their constructors are in
//! the module that this module re-exports.
//!
//! The code is a port of the reference `fpl.py`, checked against
//! `conformance/fpl.py`. The port keeps the reference's order of arithmetic,
//! because the vectors hold the reference's floats.

use std::collections::BTreeMap;
use std::convert::Infallible;

pub use crate::lack::Lack;
pub use crate::link::{link, link_term, Linked, Links, Standing};
pub use crate::mean::weighted_power_mean;
pub use crate::node::{Node, Prodrome};
pub use crate::snapshot::{nesting, snapshot, Stretch, Taken, Unsnapped, TERM_NESTING};
pub use crate::stores::{Library, Member, Stores};
pub use crate::unknown::{Nesting, Unknown};
pub use crate::walk::{lacks, loop_path, returns, steps, First, Path, Read, Step};
pub use prodrome_term::fpl::*;
use prodrome_term::schedule::Schedule;
use prodrome_term::term::schema::{self, Fields, Slot};
pub use prodrome_term::term::Closed;
use prodrome_term::term::{self as kernel, CurvePoint, KernelF};

use span::{ratio, rem_euclid, within_instants};

mod span;

/// The number of intervals of a `Within` window, which `Within` samples at 65
/// evenly spaced points (SPEC §7).
pub const WITHIN_SAMPLES: i64 = 64;

// --- §7 closed terms -------------------------------------------------------

/// Whether `term` holds an `Absent`, which is the only way that a closed term
/// reads `∅`.
pub fn holds_absent(term: &Closed) -> bool {
    term.any(|node| matches!(node, KernelF::Absent))
}

// --- §7 semantics -----------------------------------------------------------

/// The power mean of `values` with exponent `p`, as SPEC §7 defines it for
/// `Conj`, ported from `powerMean` in `utility.typ` with its summation order.
///
/// It is [`weighted_power_mean`] with every weight 1, over the values
/// clamped to at least 0.001, and 0.5 for no value. The clamp is a floor,
/// not the slack form.
pub fn power_mean(values: &[f64], p: f64) -> f64 {
    mean(values.iter().map(|v| (1.0, Some(*v))), p).unwrap_or(0.5)
}

/// The power mean that `Mean` reads, with exponent `p`, of the members
/// that have a value, each a weight and a value: [`weighted_power_mean`]
/// over the values clamped to at least 0.001, and `∅` where no member has
/// a value. With every weight 1 it is the power mean of `Conj`.
pub(crate) fn mean(members: impl IntoIterator<Item = (f64, Option<f64>)>, p: f64) -> Option<f64> {
    weighted_power_mean(
        members
            .into_iter()
            .filter_map(|(weight, value)| Some((weight, value?.max(0.001)))),
        p,
    )
}

/// The offset `[φ]_δ` in its corrected form, `x·(1−|δ|) + max(0, δ)`.
pub fn offset(x: f64, delta: f64) -> f64 {
    x * (1.0 - delta.abs()) + 0.0f64.max(delta)
}

fn eval_decay(
    start: f64,
    end: f64,
    end_date: Instant,
    lead_up: Delta,
    start_date: Option<Instant>,
    now: Instant,
) -> f64 {
    if let Some(sd) = start_date {
        if sd > now {
            return 1.0;
        }
    }
    let window_start = retreat(end_date, lead_up);
    if window_start > now {
        return 0.98;
    }
    if now > end_date {
        return end;
    }
    let frac = ratio(now - window_start, lead_up);
    (start - end) * (1.0 - frac) + end
}

fn eval_curve(points: &[CurvePoint], now: Instant) -> f64 {
    let first = &points[0];
    if now <= first.at {
        return first.value;
    }
    for pair in points.windows(2) {
        let (a, b) = (&pair[0], &pair[1]);
        if now <= b.at {
            let frac = ratio(now - a.at, b.at - a.at);
            return a.value + (b.value - a.value) * frac;
        }
    }
    points[points.len() - 1].value
}

/// The bindings of `event` as of `now`, one reading for each candidate.
///
/// A binding dated after `now` is not in force yet: reading it would let a
/// later completion change an earlier moment.
pub fn bound<'e>(
    env: &'e Env,
    event: &str,
    now: Instant,
) -> impl Iterator<Item = Option<Outcome>> + 'e {
    let held = env.outcomes.get(event);
    held.is_none().then_some(None).into_iter().chain(
        held.into_iter()
            .flatten()
            .map(move |o| o.filter(|o| o.at() <= now)),
    )
}

/// The latest tending of `todo` at or before `now`.
pub fn last_tended(env: &Env, todo: &str, now: Instant) -> Option<Instant> {
    env.tended.get(todo)?.range(..=now).next_back().copied()
}

/// The instant at which a `Periodic` reads its body: `now` folded into
/// `[anchor, anchor + period)` by a Euclidean remainder, also before `anchor`.
pub fn phase(period: Delta, anchor: Instant, now: Instant) -> Instant {
    advance(anchor, rem_euclid(now - anchor, period))
}

/// A conjunction's reading: the power mean over the members that have a
/// value, `∅` when none do. `Conj([])` keeps its stored meaning of 0.5 — it
/// has no member to be absent — so only a conjunction whose members are all
/// absent is `∅`.
fn conj(values: &[Option<f64>], p: f64) -> Option<f64> {
    match values {
        [] => Some(power_mean(&[], p)),
        values => mean(values.iter().map(|value| (1.0, *value)), p),
    }
}

/// The fulfillment of a closed term at `now` against `env`, with `None` for
/// `∅` (SPEC §7).
pub fn fulfillment(term: &Closed, now: Instant, env: &Env) -> Option<f64> {
    eval(term, now, env)
}

impl Linked {
    /// What the link reads at `now` against `env`: the fulfillment of the
    /// closed term in force, `OnLoop` where the node is on a loop, and the
    /// unknown nodes where it does not link. A reader of a value reads a
    /// loop as `∅` (SPEC §7.2).
    #[must_use]
    pub fn fulfillment(&self, now: Instant, env: &Env) -> Standing<Option<f64>> {
        self.at(now).map(|closed| fulfillment(closed, now, env))
    }

    /// The explanation of the link at `now` (SPEC §7, "Explain"): the
    /// standing in force, with the explanation of the closed term where it
    /// holds one.
    #[must_use]
    pub fn explained(&self, now: Instant, env: &Env) -> Standing<Explanation> {
        self.at(now).map(|closed| explained(closed, now, env))
    }
}

/// The evaluator proper, over the subterms of a [`Closed`].
pub(crate) fn eval(term: &Closed, now: Instant, env: &Env) -> Option<f64> {
    let read = &mut |child: &Closed, at: Instant| Ok::<_, Infallible>(eval(child, at, env));
    match eval_layer(term.out(), now, env, read) {
        Ok(value) => value,
        Err(never) => match never {},
    }
}

/// The least of the values that are numbers, `∅` where none is: how `Least`
/// and a conflict of `After` read, in the order of the members.
fn least<E>(values: impl Iterator<Item = Result<Option<f64>, E>>) -> Result<Option<f64>, E> {
    let mut least: Option<f64> = None;
    for value in values {
        least = match (least, value?) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
    }
    Ok(least)
}

/// The evaluator of SPEC §7 at one layer of the kernel, with each child
/// read at an instant by `read`. The evaluation of a [`Closed`] term reads
/// each child by this function again. The definition of a standing (feature
/// `oracle`) reads a term that holds references, and reads each reference
/// itself.
pub(crate) fn eval_layer<A, E>(
    layer: &KernelF<A>,
    now: Instant,
    env: &Env,
    read: &mut impl FnMut(&A, Instant) -> Result<Option<f64>, E>,
) -> Result<Option<f64>, E> {
    Ok(match layer {
        KernelF::Flat { value } => Some(*value),
        KernelF::Decay {
            start,
            end,
            end_date,
            lead_up,
            start_date,
        } => Some(eval_decay(
            *start,
            *end,
            *end_date,
            *lead_up,
            *start_date,
            now,
        )),
        KernelF::Curve { points } => Some(eval_curve(points, now)),
        KernelF::Absent => None,
        KernelF::Conj { terms, p } => {
            let vs = terms
                .iter()
                .map(|t| read(t, now))
                .collect::<Result<Vec<_>, _>>()?;
            conj(&vs, *p)
        }
        KernelF::Least { terms } => least(terms.iter().map(|t| read(t, now)))?,
        KernelF::Mean { members, p } => {
            let members = members
                .iter()
                .map(|member| Ok((member.weight, read(&member.term, now)?)))
                .collect::<Result<Vec<_>, _>>()?;
            mean(members, *p)
        }
        KernelF::Offset { delta, term } => read(term, now)?.map(|x| offset(x, *delta)),
        // An absent gate is no gate; an absent body is `∅`.
        KernelF::Gate { gate, body } => match read(body, now)? {
            None => None,
            Some(body) => Some(read(gate, now)?.map_or(body, |gate| (1.0 - gate).max(body))),
        },
        KernelF::Shift { delta, term } => read(term, advance(now, *delta))?,
        KernelF::Within { window, p, term } => {
            let vs = within_instants(now, *window)
                .map(|at| read(term, at))
                .collect::<Result<Vec<_>, _>>()?;
            conj(&vs, *p)
        }
        KernelF::Importance { w, term } => read(term, now)?.map(|x| x.powf(*w)),
        // A conflict reads as its most urgent candidate.
        KernelF::After {
            event,
            anchor,
            term,
            pending,
            ..
        } => least(bound(env, event, now).map(|binding| match binding {
            None => read(pending, now),
            // The body slides by the slippage: authored against `anchor`,
            // re-anchored to the actual completion.
            Some(Outcome::Completed(done)) => read(term, retreat(now, done - *anchor)),
            // Moot AS PRICING — reporting must surface it (§7, After).
            Some(Outcome::Cancelled(_)) => Ok(Some(1.0)),
        }))?,
        KernelF::Recur {
            todo,
            anchor,
            term,
            pending,
        } => match last_tended(env, todo, now) {
            None => read(pending, now)?,
            // After's slide, from the last pass instead of the completion.
            Some(tended) => read(term, retreat(now, tended - *anchor))?,
        },
        KernelF::Periodic {
            period,
            anchor,
            term,
        } => read(term, phase(*period, *anchor, now))?,
        KernelF::Piecewise(schedule) => read(schedule.at(now), now)?,
        // An absent offset is no offset; an absent term is `∅`.
        KernelF::OffsetBy { delta, term } => match read(term, now)? {
            None => None,
            Some(x) => Some(read(delta, now)?.map_or(x, |delta| offset(x, delta))),
        },
    })
}

// --- The explanation: Cofree KernelF Annotation -----------------------------

/// The Minimum Fulfillment Bound (Theorem IV.1): the floor that a composed
/// p-mean score proves about its worst direct member.
///
/// Apply it to one node at a time, because the flat bound is unsound across
/// the levels of a nested composition. The reference refuses `n < 1`; this
/// function is total and returns 1.0 for `n == 0`.
pub fn min_fulfillment(composed: f64, n: usize, p: f64) -> f64 {
    let nf = n as f64;
    if p == 0.0 {
        return composed.powf(nf);
    }
    let inner = nf * composed.powf(p) - (nf - 1.0);
    if inner > 0.0 {
        inner.powf(1.0 / p)
    } else {
        0.0
    }
}

/// Each member's share of responsibility for the p-mean it composes into,
/// `eᵢ = (1/n)·(xᵢ/M)ᵖ`; the shares sum to 1.
///
/// It applies the clamp of [`power_mean`] to the values, so that the shares
/// describe the number that `power_mean` returns.
pub fn member_shares(values: &[f64], p: f64) -> Vec<f64> {
    if values.is_empty() {
        return vec![];
    }
    let n = values.len();
    if p == 0.0 {
        return vec![1.0 / n as f64; n];
    }
    let m = power_mean(values, p);
    values
        .iter()
        .map(|v| (1.0 / n as f64) * (v.max(0.001) / m).powf(p))
        .collect()
}

/// A note's leaf: the scalars an explanation carries beside its value.
#[derive(Debug, Clone, PartialEq)]
pub enum Scalar {
    Text(String),
    Float(f64),
    Int(i64),
    Bool(bool),
}

/// The reference's `Note` as a closed type:
/// `Scalar | tuple[Scalar, …] | tuple[Mapping[str, Scalar], …]`.
#[derive(Debug, Clone, PartialEq)]
pub enum Note {
    One(Scalar),
    Many(Vec<Scalar>),
    Maps(Vec<BTreeMap<String, Scalar>>),
}

/// The term's own shape, with each node carrying its notes and its
/// fulfillment at the moment the parent used it (SPEC §7, "Explain").
///
/// A `Piecewise` node is the one exception to the shape: its `head` slot
/// holds the explanation of the piece in force, its `pieces` are empty, and
/// its notes hold the size and the start of the schedule.
#[derive(Debug, Clone, PartialEq)]
pub struct Explanation {
    pub value: Option<f64>,
    pub notes: BTreeMap<String, Note>,
    pub node: Box<KernelF<Explanation>>,
}

fn iso_note(t: Instant) -> Note {
    Note::One(Scalar::Text(iso(t)))
}

/// A field's key in the notes and on the wire: camelCase, with the suffix
/// `Hours` for a span.
pub fn wire_key(name: &str, span: bool) -> String {
    let mut words = name.split('_');
    let mut key = words.next().unwrap_or_default().to_owned();
    for word in words {
        let mut chars = word.chars();
        key.extend(chars.next().map(|c| c.to_ascii_uppercase()));
        key.push_str(chars.as_str());
    }
    if span {
        key.push_str("Hours");
    }
    key
}

/// A leaf field as a note's scalar, or `None` for an unset optional field,
/// an empty text, and a field that is not a leaf: a child, a list of
/// children or of rows, and the arguments of a call.
pub fn scalar<A>(slot: &Slot<A>) -> Option<Scalar> {
    match slot {
        Slot::Real(value) => Some(Scalar::Float(*value)),
        Slot::At(t) => Some(Scalar::Text(iso(*t))),
        Slot::Span(d) => Some(Scalar::Float(hours(*d))),
        Slot::Text(text) => (!text.is_empty()).then(|| Scalar::Text(text.clone())),
        Slot::Hash(hash) => Some(Scalar::Text(hash.to_hex())),
        Slot::Nothing
        | Slot::Child(_)
        | Slot::Children(_)
        | Slot::Rows(_, _)
        | Slot::Arguments(_) => None,
        Slot::Arg(never) => match *never {},
    }
}

/// Every leaf field, keyed by [`wire_key`].
pub fn scalars<A>(fields: &Fields<A>) -> BTreeMap<String, Scalar> {
    fields
        .iter()
        .filter_map(|(name, slot)| {
            Some((wire_key(name, matches!(slot, Slot::Span(_))), scalar(slot)?))
        })
        .collect()
}

/// The layer's own fields as notes; its subterms are explained, not noted.
fn scalar_notes(term: &Closed) -> BTreeMap<String, Note> {
    let (_, fields) = schema::kernel_fields(term.out());
    fields
        .iter()
        .filter_map(|(name, slot)| {
            let note = match slot {
                Slot::Rows(_, rows) if !slot.holds_term() => {
                    Note::Maps(rows.iter().map(scalars).collect())
                }
                leaf => Note::One(scalar(leaf)?),
            };
            Some((wire_key(name, matches!(slot, Slot::Span(_))), note))
        })
        .collect()
}

/// The explanation of `term` at `now`: the term's shape, with each node
/// carrying its fulfillment at the instant at which its parent used it (SPEC
/// §7, "Explain").
pub fn explained(term: &Closed, now: Instant, env: &Env) -> Explanation {
    explain(term, now, env)
}

fn explain(term: &Closed, now: Instant, env: &Env) -> Explanation {
    let value = eval(term, now, env);
    let mut notes = scalar_notes(term);
    let node: KernelF<Explanation> = match term.out() {
        KernelF::Flat { value } => KernelF::Flat { value: *value },
        KernelF::Decay {
            start,
            end,
            end_date,
            lead_up,
            start_date,
        } => KernelF::Decay {
            start: *start,
            end: *end,
            end_date: *end_date,
            lead_up: *lead_up,
            start_date: *start_date,
        },
        KernelF::Curve { points } => KernelF::Curve {
            points: points.clone(),
        },
        KernelF::Conj { terms, p } => {
            let kids: Vec<Explanation> = terms.iter().map(|t| explain(t, now, env)).collect();
            // An absent member bears no share, and a conjunction with no value apportions nothing.
            if let Some(value) = value {
                let vs: Vec<f64> = kids.iter().filter_map(|k| k.value).collect();
                notes.insert(
                    "certifies".into(),
                    Note::One(Scalar::Float(min_fulfillment(value, vs.len(), *p))),
                );
                let mut shares = member_shares(&vs, *p).into_iter();
                notes.insert(
                    "shares".into(),
                    Note::Many(
                        kids.iter()
                            .map(|k| {
                                Scalar::Float(match k.value {
                                    Some(_) => shares.next().expect("one share per value"),
                                    None => 0.0,
                                })
                            })
                            .collect(),
                    ),
                );
            }
            KernelF::Conj { terms: kids, p: *p }
        }
        KernelF::Least { terms } => KernelF::Least {
            terms: terms.iter().map(|t| explain(t, now, env)).collect(),
        },
        KernelF::Mean { members, p } => KernelF::Mean {
            members: members
                .iter()
                .map(|member| kernel::Member {
                    weight: member.weight,
                    term: explain(&member.term, now, env),
                })
                .collect(),
            p: *p,
        },
        KernelF::Offset { delta, term } => KernelF::Offset {
            delta: *delta,
            term: explain(term, now, env),
        },
        KernelF::Importance { w, term } => KernelF::Importance {
            w: *w,
            term: explain(term, now, env),
        },
        KernelF::Gate { gate, body } => KernelF::Gate {
            gate: explain(gate, now, env),
            body: explain(body, now, env),
        },
        KernelF::OffsetBy { delta, term } => KernelF::OffsetBy {
            delta: explain(delta, now, env),
            term: explain(term, now, env),
        },
        KernelF::Shift { delta, term } => KernelF::Shift {
            delta: *delta,
            term: explain(term, advance(now, *delta), env),
        },
        KernelF::Within { window, p, term } => {
            // The peak is over the samples that have a value, as the mean is; with none, `now`.
            let sampled: Vec<(Instant, f64)> = within_instants(now, *window)
                .filter_map(|t| eval(term, t, env).map(|v| (t, v)))
                .collect();
            let vs: Vec<f64> = sampled.iter().map(|(_, v)| *v).collect();
            let shares = member_shares(&vs, *p);
            // `max(range(n), key=…)` keeps the FIRST maximal index.
            let mut peak = 0usize;
            for (i, s) in shares.iter().enumerate() {
                if *s > shares[peak] {
                    peak = i;
                }
            }
            let at = match sampled.get(peak) {
                Some((at, _)) => {
                    notes.insert("peakAt".into(), iso_note(*at));
                    notes.insert("peakShare".into(), Note::One(Scalar::Float(shares[peak])));
                    *at
                }
                None => now,
            };
            KernelF::Within {
                window: *window,
                p: *p,
                term: explain(term, at, env),
            }
        }
        KernelF::After {
            event,
            anchor,
            term,
            pending,
            needs,
        } => {
            let reading = |binding: &Option<Outcome>| match binding {
                None => eval(pending, now, env),
                Some(Outcome::Completed(done)) => eval(term, retreat(now, *done - *anchor), env),
                Some(Outcome::Cancelled(_)) => Some(1.0),
            };
            let urgent = bound(env, event, now)
                .reduce(|a, b| match (reading(&a), reading(&b)) {
                    (Some(x), Some(y)) if y < x => b,
                    (None, Some(_)) => b,
                    _ => a,
                })
                .flatten();
            let (label, at) = match urgent {
                None => ("pending", now),
                // The slippage the parent applied.
                Some(Outcome::Completed(done)) => ("completed", retreat(now, done - *anchor)),
                Some(Outcome::Cancelled(_)) => ("cancelled", now),
            };
            notes.insert("bound".into(), Note::One(Scalar::Text(label.to_string())));
            KernelF::After {
                event: event.clone(),
                anchor: *anchor,
                term: explain(term, at, env),
                pending: explain(pending, now, env),
                needs: *needs,
            }
        }
        KernelF::Recur {
            todo,
            anchor,
            term,
            pending,
        } => {
            let at = match last_tended(env, todo, now) {
                None => {
                    notes.insert("bound".into(), Note::One(Scalar::Text("pending".into())));
                    now
                }
                Some(tended) => {
                    notes.insert("bound".into(), Note::One(Scalar::Text("tended".into())));
                    notes.insert("tended".into(), iso_note(tended));
                    notes.insert(
                        "agoHours".into(),
                        Note::One(Scalar::Float(hours(now - tended))),
                    );
                    retreat(now, tended - *anchor)
                }
            };
            KernelF::Recur {
                todo: todo.clone(),
                anchor: *anchor,
                term: explain(term, at, env),
                pending: explain(pending, now, env),
            }
        }
        KernelF::Periodic {
            period,
            anchor,
            term,
        } => {
            let at = phase(*period, *anchor, now);
            notes.insert("cycleStart".into(), iso_note(retreat(now, at - *anchor)));
            KernelF::Periodic {
                period: *period,
                anchor: *anchor,
                term: explain(term, at, env),
            }
        }
        KernelF::Piecewise(schedule) => {
            let (since, in_f) = schedule.since(now);
            let pieces = schedule.knots().len();
            notes.insert("pieces".into(), Note::One(Scalar::Int(pieces as i64)));
            notes.insert(
                "since".into(),
                Note::One(Scalar::Text(since.map(iso).unwrap_or_default())),
            );
            KernelF::Piecewise(Schedule::constant(explain(in_f, now, env)))
        }
        KernelF::Absent => KernelF::Absent,
    };
    Explanation {
        value,
        notes,
        node: Box::new(node),
    }
}
