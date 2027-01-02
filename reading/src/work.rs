//! The writers of a plan: what a todo costs a goal, a new reading of a goal, a
//! deadline, and a cancel (SPEC §7.6, "The writers").
//!
//! A person says levels: the level of the goal now, its level with the todo
//! done, and its level once a deadline has passed with the todo not done. Each
//! writer gives the events with which the plan reads the levels that were said,
//! and with which each other goal keeps its level. The events are all that a
//! writer changes, so a command that prints what changed reads them, or reads
//! the plan again. [`crate::groups::Plan::moved_with`] gives the levels back.

use std::collections::BTreeMap;

use prodrome_data::instant::{instant_of, FplError, Instant};
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_fpl::fpl::{fulfillment, Links, Prodrome, Stores};
use prodrome_fpl::plan::{self as kernel, FLOOR};
use prodrome_term::fpl::{mk_absent, mk_flat, mk_recur};
use prodrome_term::term::{expand, KernelF, Term, TermF};
use prodrome_todo::event::{
    mk_cancelled, mk_cost_revised, mk_goal_read, mk_spec_revised, Left, Level, Over, TodoEvent,
    TodoId,
};
use prodrome_todo::group::Group;
use prodrome_todo::payload::Payload;

use crate::course::{course, courses, Course, Due, FRESH};
use crate::groups::state::settlement;
use crate::groups::{in_force, key_of, located, World};
use crate::view::Entry;

/// Why a writer writes nothing.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Refused {
    #[error("no todo {:?} in this store", .0.as_str())]
    NoSuchTodo(TodoId),
    #[error("{0} is a group: its level is the mean of its parts, and a todo holds down a todo that is not a group; link one of the parts of {0}")]
    Parts(TodoId),
    #[error("{0} is the todo and the goal: an open todo that no other todo holds down is raised by doing it, with no link")]
    Itself(TodoId),
    #[error("{0} is not open, so no work holds it down and it holds nothing down")]
    NotOpen(TodoId),
    #[error("{0} has no one deadline and does not recur, so it has no level for a deadline that has passed; give {0} a deadline first, or leave that level out")]
    NoDeadline(TodoId),
    #[error("the deadline of {0} has passed; give {0} a later deadline first")]
    Passed(TodoId),
    #[error("{0} recurs, so its rhythm decides what is felt today; say the level where nobody cares for {0}, or the level now, and not both")]
    Rhythm(TodoId),
    #[error("{0} has no level yet; say both its level now and its level with the todo done")]
    NoLevel(TodoId),
    #[error("the level {now:.3} of {goal} now is above its level {done:.3} with the todo done")]
    NowAbove { goal: TodoId, now: f64, done: f64 },
    #[error(
        "the level {missed:.3} of {goal} once the deadline has passed is above its level {now:.3} now"
    )]
    MissedAbove { goal: TodoId, now: f64, missed: f64 },
    #[error("the level {level} is too low for {goal}: say at least {FLOOR}, because work raises a level by a factor")]
    Low { goal: TodoId, level: f64 },
    #[error("{todo} is felt more than that today, so {goal} cannot be so low now; say a level now above {lowest:.3}, or say also the level once the deadline has passed")]
    LowestNow {
        todo: TodoId,
        goal: TodoId,
        lowest: f64,
    },
    #[error("{todo} recurs and is felt more than that today, so {goal} cannot be so low now; say a level now above {lowest:.3}, or say the level where nobody cares for {todo} in place of the level now")]
    LowestRhythm {
        todo: TodoId,
        goal: TodoId,
        lowest: f64,
    },
    #[error("{todo} also holds down {other}, and one deadline serves both, so {goal} cannot be so low once it has passed; say a level above {lowest:.3}")]
    LowestMissed {
        todo: TodoId,
        goal: TodoId,
        other: TodoId,
        lowest: f64,
    },
    #[error("the function of {0} moves with time or reads another todo, and a new level would take its place; say the level of {0} first with a revision, or say only a lower level now")]
    Moves(TodoId),
    #[error("{0} is held down by other todos, so its function says its level; give the deadline to those todos")]
    Held(TodoId),
    #[error("{0} holds goals down, and a call that recurs would change their level today; write the recurrence without the call")]
    Called(TodoId),
    #[error("{0}")]
    Store(#[from] ProdromeError),
    #[error("{0}")]
    Fpl(#[from] FplError),
}

/// Who writes, to which store, when, and why.
#[derive(Debug, Clone, Copy)]
pub struct Hand<'a> {
    /// The store of each todo that a writer names.
    pub store: &'a Prodrome,
    pub at: Datetime,
    pub actor: &'a str,
    pub note: &'a str,
}

