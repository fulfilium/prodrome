//! The value that a view observes of a fulfillment, and when that value next
//! changes (SPEC §7, "Next change").

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroU32;

use chrono::{Duration, Timelike};

use crate::breaks::{breakpoints, Breaks};
use crate::fpl::{
    advance, eval, mean, offset, onward, phase, power_mean, retreat, Closed, Delta, Env, Instant,
    Linked, Outcome, Standing, Unknown, LAST,
};
use crate::reach::{reading, Reach};
use prodrome_term::schedule::Schedule;
use prodrome_term::term::KernelF;

/// How a value between two steps is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Rounding {
    /// The step at or below: `⌊x·n⌋`.
    Down,
    /// The nearest step, a half read upward: `⌊x·n + ½⌋`, which equals
    /// JavaScript's `Math.round` on `[0, n]`.
    Nearest,
    /// The step at or above: `⌈x·n⌉`.
    Up,
}

/// A quantisation of `[0, 1] ∪ {∅}`: `levels` equal steps, a value read as the
/// step `rounding` takes it to, and `∅` read as itself.
///
/// `observe` is monotone on numbers, reads `0` as step 0 and `1` as step
/// `levels`, and reads only `∅` as `∅` (`tests/all/observe.rs`).
/// [`next_change`] depends on the monotonicity: a monotone map of an interval
/// is one step exactly when its two ends are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Observation {
    levels: NonZeroU32,
    rounding: Rounding,
}

impl Observation {
    /// A whole percent, rounded to the nearest, as a list row prints it.
    pub const PERCENT: Observation = Observation {
        levels: match NonZeroU32::new(100) {
            Some(levels) => levels,
            None => unreachable!(),
        },
        rounding: Rounding::Nearest,
    };

    /// `[0, 1]` cut into `levels` steps, read by `rounding`.
    #[must_use]
    pub const fn new(levels: NonZeroU32, rounding: Rounding) -> Observation {
        Observation { levels, rounding }
    }

    #[must_use]
    pub const fn levels(self) -> NonZeroU32 {
        self.levels
    }

    #[must_use]
    pub const fn rounding(self) -> Rounding {
        self.rounding
    }

    /// The value at which a value observed as `step` starts to be observed
    /// as the next step up (`rising`) or down, `None` past either end: a
    /// guess for a search, never a reading.
    fn boundary(self, step: u32, rising: bool) -> Option<f64> {
        let levels = f64::from(self.levels.get());
        let offset = match self.rounding {
            Rounding::Down => 1.0,
            Rounding::Nearest => 0.5,
            Rounding::Up => 0.0,
        };
        let step = f64::from(step);
        let edge = if rising {
            step + offset
        } else {
            step - 1.0 + offset
        };
        (0.0..=levels).contains(&edge).then_some(edge / levels)
    }

    /// The step that `value` is observed as, `None` for `∅`. A number outside
    /// `[0, 1]`, which no term reads, is read as the nearer end.
    #[must_use]
    pub fn observe(self, value: Option<f64>) -> Option<u32> {
        let scaled = value?.clamp(0.0, 1.0) * f64::from(self.levels.get());
        let step = match self.rounding {
            Rounding::Down => scaled.floor(),
            Rounding::Nearest => (scaled + 0.5).floor(),
            Rounding::Up => scaled.ceil(),
        };
        // `step` is a whole number in `[0, levels]`, so the cast is exact.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(step as u32)
    }
}

/// When a behaviour's observed value next changes after an instant (law 38:
/// a next change is never late).
///
/// Where `exact` is `true`, `at` is the next step, or `None` as a proof that
/// no step comes. Where `exact` is `false`, `at` is a bound that is never
/// later than the next step and can be earlier. An early answer costs a redraw
/// that changes nothing, and a late one would show a stale number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NextChange {
    pub at: Option<Instant>,
    pub exact: bool,
}

