//! `link`, `revise` and `cancel`: what a todo costs a goal, a new reading or a
//! deadline, and a cancel. The writers are `prodrome::work`, in the library.
//! Each verb prints on the standard error the levels that it changed.

use std::collections::BTreeMap;

use prodrome::course::{course, courses, Course};
use prodrome::event::{EventKind, Level, TodoEvent, TodoId};
use prodrome::groups::{Located, Moved, Plan};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::term::{expand, Term};
use prodrome::work::{self, Cancel, Hand, Link, Refused};

use crate::command::Stamp;
use crate::others::Others;
use crate::render::works_for;
use crate::{actor_of, of_todos, price, read, require_known, Error, Outcome, Reading, Store};

/// A refusal of a writer, as a refusal of the verb.
impl From<Refused> for Error {
    fn from(refused: Refused) -> Error {
        match refused {
            Refused::NoSuchTodo(todo) => Error::NoSuchTodo(todo),
            Refused::NoDeadline(_) | Refused::Passed(_) => {
                Error::usage(format!("{refused} (prodrome revise --deadline)"))
            }
            Refused::NoLevel(_) => Error::usage(format!("{refused}: give --now and --done")),
            Refused::LowestNow { .. } => Error::usage(format!("{refused} (--missed)")),
            Refused::Parts(_)
            | Refused::Itself(_)
            | Refused::NotOpen(_)
            | Refused::Rhythm(_)
            | Refused::NowAbove { .. }
            | Refused::MissedAbove { .. }
            | Refused::Low { .. }
            | Refused::LowestMissed { .. }
            | Refused::Moves(_)
            | Refused::Held(_) => Error::usage(refused.to_string()),
            Refused::Store(error) => Error::Store(error),
            Refused::Fpl(error) => Error::Fpl(error),
        }
    }
}

/// The levels of a `link` as the command line gives them.
#[derive(Debug, Clone, Copy, clap::Args)]
pub struct Levels {
    /// The level of the goal now.
    #[arg(long, value_name = "LEVEL")]
    pub now: Option<f64>,
    /// The level of the goal with the todo done.
    #[arg(long, value_name = "LEVEL")]
    pub done: Option<f64>,
    /// The level of the goal once the deadline of the todo has passed with
    /// the todo not done, or where nobody cares for a todo that recurs.
    #[arg(long, value_name = "LEVEL")]
    pub missed: Option<f64>,
}

/// `link ID GOAL`: it prints the name of the last object that it wrote.
///
/// # Errors
///
/// No level at all, a level outside [0, 1], and each refusal of
/// [`work::link`].
pub fn link(
    store: &Store,
    id: &str,
    goal: &str,
    levels: Levels,
    stamp: &Stamp,
) -> Result<Outcome, Error> {
    let (todo, goal) = (TodoId::new(id)?, TodoId::new(goal)?);
    let Levels { now, done, missed } = levels;
    if let (None, None, None) = (now, done, missed) {
        return Err(Error::usage(format!(
            "a link states a level from 0 to 1: give --now LEVEL where {goal} is lower than its level says because of {todo}, and --done LEVEL where its level says already what {todo} costs it"
        )));
    }
    let level = |level: Option<f64>| level.map(Level::new).transpose();
    let link = Link {
        goal,
        now: level(now)?,
        done: level(done)?,
        missed: level(missed)?,
    };
    let at = price::instant(stamp.at.as_deref())?;
    require_known(store, &todo, at)?;
    let reading = read(store, at, Others::none())?;
    let (rows, stores) = (reading.rows.entries(), reading.rows.stores());
    let actor = actor_of(stamp)?;
    let events = work::link(rows, stores, hand(at, &actor, stamp), &todo, &link)?;
    append(store, &reading, at, events)
}

