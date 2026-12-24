//! The state of the todos of a set of stores for the plan kernel: each todo
//! as a situation, the actions that move them, and the history of both
//! (SPEC §7.6).

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::instant::{instant_of, FplError};
use prodrome_fpl::fpl::{Instant, Prodrome, Standing};
use prodrome_fpl::plan::{self as kernel, Action, Anchors, Course, Fulfillment};
use prodrome_term::fpl::{piecewise, Outcome};
use prodrome_term::schedule::Schedule;
use prodrome_term::term::{Closed, KernelF, Stage, TermF};
use prodrome_todo::event::{Effects, TodoEvent, TodoId};
use prodrome_todo::payload::Payload;

use super::{in_force, key_of, located, Groups, Located};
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
    /// For each todo where a candidate of its effects moves a todo, and each
    /// todo that raises itself: each candidate with its action, in the order
    /// of the register. `actions` holds the action of the first candidate,
    /// where the todo acts.
    pub candidates: BTreeMap<kernel::Key, Vec<(Effects, Action)>>,
    /// Each todo that has a price.
    pub priced: BTreeSet<Located>,
}

/// The situations, the actions, the anchors and the priced todos of
/// `entries`, with the groups `groups`, read at `now`.
///
/// One rule holds for each todo that is not a group. The todo is a
/// situation: an open todo with its function over the whole time axis as its
/// course ([`prodrome_fpl::link::Linked::whole`]), and any other todo with the
/// level 1. An open todo that does not link at `now` is no situation. A todo
/// that is on a loop at `now` is one, and its course reads `∅` there. No action
/// of the state moves a todo that is not open, so such a todo reads 1 at every
/// instant of a plan. The latest judgment of the situation is the latest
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
    let settled: BTreeSet<kernel::Key> = entries
        .iter()
        .filter(|entry| settlement(entry).is_some())
        .map(|entry| key_of(&located(entry)))
        .collect();
    let mut situations = kernel::Situations::new();
    let mut situated = BTreeMap::new();
    let mut anchors = Anchors::default();
    let mut actions = Vec::new();
    let mut candidates = BTreeMap::new();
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
        let outcome = settlement(entry);
        let course = match (outcome, entry.linked().at(now)) {
            (Some(_), _) => Some(kernel::progress(1.0)?),
            (None, Standing::Term(_) | Standing::OnLoop) => {
                Some(course(entry.linked().whole(), now))
            }
            (None, Standing::Unknown(_)) => None,
        };
        let own = course
            .as_ref()
            .filter(|_| outcome.is_none() && !moves.contains(&at));
        let acts = |effects: &Effects| action_of(effects, &at.0, &settled);
        let acted = candidates_of(&entry.reading.effects, acts, &key, own)?;
        let first = acted.first().map(|(_, action)| action);
        let fulfillment = fulfillment(entry, first, now);
        if let Some(first) = first {
            if fulfillment.is_some() {
                actions.push((key.clone(), first.clone()));
            }
            if outcome.is_none() {
                priced.insert(at.clone());
            }
            candidates.insert(key.clone(), acted);
        }
        anchors
            .fulfillments
            .extend(fulfillment.map(|fulfillment| (key.clone(), fulfillment)));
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
        candidates,
        priced,
    })
}

/// The latest settlement of a todo, or `None` where the todo is open.
fn settlement<P: Payload>(entry: &Entry<TodoEvent<P>>) -> Option<&Outcome> {
    entry.outcome().iter().flatten().max_by_key(|out| out.at())
}

/// Each candidate of the effects of the todo `key` with its action, or
/// nothing where no candidate moves a todo and the todo does not raise
/// itself. `acts` gives the action of a candidate. `own` is the course of the
/// todo where the todo raises itself: each action then also raises `key` to 1,
/// and the deadline of an action with no other move is the deadline of the
/// course.
fn candidates_of(
    effects: &[Effects],
    acts: impl Fn(&Effects) -> Action,
    key: &kernel::Key,
    own: Option<&Course>,
) -> Result<Vec<(Effects, Action)>, FplError> {
    let works = |effects: &Effects| !effects.situations().is_empty();
    if own.is_none() && !effects.iter().any(works) {
        return Ok(Vec::new());
    }
    effects
        .iter()
        .map(|effects| {
            let action = match own {
                Some(_) if works(effects) => acts(effects).and_raising(key)?,
                Some(course) => Action::raising(key, course)?,
                None => acts(effects),
            };
            Ok((effects.clone(), action))
        })
        .collect()
}

