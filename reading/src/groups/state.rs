//! The state of the todos of a set of stores for the plan kernel: what each
//! reference of a tree can name, and how much of each todo that costs a goal
//! is fulfilled (SPEC §7.6).

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::instant::FplError;
use prodrome_fpl::fpl::{Instant, Links, Prodrome, Standing, Stores};
use prodrome_fpl::plan::{self as kernel, Course, Fulfillment, Goal, Situation};
use prodrome_term::fpl::Outcome;
use prodrome_term::term::{expand, Term};
use prodrome_todo::event::TodoEvent;
use prodrome_todo::payload::Payload;

use super::{key_of, located, Groups, Located};
use crate::course::{course, Course as Shape};
use crate::todo::{demand, Seen};
use crate::view::Entry;

/// The kernel's input for a set of stores, and the todos that have a price.
pub(crate) struct State {
    pub situations: kernel::Situations,
    /// The todo of each key of `situations`.
    pub situated: BTreeMap<kernel::Key, Located>,
    pub todos: kernel::Todos,
    /// Each todo that has a price.
    pub priced: BTreeSet<Located>,
}

/// The state of `entries` at `now`, with the groups `groups`, where the specs
/// read `against`.
///
/// Each todo that is not a group is a situation. A todo that is not open
/// reads 1. An open todo that a cost or a reading over other todos makes a
/// goal reads the product of SPEC §7.6, and any other open todo reads its own
/// function. An open todo that does not link at `now` is no situation. A todo
/// that is on a loop at `now` is one, and it reads `∅`.
///
/// A todo has a price where it is open, is no group, and costs something to an
/// open goal that is no group. So does an open todo that no todo with a price holds down, because to do it is the
/// one way to raise it.
///
/// # Errors
///
/// A term that a smart constructor refuses.
pub(super) fn state<P: Payload>(
    entries: &[Entry<TodoEvent<P>>],
    groups: &Groups,
    now: Instant,
    against: &Stores,
) -> Result<State, FplError> {
    let mut links = Links::new(against);
    let mut costs: BTreeMap<kernel::Key, BTreeMap<kernel::Key, f64>> = BTreeMap::new();
    let mut held = BTreeSet::new();
    let mut state = State {
        situations: kernel::Situations::new(),
        situated: BTreeMap::new(),
        todos: kernel::Todos::new(),
        priced: BTreeSet::new(),
    };
    // The open todos that are no group.
    let parts: BTreeSet<Located> = entries
        .iter()
        .filter(|entry| settlement(entry).is_none())
        .map(located)
        .filter(|at| groups.group(at).is_none())
        .collect();
    for entry in entries {
        let at = located(entry);
        let key = key_of(&at);
        for (goal, left) in entry.reading.holds_down() {
            let goal = (at.0.clone(), goal.clone());
            let holds = parts.contains(&at) && parts.contains(&goal);
            let goal = key_of(&goal);
            if holds {
                held.insert(goal.clone());
                state.priced.insert(at.clone());
            }
            costs
                .entry(goal)
                .or_default()
                .insert(key.clone(), left.get());
        }
        state.todos.insert(key, fulfillment(entry, &mut links));
    }
    for entry in entries {
        let at = located(entry);
        if groups.group(&at).is_some() {
            continue;
        }
        let key = key_of(&at);
        let situation = if settlement(entry).is_some() {
            Situation::Settled
        } else {
            match entry.linked().at(now) {
                Standing::Unknown(_) => continue,
                Standing::Term(_) | Standing::OnLoop => {}
            }
            if !held.contains(&key) {
                state.priced.insert(at.clone());
            }
            match costs.remove(&key) {
                None if entry.reading.seen.iter().all(|seen| seen.over.is_empty()) => {
                    Situation::Todo(entry.linked().whole())
                }
                costs => goal(entry, costs.unwrap_or_default(), &mut links)?,
            }
        };
        state.situated.insert(key.clone(), at);
        state.situations.insert(key, situation);
    }
    Ok(state)
}

/// The goal that the open todo of `entry` is, where the todos of `costs` cost
/// it. Where one reading stands, its term is the link of the todo, which also
/// holds the history of the todo. A goal that nobody gave a spec is the link of
/// its checklist. Where several stand, each one is linked
/// alone, because each has its own numbers.
fn goal<P: Payload>(
    entry: &Entry<TodoEvent<P>>,
    costs: BTreeMap<kernel::Key, f64>,
    links: &mut Links,
) -> Result<Situation, FplError> {
    let (store, _) = located(entry);
    let over = |seen: &Seen| {
        seen.over
            .iter()
            .map(|(todo, left)| (key_of(&(store.clone(), todo.clone())), left.get()))
            .collect::<BTreeMap<_, _>>()
    };
    let readings = match &entry.reading.seen[..] {
        [] => vec![(entry.linked().whole(), BTreeMap::new())],
        [seen] => vec![(entry.linked().whole(), over(seen))],
        several => {
            let mut readings = Vec::new();
            for seen in several {
                for items in &entry.reading.checklists {
                    let term = demand(Some(&seen.spec), seen.over.is_empty(), *items)?;
                    readings.extend(
                        term.map(|term| (links.link_term(&term, &store).whole(), over(seen))),
                    );
                }
            }
            readings
        }
    };
    Ok(Situation::Goal(Goal::new(readings, costs)))
}

/// The latest settlement of a todo, or `None` where the todo is open.
pub(crate) fn settlement<P: Payload>(entry: &Entry<TodoEvent<P>>) -> Option<&Outcome> {
    entry.outcome().iter().flatten().max_by_key(|out| out.at())
}

/// How much of the todo of `entry` is fulfilled: a completed todo is done, and
/// any other todo reads its courses.
fn fulfillment<P: Payload>(entry: &Entry<TodoEvent<P>>, links: &mut Links) -> Fulfillment {
    let (store, _) = located(entry);
    let mut courses = || {
        entry
            .reading
            .seen
            .iter()
            .filter_map(|seen| course_of(&seen.spec, &store, links))
            .collect()
    };
    match settlement(entry) {
        Some(Outcome::Completed(_)) => Fulfillment::Done,
        Some(Outcome::Cancelled(_)) => Fulfillment::Cancelled(courses()),
        None => Fulfillment::Open(courses()),
    }
}

/// The course that the spec `spec` of a todo of `store` is, where each call
/// stands for its expansion. `None` for a spec that is none.
fn course_of(spec: &Term, store: &Prodrome, links: &mut Links) -> Option<Course> {
    let stores = links.stores();
    let shape = course(&expand(spec, stores.bodies(store), stores.limit()))?;
    let term = links.link_term(spec, store).whole();
    Some(match shape {
        Shape::Due(_) => Course::Once(term),
        Shape::Recurs { todo } => Course::Recurs { todo, term },
    })
}
