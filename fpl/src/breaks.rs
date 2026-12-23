use std::collections::BTreeSet;
use std::iter::Sum;
use std::ops::Add;

use chrono::Duration;

use crate::fpl::{
    advance, delta_of_us, div_delta, eval, fulfillment, retreat, us_of, Closed, Env, Instant,
    Linked, Standing, Unknown,
};
use crate::reach::{reading, Reach};
use prodrome_term::term::KernelF;

/// Where a term changes slope, where it jumps, and whether knots there are the
/// whole curve (SPEC §7, "Breakpoints"; law 7).
///
/// The type is a monoid: the instants concatenate, and `exact` is their
/// conjunction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breaks {
    pub slopes: Vec<Instant>,
    pub jumps: Vec<Instant>,
    pub exact: bool,
}

impl Breaks {
    fn sampled() -> Self {
        Breaks {
            exact: false,
            ..Breaks::default()
        }
    }

    /// The breakpoints of a child, at the instants of the layer that reads it
    /// at `reach`. A child that the layer reads at more than one instant, or
    /// at an instant that depends on the environment, is sampled.
    fn through(self, reach: Reach) -> Self {
        match reach {
            Reach::Same => self,
            Reach::Moved(delta) => Breaks {
                slopes: self.slopes.iter().map(|at| retreat(*at, delta)).collect(),
                jumps: self.jumps.iter().map(|at| retreat(*at, delta)).collect(),
                exact: self.exact,
            },
            Reach::Window(_) | Reach::Folded { .. } | Reach::Slid { .. } => Breaks::sampled(),
        }
    }

    fn constant(&self) -> bool {
        self.exact && self.slopes.is_empty() && self.jumps.is_empty()
    }
}

impl Default for Breaks {
    fn default() -> Self {
        Breaks {
            slopes: vec![],
            jumps: vec![],
            exact: true,
        }
    }
}

impl Add for Breaks {
    type Output = Breaks;

    fn add(mut self, other: Breaks) -> Breaks {
        self.slopes.extend(other.slopes);
        self.jumps.extend(other.jumps);
        self.exact = self.exact && other.exact;
        self
    }
}

impl Sum for Breaks {
    fn sum<I: Iterator<Item = Breaks>>(parts: I) -> Breaks {
        parts.fold(Breaks::default(), Add::add)
    }
}

/// The breakpoints of `term`.
///
/// A jump needs a knot a second before it too, or the line across it would be
/// a ramp that the evaluator never produced. A piecewise part keeps its
/// transitions as knots even when a composite part makes the whole sampled.
pub fn breakpoints(term: &Closed) -> Breaks {
    term.para(|layer: KernelF<(&Closed, Breaks)>| {
        // An exact term reads no history, so the empty environment is its
        // reading.
        local(layer, &|term: &&Closed, at| eval(term, at, &Env::new()))
    })
}

