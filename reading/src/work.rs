//! The work that a todo does for its goals: a *link*. A link names a goal,
//! the level of the goal with the todo done, and, for a todo with a
//! deadline, the level of the goal once the deadline passed with the todo
//! not done.
//!
//! The effects of the todo hold its links and its deadline (SPEC §4,
//! `EffectsRevised`), so [`Effects::situations`] answers which goals a todo
//! works for. A link writes nothing on the goal. The spec of the goal states
//! the goal's own reading, and [`crate::groups::Plan::level`] computes the
//! level from both (SPEC §7.6).

use std::collections::BTreeMap;

use prodrome_data::instant::{datetime_of, instant_of, FplError, Instant};
use prodrome_data::level::{Level, Likelihood};
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_term::fpl::mk_absent;
use prodrome_term::term::{Argument, KernelF, Term, TermF};
use prodrome_todo::event::{
    mk_effects_revised, mk_outcome, mk_spec_revised, Bound, Effects, Move, TodoEvent, TodoId,
};
use prodrome_todo::group::Group;
use prodrome_todo::payload::Payload;

use crate::groups::in_force;
use crate::view::Entry;

/// Why a link is not written.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Refused {
    #[error("no todo {:?} in this store", .0.as_str())]
    NoSuchTodo(TodoId),
    #[error("{0} is a group: its level is the mean of its parts, and work changes the reading of a todo that is not a group; link one of the parts of {0}")]
    Parts(TodoId),
    #[error("{0} is the todo and the goal of the link: an open todo that no other todo moves raises itself, with no link")]
    Itself(TodoId),
    #[error("{todo} has the deadline {deadline:?}, so its link to {goal} needs the level of {goal} once the deadline passed with {todo} not done")]
    NoMissed {
        todo: TodoId,
        goal: TodoId,
        deadline: Datetime,
    },
    #[error("{0} has no deadline, so its link has no missed level; give {0} a deadline first, or leave the missed level out")]
    NoDeadline(TodoId),
    #[error("two writers revised the effects of {0}, and neither read the other; write the effects that hold, then link")]
    Conflict(TodoId),
    #[error("{0}")]
    Store(#[from] ProdromeError),
    #[error("{0}")]
    Fpl(#[from] FplError),
}

/// What the function of a todo states, for a reader of its links.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Function {
    /// No more than open and done: no function, or one level.
    Open,
    /// No more than open, done and missed: a fall to one level at a deadline.
    Due(Instant),
    /// A group: the parts of the todo.
    Parts,
    /// More: a recurrence, a curve, a reference, or a computed form.
    More,
}

impl Function {
    /// What the term in force at `now` of the function `spec` states.
    #[must_use]
    pub fn of(spec: &Term, now: Instant) -> Function {
        let spec = in_force(spec, now);
        if Group::of_term(spec).is_some() {
            return Function::Parts;
        }
        let course = match spec.out() {
            TermF::Kernel(KernelF::Offset { term, .. }) => term,
            TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => spec,
        };
        match course.out() {
            TermF::Kernel(KernelF::Absent | KernelF::Flat { .. }) => Function::Open,
            TermF::Kernel(KernelF::Decay { end_date, .. }) => Function::Due(*end_date),
            TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => Function::More,
        }
    }
}

/// Whether `entry` keeps no function once its effects hold its links and its
/// deadline: its function states no more than they do, no todo of `rows`
/// moves it, and the function of no other todo of `rows` reads it.
#[must_use]
pub fn spent<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    entry: &Entry<TodoEvent<P>>,
    now: Instant,
) -> bool {
    let plain = match Function::of(entry.spec(), now) {
        Function::Open | Function::Due(_) => true,
        Function::Parts | Function::More => false,
    };
    plain
        && !rows.iter().any(|other| {
            other
                .reading
                .effects
                .iter()
                .any(|effects| effects.situations().contains(&&entry.key))
                || other.key != entry.key && names(in_force(other.spec(), now), &entry.key)
        })
}

/// Whether `spec` reads the todo `todo`, by a reference or as an argument of
/// a call. A reference to a todo of another store with the same key counts.
fn names(spec: &Term, todo: &TodoId) -> bool {
    spec.any(|layer| {
        let mut below = false;
        layer.each_child(|child| below |= *child);
        below
            || match layer {
                TermF::Kernel(_) => false,
                TermF::Ref { entity, .. } => entity.as_str() == todo.as_str(),
                TermF::Call { args, .. } => args.iter().any(|arg| match arg {
                    Argument::Entity(entity) => entity.as_str() == todo.as_str(),
                    Argument::Term(_)
                    | Argument::Number(_)
                    | Argument::At(_)
                    | Argument::Span(_) => false,
                }),
            }
    })
}

