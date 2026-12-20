//! The moves that a reading gives to the todos of a set of stores: which
//! todos are situations, and which are actions that move them.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::instant::{instant_of, FplError};
use prodrome_fpl::fpl::{Instant, Prodrome, Standing};
use prodrome_fpl::plan::{self as kernel, Action, Course};
use prodrome_term::term::{Closed, KernelF};
use prodrome_todo::event::{Effects, TodoEvent};
use prodrome_todo::payload::Payload;

use super::{key_of, located, Groups, Located};
use crate::view::Entry;

/// The todos that the effects in force of the open todos move: the
/// situations of a set of stores whose todos state what they do. An action
/// moves todos of its own store only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moves(BTreeSet<Located>);

impl Moves {
    /// The todos that the effects in force of the open todos of `entries`
    /// move, in the store of each open todo.
    #[must_use]
    pub fn of<P: Payload>(entries: &[Entry<TodoEvent<P>>]) -> Moves {
        Moves(
            entries
                .iter()
                .filter(|entry| entry.is_open())
                .flat_map(|entry| {
                    let (store, _) = located(entry);
                    entry
                        .reading
                        .effects
                        .iter()
                        .flat_map(Effects::situations)
                        .map(move |todo| (store.clone(), todo.clone()))
                })
                .collect(),
        )
    }

    /// Whether no open todo has a move in force.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether `at` is a situation.
    #[must_use]
    pub fn contains(&self, at: &Located) -> bool {
        self.0.contains(at)
    }
}

/// The situations that a reader chooses.
impl FromIterator<Located> for Moves {
    fn from_iter<I: IntoIterator<Item = Located>>(situations: I) -> Moves {
        Moves(situations.into_iter().collect())
    }
}

/// The kernel's input for a set of stores: its situations and actions, and
/// the todos that have a price.
pub(super) struct State {
    pub situations: kernel::Situations,
    /// The todo of each key of `situations`.
    pub situated: BTreeMap<kernel::Key, Located>,
    pub actions: kernel::Actions,
    /// For an action in conflict, the candidates after the first. The first
    /// candidate is in `actions`.
    pub rivals: BTreeMap<kernel::Key, Vec<Action>>,
    /// Each todo that has a price.
    pub priced: BTreeSet<Located>,
}

/// The situations, the actions and the priced todos of `entries`, with the
/// groups `groups`, read at `now`.
///
/// The todos that `moves` holds are the situations, and the function of each
/// is its course. Any other todo that is not a group reads `∅` in the tree.
/// The actions are the open todos outside the set, each with the effects in
/// force of its effects register.
///
/// Where `moves` is empty, the set is a tree of todos: every todo that is
/// not a group is a situation with its own course, and each open one is an
/// action that raises itself ([`Action::raising`]).
///
/// # Errors
///
/// A level that a constructor refuses. It is built from the level 1, so no
/// store gives one.
pub(super) fn state<P: Payload>(
    moves: &Moves,
    entries: &[Entry<TodoEvent<P>>],
    groups: &Groups,
    now: Instant,
) -> Result<State, FplError> {
    let todos = entries
        .iter()
        .filter(|entry| groups.group(&located(entry)).is_none());
    let mut courses = kernel::Situations::new();
    let mut situated = BTreeMap::new();
    let mut actions = Vec::new();
    let mut rivals = BTreeMap::new();
    let mut priced = BTreeSet::new();
    for entry in todos {
        let at = located(entry);
        let key = key_of(&at);
        if moves.is_empty() || moves.contains(&at) {
            if !entry.is_open() {
                situated.insert(key.clone(), at);
                courses.insert(key, kernel::progress(1.0)?);
            } else if let Standing::Term(closed) = entry.linked().at(now) {
                let course = course(closed);
                if moves.is_empty() {
                    actions.push((key.clone(), Action::raising(&key, &course)?));
                    priced.insert(at.clone());
                }
                situated.insert(key.clone(), at);
                courses.insert(key, course);
            }
        } else if entry.is_open() {
            let mut candidates = entry
                .reading
                .effects
                .iter()
                .map(|effects| action_of(effects, &at.0));
            if let Some(first) = candidates.next() {
                actions.push((key.clone(), first));
                rivals.insert(key, candidates.collect());
                priced.insert(at);
            }
        }
    }
    Ok(State {
        situations: courses,
        situated,
        actions: actions.into_iter().collect(),
        rivals,
        priced,
    })
}

/// The action that some effects of a todo of `store` give.
fn action_of(effects: &Effects, store: &Prodrome) -> Action {
    let key = |todo| key_of(&(store.clone(), todo));
    match effects {
        Effects::Open { moves } => Action::Open(
            moves
                .iter()
                .map(|(todo, done)| (key(todo.clone()), *done))
                .collect(),
        ),
        Effects::Due { deadline, moves } => Action::Due {
            deadline: instant_of(*deadline),
            moves: moves
                .iter()
                .map(|(todo, outcome)| (key(todo.clone()), *outcome))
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