impl NextChange {
    /// The answer for the first change of two behaviours: the earlier of the
    /// two answers, where `None` is later than every instant. Where the two
    /// answers name the same instant, the result is exact if either is. The
    /// exact answer is the next step of its behaviour, and the other answer
    /// is never later than the next step of its own, so the first change of
    /// the two is that instant.
    #[must_use]
    pub fn sooner(self, other: NextChange) -> NextChange {
        match (self.at, other.at) {
            (None, _) => other,
            (_, None) => self,
            (Some(mine), Some(theirs)) => match mine.cmp(&theirs) {
                Ordering::Less => self,
                Ordering::Greater => other,
                Ordering::Equal => NextChange {
                    at: self.at,
                    exact: self.exact || other.exact,
                },
            },
        }
    }
}

/// The first instant after `now` at which `observation` of `⟦term⟧(·, env)`
/// differs from its observation at `now` (SPEC §7, "Next change"; law 38).
/// Time is in microseconds, the grain of the evaluator.
///
/// `env` is a snapshot, and a binding or tending dated after `now` comes into
/// force at its instant. History that is not yet in `env` is a new input and
/// not a change in time.
///
/// On the exact fragment the bisection runs against the evaluator itself, so
/// the answer agrees with [`crate::fpl::fulfillment`] bit for bit. Elsewhere
/// the answer is early where the enclosure is loose, for example where members
/// move in opposite directions. The search looks 2⁵⁵ µs (about a thousand
/// years) ahead, and answers that horizon if nothing ends sooner.
///
/// The enclosure applies the evaluator's own float operations to bounds, so
/// it is sound only where those operations are monotone. `+`, `·`, `/`, `min`
/// and `max` are monotone because IEEE 754 rounds them correctly. `powf`,
/// `exp` and `ln` are faithfully rounded on every platform that this crate
/// builds for, although IEEE 754 does not require it.
#[must_use]
pub fn next_change(term: &Closed, now: Instant, env: &Env, observation: Observation) -> NextChange {
    next_change_before(term, now, env, observation, None)
}

/// [`next_change`] for a caller that has no use for a change at or after
/// `before`, for example one that keeps the earlier of many answers with
/// [`NextChange::sooner`] and already holds an answer at `before`. `None` is
/// no horizon, and then the answer is that of [`next_change`].
///
/// Let `plain` be the answer of [`next_change`]:
///
/// - If `plain` is before `before`, the answer is `plain`.
/// - Otherwise the answer is not before `before` and not after `plain`. Off
///   the exact fragment the search stops at `before`, and the answer is
///   `before` as a bound that is not exact. On the exact fragment the answer
///   is `plain`, because the step function costs little to build.
///
/// So for every answer `held` at `before`, `held.sooner(answer)` equals
/// `held.sooner(plain)`, including its `exact` flag where `plain` falls at
/// `before` (law 200).
///
/// The function reads the term cut to the instants from `now` on
/// ([`onward`]), so a piece of the term that no instant from `now` on reads
/// adds no cost and does not take the term off the exact fragment (law 229).
#[must_use]
pub fn next_change_before(
    term: &Closed,
    now: Instant,
    env: &Env,
    observation: Observation,
    before: Option<Instant>,
) -> NextChange {
    let term = onward(term, now);
    if let Some(observed) = observed_onward(&term, now, env, observation) {
        NextChange {
            at: observed.next_change(now),
            exact: true,
        }
    } else {
        bounded(&term, now, env, observation, before)
    }
}

/// The observed value of `term` from `from` on, as a step function:
/// `observation ∘ ⟦term⟧(·, env)` on `[from, ∞)`, with a knot at every later
/// microsecond where the value changes.
///
/// `None` where the term cut to the instants from `from` on ([`onward`]) is
/// off the exact fragment, where only the bound of [`next_change`] is known.
/// The function reads each breakpoint on its own, because a jump or a
/// crossing lands on it.
#[must_use]
pub fn observed(
    term: &Closed,
    from: Instant,
    env: &Env,
    observation: Observation,
) -> Option<Schedule<Option<u32>>> {
    observed_onward(&onward(term, from), from, env, observation)
}

/// [`observed`] of a term that [`onward`] cut at `from`.
fn observed_onward(
    term: &Closed,
    from: Instant,
    env: &Env,
    observation: Observation,
) -> Option<Schedule<Option<u32>>> {
    let breaks = breakpoints(&term.normalize());
    breaks
        .exact
        .then(|| steps(term, from, env, observation, &breaks))
}

