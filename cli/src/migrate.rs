//! `migrate-work`: the verb that moves the links of a goal from the function
//! of the goal to the effects of the todos.
//!
//! `migrate-links` of an earlier version stored a goal with links as one term:
//! the `Mean` of `Flat(J)`, the judged level of the goal, and of the `Mean` of
//! its links, each one `Offset(d, Ref todo)`. The offset states the level of
//! the goal with the todo done: `J + (1 − d)·(1 − J)`, with the `J` of the
//! write that made the link. This verb reads the writes of each goal in causal
//! order (`Goal::after`), because a later write changes `J` and keeps `d`,
//! and a plain level drops the links.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use prodrome::event::{mk_effects_revised, mk_spec_revised, Effects, Level, TodoEvent, TodoId};
use prodrome::fpl::{datetime_of, instant_of, mk_flat, mk_mean, Instant};
use prodrome::group::{Edge, Group, Referent};
use prodrome::groups::{in_force, located, Moves, Plan};
use prodrome::literal::Datetime;
use prodrome::policy::Policy;
use prodrome::reference::Todo;
use prodrome::registers;
use prodrome::store::{Overlay, Replica};
use prodrome::term::{KernelF, Term, TermF};
use prodrome::todo::{Kind, Write};
use prodrome::view::Entry;
use prodrome::work::{ended, linked, spent, Function, Link};
use prodrome_wire::Rows;

use crate::command::Stamp;
use crate::others::Others;
use crate::{actor_of, of_todos, price, read, Error, Outcome, Store};

type Row = Entry<TodoEvent<Todo>>;

