//! Links in place of moves: a todo that moved goals is a member of each goal,
//! and its own course says how urgent it is while it is undone.
//!
//! A goal is a todo whose spec is a group (SPEC §5, GROUP). A link adds the
//! todo as a member of the group of the goal, with the offset that
//! [`offset_of`] computes from the move. A goal that was a leaf keeps its spec,
//! as it is, as the own reading of the new group ([`crate::goal`]). The course
//! of a todo is `Offset(p, Flat(0))`, where `p` is the percent of the todo. With a
//! deadline, the course is the translation of `Decay(0.98, p, deadline, lead)`.
//!
//! [`link`] writes a course only for a todo whose spec states none. It keeps
//! every course that the spec holds. [`write()`] also changes the deadline of a
//! course that has a percent and a deadline (a flat course, a decay and the
//! offset of either), where the effects ask a different deadline.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::instant::{instant_of, FplError, Instant};
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_fpl::fpl::{Links as Linking, Stores};
use prodrome_fpl::plan::translate;
use prodrome_term::fpl::{delta_from_hours, mk_absent, mk_decay, mk_flat};
use prodrome_term::term::{Closed, KernelF, Term, TermF};
use prodrome_todo::event::{
    mk_effects_revised, mk_spec_revised, Bound, Effects, Move, TodoEvent, TodoId,
};
use prodrome_todo::group::{Edge, Group, Referent, ALL_OF};
use prodrome_todo::payload::Payload;

use crate::fold;
use crate::goal::{self, candidates, levels, spec_of};
use crate::groups::in_force;
use crate::view::Entry;

/// The percent that a todo with no typed percent gets.
pub const DEFAULT_PERCENT: f64 = 0.5;

/// What a deadline todo reads before its lead-up.
const BEFORE_LEAD: f64 = 0.98;

/// The shortest lead-up that a course takes: a deadline that is not after the
/// filing of the todo.
const SHORTEST_LEAD_HOURS: f64 = 1.0;