/// One link of a todo, as its writer states it.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub goal: TodoId,
    /// The level of the goal with the todo done.
    pub done: Level,
    /// The level of the goal once the deadline passed with the todo not
    /// done, where the writer states one.
    pub missed: Option<Level>,
}

/// The effects `effects` of the todo `todo` with `links` in them. A link
/// replaces the move of its goal, and every other move stays. `deadline` is
/// a deadline that replaces the one of `effects`.
///
/// # Errors
///
/// A link or a move that states no missed level where the result has a
/// deadline; a link that states one where the result has no deadline; a
/// missed level above the done level.
pub fn linked(
    todo: &TodoId,
    effects: Effects,
    deadline: Option<Datetime>,
    links: Vec<Link>,
) -> Result<Effects, Refused> {
    let done = |level| Move {
        bound: Bound::AtLeast { level },
        likelihood: Likelihood::CERTAIN,
    };
    let (deadline, open, mut due) = match (effects, deadline) {
        (Effects::Open { mut moves }, None) => {
            for link in links {
                match link.missed {
                    Some(_) => return Err(Refused::NoDeadline(todo.clone())),
                    None => moves.insert(link.goal, done(link.done)),
                };
            }
            return Ok(Effects::Open { moves });
        }
        (Effects::Open { moves }, Some(deadline)) => (deadline, moves, BTreeMap::new()),
        (Effects::Due { deadline, moves }, stated) => {
            (stated.unwrap_or(deadline), BTreeMap::new(), moves)
        }
    };
    let no_missed = |goal: &TodoId| Refused::NoMissed {
        todo: todo.clone(),
        goal: goal.clone(),
        deadline,
    };
    if let Some(goal) = open
        .keys()
        .find(|goal| !links.iter().any(|link| link.goal == **goal))
    {
        return Err(no_missed(goal));
    }
    for link in links {
        let missed = link.missed.ok_or_else(|| no_missed(&link.goal))?;
        due.insert(link.goal, mk_outcome(done(link.done), missed)?);
    }
    Ok(Effects::Due {
        deadline,
        moves: due,
    })
}

/// The events that write the link `link` of the todo `todo`, read at `at`:
/// the effects of the todo with the link, and the end of the todo's function
/// where it is [`spent`]. The effects then hold the deadline of the todo.
///
/// # Errors
///
/// A todo or a goal that `rows` do not hold, a link from a todo to itself, a
/// link from a group or to one, two effects in force, and each refusal of
/// [`linked`].
pub fn link<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    at: Datetime,
    actor: &str,
    note: &str,
    todo: &TodoId,
    link: Link,
) -> Result<Vec<TodoEvent<P>>, Refused> {
    let now = instant_of(at);
    let find = |key: &TodoId| {
        rows.iter()
            .find(|entry| entry.key == *key)
            .ok_or_else(|| Refused::NoSuchTodo(key.clone()))
    };
    let (entry, goal) = (find(todo)?, find(&link.goal)?);
    if entry.key == goal.key {
        return Err(Refused::Itself(todo.clone()));
    }
    for end in [entry, goal] {
        if Function::of(end.spec(), now) == Function::Parts {
            return Err(Refused::Parts(end.key.clone()));
        }
    }
    let [effects] = &entry.reading.effects[..] else {
        return Err(Refused::Conflict(todo.clone()));
    };
    let spent = spent(rows, entry, now);
    let deadline = match (Function::of(entry.spec(), now), effects) {
        (Function::Due(end), Effects::Open { .. }) => Some(datetime_of(end)?),
        (Function::Due(end), Effects::Due { .. }) if spent => Some(datetime_of(end)?),
        (Function::Due(_), Effects::Due { .. })
        | (Function::Open | Function::Parts | Function::More, _) => None,
    };
    let effects = linked(todo, effects.clone(), deadline, vec![link])?;
    let mut events = vec![mk_effects_revised(todo.as_str(), at, actor, effects, note)?];
    if spent {
        events.extend(ended(entry, at, actor, note)?);
    }
    Ok(events)
}

/// The event that leaves the todo of `entry` with no function, or `None`
/// where it has none.
///
/// # Errors
///
/// An actor or a note that the store refuses.
pub fn ended<P: Payload>(
    entry: &Entry<TodoEvent<P>>,
    at: Datetime,
    actor: &str,
    note: &str,
) -> Result<Option<TodoEvent<P>>, ProdromeError> {
    let none = mk_absent();
    (*entry.spec() != none)
        .then(|| mk_spec_revised(entry.key.as_str(), at, actor, none, note))
        .transpose()
}
