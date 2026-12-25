//! The move of the links of a goal from the function of the goal to the
//! effects of the todos, as events. [`migrate`] decides the events, and the
//! host writes them.
//!
//! The verb `migrate-links` of an earlier version stored a goal with links as
//! one term: the `Mean` of `Flat(J)`, the judged level of the goal, and of
//! the `Mean` of its links, each one `Offset(d, Ref todo)`. The offset states
//! the share of the shortfall of the goal that stays once the todo is done, so
//! the link in the effects holds the share `1 − d`. The function reads the
//! writes of each goal in causal order (`Goal::after`), because a plain level
//! drops the links.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::policy::Policy;
use prodrome_dag::registers::{self, Node};
use prodrome_data::instant::{datetime_of, instant_of, FplError, Instant};
use prodrome_data::level::{Level, Share};
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_fpl::fpl::{self, Member, Prodrome, Stores};
use prodrome_fpl::plan::share;
use prodrome_term::fpl::{mk_flat, mk_mean};
use prodrome_term::term::{KernelF, Term, TermF};
use prodrome_todo::event::{mk_effects_revised, mk_spec_revised, Effects, TodoEvent, TodoId};
use prodrome_todo::group::{Edge, Group, Referent};
use prodrome_todo::payload::Payload;
use prodrome_todo::todo::{Kind, Write};

use crate::groups::{in_force, located, Moves, Plan};
use crate::view::{Entry, Price};
use crate::work::{self, ended, linked, names, spent, Function, Link};

/// The events that move the links of a prodrome, and what the move did. A
/// link has the key `GOAL<TODO`.
#[derive(Debug, Clone, PartialEq)]
pub struct Migrated<P: Payload> {
    /// The events, in the order in which the host appends them.
    pub events: Vec<TodoEvent<P>>,
    /// The number of goals whose function becomes their own reading.
    pub own: usize,
    /// The number of goals that lost their links to a later function, and
    /// that get links back.
    pub restored: usize,
    /// The number of links that the events write.
    pub written: usize,
    /// The number of todos whose function ends.
    pub ended: usize,
    /// The number of links with the offset 1 that have no level. They close
    /// nothing, so no event writes them.
    pub left_out: usize,
    /// The links of `left_out` whose todo is open.
    pub left_open: Vec<String>,
    /// The links of a todo with a deadline for which the store states no
    /// missed level. The events give them the own reading of the goal.
    pub assumed: Vec<String>,
    /// The links that the function cannot move.
    pub undecided: Vec<String>,
}