/// What a view observes of a link at one instant: the observed step of its
/// value, `∅` where the node is on a loop, or the unknown nodes and calls
/// where it does not link. A loop reads `∅` (SPEC §7.2), so a view cannot
/// tell a loop from a term that reads `∅`, and a knot between the two is no
/// change (law 38).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    Value(Option<u32>),
    Unknown(Unknown),
}

impl Seen {
    /// What `observation` sees of `standing`, whose term reads `value`.
    fn of<T>(
        standing: &Standing<T>,
        value: impl FnOnce(&T) -> Option<f64>,
        observation: Observation,
    ) -> Seen {
        match standing {
            Standing::Term(term) => Seen::Value(observation.observe(value(term))),
            Standing::OnLoop => Seen::Value(None),
            Standing::Unknown(nodes) => Seen::Unknown(nodes.clone()),
        }
    }
}

/// The first instant after `now` at which what `observation` sees of
/// `linked` differs from what it sees at `now` (law 38). Inside a `Term`
/// stretch it is the [`next_change`] of the closed term; at a knot of the
/// schedule it is a change only where the seen value changes there. Where
/// the closed term of a stretch is off the exact fragment, the answer is a
/// bound that is never late, as for a closed term.
#[must_use]
pub fn linked_next_change(
    linked: &Linked,
    now: Instant,
    env: &Env,
    observation: Observation,
) -> NextChange {
    linked_next_change_before(linked, now, env, observation, None)
}

/// [`linked_next_change`] with a horizon, as [`next_change_before`] is for a
/// closed term: an answer before `before` is the plain answer, and any other
/// answer is not before `before` and not after the plain answer (law 200).
/// The search stops at the first knot after `before`.
#[must_use]
pub fn linked_next_change_before(
    linked: &Linked,
    now: Instant,
    env: &Env,
    observation: Observation,
    before: Option<Instant>,
) -> NextChange {
    let seen = |at: Instant| {
        Seen::of(
            linked.at(at),
            |closed| crate::fpl::fulfillment(closed, at, env),
            observation,
        )
    };
    let here = seen(now);
    let mut from = now;
    loop {
        let (standing, next) = linked.stretch(from);
        if let Standing::Term(closed) = standing {
            let inside = next_change_before(closed, from, env, observation, before);
            // `from` is `now` or a knot at which the seen value did not
            // change, so the term's next change from `from` is a change from
            // `here`: inside the stretch, it is the answer.
            if let Some(at) = inside.at.filter(|at| next.is_none_or(|next| *at < next)) {
                return NextChange {
                    at: Some(at),
                    exact: inside.exact,
                };
            }
        }
        let Some(next) = next else {
            return NextChange {
                at: None,
                exact: true,
            };
        };
        // No change comes before `next`, so none comes before `before`.
        // A change at `before` itself is still looked for, because the plain
        // answer there is exact.
        if before.is_some_and(|before| next > before) {
            return NextChange {
                at: before,
                exact: false,
            };
        }
        if seen(next) != here {
            return NextChange {
                at: Some(next),
                exact: true,
            };
        }
        from = next;
    }
}

/// What `observation` sees of `linked` from `from` on, as a step function
/// with a knot wherever the seen value changes: [`observed`] of the closed
/// term on each `Term` stretch, joined with the stretches of the schedule.
/// `None` where the closed term of a stretch that reaches past `from`, cut to
/// the instants from the later of `from` and the start of the stretch
/// ([`onward`]), is off the exact fragment.
#[must_use]
pub fn linked_observed(
    linked: &Linked,
    from: Instant,
    env: &Env,
    observation: Observation,
) -> Option<Schedule<Seen>> {
    let stretch = |start: Instant, standing: &Standing| -> Option<Schedule<Seen>> {
        match standing {
            Standing::Term(closed) => {
                Some(observed(closed, start, env, observation)?.map(Seen::Value))
            }
            Standing::OnLoop => Some(Schedule::constant(Seen::Value(None))),
            Standing::Unknown(nodes) => Some(Schedule::constant(Seen::Unknown(nodes.clone()))),
        }
    };
    let stretches = linked
        .schedule()
        .onward(from)
        .traverse(|(start, standing)| stretch(*start, standing).ok_or(()))
        .ok()?;
    Some(stretches.join().normal())
}