/// What a person says of a todo and a goal. A level that is `None` is not
/// said: the goal keeps the one that it has.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub goal: TodoId,
    /// The level of the goal now.
    pub now: Option<Level>,
    /// The level of the goal with the todo done.
    pub done: Option<Level>,
    /// The level of the goal once the deadline of the todo has passed, or
    /// where nobody cares for a todo that recurs.
    pub missed: Option<Level>,
}

/// What a cancel says of the goals of the todo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cancel {
    /// There was no fault, so each goal rises.
    NoFault,
    /// Nobody will do the todo, so each goal stays where it is.
    Nobody,
}

/// What a todo leaves of one goal: the number `left` while nothing of it is
/// done, and more where `felt` of it is fulfilled.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Cost {
    pub left: f64,
    pub felt: f64,
}

impl Cost {
    pub fn leaves(self) -> f64 {
        self.left + (1.0 - self.left) * self.felt
    }

    /// The number with which a todo whose fulfillment is `felt` leaves
    /// `leaves`. It is above 0 only where `leaves` is above `felt`.
    pub fn solved(leaves: f64, felt: f64) -> f64 {
        if leaves < 1.0 {
            (leaves - felt) / (1.0 - felt)
        } else {
            1.0
        }
    }
}

/// The row of `todo` in `store`.
fn row<'a, P: Payload>(
    rows: &'a [Entry<TodoEvent<P>>],
    store: &Prodrome,
    todo: &TodoId,
) -> Result<&'a Entry<TodoEvent<P>>, Refused> {
    let at = (store.clone(), todo.clone());
    rows.iter()
        .find(|entry| located(entry) == at)
        .ok_or_else(|| Refused::NoSuchTodo(todo.clone()))
}

/// The rows that a writer reads, the plan over them at the instant of the
/// write, and the events so far.
struct Desk<'a, P: Payload> {
    rows: &'a [Entry<TodoEvent<P>>],
    against: &'a Stores,
    world: World<'a>,
    now: Instant,
    hand: Hand<'a>,
    events: Vec<TodoEvent<P>>,
}

