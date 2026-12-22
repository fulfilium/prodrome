//! `link`: one link of a todo to a goal, written in the effects of the todo.
//! The writer of links is `prodrome::work`, in the library.

use prodrome::event::{Level, TodoId};
use prodrome::work::{self, Link, Refused};

use crate::command::Stamp;
use crate::others::Others;
use crate::{actor_of, of_todos, price, read, Error, Outcome, Store};

/// A refusal of the writer, as a refusal of the verb.
impl From<Refused> for Error {
    fn from(refused: Refused) -> Error {
        match refused {
            Refused::NoSuchTodo(todo) => Error::NoSuchTodo(todo),
            Refused::NoMissed { .. } => Error::usage(format!("{refused}: give --missed LEVEL, or write all the links of the todo with prodrome effects")),
            Refused::NoDeadline(_) | Refused::Passed(_) => {
                Error::usage(format!("{refused} (prodrome revise --deadline)"))
            }
            Refused::Parts(_)
            | Refused::Itself(_)
            | Refused::NotAbove { .. }
            | Refused::Counted { .. }
            | Refused::MissedAbove { .. }
            | Refused::NotOpen(_)
            | Refused::Conflict(_) => Error::usage(refused.to_string()),
            Refused::Store(error) => Error::Store(error),
            Refused::Fpl(error) => Error::Fpl(error),
        }
    }
}

/// `link ID GOAL --done LEVEL [--missed LEVEL]`: it prints the name of the
/// last object that it wrote.
///
/// # Errors
///
/// No `--done`, a level outside [0, 1], and each refusal of [`work::link`].
pub fn link(
    store: &Store,
    id: &str,
    goal: &str,
    done: Option<f64>,
    missed: Option<f64>,
    stamp: &Stamp,
) -> Result<Outcome, Error> {
    let (todo, goal) = (TodoId::new(id)?, TodoId::new(goal)?);
    let done = done.ok_or_else(|| {
        Error::usage(format!(
            "a link states a level: give --done LEVEL, the level of {goal} with {todo} done, a number from 0 to 1"
        ))
    })?;
    let link = Link {
        goal,
        done: Level::new(done)?,
        missed: missed.map(Level::new).transpose()?,
    };
    let at = price::instant(stamp.at.as_deref())?;
    let actor = actor_of(stamp)?;
    let reading = read(store, at, Others::none())?;
    let mut said = String::new();
    let (rows, stores) = (reading.rows.entries(), reading.rows.stores());
    for event in work::link(rows, stores, at, &actor, &stamp.note, &todo, link)? {
        said = store.append(of_todos(event))?.to_hex();
    }
    Ok(Outcome::said(said))
}
