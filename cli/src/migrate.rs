//! `migrate-work`: the verb that moves the links of a goal from the function
//! of the goal to the effects of the todos.
//!
//! `migrate-links` of an earlier version stored a goal with links as one term:
//! the `Mean` of `Flat(J)`, the judged level of the goal, and of the `Mean` of
//! its links, each one `Offset(d, Ref todo)`. The offset states the share of
//! the shortfall of the goal that stays once the todo is done, so the link in
//! the effects holds the share `1 − d`. This verb reads the writes of each
//! goal in causal order (`Goal::after`), because a plain level drops the
//! links.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use prodrome::event::{mk_effects_revised, mk_spec_revised, Effects, Level, Share, TodoId};
use prodrome::fpl::{datetime_of, instant_of, mk_flat, mk_mean, Instant};
use prodrome::group::{Edge, Group, Referent};
use prodrome::groups::{in_force, located, Moves, Plan};
use prodrome::literal::Datetime;
use prodrome::plan::share;
use prodrome::policy::Policy;
use prodrome::reference::Todo;
use prodrome::registers;
use prodrome::store::{Overlay, Replica};
use prodrome::term::{KernelF, Term, TermF};
use prodrome::todo::{Kind, Write};
use prodrome::work::{ended, linked, spent, Function, Link};
use prodrome_wire::Rows;

use crate::command::Stamp;
use crate::others::Others;
use crate::{actor_of, of_todos, price, read, Error, Outcome, Row, Store};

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

/// One link that the verb moves.
struct Moved<'a> {
    goal: &'a Row,
    todo: &'a Row,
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

impl Moved<'_> {
    fn gain(&self) -> Result<Gain, Error> {
        Ok(if self.offset <= 0.0 {
            Gain::Unstated
        } else if self.offset >= 1.0 {
            Gain::Nothing
        } else {
            Gain::Closes(Share::new(1.0 - self.offset)?)
        })
    }

    /// The share that takes the goal from its own reading to `done`.
    fn share_to(&self, done: Level) -> Result<Share, Error> {
        let part = share(1.0 - self.own, 1.0 - done.get(), 0.0).unwrap_or(0.0);
        if part > 0.0 {
            return Ok(Share::new(part)?);
        }
        Err(Error::usage(format!(
            "--levels: {} has the level {}, which is not above the level {} of the goal: nothing was written",
            self.key,
            done.get(),
            self.own
        )))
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

/// `migrate-work`: move each link that a goal holds, or held under its latest
/// group, to the effects of its todo, write the level of the goal as its
/// function, and print the counts.
///
/// # Errors
///
/// A link with the offset 0 and no level in `levels`; a line of
/// `levels` that names no such link, or a level that is not above the own
/// reading of the goal; and each refusal of the reading and of the writes. The
/// verb then writes nothing.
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
        for edge in &links.edges {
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

    let mut stated = stated(levels)?;
    let mut unstated = Vec::new();
    let mut left_out = 0;
    let mut left_open = Vec::new();
    let mut works: BTreeMap<&TodoId, Vec<(Moved, Share)>> = BTreeMap::new();
    for link in moved {
        let share = match (link.gain()?, stated.remove(&link.key)) {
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
            (Gain::Closes(_), Some(_)) => return Err(needless(&link.key)),
        };
        works.entry(&link.todo.key).or_default().push((link, share));
    }
    if let Some(key) = stated.keys().next() {
        return Err(needless(key));
    }
    if !unstated.is_empty() {
        return Err(Error::usage(format!(
            "{} links have the offset 0, which states no gain of the goal: nothing was written. Write each one with the level that the goal has with the todo done, as GOAL<TODO LEVEL, on one line of a file, and give the file with --levels:\n{}",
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
    // its links. These writes are no judgment yet, so the plan reads each goal
    // from the instant at which its level was judged.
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

    let restored: BTreeSet<&TodoId> = works
        .values()
        .flatten()
        .map(|(link, _)| &link.goal.key)
        .filter(|goal| !held.iter().any(|(own, _)| own.key == **goal))
        .collect();
    let mut said = format!(
        "goals given their own reading {}\ngoals given their links back {}\nlinks written {count}\nfunctions ended {ends}\nlinks with the offset 1, not written {left_out}",
        held.len(),
        restored.len(),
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

/// The refusal of a line of `--levels` for a link that needs none.
fn needless(key: &str) -> Error {
    Error::usage(format!(
        "--levels: {key} is no link that needs a level: nothing was written"
    ))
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