/// A refusal of the writer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    /// A move names a goal that the rows do not hold.
    #[error("no todo {:?} in this store", .0.as_str())]
    NoSuchTodo(TodoId),
    /// The effects hold cost moves (`AtMost`), and a cost has no link.
    #[error("the effects hold {0} cost moves (AtMost), and a cost has no link")]
    Costs(usize),
    /// A constructor refused an event.
    #[error("{0}")]
    Store(#[from] ProdromeError),
    /// A constructor refused a term.
    #[error("{0}")]
    Fpl(#[from] FplError),
}

/// The effects in force of a todo, read as moves of goals.
pub struct Mover {
    pub todo: TodoId,
    pub effects: Effects,
}

/// The writes that replace the effects of some todos by links.
pub struct Links<P> {
    /// The events to append, in order.
    pub events: Vec<TodoEvent<P>>,
    /// The number of goal memberships written.
    pub written: usize,
    /// The number of percents and of levels of goals that the writer chose,
    /// because the store held none.
    pub defaulted: usize,
    /// The number of movers that are no goal and whose spec is a course. The
    /// writer keeps each of them as it is.
    pub kept: usize,
}

/// The todos with effects in force, with their effects. A todo whose effects
/// conflict has the first candidate that moves a goal.
#[must_use]
pub fn movers<P: Payload>(rows: &[Entry<TodoEvent<P>>]) -> Vec<Mover> {
    rows.iter()
        .filter_map(|entry| {
            let effects = entry
                .reading
                .effects
                .iter()
                .find(|effects| !effects.situations().is_empty())?;
            Some(Mover {
                todo: entry.key.clone(),
                effects: effects.clone(),
            })
        })
        .collect()
}

/// The number of cost moves (`AtMost`) of the movers: a cost has no link.
#[must_use]
pub fn costs(movers: &[Mover]) -> usize {
    movers
        .iter()
        .flat_map(|mover| moves(&mover.effects))
        .filter(|(_, mv)| matches!(mv.bound, Bound::AtMost { .. }))
        .count()
}

/// The goal and the move of each move of the effects. For a todo with a
/// deadline, the move is the one that holds once the todo is done.
fn moves(effects: &Effects) -> Vec<(&TodoId, Move)> {
    match effects {
        Effects::Open { moves } => moves.iter().map(|(goal, mv)| (goal, *mv)).collect(),
        Effects::Due { moves, .. } => moves
            .iter()
            .map(|(goal, outcome)| (goal, outcome.done()))
            .collect(),
    }
}

/// The offset of the link that replaces the move `mv` of a goal whose own
/// reading has the level `judged` at the write. The move raises the goal to
/// `x` with likelihood `q`. The lift is `q·max(0, x − judged)/(1 − judged)`,
/// and 0 where `judged` is 1.
/// The offset is `1 − lift`. A todo of this offset reads `1 − lift·(1 − v)` to
/// its goal where the todo reads `v`. A cost (`AtMost`) and a target at or
/// below `judged` lift nothing, and give the offset 1.
#[must_use]
pub fn offset_of(judged: f64, mv: &Move) -> f64 {
    let lift = match mv.bound {
        Bound::AtLeast { level } if judged < 1.0 => {
            mv.likelihood.get() * (level.get() - judged).max(0.0) / (1.0 - judged)
        }
        Bound::AtLeast { .. } | Bound::AtMost { .. } => 0.0,
    };
    1.0 - lift
}

/// The events that write the effects `effects` of the todo `todo`, read at
/// `at`. `stores` is the set that the rows were read against: it gives the
/// level of each goal at `at`.
///
/// If the rows hold no effects in force, the events are the links and the
/// course of `link`, and none of them is an `EffectsRevised`. After the
/// events, the rows still hold no effects in force. If the rows hold effects
/// in force, the one event is an `EffectsRevised` of the todo.
///
/// # Errors
///
/// Effects that hold a cost, where the rows hold no effects in force; a goal
/// that the rows do not hold; a term or an event that its constructor refuses.
pub fn write<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    stores: &Stores,
    at: Datetime,
    actor: &str,
    note: &str,
    todo: TodoId,
    effects: Effects,
) -> Result<Vec<TodoEvent<P>>, Refused> {
    if !movers(rows).is_empty() {
        return Ok(vec![mk_effects_revised(
            todo.as_str(),
            at,
            actor,
            effects,
            note,
        )?]);
    }
    let movers = [Mover { todo, effects }];
    match costs(&movers) {
        0 => {
            let mut events = link(rows, stores, at, actor, note, &movers)?.events;
            let [mover] = &movers;
            events.extend(retimed(rows, at, actor, note, mover)?);
            Ok(events)
        }
        costs => Err(Refused::Costs(costs)),
    }
}

/// What the spec in force of a todo is: a group, no spec, a percent with no
/// deadline, a percent with a deadline, or a term that is no such course
/// (for example a `Recur`, a `Curve` or a computed form).
enum Own {
    /// The spec is a group: it keeps its price, and the todo gets only links.
    Group,
    /// The spec states no price.
    Unpriced,
    /// A flat price, or a course with no deadline: it reads `percent`.
    Open { percent: f64 },
    /// A decay, or a course with a deadline: it reads `percent` after
    /// `deadline`.
    Due { percent: f64, deadline: Instant },
    /// Any other term: a recurring course, a curve, a computed course.
    Other,
}

/// The own course that the spec `spec` states, read at `now`.
fn course_of(spec: &Term, now: Instant) -> Own {
    let spec = in_force(spec, now);
    if Group::of_term(spec).is_some() {
        return Own::Group;
    }
    match spec.out() {
        TermF::Kernel(KernelF::Flat { value }) => Own::Open { percent: *value },
        TermF::Kernel(KernelF::Decay { end, end_date, .. }) => Own::Due {
            percent: *end,
            deadline: *end_date,
        },
        TermF::Kernel(KernelF::Offset { delta, term }) => match term.out() {
            TermF::Kernel(KernelF::Flat { value }) if *value == 0.0 => {
                Own::Open { percent: *delta }
            }
            TermF::Kernel(KernelF::Decay { end, end_date, .. }) if *end == 0.0 => Own::Due {
                percent: *delta,
                deadline: *end_date,
            },
            TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => Own::Other,
        },
        TermF::Kernel(KernelF::Absent) => Own::Unpriced,
        TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => Own::Other,
    }
}