/// How far ahead, in powers of two of a microsecond, the conservative search
/// looks: 2⁵⁵ µs is about 1142 years.
const HORIZON: u32 = 55;

/// The conservative answer, for a term that [`onward`] cut at `now`: the
/// first microsecond `t` at which the enclosure
/// over `[now, t]` is not one observed value, found by doubling and then
/// bisection. Sound whatever the enclosure's tightness: the answer `t` is
/// returned only where `[now, t − 1µs]` was proved one value, or `t` is the
/// first microsecond after `now`.
///
/// The search proves no change before `before` and does not look past it.
/// Where it proves that, the answer is `before`. The enclosure over `[now, t]`
/// grows with `t`, so a search that ends at the horizon finds the same
/// microsecond as one that does not, where that microsecond is before it.
fn bounded(
    term: &Closed,
    now: Instant,
    env: &Env,
    observation: Observation,
    before: Option<Instant>,
) -> NextChange {
    let here = observation.observe(eval(term, now, env));
    let holds =
        |to: Option<Instant>| range(term, Span { from: now, to }, env).is(observation, here);
    let never = NextChange {
        at: None,
        exact: true,
    };
    if holds(None) {
        return never;
    }
    let base = grain(now);
    // The microseconds from `base` to the last instant of the time axis,
    // where the search ends, and at most the horizon.
    let room = (LAST - base).num_microseconds().unwrap_or(i64::MAX);
    if room == 0 {
        return never;
    }
    let at = |us: i64| advance(base, Duration::microseconds(us));
    let farthest = room.min(1 << HORIZON);
    // The last microsecond to look at, and the bound that the answer is where
    // nothing there changes.
    let (limit, end) = match before {
        Some(before) if last_before(base, before) < farthest => (last_before(base, before), before),
        _ => (farthest, at(farthest)),
    };
    let bound = |at| NextChange {
        at: Some(at),
        exact: false,
    };
    // A change is at least a microsecond after `base`.
    if limit < 1 {
        return bound(end);
    }
    let holds_until = |us: i64| holds(Some(at(us)));
    // The enclosure over `[now, t]` grows with `t`, so where it is one value
    // up to the horizon, it is one value at every earlier microsecond.
    if limit < farthest && holds_until(limit) {
        return bound(end);
    }
    // `same` is proved one value, or is 0, which nothing needs proved.
    let mut same = 0;
    for bit in 0..=HORIZON {
        let changed = (1i64 << bit).min(limit);
        if !holds_until(changed) {
            let mut changed = changed;
            while changed - same > 1 {
                let middle = same + (changed - same) / 2;
                if holds_until(middle) {
                    same = middle;
                } else {
                    changed = middle;
                }
            }
            return bound(at(changed));
        }
        same = changed;
        if changed == limit {
            break;
        }
    }
    bound(end)
}

/// The whole microseconds from `base` to the last instant before `before`,
/// at most `i64::MAX`.
fn last_before(base: Instant, before: Instant) -> i64 {
    let span = before - base;
    span.num_microseconds().map_or(i64::MAX, |us| {
        if span == Duration::microseconds(us) {
            us - 1
        } else {
            us
        }
    })
}

/// A stretch of time, `[from, to]`, for ever where `to` is `None`.
#[derive(Debug, Clone, Copy)]
struct Span {
    from: Instant,
    to: Option<Instant>,
}

impl Span {
    fn holds(self, at: Instant) -> bool {
        self.from <= at && self.to.is_none_or(|to| at <= to)
    }

    /// The stretches of the child that a layer reads over `self`: every
    /// instant that the layer reads at, in `self`, lies in them. A window
    /// reads past the end of `self`, by the last of its samples. `Periodic`
    /// folds `self` onto its cycle.
    fn through(self, reach: Reach) -> Vec<Span> {
        match reach {
            Reach::Same | Reach::Slid { .. } => vec![self],
            Reach::Moved(delta) => vec![self.shifted(delta)],
            Reach::Window(_) => vec![Span {
                to: self
                    .to
                    .map(|to| reach.instants(to).fold(to, |_, last| last)),
                ..self
            }],
            Reach::Folded { period, anchor } => cycle(period, anchor, self),
        }
    }