/// The fulfillment of the todo of `entry` with the action `action`, or `None`
/// where the todo does not act. An open todo with no action has one too,
/// because the writer of its first link reads it ([`pending`]).
///
/// A completed todo was done at its completion. A todo that was cancelled
/// after its deadline did not meet the deadline, and a todo that was cancelled
/// before it does not act.
fn fulfillment<P: Payload>(
    entry: &Entry<TodoEvent<P>>,
    action: Option<&Action>,
    now: Instant,
) -> Option<Fulfillment> {
    match (settlement(entry), action) {
        (Some(Outcome::Completed(at)), _) => Some(Fulfillment::Done { at: *at }),
        (Some(Outcome::Cancelled(at)), Some(Action::Due { deadline, .. })) => {
            (deadline < at).then_some(Fulfillment::Once)
        }
        (Some(Outcome::Cancelled(_)), Some(Action::Open(_)) | None) => None,
        (None, _) => Some(pending(entry, now)),
    }
}

/// The fulfillment of the open todo of `entry`. The todo recurs where its
/// function at `now` is a `Recur`, and is done once otherwise. A todo that is
/// on a loop at `now` has no term there, so the piece in force of the function
/// that its writer gave says whether it recurs. The term of a todo that
/// recurs is its link over the whole time axis, as its course is.
fn pending<P: Payload>(entry: &Entry<TodoEvent<P>>, now: Instant) -> Fulfillment {
    let recurs = match entry.linked().at(now) {
        Standing::Term(closed) => passes(schedule_of(closed).at(now).out()),
        Standing::OnLoop => match in_force(entry.spec(), now).out() {
            TermF::Kernel(kernel) => passes(kernel),
            TermF::Ref { .. } | TermF::Call { .. } => None,
        },
        Standing::Unknown(_) => None,
    };
    recurs.map_or(Fulfillment::Once, |todo| Fulfillment::Recurring {
        todo,
        term: entry.linked().whole(),
    })
}

/// The todo whose passes a `Recur` reads.
fn passes<A>(term: &KernelF<A>) -> Option<String> {
    if let KernelF::Recur { todo, .. } = term {
        Some(todo.clone())
    } else {
        None
    }
}

/// The action that some effects of a todo of `store` give: their moves of the
/// todos that `settled` does not hold.
fn action_of(effects: &Effects, store: &Prodrome, settled: &BTreeSet<kernel::Key>) -> Action {
    let open = |todo: &TodoId| {
        Some(key_of(&(store.clone(), todo.clone()))).filter(|key| !settled.contains(key))
    };
    match effects {
        Effects::Open { moves } => Action::Open(
            moves
                .iter()
                .filter_map(|(todo, done)| Some((open(todo)?, *done)))
                .collect(),
        ),
        Effects::Due { deadline, moves } => Action::Due {
            deadline: instant_of(*deadline),
            moves: moves
                .iter()
                .filter_map(|(todo, outcome)| Some((open(todo)?, *outcome)))
                .collect(),
        },
    }
}

/// The course at `now` of a todo whose link is `whole`, over the whole time
/// axis. A todo with a deadline is missed after it, and its course holds the
/// decay in force from the deadline on, so a revision that is written after
/// the deadline changes no reading of the missed todo. Every other todo is
/// ongoing at every instant.
fn course(whole: Closed, now: Instant) -> Course {
    match deadline(&whole, now) {
        Some((deadline, decay)) => Course::Missable {
            term: piecewise(Schedule::of(whole, BTreeMap::from([(deadline, decay)]))),
            deadline,
        },
        None => Course::Open(whole),
    }
}

/// The term that `whole` holds at each instant.
fn schedule_of(whole: &Closed) -> Schedule<Closed> {
    whole
        .clone()
        .into_schedule()
        .unwrap_or_else(Schedule::constant)
}

/// The deadline at `now` of a todo whose link is `whole`: the end of the
/// `Decay` that the link holds at `now`, with that decay, where the link holds
/// it at every instant from `now` up to and at the end. An end before `now` is
/// a deadline that passed. No other term gives a deadline (SPEC §7.6).
fn deadline(whole: &Closed, now: Instant) -> Option<(Instant, Closed)> {
    let schedule = schedule_of(whole);
    let held = schedule.at(now);
    let KernelF::Decay { end_date, .. } = held.out() else {
        return None;
    };
    schedule
        .next_change(now)
        .is_none_or(|change| change > *end_date)
        .then(|| (*end_date, held.clone()))
}