/// The deadline of the own course of a todo at `at`: `None` where the todo has
/// no course with a deadline, and where concurrent writers wrote several specs.
/// The work linked to the todo does not change it.
#[must_use]
pub fn deadline_of<P: Payload>(entry: &Entry<TodoEvent<P>>, at: Datetime) -> Option<Instant> {
    let now = instant_of(at);
    let [spec] = candidates(entry, now)[..] else {
        return None;
    };
    match course_of(&goal::own_of(spec), now) {
        Own::Due { deadline, .. } => Some(deadline),
        Own::Group | Own::Unpriced | Own::Open { .. } | Own::Other => None,
    }
}

/// The spec that gives the todo of `mover` the deadline of its effects, where
/// its course has a percent and a different deadline, or no deadline and the
/// effects ask one. The course keeps its percent.
fn retimed<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    at: Datetime,
    actor: &str,
    note: &str,
    mover: &Mover,
) -> Result<Option<TodoEvent<P>>, Refused> {
    let now = instant_of(at);
    let Some(entry) = rows.iter().find(|entry| entry.key == mover.todo) else {
        return Ok(None);
    };
    if moves(&mover.effects)
        .iter()
        .any(|(goal, _)| **goal == mover.todo)
    {
        return Ok(None);
    }
    let percent = match (course_of(&spec_of(entry, now)?, now), &mover.effects) {
        (Own::Open { percent }, Effects::Due { .. })
        | (Own::Due { percent, .. }, Effects::Open { .. }) => percent,
        (
            Own::Due { percent, deadline },
            Effects::Due {
                deadline: asked, ..
            },
        ) if deadline != instant_of(*asked) => percent,
        (Own::Due { .. }, Effects::Due { .. })
        | (Own::Open { .. }, Effects::Open { .. })
        | (Own::Group | Own::Unpriced | Own::Other, Effects::Open { .. } | Effects::Due { .. }) => {
            return Ok(None)
        }
    };
    let lead = lead_of(entry, &mover.effects);
    Ok(Some(mk_spec_revised(
        mover.todo.as_str(),
        at,
        actor,
        course(percent, &mover.effects, lead)?,
        note,
    )?))
}

