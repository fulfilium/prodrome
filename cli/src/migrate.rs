//! `migrate-work`: the verb that moves the links of a goal from the function
//! of the goal to the effects of the todos. [`migrate::migrate`] gives the
//! events, and this module appends them and prints the counts.

use std::collections::BTreeMap;
use std::path::Path;

use prodrome::event::Level;
use prodrome::groups::located;
use prodrome::migrate::{self, Migrated, Refused};

use crate::command::Stamp;
use crate::others::Others;
use crate::{actor_of, of_todos, price, read, Error, Outcome, Row, Store};

impl From<Refused> for Error {
    fn from(refused: Refused) -> Error {
        match refused {
            Refused::Unstated(keys) => Error::usage(format!(
                "{} links have the offset 0, which states no gain of the goal: nothing was written. Write each one with the level that the goal has with the todo done, as GOAL<TODO LEVEL, on one line of a file, and give the file with --levels:\n{}",
                keys.len(),
                keys.join("\n")
            )),
            Refused::Needless(_) | Refused::NotAbove { .. } => {
                Error::usage(format!("--levels: {refused}: nothing was written"))
            }
            Refused::Work(refused) => refused.into(),
            Refused::Store(error) => Error::Store(error),
            Refused::Fpl(error) => Error::Fpl(error),
        }
    }
}

/// The levels of the file `levels`: one `GOAL<TODO LEVEL` on each line.
fn stated(levels: Option<&Path>) -> Result<BTreeMap<String, Level>, Error> {
    let Some(path) = levels else {
        return Ok(BTreeMap::new());
    };
    let text = std::fs::read_to_string(path)
        .map_err(|why| Error::usage(format!("--levels {}: {why}", path.display())))?;
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let refused = || Error::usage(format!("--levels: {line:?} is not GOAL<TODO LEVEL"));
            let (key, level) = line.trim().rsplit_once(' ').ok_or_else(refused)?;
            let level = level.parse().map_err(|_| refused())?;
            Ok((key.trim().to_owned(), Level::new(level)?))
        })
        .collect()
}

/// `migrate-work`: append the events of [`migrate::migrate`], and print the
/// counts.
///
/// # Errors
///
/// A line of `levels` that is not `GOAL<TODO LEVEL`, and each refusal of
/// [`migrate::migrate`]. The verb then writes nothing.
pub fn migrate(store: &Store, levels: Option<&Path>, stamp: &Stamp) -> Result<Outcome, Error> {
    let at = price::instant(stamp.at.as_deref())?;
    let actor = actor_of(stamp)?;
    let levels = stated(levels)?;
    let before = read(store, at, Others::none())?;
    let home = before.home();
    let rows: Vec<Row> = before
        .rows
        .entries()
        .iter()
        .filter(|entry| located(entry).0 == home)
        .cloned()
        .collect();
    let Migrated {
        events,
        own,
        restored,
        written,
        ended,
        left_out,
        left_open,
        assumed,
        undecided,
    } = migrate::migrate(
        before.rows.nodes(),
        &rows,
        before.rows.stores(),
        store.policy(),
        at,
        &actor,
        &stamp.note,
        levels,
    )?;
    for event in events {
        store.append(of_todos(event))?;
    }
    let mut said = format!(
        "goals given their own reading {own}\ngoals given their links back {restored}\nlinks written {written}\nfunctions ended {ended}\nlinks with the offset 1, not written {left_out}"
    );
    for (what, keys) in [
        ("links with the offset 1 whose todo is open", left_open),
        (
            "links with no missed level, written with the level of the goal",
            assumed,
        ),
        ("links not decided", undecided),
    ] {
        said.push_str(&format!("\n{what} {}", keys.len()));
        for key in keys {
            said.push_str(&format!("\n  {key}"));
        }
    }
    Ok(Outcome::said(said))
}
