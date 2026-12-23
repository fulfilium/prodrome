//! The work that a todo does for its goals: a *link*. A link names a goal,
//! the share of the shortfall of the goal that the todo closes, and, for a
//! todo with a deadline, the level of the goal once the deadline passed with
//! the todo not done.
//!
//! A person says a level: the level of the goal with the todo done. [`link`]
//! turns that level into the share once, against the level that the goal has
//! at the write. The share then means the same whatever happens to the goal.
//! [`crate::groups::Plan::moved_with`] turns the shares of a todo back into
//! levels.
//!
//! The effects of the todo hold its links and its deadline (SPEC §4,
//! `EffectsRevised`), so [`Effects::situations`] answers which goals a todo
//! works for. A link writes nothing on the goal. The spec of the goal states
//! the goal's own reading, and [`crate::groups::Plan::level`] computes the
//! level from both (SPEC §7.6).

use std::collections::BTreeMap;

use prodrome_data::instant::{datetime_of, instant_of, FplError, Instant};
use prodrome_data::level::{Level, Likelihood, Share};
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_fpl::fpl::Stores;
use prodrome_term::fpl::mk_absent;
use prodrome_term::term::{Argument, KernelF, Term, TermF};
use prodrome_todo::event::{
    mk_effects_revised, mk_outcome, mk_spec_revised, Bound, Effects, Move, TodoEvent, TodoId,
};
use prodrome_todo::group::Group;
use prodrome_todo::payload::Payload;

use crate::groups::{in_force, located, Plan, Unshared};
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
    #[error("{goal} has the level {now} without this link, and the level {} that the link says is not above it; say a higher level, or judge {goal} first", .done.get())]
    NotAbove { goal: TodoId, now: f64, done: Level },
    #[error("{todo} recurs, and the latest judgment of {goal} counts it as done, so a link adds nothing to that level; judge {goal} again when {todo} is not done")]
    Counted { todo: TodoId, goal: TodoId },
    #[error("the missed level {} of {goal} is above its done level {}", .missed.get(), .done.get())]
    MissedAbove {
        goal: TodoId,
        done: Level,
        missed: Level,
    },
    #[error(
        "{0} is not open, and a link says what doing an open todo will do; judge the goal instead"
    )]
    NotOpen(TodoId),
    #[error("the deadline of {0} passed, so no plan does {0}; give {0} a new deadline first")]
    Passed(TodoId),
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
pub(crate) fn names(spec: &Term, todo: &TodoId) -> bool {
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

/// One link of a todo. `Gain` is what the link says that the todo does once
/// it is done: a [`Level`] as a person says it, and a [`Share`] as the effects
/// hold it.
#[derive(Debug, Clone, PartialEq)]
pub struct Link<Gain> {
    pub goal: TodoId,
    pub done: Gain,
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
/// deadline, and a link that states one where the result has no deadline.
pub fn linked(
    todo: &TodoId,
    effects: Effects,
    deadline: Option<Datetime>,
    links: Vec<Link<Share>>,
) -> Result<Effects, Refused> {
    let done = |share| Move {
        bound: Bound::Closes { share },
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

/// The row of the todo `key`.
fn row<'a, P: Payload>(
    rows: &'a [Entry<TodoEvent<P>>],
    key: &TodoId,
) -> Result<&'a Entry<TodoEvent<P>>, Refused> {
    rows.iter()
        .find(|entry| entry.key == *key)
        .ok_or_else(|| Refused::NoSuchTodo(key.clone()))
}

/// Refuses the todo of `entry` where it is a group at `now`.
fn not_a_group<P: Payload>(entry: &Entry<TodoEvent<P>>, now: Instant) -> Result<(), Refused> {
    match Function::of(entry.spec(), now) {
        Function::Parts => Err(Refused::Parts(entry.key.clone())),
        Function::Open | Function::Due(_) | Function::More => Ok(()),
    }
}

/// The open todo `todo` of `rows`, with the effects that are in force for it.
///
/// # Errors
///
/// A todo that `rows` do not hold, a group, a todo that is not open, and two
/// effects in force.
pub fn open_todo<'a, P: Payload>(
    rows: &'a [Entry<TodoEvent<P>>],
    now: Instant,
    todo: &TodoId,
) -> Result<(&'a Entry<TodoEvent<P>>, &'a Effects), Refused> {
    let entry = row(rows, todo)?;
    not_a_group(entry, now)?;
    if !entry.is_open() {
        return Err(Refused::NotOpen(todo.clone()));
    }
    let [effects] = &entry.reading.effects[..] else {
        return Err(Refused::Conflict(todo.clone()));
    };
    Ok((entry, effects))
}

/// The link `link` of the todo `todo` at `now`, with its level as the share
/// that gives that level when the todo is done at `now`. The share does not
/// depend on the other links of the todo, so a writer of several links takes
/// each share from the same `rows`, and gives all of them to [`linked`].
///
/// # Errors
///
/// A todo or a goal that `rows` do not hold, a link from a todo to itself, a
/// link from a group or to one, a todo that is not open, two effects in force,
/// a missed level above the done level, and a level that no share gives.
pub fn checked_share<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    against: &Stores,
    now: Instant,
    todo: &TodoId,
    link: Link<Level>,
) -> Result<Link<Share>, Refused> {
    let (entry, goal) = (row(rows, todo)?, row(rows, &link.goal)?);
    if entry.key == goal.key {
        return Err(Refused::Itself(todo.clone()));
    }
    not_a_group(entry, now)?;
    not_a_group(goal, now)?;
    open_todo(rows, now, todo)?;
    let done = link.done;
    if let Some(missed) = link.missed.filter(|missed| *missed > done) {
        let goal = link.goal;
        return Err(Refused::MissedAbove { goal, done, missed });
    }
    let share = Plan::share_with(rows, (&located(entry), &located(goal)), done, now, against)
        .map_err(|unshared| match unshared {
            Unshared::NotAbove { now } => Refused::NotAbove {
                goal: link.goal.clone(),
                now,
                done,
            },
            Unshared::Counted => Refused::Counted {
                todo: todo.clone(),
                goal: link.goal.clone(),
            },
            Unshared::Refused(error) => Refused::Fpl(error),
        })?;
    Ok(Link {
        goal: link.goal,
        done: share,
        missed: link.missed,
    })
}