    fn shifted(self, by: Delta) -> Span {
        Span {
            from: advance(self.from, by),
            to: self.to.map(|to| advance(to, by)),
        }
    }

    /// The stretch before `at` and the stretch from it, either possibly empty.
    fn split(self, at: Instant) -> (Option<Span>, Option<Span>) {
        if at <= self.from {
            (None, Some(self))
        } else if self.to.is_some_and(|to| at > to) {
            (Some(self), None)
        } else {
            (
                Some(Span {
                    from: self.from,
                    to: Some(retreat(at, Duration::microseconds(1))),
                }),
                Some(Span { from: at, ..self }),
            )
        }
    }

    /// The stretch cut where `schedule` changes, each part with the value
    /// in force over it.
    fn parts<T>(self, schedule: &Schedule<T>) -> Vec<(&T, Span)> {
        let mut parts = vec![];
        let (mut current, mut rest) = (schedule.at(self.from), Some(self));
        for (at, next) in schedule.knots() {
            let Some(span) = rest else { break };
            if *at <= span.from {
                continue;
            }
            let (before, after) = span.split(*at);
            parts.extend(before.map(|before| (current, before)));
            (current, rest) = (next, after);
        }
        parts.extend(rest.map(|span| (current, span)));
        parts
    }
}

/// What a term can read over a stretch: whether `∅` is possible, and the
/// least and greatest number, `None` where it is `∅` throughout.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Range {
    absent: bool,
    values: Option<(f64, f64)>,
}

impl Range {
    const ABSENT: Range = Range {
        absent: true,
        values: None,
    };

    fn point(value: Option<f64>) -> Range {
        value.map_or(Range::ABSENT, |value| Range {
            absent: false,
            values: Some((value, value)),
        })
    }

    fn hull(self, other: Range) -> Range {
        Range {
            absent: self.absent || other.absent,
            values: hull_values(self.values, other.values),
        }
    }

    /// Through a function that is monotone increasing on `[0, 1]`.
    fn map(self, f: impl Fn(f64) -> f64) -> Range {
        Range {
            values: self.values.map(|(low, high)| (f(low), f(high))),
            ..self
        }
    }

    fn map_high(self, f: impl Fn(f64) -> f64) -> Range {
        Range {
            values: self.values.map(|(low, high)| (low, f(high))),
            ..self
        }
    }

    /// Whether every reading in the range is observed as `step`. Monotone
    /// observation makes the two ends enough.
    fn is(self, observation: Observation, step: Option<u32>) -> bool {
        match (step, self.values) {
            (None, values) => values.is_none(),
            (Some(_), None) => false,
            (Some(_), Some((low, high))) => {
                !self.absent
                    && observation.observe(Some(low)) == step
                    && observation.observe(Some(high)) == step
            }
        }
    }
}

fn hull_values(one: Option<(f64, f64)>, other: Option<(f64, f64)>) -> Option<(f64, f64)> {
    match (one, other) {
        (Some((a, b)), Some((c, d))) => Some((a.min(c), b.max(d))),
        (one, other) => one.or(other),
    }
}

fn hull_of(ranges: impl IntoIterator<Item = Range>) -> Range {
    ranges
        .into_iter()
        .reduce(Range::hull)
        .expect("a stretch has a part")
}