/// The breakpoints of one layer, from the breakpoints of its children. `read`
/// gives the reading of a child at an instant.
pub(crate) fn local<C: Copy>(
    layer: KernelF<(C, Breaks)>,
    read: &impl Fn(&C, Instant) -> Option<f64>,
) -> Breaks {
    let layer = reading(&layer).map(|(child, reach)| (child.0, child.1.clone().through(*reach)));
    match layer {
        KernelF::Least { terms } => least(terms, read),
        KernelF::Flat { .. } | KernelF::Absent => Breaks::default(),
        KernelF::Decay {
            end_date,
            lead_up,
            start_date,
            ..
        } => Breaks {
            slopes: vec![end_date],
            jumps: BTreeSet::from_iter(
                [Some(retreat(end_date, lead_up)), start_date]
                    .into_iter()
                    .flatten(),
            )
            .into_iter()
            .collect(),
            exact: true,
        },
        KernelF::Curve { points } => Breaks {
            slopes: points.iter().map(|point| point.at).collect(),
            ..Breaks::default()
        },
        KernelF::Piecewise(schedule) => {
            let transitions = Breaks {
                jumps: schedule.knots().iter().map(|(at, _)| *at).collect(),
                ..Breaks::default()
            };
            let (head, pieces) = schedule.into_parts();
            std::iter::once(head)
                .chain(pieces.into_iter().map(|(_, piece)| piece))
                .map(|(_, breaks)| breaks)
                .sum::<Breaks>()
                + transitions
        }
        // Affine in the child, which a `Shift` reads at its own instant plus the delta.
        KernelF::Offset {
            term: (_, term), ..
        }
        | KernelF::Shift {
            term: (_, term), ..
        } => term,
        KernelF::OffsetBy {
            delta: (_, delta),
            term: (_, term),
        } => {
            if term.constant() {
                delta
            } else if delta.constant() {
                term
            } else {
                Breaks::sampled()
            }
        }
        layer @ (KernelF::Conj { .. }
        | KernelF::Mean { .. }
        | KernelF::Gate { .. }
        | KernelF::Importance { .. }) => {
            if layer
                .children()
                .into_iter()
                .all(|(_, breaks)| breaks.constant())
            {
                Breaks::default()
            } else {
                Breaks::sampled()
            }
        }
        KernelF::Within { .. }
        | KernelF::After { .. }
        | KernelF::Recur { .. }
        | KernelF::Periodic { .. } => Breaks::sampled(),
    }
}

/// Exact members are lines between their instants, so their least bends only
/// there and where two of them cross.
fn least<C: Copy>(members: Vec<(C, Breaks)>, read: &impl Fn(&C, Instant) -> Option<f64>) -> Breaks {
    let (terms, breaks): (Vec<C>, Vec<Breaks>) = members.into_iter().unzip();
    let mut whole: Breaks = breaks.into_iter().sum();
    if whole.exact {
        let instants: BTreeSet<Instant> =
            whole.slopes.iter().chain(&whole.jumps).copied().collect();
        let crossings: Vec<Instant> = instants
            .iter()
            .zip(instants.iter().skip(1))
            .flat_map(|(from, to)| crossings(&terms, read, *from, *to))
            .collect();
        whole.slopes.extend(crossings);
    }
    whole
}

/// Where two members, each a line on `[from, to)`, meet strictly inside it.
pub(crate) fn crossings<C>(
    members: &[C],
    read: &impl Fn(&C, Instant) -> Option<f64>,
    from: Instant,
    to: Instant,
) -> Vec<Instant> {
    let span = (to - from).num_microseconds().unwrap_or(i64::MAX);
    let half = span / 2;
    let at_instant = |at: Instant| -> Vec<Option<f64>> {
        members.iter().map(|member| read(member, at)).collect()
    };
    let lines: Vec<(f64, f64)> = at_instant(from)
        .into_iter()
        .zip(at_instant(advance(from, Duration::microseconds(half))))
        .filter_map(|(start, middle)| Some((start?, middle?)))
        .collect();
    let mut out = Vec::new();
    for (i, (a0, a1)) in lines.iter().enumerate() {
        for (b0, b1) in &lines[i + 1..] {
            let (d0, d1) = (a0 - b0, a1 - b1);
            let at = d0 / (d0 - d1) * half as f64;
            if d0 != d1 && 0.0 < at && at < span as f64 {
                out.push(advance(from, Duration::microseconds(at.round() as i64)));
            }
        }
    }
    out
}

/// The number of evaluations for a term that is not piecewise-linear: one
/// every ~1.9 h over a week, one every ~9 h over a month.
pub(crate) const SAMPLES: i64 = 96;

/// One point of a drawn curve. The value is `∅` where the term has no value,
/// and a reader must draw no line to or from that point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Knot {
    pub at: Instant,
    pub value: Option<f64>,
}

/// A span of a window, `[from, to]`, on which a link does not link: its walk
/// meets `nodes`, nodes that the set of stores does not hold, or calls that
/// did not expand. A reader draws no line over the span.
#[derive(Debug, Clone, PartialEq)]
pub struct Unlinked {
    pub from: Instant,
    pub to: Instant,
    pub nodes: Unknown,
}

