//! Links in place of moves: a todo that moved goals is a member of each goal,
//! and its own course says how urgent it is while it is undone.
//!
//! A goal is a todo whose spec is a group (SPEC §5, GROUP). A link adds the
//! todo as a member of the group of the goal, with no offset. A goal that was a
//! leaf keeps its level as the judged row of the new group. The course of a
//! todo is `Offset(p, Flat(0))`, where `p` is the percent of the todo. With a
//! deadline, the course is the translation of `Decay(0.98, p, deadline, lead)`.

use std::collections::BTreeMap;

use prodrome::event::{mk_effects_revised, mk_spec_revised, Bound, Effects, TodoEvent, TodoId};
use prodrome::fpl::{delta_from_hours, instant_of, mk_decay, mk_flat, Closed, Instant};
use prodrome::group::{Edge, Group, Referent, ALL_OF};
use prodrome::groups::in_force;
use prodrome::literal::Datetime;
use prodrome::plan::translate;
use prodrome::reference::Todo;
use prodrome::term::{KernelF, Term, TermF};

use crate::command::Stamp;
use crate::others::Others;
use crate::{actor_of, of_todos, price, read, Error, Outcome, Reading, Row, Store};

/// The percent that a todo with no typed percent gets.
const DEFAULT: f64 = 0.5;

/// What a deadline todo reads before its lead-up.
const BEFORE_LEAD: f64 = 0.98;

/// The shortest lead-up that a course takes: a deadline that is not after the
/// filing of the todo.
const SHORTEST_LEAD_HOURS: f64 = 1.0;

/// The effects in force of a todo, read as moves of goals.
pub struct Mover {
    pub todo: TodoId,
    pub effects: Effects,
}

/// The writes that replace the effects of some todos by links.
pub struct Links {
    /// The events to append, in order.
    pub events: Vec<TodoEvent<Todo>>,
    /// The number of goal memberships written.
    pub written: usize,
    /// The number of percents and judged levels that the writer chose, because
    /// the store held none.
    pub defaulted: usize,
}

/// The todos with effects in force, with their effects. A todo whose effects
/// conflict has the first candidate that moves a goal.
#[must_use]
pub fn movers(reading: &Reading) -> Vec<Mover> {
    reading
        .rows
        .entries()
        .iter()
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

/// The links of `movers`, read at `at`: for each goal that they move, the
/// revised spec of the goal, and for each mover that is no goal, its course.
///
/// # Errors
///
/// A goal that the store does not hold, or a term that its constructor refuses.
pub fn link(
    reading: &Reading,
    at: Datetime,
    actor: &str,
    note: &str,
    movers: &[Mover],
) -> Result<Links, Error> {
    let now = instant_of(at);
    let find = |todo: &TodoId| {
        reading
            .rows
            .entries()
            .iter()
            .find(|entry| &entry.key == todo)
    };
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
        let entry = find(goal).ok_or_else(|| Error::NoSuchTodo((*goal).clone()))?;
        written += edges.len();
        let base = match Group::of_term(in_force(entry.spec(), now)) {
            Some(group) => group,
            None => {
                let judged = entry.value().ok().flatten().unwrap_or_else(|| {
                    defaulted += 1;
                    DEFAULT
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
                DEFAULT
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

/// The `EffectsRevised` that leaves each mover with no move.
///
/// # Errors
///
/// A todo id that the store refuses.
pub fn cleared(
    movers: &[Mover],
    at: Datetime,
    actor: &str,
    note: &str,
) -> Result<Vec<TodoEvent<Todo>>, Error> {
    movers
        .iter()
        .map(|mover| {
            Ok(mk_effects_revised(
                mover.todo.as_str(),
                at,
                actor,
                Effects::default(),
                note,
            )?)
        })
        .collect()
}

/// The percent that the spec of the todo states (`None` where it states
/// none), and the lead-up from the filing of the todo to its deadline, for a
/// todo that needs a course. A spec that is a course already needs none.
fn course_of(entry: &Row, effects: &Effects, now: Instant) -> Option<(Option<f64>, f64)> {
    let lead = match effects {
        Effects::Open { .. } => 0.0,
        Effects::Due { deadline, .. } => {
            let span = instant_of(*deadline) - instant_of(entry.begun);
            (span.num_seconds() as f64 / 3600.0).max(SHORTEST_LEAD_HOURS)
        }
    };
    match in_force(entry.spec(), now).out() {
        TermF::Kernel(KernelF::Flat { value }) => Some((Some(*value), lead)),
        TermF::Kernel(KernelF::Decay { end, .. }) => Some((Some(*end), lead)),
        TermF::Kernel(KernelF::Offset { .. }) => None,
        TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => Some((None, lead)),
    }
}

/// The course of a todo with the percent `percent`: it reads `percent` while
/// the todo is undone, and with a deadline it reads about 1 until the lead-up
/// of `lead_hours` before the deadline.
fn course(percent: f64, effects: &Effects, lead_hours: f64) -> Result<Term, Error> {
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

/// `migrate-links`: replace the effects of every todo by links, and print the
/// counts of what the verb read and wrote. It refuses a store that holds a
/// cost, because a cost has no link.
///
/// # Errors
///
/// A store with cost moves, and each refusal of the reading and the writes.
pub fn migrate(store: &Store, stamp: &Stamp) -> Result<Outcome, Error> {
    let at = price::instant(stamp.at.as_deref())?;
    let actor = actor_of(stamp)?;
    let before = read(store, at, Others::none())?;
    let movers = movers(&before);
    let costs = costs(&movers);
    if costs > 0 {
        return Err(Error::usage(format!(
            "the store holds {costs} cost moves (AtMost), and a cost has no link: nothing was written"
        )));
    }
    let moves: usize = movers
        .iter()
        .map(|mover| mover.effects.situations().len())
        .sum();
    let links = link(&before, at, &actor, &stamp.note, &movers)?;
    for event in links
        .events
        .into_iter()
        .chain(cleared(&movers, at, &actor, &stamp.note)?)
    {
        store.append(of_todos(event))?;
    }
    let after = read(store, at, Others::none())?;
    let now = instant_of(at);
    let groups = |reading: &Reading| -> Vec<(TodoId, Group)> {
        reading
            .rows
            .entries()
            .iter()
            .filter_map(|entry| {
                Group::of_term(in_force(entry.spec(), now)).map(|group| (entry.key.clone(), group))
            })
            .collect()
    };
    let goals_after = groups(&after);
    let groups_before = groups(&before);
    let goals_before: std::collections::BTreeSet<&TodoId> = groups_before
        .iter()
        .map(|(goal, _)| goal)
        .chain(movers.iter().flat_map(|mover| mover.effects.situations()))
        .collect();
    let linked: std::collections::BTreeSet<&TodoId> = goals_after
        .iter()
        .flat_map(|(_, group)| group.edges().iter().map(|edge| edge.member.todo()))
        .collect();
    let judged = goals_after
        .iter()
        .filter(|(_, group)| group.judged().is_some())
        .count();
    let effects_after = after
        .rows
        .entries()
        .iter()
        .filter(|entry| {
            entry
                .reading
                .effects
                .iter()
                .any(|e| !e.situations().is_empty())
        })
        .count();
    Ok(Outcome::said(format!(
        "moves in force {moves}\nlinks written {}\ntodos with effects before {}\ntodos linked after {}\neffects in force after {effects_after}\ngoals before {}\ngoals after {}\ntodos given the default {DEFAULT} {}\ngoals with a judged row {judged}",
        links.written,
        movers.len(),
        linked.len(),
        goals_before.len(),
        goals_after.len(),
        links.defaulted,
    )))
}