/// The enclosure of `term` over `span`: exact on the exact fragment, and
/// composed from the children's enclosures above it.
fn range(term: &Closed, span: Span, env: &Env) -> Range {
    let breaks = breakpoints(&term.normalize());
    if breaks.exact {
        return exact_range(term, span, env, &breaks);
    }
    let of = |span: Span, read: (&Closed, Reach)| range_read(span, read, env);
    match reading(term.out()) {
        KernelF::Conj { terms, p } => conj_range(terms.into_iter().map(|child| of(span, child)), p),
        KernelF::Least { terms } => least_range(terms.into_iter().map(|child| of(span, child))),
        KernelF::Mean { members, p } => mean_range(
            &members
                .into_iter()
                .map(|member| (member.weight, of(span, member.term)))
                .collect::<Vec<_>>(),
            p,
        ),
        KernelF::Offset { delta, term } => of(span, term).map(|x| offset(x, delta)),
        KernelF::Importance { w, term } => of(span, term).map(|x| x.powf(w)),
        KernelF::Shift { term, .. } | KernelF::Periodic { term, .. } => of(span, term),
        // An absent gate is no gate; otherwise `max(1 − gate, body)`,
        // antitone in the gate and monotone in the body.
        KernelF::Gate { gate, body } => modulated(
            of(span, gate),
            of(span, body),
            |(g_low, g_high), (b_low, b_high)| {
                ((1.0 - g_high).max(b_low), (1.0 - g_low).max(b_high))
            },
        ),
        // An absent delta is no offset; `offset` is monotone in both.
        KernelF::OffsetBy { delta, term } => modulated(
            of(span, delta),
            of(span, term),
            |(d_low, d_high), (x_low, x_high)| (offset(x_low, d_low), offset(x_high, d_high)),
        ),
        // Every sample of every instant of the span lies in the span widened
        // by the window, and a power mean lies between its least and greatest
        // member, each clamped up to 0.001.
        KernelF::Within { term, .. } => of(span, term).map_high(|high| high.max(0.001)),
        KernelF::After {
            event,
            term,
            pending,
            ..
        } => after_range(&event, term, pending, span, env),
        KernelF::Piecewise(schedule) => hull_of(
            span.parts(&schedule)
                .into_iter()
                .map(|(piece, part)| of(part, *piece)),
        ),
        // `pending` until the first tending, and after each the term re-anchored to it.
        KernelF::Recur {
            todo,
            term,
            pending,
            ..
        } => {
            // The last tending, a step function: none, then each from its instant.
            let tendings = env.tended.get(&todo).into_iter().flatten();
            let last = Schedule::of(None, tendings.map(|at| (*at, Some(*at))).collect());
            hull_of(
                span.parts(&last)
                    .into_iter()
                    .map(|(tended, part)| match tended {
                        None => of(part, pending),
                        Some(tended) => of(part, (term.0, term.1.slid(*tended))),
                    }),
            )
        }
        // Exact, and taken above.
        KernelF::Flat { .. } | KernelF::Decay { .. } | KernelF::Curve { .. } | KernelF::Absent => {
            exact_range(term, span, env, &breaks)
        }
    }
}

/// The range of a child over the stretches of `span` that its layer reads it
/// in.
fn range_read(span: Span, (child, reach): (&Closed, Reach), env: &Env) -> Range {
    hull_of(
        span.through(reach)
            .into_iter()
            .map(|part| range(child, part, env)),
    )
}

/// A term `of` modulated by `by`, which is no modulation where `by` is `∅`:
/// `f` takes the two bounds to the result's, so it must be monotone in each
/// end it reads. `∅` where `of` is.
fn modulated(by: Range, of: Range, f: impl Fn((f64, f64), (f64, f64)) -> (f64, f64)) -> Range {
    let modulated = by.values.zip(of.values).map(|(by, of)| f(by, of));
    Range {
        absent: of.absent,
        values: if by.absent {
            hull_values(of.values, modulated)
        } else {
            modulated
        },
    }
}

/// `After`: the least over the candidates, each `pending` until its binding
/// comes into force and its reading from then.
fn after_range(
    event: &str,
    term: (&Closed, Reach),
    pending: (&Closed, Reach),
    span: Span,
    env: &Env,
) -> Range {
    let Some(candidates) = env.outcomes.get(event) else {
        return range_read(span, pending, env);
    };
    least_range(candidates.iter().map(|candidate| {
        let Some(outcome) = candidate else {
            return range_read(span, pending, env);
        };
        hull_of(
            span.parts(&Schedule::of(
                None,
                BTreeMap::from([(outcome.at(), Some(*outcome))]),
            ))
            .into_iter()
            .map(|(binding, part)| match binding {
                None => range_read(part, pending, env),
                Some(Outcome::Completed(done)) => {
                    range_read(part, (term.0, term.1.slid(*done)), env)
                }
                Some(Outcome::Cancelled(_)) => Range::point(Some(1.0)),
            }),
        )
    }))
}