/// `revise ID`, for the term `spec` of the words of the command.
///
/// # Errors
///
/// Each refusal of [`work::revise`].
pub fn revise(
    store: &Store,
    reading: &Reading,
    at: Datetime,
    todo: &TodoId,
    spec: Term,
    (actor, note): (&str, &str),
) -> Result<Outcome, Error> {
    let (rows, stores) = (reading.rows.entries(), reading.rows.stores());
    let home = reading.home();
    let due = match course(&expand(&spec, stores.bodies(&home), stores.limit())) {
        Some(Course::Due(_)) => true,
        Some(Course::Recurs { .. }) | None => false,
    };
    let hand = Hand { at, actor, note };
    let events = work::revise(rows, stores, hand, todo, spec)?;
    let mut outcome = append(store, reading, at, events)?;
    let goals = rows
        .iter()
        .filter(|entry| due && entry.key == *todo && courses(entry, stores).is_empty());
    for (goal, _) in goals.flat_map(|entry| entry.reading.holds_down()) {
        outcome.warnings.push(format!(
            "to say how low {goal} is once the deadline has passed: prodrome link {todo} {goal} --missed LEVEL"
        ));
    }
    Ok(outcome)
}

/// `cancel ID`.
///
/// # Errors
///
/// No answer where the todo holds a goal down, and each refusal of
/// [`work::cancel`].
pub fn cancel(
    store: &Store,
    id: &str,
    why: Option<Cancel>,
    stamp: &Stamp,
) -> Result<Outcome, Error> {
    let todo = TodoId::new(id)?;
    let at = price::instant(stamp.at.as_deref())?;
    require_known(store, &todo, at)?;
    let reading = read(store, at, Others::none())?;
    let rows = reading.rows.entries();
    let held: Vec<&str> = rows
        .iter()
        .filter(|entry| entry.key == todo)
        .flat_map(|entry| entry.reading.holds_down())
        .map(|(goal, _)| goal.as_str())
        .collect();
    let why = match why {
        Some(why) => why,
        None if held.is_empty() => Cancel::Nobody,
        None => {
            return Err(Error::usage(format!(
                "{todo} holds down {}: was there no fault, or will nobody do it? With --why no-fault each goal rises, and with --why nobody each goal stays where it is",
                held.join(", ")
            )))
        }
    };
    let actor = actor_of(stamp)?;
    let events = work::cancel(rows, hand(at, &actor, stamp), &todo, why)?;
    append(store, &reading, at, events)
}

fn hand<'a>(at: Datetime, actor: &'a str, stamp: &'a Stamp) -> Hand<'a> {
    Hand {
        at,
        actor,
        note: &stamp.note,
    }
}

/// Appends `events`, and gives the name of the last one. The warnings hold
/// each pair of a todo and a goal whose levels the events changed, and each
/// goal that reads another level than the one that somebody said.
fn append(
    store: &Store,
    before: &Reading,
    at: Datetime,
    events: Vec<TodoEvent<Todo>>,
) -> Result<Outcome, Error> {
    let costs = events.iter().any(|event| match &event.kind {
        EventKind::CostRevised(_) | EventKind::GoalRead(_) => true,
        EventKind::SpecRevised { .. } | EventKind::Cancelled { .. } => before
            .rows
            .entries()
            .iter()
            .any(|entry| entry.key == event.header.todo && !entry.reading.costs.is_empty()),
        EventKind::Created { .. }
        | EventKind::Completed { .. }
        | EventKind::Reopened { .. }
        | EventKind::Tended { .. }
        | EventKind::Authored(_)
        | EventKind::EntryRevised(_) => false,
    });
    let names = store
        .append_all(events.into_iter().map(of_todos))
        .map_err(|stopped| stopped.why)?;
    let outcome = Outcome::said(names.last().map(|name| name.to_hex()).unwrap_or_default());
    if !costs {
        return Ok(outcome);
    }
    let after = read(store, at, Others::none())?;
    let old = all_moved(before)?;
    let changed = all_moved(&after)?
        .into_iter()
        .filter(|(at, goals)| old.get(at) != Some(goals))
        .flat_map(|((_, todo), goals)| {
            goals
                .into_iter()
                .map(move |(goal, moved)| format!("{todo} holds down {}", works_for(&goal, &moved)))
        })
        .collect();
    Ok(outcome.warning(changed))
}

/// What each open todo does for its goals.
fn all_moved(reading: &Reading) -> Result<BTreeMap<Located, BTreeMap<TodoId, Moved>>, Error> {
    let entries = reading.rows.entries();
    let now = prodrome::fpl::instant_of(reading.rows.at());
    let open = entries.iter().filter(|entry| entry.is_open());
    Ok(Plan::moved_with(entries, open, now, reading.rows.stores())?)
}