/// The events that write the link `link` of the todo `todo`, read at `at`:
/// the effects of the todo with the link, and the end of the todo's function
/// where it is [`spent`]. The effects then hold the deadline of the todo. The
/// goal reads the level of the link when the todo is done at `at`.
///
/// # Errors
///
/// Each refusal of [`checked_share`] and of [`linked`], and a todo whose
/// deadline passed.
pub fn link<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    against: &Stores,
    at: Datetime,
    actor: &str,
    note: &str,
    todo: &TodoId,
    link: Link<Level>,
) -> Result<Vec<TodoEvent<P>>, Refused> {
    let now = instant_of(at);
    let link = checked_share(rows, against, now, todo, link)?;
    let (entry, effects) = open_todo(rows, now, todo)?;
    let spent = spent(rows, entry, now);
    let deadline = match (Function::of(entry.spec(), now), effects) {
        (Function::Due(end), Effects::Open { .. }) => Some(datetime_of(end)?),
        (Function::Due(end), Effects::Due { .. }) if spent => Some(datetime_of(end)?),
        (Function::Due(_), Effects::Due { .. })
        | (Function::Open | Function::Parts | Function::More, _) => None,
    };
    let effects = linked(todo, effects.clone(), deadline, vec![link])?;
    match effects {
        Effects::Due { deadline, .. } if instant_of(deadline) < now => {
            return Err(Refused::Passed(todo.clone()));
        }
        Effects::Due { .. } | Effects::Open { .. } => {}
    }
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