/// The stretches of one cycle `span` folds onto: all of it, one stretch of
/// it, or two where the span wraps.
fn cycle(period: Delta, anchor: Instant, span: Span) -> Vec<Span> {
    let one = Duration::microseconds(1);
    let last = retreat(advance(anchor, period), one);
    let stretch = |from, to| Span { from, to: Some(to) };
    match span.to {
        Some(to) if to - span.from < period => {
            let start = phase(period, anchor, span.from);
            let stop = advance(start, to - span.from);
            if stop <= last {
                vec![stretch(start, stop)]
            } else {
                vec![stretch(start, last), stretch(anchor, retreat(stop, period))]
            }
        }
        _ => vec![stretch(anchor, last)],
    }
}

/// An exact term over a stretch: affine between its breakpoints, so its
/// least and greatest readings are at the stretch's ends and at, or a
/// microsecond either side of, a breakpoint inside it.
fn exact_range(term: &Closed, span: Span, env: &Env, breaks: &Breaks) -> Range {
    let one = Duration::microseconds(1);
    let mut at: BTreeSet<Instant> = span.to.into_iter().chain([span.from]).collect();
    for cut in breaks.slopes.iter().chain(&breaks.jumps) {
        at.extend(
            [retreat(*cut, one), *cut, advance(*cut, one)]
                .into_iter()
                .filter(|t| span.holds(*t)),
        );
    }
    hull_of(at.into_iter().map(|t| Range::point(eval(term, t, env))))
}

/// `Conj`: the power mean of the members that have a value, as [`mean_range`]
/// encloses it with every weight 1. `Conj([])` reads 0.5.
fn conj_range(members: impl Iterator<Item = Range>, p: f64) -> Range {
    let members: Vec<(f64, Range)> = members.map(|member| (1.0, member)).collect();
    if members.is_empty() {
        return Range::point(Some(power_mean(&[], p)));
    }
    mean_range(&members, p)
}

/// `Mean`: the weighted power mean of the members that have a value, each a
/// weight and a range. With every member valued throughout, it is monotone in
/// each; otherwise it lies between the least and greatest of whichever are
/// present, each clamped up to 0.001.
fn mean_range(members: &[(f64, Range)], p: f64) -> Range {
    let absent = members.iter().all(|(_, member)| member.absent);
    let bounds: Vec<(f64, (f64, f64))> = members
        .iter()
        .filter_map(|(weight, member)| Some((*weight, member.values?)))
        .collect();
    if bounds.is_empty() {
        return Range::ABSENT;
    }
    let values = if members.iter().any(|(_, member)| member.absent) {
        Some((
            bounds
                .iter()
                .map(|(_, b)| b.0)
                .fold(f64::INFINITY, f64::min),
            bounds.iter().map(|(_, b)| b.1).fold(0.001, f64::max),
        ))
    } else {
        let low = mean(bounds.iter().map(|(weight, b)| (*weight, Some(b.0))), p);
        let high = mean(bounds.iter().map(|(weight, b)| (*weight, Some(b.1))), p);
        low.zip(high)
    };
    Range { absent, values }
}

/// `Least`: the least of the members that have a value. Its floor is the
/// least floor; its ceiling the least ceiling of the members valued
/// throughout, which are always among those present, or failing one the
/// greatest ceiling.
fn least_range(members: impl Iterator<Item = Range>) -> Range {
    let members: Vec<Range> = members.collect();
    let bounds: Vec<(f64, f64)> = members.iter().filter_map(|member| member.values).collect();
    if bounds.is_empty() {
        return Range::ABSENT;
    }
    let low = bounds.iter().map(|b| b.0).fold(f64::INFINITY, f64::min);
    let always: Vec<f64> = members
        .iter()
        .filter(|member| !member.absent)
        .filter_map(|member| member.values.map(|b| b.1))
        .collect();
    let high = if always.is_empty() {
        bounds.iter().map(|b| b.1).fold(f64::NEG_INFINITY, f64::max)
    } else {
        always.into_iter().fold(f64::INFINITY, f64::min)
    };
    Range {
        absent: members.iter().all(|member| member.absent),
        values: Some((low, high)),
    }
}