/// Why no event is given. A link has the key `GOAL<TODO`.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Refused {
    #[error("{} links have the offset 0, which states no gain of the goal", .0.len())]
    Unstated(Vec<String>),
    #[error("{0} is no link that needs a level")]
    Needless(String),
    #[error("{key} has the level {}, which is not above the level {own} of the goal", .done.get())]
    NotAbove { key: String, done: Level, own: f64 },
    #[error("{0}")]
    Work(#[from] work::Refused),
    #[error("{0}")]
    Store(#[from] ProdromeError),
    #[error("{0}")]
    Fpl(#[from] FplError),
}

/// The judged level and the links that one write of a goal stored.
struct Links {
    judged: f64,
    /// The instant of the judgment that stated `judged`.
    since: Datetime,
    /// The instant of the write.
    written: Datetime,
    edges: Vec<Edge>,
}

/// What the writes of the function of one todo leave.
enum Goal {
    /// No link: the latest write, or none.
    Plain(Option<(Datetime, Term)>),
    /// The function in force holds the links.
    Held(Links),
    /// The function in force is a reading of the goal, written over the links.
    Lost(Links, (Datetime, Term)),
}

impl Goal {
    /// The goal after one more write of its function: `term`, at `at`.
    fn after(self, at: Datetime, term: &Term) -> Goal {
        let Some((judged, group)) = judged_row(term) else {
            let write = (at, term.clone());
            return match self {
                Goal::Held(links) | Goal::Lost(links, _) if Group::of_term(term).is_none() => {
                    Goal::Lost(links, write)
                }
                Goal::Held(_) | Goal::Lost(..) | Goal::Plain(_) => Goal::Plain(Some(write)),
            };
        };
        let since = match self {
            Goal::Plain(None) => at,
            Goal::Plain(Some((then, own))) | Goal::Lost(_, (then, own)) => {
                if states(&own, judged) {
                    then
                } else {
                    at
                }
            }
            Goal::Held(links) if links.judged == judged && links.edges != group.edges() => {
                links.since
            }
            Goal::Held(_) => at,
        };
        Goal::Held(Links {
            judged,
            since,
            written: at,
            edges: group.edges().to_vec(),
        })
    }
}

/// The judged level and the links of a term in the form of `migrate-links`: a
/// `Mean` whose first row is a `Flat` of weight 1, and whose other rows are
/// one group of weight 1, or the links themselves.
fn judged_row(term: &Term) -> Option<(f64, Group)> {
    let TermF::Kernel(KernelF::Mean { members, p }) = term.out() else {
        return None;
    };
    let (first, rest) = members.split_first()?;
    let TermF::Kernel(KernelF::Flat { value }) = first.term.out() else {
        return None;
    };
    let nested = match rest {
        [one] if one.weight == 1.0 => Group::of_term(&one.term),
        _ => None,
    };
    let group = nested.or_else(|| Group::of_term(&mk_mean(rest.to_vec(), *p).ok()?))?;
    (first.weight == 1.0).then_some((*value, group))
}

/// Whether the writer of links read the judged level `judged` from the
/// function `own`. A function that is not one level reads a level of its own
/// at each instant, and a group reads none.
fn states(own: &Term, judged: f64) -> bool {
    match own.out() {
        TermF::Kernel(KernelF::Flat { value }) => *value == judged,
        TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => Group::of_term(own).is_none(),
    }
}

/// One link that moves.
struct Moved<'a, P: Payload> {
    goal: &'a Entry<TodoEvent<P>>,
    todo: &'a Entry<TodoEvent<P>>,
    key: String,
    offset: f64,
    /// The own reading of the goal.
    own: f64,
}

/// What the offset of a link says that the todo closes.
enum Gain {
    /// The offset 0. `migrate-links` wrote it for a link that takes the goal
    /// to 1, and the writer of a group wrote it for a link that nobody gave a
    /// number, so only the owner of the store knows the gain.
    Unstated,
    /// The offset 1: the todo closes nothing, and a share of 0 is no link.
    Nothing,
    Closes(Share),
}

impl<P: Payload> Moved<'_, P> {
    fn gain(&self) -> Result<Gain, ProdromeError> {
        Ok(if self.offset <= 0.0 {
            Gain::Unstated
        } else if self.offset >= 1.0 {
            Gain::Nothing
        } else {
            Gain::Closes(Share::new(1.0 - self.offset)?)
        })
    }

    /// The share that takes the goal from its own reading to `done`.
    fn share_to(&self, done: Level) -> Result<Share, Refused> {
        let part = share(1.0 - self.own, 1.0 - done.get(), 0.0).unwrap_or(0.0);
        if part > 0.0 {
            return Ok(Share::new(part)?);
        }
        Err(Refused::NotAbove {
            key: self.key.clone(),
            done,
            own: self.own,
        })
    }
}

