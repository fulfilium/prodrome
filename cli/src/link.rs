//! `migrate-links`: the verb that replaces the effects of a store by links. The
//! writer of links is `prodrome::link`, in the library.

use std::collections::BTreeSet;

use prodrome::event::TodoId;
use prodrome::fpl::instant_of;
use prodrome::fpl::mk_absent;
use prodrome::goal::spec_of;
use prodrome::group::Group;
use prodrome::link::{cleared, costs, link, movers, Refused, DEFAULT_PERCENT};

use crate::command::Stamp;
use crate::others::Others;
use crate::{actor_of, of_todos, price, read, Error, Outcome, Reading, Store};

/// A refusal of the writer, as a refusal of the verb.
impl From<Refused> for Error {
    fn from(refused: Refused) -> Error {
        match refused {
            Refused::NoSuchTodo(todo) => Error::NoSuchTodo(todo),
            Refused::Costs(_) => Error::Usage(refused.to_string()),
            Refused::Store(error) => Error::Store(error),
            Refused::Fpl(error) => Error::Fpl(error),
        }
    }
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
    let movers = movers(before.rows.entries());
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
    let links = link(
        before.rows.entries(),
        before.rows.stores(),
        at,
        &actor,
        &stamp.note,
        &movers,
    )?;
    for event in links
        .events
        .into_iter()
        .chain(cleared(&movers, at, &actor, &stamp.note)?)
    {
        store.append(of_todos(event))?;
    }
    let after = read(store, at, Others::none())?;
    let now = instant_of(at);
    let groups = |reading: &Reading| -> Result<Vec<(TodoId, Group)>, Error> {
        reading
            .rows
            .entries()
            .iter()
            .filter_map(|entry| match spec_of(entry, now) {
                Ok(spec) => Group::of_term(&spec).map(|group| Ok((entry.key.clone(), group))),
                Err(why) => Some(Err(why.into())),
            })
            .collect()
    };
    let goals_after = groups(&after)?;
    let groups_before = groups(&before)?;
    let goals_before: BTreeSet<&TodoId> = groups_before
        .iter()
        .map(|(goal, _)| goal)
        .chain(movers.iter().flat_map(|mover| mover.effects.situations()))
        .collect();
    let linked: BTreeSet<&TodoId> = goals_after
        .iter()
        .flat_map(|(_, group)| group.edges().iter().map(|edge| edge.member.todo()))
        .collect();
    let own = goals_after
        .iter()
        .filter(|(_, group)| *group.own() != mk_absent())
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
        "moves in force {moves}\nlinks written {}\ntodos with effects before {}\ntodos linked after {}\neffects in force after {effects_after}\ngoals before {}\ngoals after {}\nown courses kept {}\ntodos given the default {DEFAULT_PERCENT} {}\ngoals with an own reading {own}",
        links.written,
        movers.len(),
        linked.len(),
        goals_before.len(),
        goals_after.len(),
        links.kept,
        links.defaulted,
    )))
}