/// The judged level and the links that one write of a goal stored.
struct Links {
    judged: f64,
    /// The instant of the judgment that stated `judged`.
    since: Datetime,
    /// The instant of the write.
    written: Datetime,
    /// Each link, with the judged level of the write that made it.
    edges: Vec<(Edge, f64)>,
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
        let (since, before) = match self {
            Goal::Plain(None) => (at, Vec::new()),
            Goal::Plain(Some((then, own))) | Goal::Lost(_, (then, own)) => {
                (if states(&own, judged) { then } else { at }, Vec::new())
            }
            Goal::Held(links) => {
                let relinked = !links.edges.iter().map(|(edge, _)| edge).eq(group.edges());
                let kept = relinked && links.judged == judged;
                (if kept { links.since } else { at }, links.edges)
            }
        };
        let edges = group
            .edges()
            .iter()
            .map(|edge| {
                let made = before.iter().find(|(held, _)| held == edge);
                (edge.clone(), made.map_or(judged, |(_, judged)| *judged))
            })
            .collect();
        Goal::Held(Links {
            judged,
            since,
            written: at,
            edges,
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

/// One link that the verb moves.
struct Moved<'a> {
    goal: &'a Row,
    todo: &'a Row,
    key: String,
    /// The level of the goal with the todo done, or `None` where the offset
    /// of the link states none.
    done: Option<f64>,
    /// The own reading of the goal.
    own: f64,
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

/// `migrate-work`: move each link that a goal holds, or held under its latest
/// group, to the effects of its todo, write the level of the goal as its
/// function, and print the counts.
///
/// # Errors
///
/// A link that states no level, in the store and in `levels`; a line of
/// `levels` that names no such link; and each refusal of the reading and of
/// the writes. The verb then writes nothing.
pub fn migrate(store: &Store, levels: Option<&Path>, stamp: &Stamp) -> Result<Outcome, Error> {
    let at = price::instant(stamp.at.as_deref())?;
    let now = instant_of(at);
    let actor = actor_of(stamp)?;
    let note = &stamp.note;
    let before = read(store, at, Others::none())?;
    let home = before.home();
    let state = registers::fold(before.rows.nodes());
    let rows: BTreeMap<&TodoId, &Row> = before
        .rows
        .entries()
        .iter()
        .filter(|entry| located(entry).0 == home)
        .map(|entry| (&entry.key, entry))
        .collect();
    // The writes of one todo that bind at `now`, in causal order.
    let stream = |entry: &Row| {
        state
            .stream(&entry.genesis, &entry.key)
            .iter()
            .filter(|stamp| {
                instant_of(stamp.event.at()) <= now
                    && store
                        .policy()
                        .standing(&stamp.name, stamp.event.as_ref())
                        .binds()
            })
            .flat_map(|stamp| Write::of(&stamp.event).map(|write| (stamp.event.at(), write)))
    };

    let mut held: Vec<(&Row, Links)> = Vec::new();
    let mut restored: BTreeSet<&TodoId> = BTreeSet::new();
    let mut moved: Vec<Moved> = Vec::new();
    let mut undecided: Vec<String> = Vec::new();
    for goal in rows.values().copied() {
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
        for (edge, judged) in &links.edges {
            let key = format!("{}<{}", goal.key, edge.member);
            let todo = match &edge.member {
                Referent::Here(todo) => rows.get(todo).copied(),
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
                    done: (edge.offset != 0.0)
                        .then_some(judged + (1.0 - edge.offset) * (1.0 - judged)),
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
            Some(_) => {
                restored.extend(found.iter().map(|link| &link.goal.key));
                moved.append(&mut found);
            }
        }
        undecided.append(&mut refused);
    }

    let mut stated = stated(levels)?;
    let mut unstated = Vec::new();
    let mut works: BTreeMap<&TodoId, Vec<(Moved, Level)>> = BTreeMap::new();
    for link in moved {
        let done = match link.done {
            Some(done) => Some(Level::new(done)?),
            None => stated.remove(&link.key),
        };
        match done {
            Some(done) => works.entry(&link.todo.key).or_default().push((link, done)),
            None => unstated.push(link.key),
        }
    }
    if let Some(key) = stated.keys().next() {
        return Err(Error::usage(format!(
            "--levels: {key} is no link that needs a level: nothing was written"
        )));
    }
    if !unstated.is_empty() {
        return Err(Error::usage(format!(
            "{} links have the offset 0, which states no level of the goal: nothing was written. Write each one with its level, as GOAL<TODO LEVEL, on one line of a file, and give the file with --levels:\n{}",
            unstated.len(),
            unstated.join("\n")
        )));
    }

    let mut assumed = Vec::new();
    let mut count = 0;
    let mut revisions = Vec::new();
    for (todo, links) in rows
        .values()
        .filter_map(|todo| Some((todo, works.get(&todo.key)?)))
    {
        count += links.len();
        let (effects, own) = (last_effects(stream(todo)), function_of(stream(todo), now)?);
        let deadline = match (&effects, own) {
            (Some((at, Effects::Due { deadline, .. })), Some((written, end))) => {
                Some(if written > *at { end } else { *deadline })
            }
            (Some((_, Effects::Due { deadline, .. })), None) => Some(*deadline),
            (Some((_, Effects::Open { .. })) | None, own) => own.map(|(_, end)| end),
        };
        for current in &todo.reading.effects {
            let (deadline, due) = match current {
                Effects::Open { moves } if moves.is_empty() => (deadline, deadline.is_some()),
                Effects::Open { .. } => (None, false),
                Effects::Due { .. } => (None, true),
            };
            let mut stated = Vec::new();
            for (link, done) in links {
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
                    done: *done,
                    missed: due.then_some(if missed > *done { *done } else { missed }),
                });
            }
            let effects = linked(&todo.key, current.clone(), deadline, stated)?;
            revisions.push(mk_effects_revised(
                todo.key.as_str(),
                at,
                &actor,
                effects,
                note,
            )?);
        }
    }

    // The store as it is once each goal has its own reading and each todo has
    // its links. These writes are no judgment and no statement yet, so the
    // plan reads each goal from the instant at which its level was judged, and
    // each link that moves here speaks about that level, as its offset did.
    let overlay = Overlay::new(store);
    for (goal, links) in &held {
        let own = mk_flat(links.judged)?;
        overlay.append(of_todos(mk_spec_revised(
            goal.key.as_str(),
            at,
            &actor,
            own,
            note,
        )?))?;
    }
    for event in &revisions {
        overlay.append(of_todos(event.clone()))?;
    }
    let after = Rows::with_stores(
        overlay.held()?.dag,
        at,
        store.policy(),
        &Others::none().stores(at, store.policy())?,
    )?;
    let mut entries = after.entries().to_vec();
    for (goal, links) in &held {
        for entry in entries
            .iter_mut()
            .filter(|entry| located(entry) == located(goal))
        {
            entry.reading.judged = vec![links.since];
        }
    }
    for entry in entries
        .iter_mut()
        .filter(|entry| located(entry).0 == home && works.contains_key(&entry.key))
    {
        entry.reading.stated = Vec::new();
    }
    let entries = entries.as_slice();
    let plan = Plan::read_unpriced(entries, now, &Moves::of(entries), after.stores())?;

    let mut events = Vec::new();
    for (goal, links) in &held {
        let level = plan.level(&located(goal)).unwrap_or(links.judged);
        let own = mk_flat(level)?;
        events.push(mk_spec_revised(goal.key.as_str(), at, &actor, own, note)?);
    }
    events.append(&mut revisions);
    let mut ends = 0;
    for entry in entries.iter().filter(|entry| {
        located(entry).0 == home && works.contains_key(&entry.key) && spent(entries, entry, now)
    }) {
        let open = entry
            .reading
            .effects
            .iter()
            .any(|effects| matches!(effects, Effects::Open { .. }));
        match Function::of(entry.spec(), now) {
            Function::Due(_) if open => {}
            Function::Due(_) | Function::Open | Function::Parts | Function::More => {
                let end = ended(entry, at, &actor, note)?;
                ends += end.iter().count();
                events.extend(end);
            }
        }
    }
    for event in events {
        store.append(of_todos(event))?;
    }

    let mut said = format!(
        "goals given their own reading {}\ngoals given their links back {}\nlinks written {count}\nfunctions ended {ends}",
        held.len(),
        restored.len(),
    );
    for (what, keys) in [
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

/// The last effects of a todo that move a goal, and their instant.
fn last_effects<'a>(
    writes: impl Iterator<Item = (Datetime, Write<'a, Todo>)>,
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
fn function_of<'a>(
    writes: impl Iterator<Item = (Datetime, Write<'a, Todo>)>,
    now: Instant,
) -> Result<Option<(Datetime, Datetime)>, Error> {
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
