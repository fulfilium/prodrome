//! The moves that a reading gives to the todos of a store: which todos are
//! situations, and which are actions that move them.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::instant::{instant_of, FplError};
use prodrome_fpl::fpl::{Instant, Standing};
use prodrome_fpl::plan::{self as kernel, Action, Course, Leaf};
use prodrome_term::term::{Closed, KernelF};
use prodrome_todo::event::{Effects, TodoEvent, TodoId};
use prodrome_todo::payload::Payload;

use super::{key_of, shape, Groups};
use crate::view::Entry;

/// What the open todos of a store move.
#[derive(Debug, Clone, PartialEq)]
pub enum Moves {
    /// The todo tree: each todo is a situation, and each open todo is an
    /// action that moves itself with the bound `AtLeast(1)` and the
    /// likelihood 1 ([`kernel::leaves`]).
    Own,
    /// The todos in the set are the situations, and the function of each is
    /// its course. Any other todo reads `∅` in the tree. The actions are the
    /// open todos outside the set, each with the effects in force of its
    /// effects register.
    Stated(BTreeSet<TodoId>),
}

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

impl Moves {
    /// The situations, the actions and the priced todos of `entries`, with
    /// the groups `groups`, read at `now`.
    ///
    /// # Errors
    ///
    /// A level or an outcome that a constructor refuses. They are built from
    /// the level 1, so no store gives one.
    pub(super) fn state<P: Payload>(
        &self,
        entries: &[Entry<TodoEvent<P>>],
        groups: &Groups,
        now: Instant,
    ) -> Result<State, FplError> {
        let todos = entries
            .iter()
            .filter(|entry| groups.group(&entry.key).is_none());
        match self {
            Moves::Own => {
                let leaves = todos.map(|entry| {
                    if !entry.is_open() {
                        return Some((key_of(&entry.key), Leaf::Done));
                    }
                    match entry.linked().at(now) {
                        Standing::Term(closed) => {
                            Some((key_of(&entry.key), Leaf::Live(course(closed))))
                        }
                        Standing::OnLoop | Standing::Unknown(_) => None,
                    }
                });
                let (situations, actions) = kernel::leaves(leaves.flatten())?;
                let priced = entries
                    .iter()
                    .filter(|entry| entry.is_open())
                    .filter_map(|entry| {
                        let is_group = groups.group(&entry.key).is_some();
                        let below = if is_group {
                            shape(groups, &entry.key, &mut Vec::new()).leaves()
                        } else {
                            BTreeSet::from([entry.key.clone()])
                        };
                        // A todo that does not link is not in the tree's todos,
                        // and it does not count in a group.
                        let keys: Vec<kernel::Key> = below
                            .iter()
                            .map(key_of)
                            .filter(|key| situations.contains_key(key))
                            .collect();
                        (is_group || !keys.is_empty()).then(|| (entry.key.clone(), keys))
                    })
                    .collect();
                Ok(State {
                    situations,
                    actions,
                    rivals: BTreeMap::new(),
                    priced,
                })
            }
            Moves::Stated(stated) => {
                let mut situations = kernel::Situations::new();
                let mut actions = Vec::new();
                let mut rivals = BTreeMap::new();
                let mut priced = BTreeMap::new();
                for entry in todos {
                    let key = key_of(&entry.key);
                    if stated.contains(&entry.key) {
                        if !entry.is_open() {
                            situations.insert(key, kernel::progress(1.0)?);
                        } else if let Standing::Term(closed) = entry.linked().at(now) {
                            situations.insert(key, course(closed));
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
                    situations,
                    actions: actions.into_iter().collect(),
                    rivals,
                    priced,
                })
            }
        }
    }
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
