//! Links in place of moves: a todo that moved goals is a member of each goal,
//! and its own course says how urgent it is while it is undone.
//!
//! A goal is a todo whose spec is a group (SPEC §5, GROUP). A link adds the
//! todo as a member of the group of the goal, with no offset. A goal that was a
//! leaf keeps its level as the judged row of the new group. The course of a
//! todo is `Offset(p, Flat(0))`, where `p` is the percent of the todo. With a
//! deadline, the course is the translation of `Decay(0.98, p, deadline, lead)`.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::instant::{instant_of, FplError, Instant};
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_fpl::plan::translate;
use prodrome_term::fpl::{delta_from_hours, mk_decay, mk_flat};
use prodrome_term::term::{Closed, KernelF, Term, TermF};
use prodrome_todo::event::{
    mk_effects_revised, mk_spec_revised, Bound, Effects, TodoEvent, TodoId,
};
use prodrome_todo::group::{Edge, Group, Referent, ALL_OF};
use prodrome_todo::payload::Payload;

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
    /// The number of percents and judged levels that the writer chose, because
    /// the store held none.
    pub defaulted: usize,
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
        .flat_map(|mover| bounds(&mover.effects))
        .filter(|(_, bound)| matches!(bound, Bound::AtMost { .. }))
        .count()
}

/// The goal and the bound of each move of the effects.
fn bounds(effects: &Effects) -> Vec<(&TodoId, Bound)> {
    match effects {
        Effects::Open { moves } => moves.iter().map(|(goal, mv)| (goal, mv.bound)).collect(),
        Effects::Due { moves, .. } => moves
            .iter()
            .map(|(goal, outcome)| (goal, outcome.done().bound))
            .collect(),
    }
}

/// The events that write the effects `effects` of the todo `todo`, read at
/// `at`.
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
        0 => Ok(link(rows, at, actor, note, &movers)?.events),
        costs => Err(Refused::Costs(costs)),
    }
}

/// The links of `movers`, read at `at`: for each goal that they move, the
/// revised spec of the goal, and for each mover that is no goal, its course.
///
/// # Errors
///
/// A goal that the store does not hold, or a term that its constructor refuses.
pub fn link<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    at: Datetime,
    actor: &str,
    note: &str,
    movers: &[Mover],
) -> Result<Links<P>, Refused> {
    let now = instant_of(at);
    let find = |todo: &TodoId| rows.iter().find(|entry| &entry.key == todo);
    let mut members: BTreeMap<&TodoId, Vec<Edge>> = BTreeMap::new();
    for mover in movers {
        for (goal, _) in bounds(&mover.effects) {
            members.entry(goal).or_default().push(Edge {
                member: Referent::Here(mover.todo.clone()),
                weight: 1.0,
                offset: 0.0,
            });
        }
    }

    let mut events = Vec::new();
    let mut written = 0;
    let mut defaulted = 0;
    for (goal, edges) in &members {
        let entry = find(goal).ok_or_else(|| Refused::NoSuchTodo((*goal).clone()))?;
        written += edges.len();
        let base = match Group::of_term(in_force(entry.spec(), now)) {
            Some(group) => group,
            None => {
                let judged = entry.value().ok().flatten().unwrap_or_else(|| {
                    defaulted += 1;
                    DEFAULT_PERCENT
                });
                Group::of_judged(ALL_OF, judged)?
            }
        };
        let group = base.with(edges.clone())?;
        events.push(mk_spec_revised(
            goal.as_str(),
            at,
            actor,
            group.term().clone(),
            note,
        )?);
    }

    for mover in movers {
        if members.contains_key(&mover.todo) {
            continue;
        }
        let Some(entry) = find(&mover.todo) else {
            continue;
        };
        if let Some((percent, lead)) = course_of(entry, &mover.effects, now) {
            let percent = percent.unwrap_or_else(|| {
                defaulted += 1;
                DEFAULT_PERCENT
            });
            events.push(mk_spec_revised(
                mover.todo.as_str(),
                at,
                actor,
                course(percent, &mover.effects, lead)?,
                note,
            )?);
        }
    }
    Ok(Links {
        events,
        written,
        defaulted,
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
            Group::of_term(in_force(entry.spec(), now))
                .is_some_and(|group| group.edges().iter().any(|edge| edge.member == member))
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

/// The percent that the spec of the todo states (`None` where it states
/// none), and the lead-up from the filing of the todo to its deadline, for a
/// todo that needs a course. A spec that is a course already needs none, and a
/// spec that is a group keeps its price: the todo gets only its links.
fn course_of<P: Payload>(
    entry: &Entry<TodoEvent<P>>,
    effects: &Effects,
    now: Instant,
) -> Option<(Option<f64>, f64)> {
    let lead = match effects {
        Effects::Open { .. } => 0.0,
        Effects::Due { deadline, .. } => {
            let span = instant_of(*deadline) - instant_of(entry.begun);
            (span.num_seconds() as f64 / 3600.0).max(SHORTEST_LEAD_HOURS)
        }
    };
    let spec = in_force(entry.spec(), now);
    if Group::of_term(spec).is_some() {
        return None;
    }
    match spec.out() {
        TermF::Kernel(KernelF::Flat { value }) => Some((Some(*value), lead)),
        TermF::Kernel(KernelF::Decay { end, .. }) => Some((Some(*end), lead)),
        TermF::Kernel(KernelF::Offset { .. }) => None,
        TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => Some((None, lead)),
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