/// The links of `movers`, read at `at` against `stores`: for each goal that
/// they move, the revised spec of the goal, and for each mover that is no
/// goal, its course.
///
/// # Errors
///
/// A goal that the store does not hold, or a term that its constructor refuses.
pub fn link<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    stores: &Stores,
    at: Datetime,
    actor: &str,
    note: &str,
    movers: &[Mover],
) -> Result<Links<P>, Refused> {
    let now = instant_of(at);
    let find = |todo: &TodoId| rows.iter().find(|entry| &entry.key == todo);
    let mut members: BTreeMap<&TodoId, Vec<(&TodoId, Move)>> = BTreeMap::new();
    for mover in movers {
        for (goal, mv) in moves(&mover.effects) {
            members.entry(goal).or_default().push((&mover.todo, mv));
        }
    }

    let mut linking = Linking::new(stores);
    let mut events = Vec::new();
    let mut written = 0;
    let mut defaulted = 0;
    for (goal, edges) in &members {
        let entry = find(goal).ok_or_else(|| Refused::NoSuchTodo((*goal).clone()))?;
        written += edges.len();
        let spec = spec_of(entry, now)?;
        let base = match Group::of_term(&spec) {
            Some(group) => group,
            None if spec == mk_absent() => {
                defaulted += 1;
                Group::of_own(ALL_OF, mk_flat(DEFAULT_PERCENT)?)?
            }
            None => Group::of_own(ALL_OF, spec)?,
        };
        let judged = if *base.own() == mk_absent() {
            0.0
        } else {
            let home = fold::prodrome_of(entry.genesis.as_ref());
            levels(&mut linking, base.own(), &home)(now).unwrap_or_else(|| {
                defaulted += 1;
                DEFAULT_PERCENT
            })
        };
        let group = base.with(
            edges
                .iter()
                .map(|(todo, mv)| Edge {
                    member: Referent::Here((*todo).clone()),
                    weight: 1.0,
                    offset: offset_of(judged, mv),
                })
                .collect(),
        )?;
        events.push(mk_spec_revised(
            goal.as_str(),
            at,
            actor,
            group.term().clone(),
            note,
        )?);
    }

    let mut kept = 0;
    for mover in movers {
        if members.contains_key(&mover.todo) {
            continue;
        }
        let Some(entry) = find(&mover.todo) else {
            continue;
        };
        match course_of(&spec_of(entry, now)?, now) {
            Own::Unpriced => {
                defaulted += 1;
                let lead = lead_of(entry, &mover.effects);
                events.push(mk_spec_revised(
                    mover.todo.as_str(),
                    at,
                    actor,
                    course(DEFAULT_PERCENT, &mover.effects, lead)?,
                    note,
                )?);
            }
            Own::Open { .. } | Own::Due { .. } | Own::Other => kept += 1,
            Own::Group => {}
        }
    }
    Ok(Links {
        events,
        written,
        defaulted,
        kept,
    })
}

/// The goals whose group in force at `at` holds `todo` as a member, sorted.
/// It is the inverse of [`write()`]: after `write` links a todo into a goal, the
/// goal is in the result, and after the link is removed, it is not.
#[must_use]
pub fn goals_of<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    todo: &TodoId,
    at: Datetime,
) -> Vec<TodoId> {
    let now = instant_of(at);
    let member = Referent::Here(todo.clone());
    rows.iter()
        .filter(|entry| {
            candidates(entry, now)
                .into_iter()
                .filter_map(Group::of_term)
                .any(|group| group.edges().iter().any(|edge| edge.member == member))
        })
        .map(|entry| entry.key.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// The `EffectsRevised` that leaves each mover with no move.
///
/// # Errors
///
/// A todo id that the store refuses.
pub fn cleared<P: Payload>(
    movers: &[Mover],
    at: Datetime,
    actor: &str,
    note: &str,
) -> Result<Vec<TodoEvent<P>>, ProdromeError> {
    movers
        .iter()
        .map(|mover| mk_effects_revised(mover.todo.as_str(), at, actor, Effects::default(), note))
        .collect()
}

/// The lead-up in hours from the filing of the todo to the deadline of the
/// effects, and 0 for effects with no deadline.
fn lead_of<P: Payload>(entry: &Entry<TodoEvent<P>>, effects: &Effects) -> f64 {
    match effects {
        Effects::Open { .. } => 0.0,
        Effects::Due { deadline, .. } => {
            let span = instant_of(*deadline) - instant_of(entry.begun);
            (span.num_seconds() as f64 / 3600.0).max(SHORTEST_LEAD_HOURS)
        }
    }
}

/// The course of a todo with the percent `percent`: it reads `percent` while
/// the todo is undone, and with a deadline it reads about 1 until the lead-up
/// of `lead_hours` before the deadline.
fn course(percent: f64, effects: &Effects, lead_hours: f64) -> Result<Term, FplError> {
    let authored = match effects {
        Effects::Due { deadline, .. } if percent < BEFORE_LEAD => mk_decay(
            BEFORE_LEAD,
            percent,
            instant_of(*deadline),
            delta_from_hours(lead_hours),
            None,
        )?,
        Effects::Open { .. } | Effects::Due { .. } => mk_flat(percent)?,
    };
    Ok(Closed::of(&authored)
        .and_then(|closed| translate(&closed))
        .map_or(authored, |closed| closed.term()))
}