/// The events that move each link that a goal holds, or held under its latest
/// group, to the effects of its todo, and that write the level of the goal as
/// its function, read at `at`.
///
/// `nodes` are the nodes of the store. `rows` are the rows of the one
/// prodrome of `nodes` that the host appends the events to, because an event
/// names a todo by its key alone. `against` is the set of stores that the rows
/// read. `levels` gives, for the key `GOAL<TODO` of a link, the level that the
/// goal has with the todo done: a link with the offset 0 needs one, and a link
/// with the offset 1 can have one.
///
/// The host appends all the events or none: the level of a goal in an early
/// event counts the links that later events write.
///
/// # Errors
///
/// A link with the offset 0 and no level in `levels`; a key of `levels` that
/// is no such link, or a level that is not above the own reading of the goal;
/// and each refusal of the reading and of the events.
#[allow(clippy::too_many_arguments)]
pub fn migrate<P: Payload>(
    nodes: &[Node<TodoEvent<P>>],
    rows: &[Entry<TodoEvent<P>>],
    against: &Stores,
    policy: &impl Policy<TodoEvent<P>>,
    at: Datetime,
    actor: &str,
    note: &str,
    mut levels: BTreeMap<String, Level>,
) -> Result<Migrated<P>, Refused> {
    let now = instant_of(at);
    let state = registers::fold(nodes);
    let by_key: BTreeMap<&TodoId, &Entry<TodoEvent<P>>> =
        rows.iter().map(|entry| (&entry.key, entry)).collect();
    // The writes of one todo that bind at `now`, in causal order.
    let stream = |entry: &Entry<TodoEvent<P>>| {
        state
            .stream(&entry.genesis, &entry.key)
            .iter()
            .filter(|stamp| {
                instant_of(stamp.event.header.at) <= now
                    && policy.standing(&stamp.name, stamp.event.as_ref()).binds()
            })
            .flat_map(|stamp| Write::of(&stamp.event).map(|write| (stamp.event.header.at, write)))
    };

    let mut held: Vec<(&Entry<TodoEvent<P>>, Links)> = Vec::new();
    let mut moved: Vec<Moved<P>> = Vec::new();
    let mut undecided: Vec<String> = Vec::new();
    for goal in by_key.values().copied() {
        let last = stream(goal).fold(Goal::Plain(None), |goal, (at, write)| match write {
            Write::Spec(term) => goal.after(at, in_force(term, now)),
            Write::State(_)
            | Write::Tend(_)
            | Write::Effects(_)
            | Write::Entry(_)
            | Write::Content(_) => goal,
        });
        let (links, lost) = match last {
            Goal::Plain(_) => continue,
            Goal::Held(links) => (links, None),
            Goal::Lost(links, _) => (links, Some(goal.value().ok().flatten())),
        };
        let own = lost.flatten().unwrap_or(links.judged);
        let conflict = goal.conflicts.contains_key(&Kind::Spec);
        let (mut found, mut refused) = (Vec::new(), Vec::new());
        for edge in &links.edges {
            let key = format!("{}<{}", goal.key, edge.member);
            let todo = match &edge.member {
                Referent::Here(todo) => by_key.get(todo).copied(),
                Referent::In { .. } => None,
            };
            let todo = todo.filter(|todo| {
                !conflict
                    && edge.weight == 1.0
                    && todo.key != goal.key
                    && todo.reading.effects.len() == 1
                    && Function::of(todo.spec(), now) != Function::Parts
            });
            let Some(todo) = todo else {
                refused.push(key);
                continue;
            };
            let kept = todo
                .reading
                .effects
                .iter()
                .any(|effects| effects.situations().contains(&&goal.key));
            let revised = lost.is_some()
                && stream(todo)
                    .any(|(at, write)| write.kind() == Some(Kind::Effects) && at > links.written);
            if !kept && !revised {
                found.push(Moved {
                    goal,
                    todo,
                    key,
                    offset: edge.offset,
                    own,
                });
            }
        }
        match lost {
            None if !refused.is_empty() => {}
            None => {
                held.push((goal, links));
                moved.append(&mut found);
            }
            Some(_) => moved.append(&mut found),
        }
        undecided.append(&mut refused);
    }

    let mut unstated = Vec::new();
    let mut left_out = 0;
    let mut left_open = Vec::new();
    let mut works: BTreeMap<&TodoId, Vec<(Moved<P>, Share)>> = BTreeMap::new();
    for link in moved {
        let share = match (link.gain()?, levels.remove(&link.key)) {
            (Gain::Closes(share), None) => share,
            (Gain::Unstated | Gain::Nothing, Some(done)) => link.share_to(done)?,
            (Gain::Unstated, None) => {
                unstated.push(link.key);
                continue;
            }
            (Gain::Nothing, None) => {
                left_out += 1;
                if link.todo.is_open() {
                    left_open.push(link.key);
                }
                continue;
            }
            (Gain::Closes(_), Some(_)) => return Err(Refused::Needless(link.key)),
        };
        works.entry(&link.todo.key).or_default().push((link, share));
    }
    if let Some(key) = levels.into_keys().next() {
        return Err(Refused::Needless(key));
    }
    if !unstated.is_empty() {
        return Err(Refused::Unstated(unstated));
    }

    // The rows as they are once each goal has its own reading and each todo has
    // its links. A goal keeps the instant at which its level was judged, so the
    // plan below counts the work that was finished since then.
    let mut after = rows.to_vec();
    let mut assumed = Vec::new();
    let mut count = 0;
    let mut revisions = Vec::new();
    for todo in &mut after {
        let Some(links) = works.get(&todo.key) else {
            continue;
        };
        count += links.len();
        let (effects, own) = (last_effects(stream(todo)), function_of(stream(todo), now)?);
        let deadline = match (&effects, own) {
            (Some((at, Effects::Due { deadline, .. })), Some((written, end))) => {
                Some(if written > *at { end } else { *deadline })
            }
            (Some((_, Effects::Due { deadline, .. })), None) => Some(*deadline),
            (Some((_, Effects::Open { .. })) | None, own) => own.map(|(_, end)| end),
        };
        for current in &mut todo.reading.effects {
            let (deadline, due) = match &*current {
                Effects::Open { moves } if moves.is_empty() => (deadline, deadline.is_some()),
                Effects::Open { .. } => (None, false),
                Effects::Due { .. } => (None, true),
            };
            let mut stated = Vec::new();
            for (link, share) in links {
                let missed = match &effects {
                    Some((_, Effects::Due { moves, .. })) => {
                        moves.get(&link.goal.key).map(|outcome| outcome.missed())
                    }
                    Some((_, Effects::Open { .. })) | None => None,
                };
                if due && missed.is_none() {
                    assumed.push(link.key.clone());
                }
                let missed = match missed {
                    Some(missed) => missed,
                    None => Level::new(link.own)?,
                };
                stated.push(Link {
                    goal: link.goal.key.clone(),
                    done: *share,
                    missed: due.then_some(missed),
                });
            }
            *current = linked(&todo.key, current.clone(), deadline, stated)?;
            let (key, effects) = (todo.key.as_str(), current.clone());
            revisions.push(mk_effects_revised(key, at, actor, effects, note)?);
        }
    }

    let mut members: BTreeMap<Prodrome, Member> = BTreeMap::new();
    for (goal, links) in &held {
        let (home, key) = located(goal);
        members
            .entry(home)
            .or_insert_with_key(|home| against.member(home).cloned().unwrap_or_default())
            .specs
            .insert(key.to_string(), mk_flat(links.judged)?);
    }
    let stores = members
        .into_iter()
        .fold(against.clone(), |stores, (home, member)| {
            stores.with(home, member)
        });
    let mut chains = fpl::Links::new(&stores);
    for entry in &mut after {
        let mut spec = entry.spec().clone();
        if let Some((_, links)) = held.iter().find(|(goal, _)| goal.key == entry.key) {
            entry.reading.judged = vec![links.since];
            spec = mk_flat(links.judged)?;
        }
        let (home, key) = located(entry);
        let env = stores
            .member(&home)
            .map(|member| member.env.clone())
            .unwrap_or_default();
        let node = fpl::Node::new(home, key.as_ref());
        entry.price = Price::read(spec, chains.link(&node), &node, &stores, now, &env);
    }
    let plan = Plan::read_unpriced(&after, now, &Moves::of(&after), &stores)?;

    let mut events = Vec::new();
    for (goal, links) in &held {
        let level = plan.level(&located(goal)).unwrap_or(links.judged);
        let own = mk_flat(level)?;
        events.push(mk_spec_revised(goal.key.as_str(), at, actor, own, note)?);
    }
    events.append(&mut revisions);
    let mut ends = 0;
    for entry in after.iter().filter(|entry| {
        works.contains_key(&entry.key)
            && spent(&after, entry, now)
            && !read_elsewhere(&stores, entry, now)
    }) {
        let open = entry
            .reading
            .effects
            .iter()
            .any(|effects| matches!(effects, Effects::Open { .. }));
        match Function::of(entry.spec(), now) {
            Function::Due(_) if open => {}
            Function::Due(_) | Function::Open | Function::Parts | Function::More => {
                let end = ended(entry, at, actor, note)?;
                ends += end.iter().count();
                events.extend(end);
            }
        }
    }

    let restored: BTreeSet<&TodoId> = works
        .values()
        .flatten()
        .map(|(link, _)| &link.goal.key)
        .filter(|goal| !held.iter().any(|(own, _)| own.key == **goal))
        .collect();
    Ok(Migrated {
        events,
        own: held.len(),
        restored: restored.len(),
        written: count,
        ended: ends,
        left_out,
        left_open,
        assumed,
        undecided,
    })
}