impl<'a, P: Payload> Desk<'a, P> {
    fn open(
        rows: &'a [Entry<TodoEvent<P>>],
        against: &'a Stores,
        hand: Hand<'a>,
    ) -> Result<Desk<'a, P>, FplError> {
        let now = instant_of(hand.at);
        Ok(Desk {
            rows,
            against,
            world: World::of(rows, now, against)?,
            now,
            hand,
            events: Vec::new(),
        })
    }

    /// The open todo `todo`, which is no group.
    fn part(&self, todo: &TodoId) -> Result<&'a Entry<TodoEvent<P>>, Refused> {
        let entry = row(self.rows, self.hand.store, todo)?;
        if self.world.groups.group(&located(entry)).is_some() {
            return Err(Refused::Parts(todo.clone()));
        }
        if settlement(entry).is_some() {
            return Err(Refused::NotOpen(todo.clone()));
        }
        Ok(entry)
    }

    fn key(&self, entry: &Entry<TodoEvent<P>>) -> kernel::Key {
        key_of(&located(entry))
    }

    /// How much of the todo of `entry` is fulfilled now.
    fn felt(&self, entry: &Entry<TodoEvent<P>>) -> f64 {
        self.world
            .levels()
            .fulfilled(&kernel::Plan::new(), &self.key(entry), self.now)
    }

    /// The course of the todo of `entry`, where one spec stands for it.
    fn course(&self, entry: &Entry<TodoEvent<P>>) -> Option<Course> {
        match (&entry.reading.seen[..], &courses(entry, self.against)[..]) {
            ([_], [course]) => Some(course.clone()),
            _ => None,
        }
    }

    fn course_of(&self, spec: &Term) -> Option<Course> {
        course(&expand(
            spec,
            self.against.bodies(self.hand.store),
            self.against.limit(),
        ))
    }

    /// The rows whose cost of `goal` somebody wrote, each with that cost.
    fn costs(
        &self,
        goal: &TodoId,
    ) -> impl Iterator<Item = (&'a Entry<TodoEvent<P>>, Cost)> + use<'_, 'a, P> {
        let goal = goal.clone();
        let own = |entry: &&Entry<TodoEvent<P>>| located(entry).0 == *self.hand.store;
        self.rows.iter().filter(own).filter_map(move |entry| {
            let left = entry.reading.costs.get(&goal)?.get();
            let felt = self.felt(entry);
            Some((entry, Cost { left, felt }))
        })
    }

    /// Whether a todo costs the todo of `entry` something, so that its
    /// function says its level.
    fn is_held(&self, entry: &Entry<TodoEvent<P>>) -> bool {
        self.costs(&entry.key).any(|(_, cost)| cost.left < 1.0)
    }

    /// What the todo of `entry` leaves of each goal that it holds down.
    fn holds(&self, entry: &'a Entry<TodoEvent<P>>) -> Vec<(&'a TodoId, Cost)> {
        let felt = self.felt(entry);
        let cost = |left: Left| Cost {
            left: left.get(),
            felt,
        };
        entry
            .reading
            .holds_down()
            .map(|(goal, left)| (goal, cost(left)))
            .collect()
    }

    fn write_cost(&mut self, todo: &TodoId, goal: &TodoId, left: f64) -> Result<(), Refused> {
        let Hand {
            at, actor, note, ..
        } = self.hand;
        let left = Left::new(left)?;
        self.events.push(mk_cost_revised(
            todo.as_str(),
            at,
            actor,
            goal.clone(),
            left,
            note,
        )?);
        Ok(())
    }

    fn write_spec(&mut self, todo: &TodoId, spec: Term) -> Result<(), Refused> {
        let Hand {
            at, actor, note, ..
        } = self.hand;
        self.events
            .push(mk_spec_revised(todo.as_str(), at, actor, spec, note)?);
        Ok(())
    }

    /// What each todo leaves of `goal`, where the open todos leave `level` of
    /// it or more.
    ///
    /// Where they leave less, what they leave was too low. Each open todo then
    /// leaves `m^k` in place of `m`, with the one `k` for which their product
    /// is `level`, and the events that say so are written. The todo `except`
    /// is not one of them, and the answer does not hold it. A todo whose
    /// course decides what is felt today cannot leave more than its course
    /// lets it, so the product can stay below `level`.
    fn rescale(
        &mut self,
        goal: &TodoId,
        level: f64,
        except: Option<&TodoId>,
    ) -> Result<BTreeMap<TodoId, f64>, Refused> {
        let costs: Vec<_> = self
            .costs(goal)
            .filter(|(entry, _)| Some(&entry.key) != except)
            .collect();
        let product: f64 = costs
            .iter()
            .filter(|(entry, _)| settlement(entry).is_none())
            .map(|(_, cost)| cost.leaves())
            .product();
        let mut leaves = BTreeMap::new();
        for (entry, cost) in costs {
            let now = cost.leaves();
            let counts = settlement(entry).is_none() && now < 1.0 && product < level;
            let now = if counts {
                self.soften(goal, entry, cost, now.powf(level.ln() / product.ln()))?
            } else {
                now
            };
            leaves.insert(entry.key.clone(), now);
        }
        Ok(leaves)
    }

    /// The todo of `entry` leaves `leaves` of `goal` now, or as much as its
    /// course lets it. A todo with a deadline ahead and with no other goal
    /// keeps its level for the deadline that has passed, and its course
    /// starts higher.
    fn soften(
        &mut self,
        goal: &TodoId,
        entry: &'a Entry<TodoEvent<P>>,
        cost: Cost,
        leaves: f64,
    ) -> Result<f64, Refused> {
        let Cost { left, felt } = cost;
        if let Some(Course::Due(due)) = self.course(entry) {
            if due.end > self.now && self.holds(entry).len() == 1 && !self.is_held(entry) {
                let felt = ((leaves - left) / (1.0 - left)).min(FRESH);
                self.write_spec(&entry.key, due.spec(felt, self.now)?)?;
                return Ok(Cost { left, felt }.leaves());
            }
        }
        let left = Cost::solved(leaves, felt).clamp(left, left.powf(felt));
        self.write_cost(&entry.key, goal, left)?;
        Ok(Cost { left, felt }.leaves())
    }

    /// A reading of `goal` by the term `spec`, over what each todo leaves of
    /// it, or a plain revision where no todo costs it.
    fn write_reading(
        &mut self,
        goal: &TodoId,
        spec: Term,
        leaves: BTreeMap<TodoId, f64>,
    ) -> Result<(), Refused> {
        if leaves.is_empty() {
            return self.write_spec(goal, spec);
        }
        let Hand {
            at, actor, note, ..
        } = self.hand;
        let over = leaves
            .into_iter()
            .map(|(todo, leaves)| Ok((todo, Left::new(leaves)?)))
            .collect::<Result<BTreeMap<_, _>, FplError>>()?;
        self.events.push(mk_goal_read(
            goal.as_str(),
            at,
            actor,
            spec,
            Over::new(over)?,
            note,
        )?);
        Ok(())
    }

    /// What `term` reads now as a function of a todo of the store.
    fn value(&self, term: &Term) -> Option<f64> {
        let store = self.hand.store;
        let linked = Links::new(self.against).link_term(term, store).whole();
        let env = self.against.members().find(|(name, _)| *name == store)?.1;
        fulfillment(&linked, self.now, &env.env)
    }

    /// The course of the todo of `entry` is now one whose fulfillment today
    /// is `felt`. Each goal but `except` keeps its level now and its level
    /// with the todo done.
    fn refelt(
        &mut self,
        entry: &'a Entry<TodoEvent<P>>,
        felt: f64,
        except: Option<&TodoId>,
    ) -> Result<(), Refused> {
        for (goal, cost) in self.holds(entry) {
            if Some(goal) != except && cost.felt != felt {
                self.write_cost(&entry.key, goal, Cost::solved(cost.leaves(), felt))?;
            }
        }
        Ok(())
    }
}