/// [`observed`] on the exact fragment: stretch by stretch between the
/// breakpoints after `from`, every step in each.
fn steps(
    term: &Closed,
    from: Instant,
    env: &Env,
    observation: Observation,
    breaks: &Breaks,
) -> Schedule<Option<u32>> {
    let head = observation.observe(eval(term, from, env));
    let base = grain(from);
    let at = |us: i64| advance(base, Duration::microseconds(us));
    let read = |us: i64| observation.observe(eval(term, at(us), env));
    // A cut farther than 2⁶³ µs from `from` is not looked for.
    let cuts: BTreeSet<(Instant, i64)> = breaks
        .slopes
        .iter()
        .chain(&breaks.jumps)
        .filter(|cut| **cut > from)
        .filter_map(|cut| (*cut - base).num_microseconds().map(|us| (*cut, us)))
        .collect();
    let mut knots = BTreeMap::new();
    let mut current = head;
    let mut start = 0i64;
    let mut step = |us: i64, current: &mut Option<u32>| {
        *current = read(us);
        knots.insert(at(us), *current);
    };
    for (_, end) in cuts {
        // The stretch's line, read at its two ends: where it crosses the
        // next step's boundary is where that step's search starts.
        let (low, high) = (start.saturating_add(1), end.saturating_sub(1));
        let line = eval(term, at(low), env).zip(eval(term, at(high), env));
        let guess = |current: Option<u32>| {
            let ((from, to), step) = line.zip(current)?;
            let boundary = observation.boundary(step, to > from)?;
            let fraction = (boundary - from) / (to - from);
            // Rounded to the grid; `first_in` clamps it into the stretch. A
            // line that never reaches the boundary inside it (a fraction far
            // outside `[0, 1]`) saturates there rather than overflowing.
            #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
            let us = || low.saturating_add((fraction * (high - low) as f64).round() as i64);
            fraction.is_finite().then(us)
        };
        while let Some(us) = first_in(start.saturating_add(1), high, guess(current), |us| {
            read(us) != current
        }) {
            step(us, &mut current);
            start = us;
        }
        if read(end) != current {
            step(end, &mut current);
        }
        start = end;
    }
    let after = start.saturating_add(1);
    if read(after) != current {
        step(after, &mut current);
    }
    Schedule::of(head, knots)
}

/// The first `us` in `[low, high]` where `differs`, which is false and then
/// true across the range. The search starts at `guess` (or `low`) and
/// gallops outward to bracket the change before bisecting it, so a good
/// guess costs a few readings and a bad one costs twice a bisection.
fn first_in(low: i64, high: i64, guess: Option<i64>, differs: impl Fn(i64) -> bool) -> Option<i64> {
    if low > high || !differs(high) {
        return None;
    }
    let guess = guess.unwrap_or(low).clamp(low, high);
    // `same` does not differ, or is `low - 1` and never read; `changed` does.
    let (mut same, mut changed) = if differs(guess) {
        (low - 1, guess)
    } else {
        (guess, high)
    };
    let mut stride = 1;
    if changed == guess {
        while changed > low {
            let probe = (guess - stride).max(low);
            if !differs(probe) {
                same = probe;
                break;
            }
            changed = probe;
            stride *= 2;
        }
    } else {
        while changed - same > stride {
            let probe = guess + stride;
            if differs(probe) {
                changed = probe;
                break;
            }
            same = probe;
            stride *= 2;
        }
    }
    while changed - same > 1 {
        let middle = same + (changed - same) / 2;
        if differs(middle) {
            changed = middle;
        } else {
            same = middle;
        }
    }
    Some(changed)
}

/// `now` on the microsecond grid, at or before it: every instant a step is
/// looked for at is `grain(now)` plus whole microseconds, so the first is
/// after `now` and a breakpoint, itself on the grid, is one of them.
fn grain(now: Instant) -> Instant {
    now - Duration::nanoseconds(i64::from(now.nanosecond() % 1000))
}