/// Whether the function of a todo of another prodrome of `stores` reads
/// `entry`. A reference to another todo with the same key counts, as it does
/// in [`spent`].
fn read_elsewhere<P: Payload>(stores: &Stores, entry: &Entry<TodoEvent<P>>, now: Instant) -> bool {
    let (home, _) = located(entry);
    stores
        .members()
        .filter(|(prodrome, _)| **prodrome != home)
        .flat_map(|(_, member)| member.specs.values())
        .any(|spec| names(in_force(spec, now), &entry.key))
}

/// The last effects of a todo that move a goal, and their instant.
fn last_effects<'a, P: Payload>(
    writes: impl Iterator<Item = (Datetime, Write<'a, P>)>,
) -> Option<(Datetime, &'a Effects)> {
    writes
        .filter_map(|(at, write)| match write {
            Write::Effects(effects) => (!effects.situations().is_empty()).then_some((at, effects)),
            Write::Spec(_)
            | Write::State(_)
            | Write::Tend(_)
            | Write::Entry(_)
            | Write::Content(_) => None,
        })
        .last()
}

/// The deadline of the last function of a todo, after the instant at which the
/// function was written. A todo that is done keeps the deadline that it had.
fn function_of<'a, P: Payload>(
    writes: impl Iterator<Item = (Datetime, Write<'a, P>)>,
    now: Instant,
) -> Result<Option<(Datetime, Datetime)>, FplError> {
    let written = writes
        .filter_map(|(at, write)| match write {
            Write::Spec(term) => Some((at, Function::of(in_force(term, now), now))),
            Write::State(_)
            | Write::Tend(_)
            | Write::Effects(_)
            | Write::Entry(_)
            | Write::Content(_) => None,
        })
        .last();
    Ok(match written {
        Some((written, Function::Due(end))) => Some((written, datetime_of(end)?)),
        Some((_, Function::Open | Function::Parts | Function::More)) | None => None,
    })
}