/// The events that write `link`, what the todo `todo` costs a goal.
///
/// The todo leaves of the goal the level now, divided by the level with the
/// todo done. Where the level with the todo done is the one that the goal has
/// already, the lack is new: the goal falls, and nothing is written on the
/// goal. Where it is another level, the lack was known: the goal is read again,
/// and other todos hold it down by less where that level needs it. Where the
/// two levels are equal, the todo costs the goal nothing.
///
/// # Errors
///
/// A todo or a goal that the store does not hold, that is not open, or that is
/// a group, and levels that no number gives.
pub fn link<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    against: &Stores,
    hand: Hand<'_>,
    todo: &TodoId,
    link: &Link,
) -> Result<Vec<TodoEvent<P>>, Refused> {
    let mut desk = Desk::open(rows, against, hand)?;
    let goal = &link.goal;
    if goal == todo {
        return Err(Refused::Itself(todo.clone()));
    }
    let (entry, aim) = (desk.part(todo)?, desk.part(goal)?);
    let felt = desk.felt(entry);
    let present = desk
        .world
        .levels()
        .level(&kernel::Plan::new(), &desk.key(aim), desk.now);
    // The level with the todo done is the level without what it leaves. A plan
    // that does a todo that recurs gives the level after one pass instead.
    let held = desk
        .holds(entry)
        .into_iter()
        .find(|(held, _)| *held == goal);
    let free = present.map(|level| level / held.map_or(1.0, |(_, cost)| cost.leaves()));
    let said = |said: Option<Level>, held: Option<f64>| {
        said.map(Level::get)
            .or(held)
            .ok_or_else(|| Refused::NoLevel(goal.clone()))
    };
    let missed = link.missed.map(Level::get);
    let done = said(link.done, free)?;
    let floor = |level: f64| {
        if level < FLOOR {
            return Err(Refused::Low {
                goal: goal.clone(),
                level,
            });
        }
        Ok(level)
    };
    let course = missed.map(|missed| (floor(missed), desk.course(entry)));
    let (now, left, felt) = match course {
        Some((_, None)) => return Err(Refused::NoDeadline(todo.clone())),
        Some((missed, Some(Course::Recurs { .. }))) => {
            let missed = missed?;
            if link.now.is_some() {
                return Err(Refused::Rhythm(todo.clone()));
            }
            let left = below(goal, missed, done)? / done;
            (done * Cost { left, felt }.leaves(), left, felt)
        }
        Some((missed, Some(Course::Due(due)))) => {
            let (missed, now) = (missed?, floor(said(link.now, present)?)?);
            let now = below(goal, now, done)?;
            let missed = at_most(missed, now).ok_or_else(|| Refused::MissedAbove {
                goal: goal.clone(),
                now,
                missed,
            })?;
            if due.end <= desk.now {
                return Err(Refused::Passed(todo.clone()));
            }
            if desk.is_held(entry) {
                return Err(Refused::Held(todo.clone()));
            }
            let (leaves, left) = (now / done, missed / done);
            let felt = if left < 1.0 {
                ((leaves - left) / (1.0 - left)).min(FRESH)
            } else {
                0.0
            };
            let other = desk
                .holds(entry)
                .into_iter()
                .filter(|(other, _)| *other != goal)
                .map(|(other, cost)| (other, cost.leaves()))
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((other, least)) = other.filter(|(_, least)| felt >= *least) {
                return Err(Refused::LowestMissed {
                    todo: todo.clone(),
                    goal: goal.clone(),
                    other: other.clone(),
                    lowest: done * (leaves - least) / (1.0 - least),
                });
            }
            desk.refelt(entry, felt, Some(goal))?;
            desk.write_spec(todo, Due { last: 0.0, ..due }.spec(felt, desk.now)?)?;
            (now, left, felt)
        }
        None => {
            let now = below(goal, floor(said(link.now, present)?)?, done)?;
            let leaves = now / done;
            // The level of today is also the missed level where nobody said
            // one, so nothing is felt of the todo until it is done.
            let first = leaves < 1.0 && desk.holds(entry).is_empty() && !desk.is_held(entry);
            let felt = match desk.course(entry).filter(|_| first) {
                Some(Course::Due(due)) => {
                    desk.write_spec(todo, Due { last: 0.0, ..due }.spec(0.0, desk.now)?)?;
                    0.0
                }
                Some(Course::Recurs { .. }) | None => felt,
            };
            if leaves < 1.0 && leaves <= felt {
                let (todo, goal, lowest) = (todo.clone(), goal.clone(), done * felt);
                return Err(match desk.course(entry) {
                    Some(Course::Recurs { .. }) => Refused::LowestRhythm { todo, goal, lowest },
                    Some(Course::Due(_)) | None => Refused::LowestNow { todo, goal, lowest },
                });
            }
            (now, Cost::solved(leaves, felt), felt)
        }
    };
    desk.write_cost(todo, goal, left)?;
    let leaves = Cost { left, felt }.leaves();
    let follows = link.done.is_none_or(|said| Some(said.get()) == free)
        && free.is_some_and(|free| close(free * leaves, now));
    if !follows {
        if !flat(aim.spec(), desk.now) {
            return Err(Refused::Moves(goal.clone()));
        }
        let mut over = desk.rescale(goal, (now / leaves).min(1.0), Some(todo))?;
        over.insert(todo.clone(), leaves);
        desk.write_reading(goal, mk_flat(now)?, over)?;
    }
    Ok(desk.events)
}

