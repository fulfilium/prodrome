//! The state of the todos of a set of stores for the plan kernel: each todo
//! as a situation, the actions that move them, and the history of both
//! (SPEC §7.6).

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::instant::{instant_of, FplError};
use prodrome_fpl::fpl::{Instant, Prodrome, Standing};
use prodrome_fpl::plan::{self as kernel, Action, Anchors, Course, Fulfillment};
use prodrome_term::fpl::Outcome;
use prodrome_term::term::{Closed, KernelF};
use prodrome_todo::event::{Effects, TodoEvent};
use prodrome_todo::payload::Payload;

use super::{key_of, located, Groups, Located};
use crate::view::Entry;

/// The todos that the effects in force of the open todos move. An action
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

    /// Whether the set holds `at`.
    #[must_use]
    pub fn contains(&self, at: &Located) -> bool {
        self.0.contains(at)
    }
}

/// The todos that a reader takes as moved by other todos.
impl FromIterator<Located> for Moves {
    fn from_iter<I: IntoIterator<Item = Located>>(situations: I) -> Moves {
        Moves(situations.into_iter().collect())
    }
}

/// The kernel's input for a set of stores: its situations, its actions and
/// the history of both, and the todos that have a price.
pub(super) struct State {
    pub situations: kernel::Situations,
    /// The todo of each key of `situations`.
    pub situated: BTreeMap<kernel::Key, Located>,
    pub actions: kernel::Actions,
    pub anchors: Anchors,
    /// For an action in conflict, the candidates after the first. The first
    /// candidate is in `actions`.
    pub rivals: BTreeMap<kernel::Key, Vec<Action>>,
    /// Each todo that has a price.
    pub priced: BTreeSet<Located>,
}

/// The situations, the actions, the anchors and the priced todos of
/// `entries`, with the groups `groups`, read at `now`.
///
/// One rule holds for each todo that is not a group. The todo is a
/// situation: an open todo with its function as its course, and any other
/// todo with the level 1. The latest judgment of the situation is the latest
/// instant of the writes in force of its spec register, and the instant from
/// which the todo exists where it has none.
///
/// The todo is an action where a candidate of its effects in force moves a
/// todo. An open todo that `moves` does not hold also raises itself to 1, so
/// it is always an action. An open action has a price. The action of a todo
/// that is not open has a fulfillment from its outcome ([`fulfillment`]) and
/// no price.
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
    let mut situations = kernel::Situations::new();
    let mut situated = BTreeMap::new();
    let mut anchors = Anchors::default();
    let mut actions = Vec::new();
    let mut rivals = BTreeMap::new();
    let mut priced = BTreeSet::new();
    for entry in entries {
        let at = located(entry);
        if groups.group(&at).is_some() {
            continue;
        }
        let key = key_of(&at);
        let judged = entry.reading.judged.iter().max();
        anchors
            .judged
            .insert(key.clone(), instant_of(*judged.unwrap_or(&entry.begun)));
        let outcome = entry.outcome().iter().flatten().max_by_key(|out| out.at());
        let function = match entry.linked().at(now) {
            Standing::Term(closed) => Some(closed),
            Standing::OnLoop | Standing::Unknown(_) => None,
        };
        let course = match outcome {
            Some(_) => Some(kernel::progress(1.0)?),
            None => function.map(course),
        };
        let own = course
            .as_ref()
            .filter(|_| outcome.is_none() && !moves.contains(&at));
        let mut candidates = candidates(&entry.reading.effects, &at.0, &key, own)?.into_iter();
        if let Some(first) = candidates.next() {
            if let Some(fulfillment) = fulfillment(outcome, function, &first) {
                anchors.fulfillments.insert(key.clone(), fulfillment);
                actions.push((key.clone(), first));
            }
            if outcome.is_none() {
                rivals.insert(key.clone(), candidates.collect());
                priced.insert(at.clone());
            }
        }
        if let Some(course) = course {
            situated.insert(key.clone(), at);
            situations.insert(key, course);
        }
    }
    Ok(State {
        situations,
        situated,
        actions: actions.into_iter().collect(),
        anchors,
        rivals,
        priced,
    })
}

/// The action of the todo `key` of `store` for each candidate of its effects,
/// or no action where no candidate moves a todo. `own` is the course of the
/// todo where the todo raises itself: each action then also raises `key` to
/// 1, and the deadline of an action with no other move is the deadline of the
/// course.
fn candidates(
    effects: &[Effects],
    store: &Prodrome,
    key: &kernel::Key,
    own: Option<&Course>,
) -> Result<Vec<Action>, FplError> {
    let works = |effects: &Effects| !effects.situations().is_empty();
    match own {
        Some(course) => effects
            .iter()
            .map(|effects| {
                if works(effects) {
                    action_of(effects, store).and_raising(key)
                } else {
                    Action::raising(key, course)
                }
            })
            .collect(),
        None if effects.iter().any(works) => Ok(effects
            .iter()
            .map(|effects| action_of(effects, store))
            .collect()),
        None => Ok(Vec::new()),
    }
}

/// The fulfillment of `action`, the action of a todo with the function
/// `function` in force and the settlement `outcome`, or `None` where the
/// todo does not act.
///
/// An open todo recurs where its function is a `Recur`, and is done once
/// otherwise. A completed todo was done at its completion. A todo that was
/// cancelled after its deadline did not meet the deadline, and a todo that
/// was cancelled before it does not act.
fn fulfillment(
    outcome: Option<&Outcome>,
    function: Option<&Closed>,
    action: &Action,
) -> Option<Fulfillment> {
    match (outcome, action) {
        (Some(Outcome::Completed(at)), _) => Some(Fulfillment::Done { at: *at }),
        (Some(Outcome::Cancelled(at)), Action::Due { deadline, .. }) => {
            (deadline < at).then_some(Fulfillment::Once)
        }
        (Some(Outcome::Cancelled(_)), Action::Open(_)) => None,
        (None, _) => Some(match function.map(|closed| (closed, closed.out())) {
            Some((closed, KernelF::Recur { todo, .. })) => Fulfillment::Recurring {
                todo: todo.clone(),
                term: closed.clone(),
            },
            Some(_) | None => Fulfillment::Once,
        }),
    }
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
