//! The moves that a reading gives to the todos of a store: which todos are
//! situations, and which are actions that move them.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::instant::{instant_of, FplError};
use prodrome_fpl::fpl::{Instant, Standing};
use prodrome_fpl::plan::{self as kernel, Action, Course};
use prodrome_term::term::{Closed, KernelF};
use prodrome_todo::event::{Effects, TodoEvent, TodoId};
use prodrome_todo::payload::Payload;

use super::{key_of, Groups};
use crate::view::Entry;

/// The kernel's input for a store: its situations and actions, and the todos
/// that have a price.
pub(super) struct State {
    pub situations: kernel::Situations,
    pub actions: kernel::Actions,
    /// For an action in conflict, the candidates after the first. The first
    /// candidate is in `actions`.
    pub rivals: BTreeMap<kernel::Key, Vec<Action>>,
    /// Each todo that has a price, with the actions that the price leaves
    /// as they are in the plan.
    pub priced: BTreeMap<TodoId, Vec<kernel::Key>>,
}

/// The situations, the actions and the priced todos of `entries`, with the
/// groups `groups`, read at `now`.
///
/// The todos in `situations` are the situations, and the function of each is
/// its course. Any other todo that is not a group reads `∅` in the tree. The
/// actions are the open todos outside the set, each with the effects in force
/// of its effects register.
///
/// # Errors
///
/// A level that a constructor refuses. It is built from the level 1, so no
/// store gives one.
pub(super) fn state<P: Payload>(
    situations: &BTreeSet<TodoId>,
    entries: &[Entry<TodoEvent<P>>],
    groups: &Groups,
    now: Instant,
) -> Result<State, FplError> {
    let todos = entries
        .iter()
        .filter(|entry| groups.group(&entry.key).is_none());
    let mut courses = kernel::Situations::new();
    let mut actions = Vec::new();
    let mut rivals = BTreeMap::new();
    let mut priced = BTreeMap::new();
    for entry in todos {
        let key = key_of(&entry.key);
        if situations.contains(&entry.key) {
            if !entry.is_open() {
                courses.insert(key, kernel::progress(1.0)?);
            } else if let Standing::Term(closed) = entry.linked().at(now) {
                courses.insert(key, course(closed));
            }
        } else if entry.is_open() {
            let mut candidates = entry.reading.effects.iter().map(action_of);
            if let Some(first) = candidates.next() {
                actions.push((key.clone(), first));
                rivals.insert(key.clone(), candidates.collect());
                priced.insert(entry.key.clone(), vec![key]);
            }
        }
    }
    Ok(State {
        situations: courses,
        actions: actions.into_iter().collect(),
        rivals,
        priced,
    })
}

/// The todos that the effects in force of the open todos of `entries` move:
/// the situations of a store whose todos state what they do.
#[must_use]
pub fn moved<P: Payload>(entries: &[Entry<TodoEvent<P>>]) -> BTreeSet<TodoId> {
    entries
        .iter()
        .filter(|entry| entry.is_open())
        .flat_map(|entry| entry.reading.effects.iter())
        .flat_map(Effects::situations)
        .cloned()
        .collect()
}

/// The action that some effects give.
fn action_of(effects: &Effects) -> Action {
    match effects {
        Effects::Open { moves } => Action::Open(
            moves
                .iter()
                .map(|(todo, done)| (key_of(todo), *done))
                .collect(),
        ),
        Effects::Due { deadline, moves } => Action::Due {
            deadline: instant_of(*deadline),
            moves: moves
                .iter()
                .map(|(todo, outcome)| (key_of(todo), *outcome))
                .collect(),
        },
    }
}

/// A decay is missed after its end date, as `plan::due` builds it. Every
/// other function is ongoing at every instant.
fn course(closed: &Closed) -> Course {
    if let KernelF::Decay { end_date, .. } = closed.out() {
        Course::Missable {
            term: closed.clone(),
            deadline: *end_date,
        }
    } else {
        Course::Open(closed.clone())
    }
}