/// The level `now`, where it is not above the level `done`.
fn below(goal: &TodoId, now: f64, done: f64) -> Result<f64, Refused> {
    at_most(now, done).ok_or_else(|| Refused::NowAbove {
        goal: goal.clone(),
        now,
        done,
    })
}

/// The level `level`, where it is not above `most`. A level that is `most` but
/// for the rounding of the kernel is `most`.
fn at_most(level: f64, most: f64) -> Option<f64> {
    (level <= most || close(level, most)).then(|| level.min(most))
}

/// Whether two levels are one level, but for the rounding of the kernel.
fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12
}

/// Whether the term in force at `now` of `spec` is one level, or no term.
pub(crate) fn flat(spec: &Term, now: Instant) -> bool {
    matches!(
        in_force(spec, now).out(),
        TermF::Kernel(KernelF::Flat { .. } | KernelF::Absent)
    )
}

/// The events that give the todo `todo` the spec `spec`.
///
/// On a goal, `spec` is what somebody sees of it: the goal reads `spec` from
/// the instant of the write, while nothing else changes. Where the open todos
/// leave less than that, they hold it down by less from then on.
///
/// On a todo that holds goals down, no goal changes its level now, nor its
/// level with the todo done. A deadline takes the end and the length of the
/// fall from `spec`, and no other number. The same holds for the fall that a
/// `Recur` reads before its first tending. A spec that is no course takes the
/// deadline away.
///
/// # Errors
///
/// A todo that the store does not hold, a deadline that is not ahead on a todo
/// that holds a goal down, a course for a goal that holds another goal down,
/// and a call that recurs for a todo that holds a goal down.
pub fn revise<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    against: &Stores,
    hand: Hand<'_>,
    todo: &TodoId,
    spec: Term,
) -> Result<Vec<TodoEvent<P>>, Refused> {
    let mut desk = Desk::open(rows, against, hand)?;
    let entry = row(rows, hand.store, todo)?;
    let works = settlement(entry).is_none() && !desk.holds(entry).is_empty();
    let goal = desk.is_held(entry);
    if Group::of_term(&spec).is_some() || !works && !goal {
        desk.write_spec(todo, spec)?;
        return Ok(desk.events);
    }
    let course = desk.course_of(&spec).filter(|_| works);
    let (spec, felt) = match course {
        None => (spec, 0.0),
        Some(_) if goal => return Err(Refused::Held(todo.clone())),
        Some(Course::Due(due)) => {
            if due.end <= desk.now {
                return Err(Refused::Passed(todo.clone()));
            }
            let felt = desk.felt(entry).min(FRESH);
            (Due { last: 0.0, ..due }.spec(felt, desk.now)?, felt)
        }
        Some(Course::Recurs { .. }) => desk.rhythm(entry, spec)?,
    };
    if works {
        desk.refelt(entry, felt, None)?;
    }
    if goal && spec != mk_absent() {
        let level = desk.value(&spec).unwrap_or(0.0);
        let leaves = desk.rescale(todo, level.max(FLOOR), None)?;
        desk.write_reading(todo, spec, leaves)?;
    } else {
        desk.write_spec(todo, spec)?;
    }
    Ok(desk.events)
}