/// A term's fulfillment over a window, and whether the knots are the whole
/// curve. A closed term links everywhere, so `unlinked` is empty for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub knots: Vec<Knot>,
    pub exact: bool,
    pub unlinked: Vec<Unlinked>,
}

/// The curve the graph draws for one term over `[from, to]`.
///
/// Exact where the term is piecewise-linear: knots at the window edges, at
/// every slope change inside it, and a second before every jump inside it,
/// where that second is still after `from`: every knot is in the window.
/// Composite terms also get `SAMPLES` evenly spaced evaluations. Each knot
/// is evaluated against `env_at(t)`, the environment as of that instant, so a
/// dependency that an `After` reads is unbound before it completed and bound
/// from then on.
pub fn series_knots(
    term: &Closed,
    from: Instant,
    to: Instant,
    env_at: impl Fn(Instant) -> Env,
) -> Series {
    // The schedule at the root, where the breakpoints can read it.
    let spec = term.normalize();
    drawn(breakpoints(&spec), from, to, |at| {
        fulfillment(&spec, at, &env_at(at))
    })
}

/// The knots over `[from, to]` of a function of time with the breakpoints
/// `breaks`, whose value at an instant is `value`.
pub(crate) fn drawn(
    breaks: Breaks,
    from: Instant,
    to: Instant,
    value: impl Fn(Instant) -> Option<f64>,
) -> Series {
    let mut instants: BTreeSet<Instant> = BTreeSet::from([from, to]);
    for b in breaks.slopes.iter().chain(&breaks.jumps) {
        if from < *b && *b < to {
            instants.insert(*b);
        }
    }
    for j in &breaks.jumps {
        let before = retreat(*j, Duration::seconds(1));
        if from < before && *j <= to {
            instants.insert(before);
        }
    }
    if !breaks.exact {
        // The reference's `(end - start) / SAMPLES` is microsecond-exact and
        // rounded half to even; `i * step` is then exact. Anything coarser
        // would put the samples on instants the reference never evaluated.
        let step = us_of(div_delta(to - from, SAMPLES));
        for i in 0..=SAMPLES {
            instants.insert(advance(from, delta_of_us(step * i128::from(i))));
        }
    }
    Series {
        knots: instants
            .into_iter()
            .map(|at| Knot {
                at,
                value: value(at),
            })
            .collect(),
        exact: breaks.exact,
        unlinked: Vec::new(),
    }
}

/// The curve the graph draws for a link over `[from, to]`: the knots of
/// [`series_knots`] on each `Term` stretch, a knot `∅` at each end of each
/// `OnLoop` stretch, and each `Unknown` stretch as a span of
/// [`Series::unlinked`]. A stretch that a later one follows ends with a knot
/// one second before the next stretch starts, so that a line is drawn up to
/// the jump, as [`series_knots`] draws one up to a jump of a term.
pub fn linked_series_knots(
    linked: &Linked,
    from: Instant,
    to: Instant,
    env_at: impl Fn(Instant) -> Env,
) -> Series {
    let mut series = Series {
        knots: Vec::new(),
        exact: true,
        unlinked: Vec::new(),
    };
    let mut start = from;
    loop {
        let (standing, next) = linked.stretch(start);
        let next = next.filter(|next| *next <= to);
        let end = next.map_or(to, |next| retreat(next, Duration::seconds(1)).max(start));
        match standing {
            Standing::Term(closed) => {
                let part = series_knots(closed, start, end, &env_at);
                series.exact &= part.exact;
                series.knots.extend(part.knots);
            }
            Standing::OnLoop => {
                let ends = BTreeSet::from([start, end]);
                series
                    .knots
                    .extend(ends.into_iter().map(|at| Knot { at, value: None }));
            }
            Standing::Unknown(nodes) => series.unlinked.push(Unlinked {
                from: start,
                to: end,
                nodes: nodes.clone(),
            }),
        }
        match next {
            Some(next) => start = next,
            None => return series,
        }
    }
}