impl<P: Payload> Desk<'_, P> {
    /// The recurrence `spec` for the todo of `entry`, and its fulfillment now.
    /// Before the first tending, the fulfillment stays what it is. After one,
    /// the rhythm decides it, and a goal can change its level.
    fn rhythm(&self, entry: &Entry<TodoEvent<P>>, spec: Term) -> Result<(Term, f64), Refused> {
        let felt = self.felt(entry);
        let TermF::Kernel(KernelF::Recur {
            todo,
            anchor,
            term,
            pending,
        }) = spec.out()
        else {
            return Err(Refused::Called(entry.key.clone()));
        };
        let pending = match self.course_of(pending) {
            Some(Course::Due(due)) if due.end > self.now => {
                Due { last: 0.0, ..due }.spec(felt, self.now)?
            }
            Some(Course::Due(_) | Course::Recurs { .. }) | None => mk_flat(felt)?,
        };
        let spec = mk_recur(todo.clone(), *anchor, term.clone(), pending)?;
        Ok((spec, felt))
    }
}

/// The events that cancel the todo `todo`. Where nobody will do it, each goal
/// keeps its level. Where there was no fault, the todo costs its goals nothing
/// from then on, and each goal rises.
///
/// # Errors
///
/// A todo that the store does not hold, and an actor that the store refuses.
pub fn cancel<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    hand: Hand<'_>,
    todo: &TodoId,
    cancel: Cancel,
) -> Result<Vec<TodoEvent<P>>, Refused> {
    let Hand {
        store,
        at,
        actor,
        note,
    } = hand;
    let entry = row(rows, store, todo)?;
    let mut events = vec![mk_cancelled(todo.as_str(), at, actor, note)?];
    match cancel {
        Cancel::Nobody => {}
        Cancel::NoFault => {
            for (goal, _) in entry.reading.holds_down() {
                events.push(mk_cost_revised(
                    todo.as_str(),
                    at,
                    actor,
                    goal.clone(),
                    Left::ALL,
                    note,
                )?);
            }
        }
    }
    Ok(events)
}
