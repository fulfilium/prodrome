//! The move of a store from the form of release 0.14.0, in which an
//! `EffectsRevised` says what a todo does to each goal, to the form in which a
//! todo costs a goal (SPEC §7.6). Each goal reads the same number in both
//! forms at the instant of the move (law 293).
//!
//! The verb `migrate-costs` is the only caller. The release after the next one
//! deletes the verb and this module.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::fold;
use prodrome_dag::policy::Policy;
use prodrome_dag::registers::{self, Node};
use prodrome_data::fold::sole::Only;
use prodrome_data::fold::Product;
use prodrome_data::instant::{instant_of, FplError, Instant};
use prodrome_data::level::Left;
use prodrome_data::schema::both::Both;
use prodrome_data::schema::Schema;
use prodrome_fpl::fpl::{fulfillment, Links, Prodrome, Standing, Stores};
use prodrome_fpl::plan::{self as kernel, FLOOR};
use prodrome_term::definitions::Definitions;
use prodrome_term::fpl::{mk_decay, mk_flat, mk_least, Delta, Outcome};
use prodrome_term::term::{Closed, KernelF, Stage, Term, TermF};
use prodrome_todo::event::{
    mk_cost_revised, mk_goal_read, mk_spec_revised, Over, TodoEvent, TodoId,
};
use prodrome_todo::payload::Payload;

use crate::course::{courses, Course, Due, FRESH};
use crate::fold::prodrome_of;
use crate::groups::state::settlement;
use crate::groups::{in_force, key_of, located, Plan, World};
use crate::view::Entry;
use crate::work::{flat, Cost, Hand, Refused};

mod old;

use old::{Account, Clock, Effects, Mover, Own, Stands, What};
pub use old::{EffectsRevised, Then, ThenVocabulary};

/// How far two readings of one level differ where only the arithmetic rounds.
const CLOSE: f64 = 1e-12;

/// The days in which a deadline that only an `EffectsRevised` holds comes
/// near, as `prodrome due` gives them.
const LEAD: Delta = Delta::days(3);

/// What the history of a store in the old form says of one todo.
#[derive(Debug, Clone, PartialEq)]
pub struct Before {
    /// The instant of the latest write of the todo's own function in force, or
    /// the least instant of the todo where nobody wrote a function.
    judged: Instant,
    effects: Option<Effects>,
}

/// Each todo of each prodrome, by the writes at or before `now` that `policy`
/// lets bind: `old` is the history in the old form, and `new` is the same
/// history without the `EffectsRevised`. Where several writes of the effects of
/// one todo stand against each other, the first one acts.
pub fn before<P: Payload>(
    old: Vec<Node<Both<Then<P>, Definitions>>>,
    new: &[Node<TodoEvent<P>>],
    now: Instant,
    policy: &(impl Policy<Then<P>> + Policy<TodoEvent<P>>),
) -> BTreeMap<(Prodrome, TodoId), Before> {
    let mut todos = BTreeMap::new();
    for (genesis, prodrome) in registers::fold(&Node::left(old)).prodromes() {
        for (todo, stream) in prodrome {
            let registers = fold::read(stream, Some(now), policy);
            let effects = registers
                .reading(Only)
                .first()
                .and_then(|stamp| stamp.event.effects());
            todos.extend(
                stream
                    .iter()
                    .map(|stamp| instant_of(stamp.event.at()))
                    .min()
                    .map(|begun| {
                        let before = Before {
                            judged: begun,
                            effects: effects.cloned(),
                        };
                        ((prodrome_of(genesis.as_ref()), todo.clone()), before)
                    }),
            );
        }
    }
    for (genesis, prodrome) in registers::fold(new).prodromes() {
        for (todo, stream) in prodrome {
            let registers = fold::read(stream, Some(now), policy);
            let judged = registers
                .spec_writes()
                .into_iter()
                .map(|stamp| instant_of(stamp.event.at()))
                .max();
            let before = todos.get_mut(&(prodrome_of(genesis.as_ref()), todo.clone()));
            if let (Some(before), Some(judged)) = (before, judged) {
                before.judged = judged;
            }
        }
    }
    todos
}

/// What the move writes, and what the owner of the store reads of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Migration<P> {
    pub events: Vec<TodoEvent<P>>,
    /// Each goal whose open todos cost it too much together for a level of at
    /// most 1, with its level now: the move makes the costs smaller.
    pub smaller: BTreeMap<TodoId, f64>,
    /// Each level with a todo done, or once its deadline has passed, that the
    /// new form reads otherwise.
    pub changed: Vec<Changed>,
    /// What the old form holds and the new form does not.
    pub dropped: Vec<Dropped>,
    levels: BTreeMap<TodoId, Option<f64>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Changed {
    pub todo: TodoId,
    pub goal: TodoId,
    pub when: When,
    pub before: f64,
    pub after: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum When {
    Done,
    Missed,
}

/// A part of the old form that has no place in the new form.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Dropped {
    #[error(
        "{0} is no todo of this store, or it is a group, so what it does to a goal is dropped"
    )]
    Todo(TodoId),
    #[error("{goal} has no level, or it is a group or no todo of this store, so the link of {todo} to it is dropped")]
    Goal { todo: TodoId, goal: TodoId },
    #[error("{goal} does not rise when {todo} is done, so the link is dropped")]
    NoGain { todo: TodoId, goal: TodoId },
    #[error("the deadline of {0} is dropped: give it again with prodrome revise --deadline")]
    Deadline(TodoId),
    #[error("the level of {0} moved with time, and it stays at its level now until somebody writes a new one")]
    Still(TodoId),
}

/// Why a store does not move.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Unmoved {
    #[error("the todo {0} of another store, which this one holds too, says what it does to a goal: move each store before one holds the other")]
    Abroad(TodoId),
    #[error("the store holds both forms, so a move stopped before its end, or an old copy was merged into a store that had moved: put back the copy from before, and move that")]
    Both,
    #[error("{0}")]
    Refused(#[from] Refused),
}

impl From<FplError> for Unmoved {
    fn from(error: FplError) -> Unmoved {
        Unmoved::Refused(error.into())
    }
}

/// How the fulfillment of an open todo reads in the new form.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    /// By the functions that the todo has, which give the number now.
    Kept(f64),
    /// By a course to a deadline that the move writes. `read` is the todo's own
    /// level where somebody reads that level, because one function then says
    /// both. The move chooses the fulfillment otherwise.
    Dated {
        end: Instant,
        lead: Delta,
        read: Option<f64>,
    },
}

/// One goal that an open todo moves, in levels of the old form.
#[derive(Debug, Clone)]
struct Pair {
    goal: TodoId,
    level: f64,
    /// The level with the todo done.
    done: f64,
    /// The level once the deadline has passed with the todo not done, or where
    /// nobody cares for a todo that recurs.
    missed: f64,
}

/// What a todo costs one goal.
#[derive(Debug, Clone)]
struct Share {
    pair: Pair,
    /// What the todo leaves of the goal now.
    leaves: f64,
    /// What it leaves of the goal where nothing of the todo is fulfilled.
    left: f64,
}

/// An open todo and what it costs.
#[derive(Debug, Clone)]
struct Work {
    todo: TodoId,
    way: Way,
    /// The fulfillment that the move chooses for a dated todo whose own level
    /// nobody reads.
    chosen: f64,
    costs: Vec<Share>,
}

/// One store in the old form at the instant of the move.
struct Old<'a, P: Payload> {
    rows: BTreeMap<&'a TodoId, &'a Entry<TodoEvent<P>>>,
    against: &'a Stores,
    world: World<'a>,
    before: BTreeMap<TodoId, Before>,
    movers: Vec<Mover>,
    clock: Clock<'a>,
    home: &'a Prodrome,
}

/// The events that move the store of `hand`, whose rows without the old events
/// are `rows`.
///
/// # Errors
///
/// See [`Unmoved`].
pub fn migrate<P: Payload>(
    rows: &[Entry<TodoEvent<P>>],
    against: &Stores,
    before: BTreeMap<(Prodrome, TodoId), Before>,
    hand: Hand<'_>,
) -> Result<Migration<P>, Unmoved> {
    let home = hand.store;
    let now = instant_of(hand.at);
    let mut local = BTreeMap::new();
    for ((store, todo), before) in before {
        if store == *home {
            local.insert(todo, before);
        } else if before.effects.is_some() {
            return Err(Unmoved::Abroad(todo));
        }
    }
    let moved = |entry: &Entry<TodoEvent<P>>| {
        !entry.reading.costs.is_empty()
            || entry.reading.seen.iter().any(|seen| !seen.over.is_empty())
    };
    if local.values().any(|todo| todo.effects.is_some()) && rows.iter().any(moved) {
        return Err(Unmoved::Both);
    }
    let Some((_, member)) = against.members().find(|(store, _)| *store == home) else {
        return Ok(Migration::nothing());
    };
    Old {
        rows: rows
            .iter()
            .filter(|entry| located(entry).0 == *home)
            .map(|entry| (&entry.key, entry))
            .collect(),
        against,
        world: World::of(rows, now, against)?,
        before: local,
        movers: Vec::new(),
        clock: Clock {
            now,
            env: &member.env,
        },
        home,
    }
    .migrate(hand)
}

impl<P> Migration<P> {
    fn nothing() -> Migration<P> {
        Migration {
            events: Vec::new(),
            smaller: BTreeMap::new(),
            changed: Vec::new(),
            dropped: Vec::new(),
            levels: BTreeMap::new(),
        }
    }

    /// The todos whose level in `plan`, the plan of the moved store `home`, is
    /// not the level that the old form read. A level below the least level of a
    /// goal that todos hold down reads as that level.
    pub fn differ<'a>(&'a self, plan: &Plan, home: &Prodrome) -> Vec<&'a TodoId> {
        let same = |before: Option<f64>, after: Option<f64>| match (before, after) {
            (Some(before), Some(after)) => {
                (before - after).abs() < CLOSE || before < FLOOR && after <= FLOOR + CLOSE
            }
            (None, None) => true,
            (Some(_), None) | (None, Some(_)) => false,
        };
        self.levels
            .iter()
            .filter(|(todo, level)| !same(**level, plan.level(&(home.clone(), (*todo).clone()))))
            .map(|(todo, _)| todo)
            .collect()
    }
}

impl<P: Payload> Old<'_, P> {
    fn migrate(mut self, hand: Hand<'_>) -> Result<Migration<P>, Unmoved> {
        let mut out = Migration::nothing();
        self.movers = self.movers(&mut out.dropped);
        let accounts: BTreeMap<TodoId, Account> = self
            .rows
            .values()
            .filter(|entry| self.reads(entry))
            .map(|entry| (entry.key.clone(), self.account(entry, What::Stands)))
            .collect();
        let pairs = self.pairs(&accounts, &mut out.dropped);
        let goals = Goals::of(&accounts, &pairs);
        let watched = self.watched();
        let mut works = Vec::new();
        for (todo, pairs) in pairs {
            let Some(mover) = self.movers.iter().find(|mover| mover.todo == todo) else {
                continue;
            };
            let way = self.way(mover, &pairs, &goals, &watched, &mut out.dropped);
            let costs = self.costs(mover, way, pairs, &mut out.dropped);
            works.push(Work {
                todo,
                way,
                chosen: 0.0,
                costs,
            });
        }
        out.smaller = soften(&mut works);
        for work in &mut works {
            work.settle(self.clock.now);
        }
        self.write(&works, &goals, hand, &mut out)?;
        out.changed = works
            .iter()
            .flat_map(|work| work.changed(self.clock.now))
            .collect();
        out.levels = accounts
            .into_iter()
            .map(|(todo, account)| (todo, account.level()))
            .collect();
        for work in works.iter().filter(|work| !work.costs.is_empty()) {
            if let Way::Dated { read: None, .. } = work.way {
                out.levels.remove(&work.todo);
            }
        }
        Ok(out)
    }

    /// Whether the old form reads a level of the todo that its links can
    /// change: it is open, it is no group, and its function links.
    fn reads(&self, entry: &Entry<TodoEvent<P>>) -> bool {
        settlement(entry).is_none()
            && self.world.groups.group(&located(entry)).is_none()
            && !matches!(entry.linked().at(self.clock.now), Standing::Unknown(_))
    }

    /// The todos whose effects act: an open one, a completed one, and one that
    /// somebody cancelled after its deadline had passed.
    fn movers(&self, dropped: &mut Vec<Dropped>) -> Vec<Mover> {
        let mut movers = Vec::new();
        for (todo, before) in &self.before {
            let Some(effects) = &before.effects else {
                continue;
            };
            let entry = self
                .rows
                .get(todo)
                .filter(|entry| self.world.groups.group(&located(entry)).is_none());
            let Some(entry) = entry else {
                dropped.push(Dropped::Todo(todo.clone()));
                continue;
            };
            let stands = match settlement(entry) {
                None => self.rhythm(entry).map_or(Stands::Undone, Stands::Recurs),
                Some(Outcome::Completed(at)) => Stands::Done(*at),
                Some(Outcome::Cancelled(at)) => match effects.deadline() {
                    Some(deadline) if deadline < *at => Stands::Undone,
                    Some(_) | None => continue,
                },
            };
            movers.push(Mover {
                todo: todo.clone(),
                effects: effects.clone(),
                stands,
            });
        }
        movers
    }

    /// The function of a todo that recurs at the instant of the move.
    fn rhythm(&self, entry: &Entry<TodoEvent<P>>) -> Option<Closed> {
        let now = self.clock.now;
        let recurs = match entry.linked().at(now) {
            Standing::Term(term) => {
                let piece = term
                    .clone()
                    .into_schedule()
                    .map_or_else(|term| term, |schedule| schedule.at(now).clone());
                matches!(piece.out(), KernelF::Recur { .. })
            }
            Standing::OnLoop => entry.reading.seen.iter().any(|seen| {
                matches!(
                    in_force(&seen.spec, now).out(),
                    TermF::Kernel(KernelF::Recur { .. })
                )
            }),
            Standing::Unknown(_) => false,
        };
        recurs.then(|| entry.linked().whole())
    }

    fn account(&self, goal: &Entry<TodoEvent<P>>, what: What<'_>) -> Account {
        let own = Own {
            reading: self.world.levels().level(
                &kernel::Plan::new(),
                &key_of(&located(goal)),
                self.clock.now,
            ),
            judged: self
                .before
                .get(&goal.key)
                .map_or(self.clock.now, |before| before.judged),
        };
        self.clock.account(&goal.key, own, &self.movers, what)
    }

    /// What each open todo does to each goal, in levels of the old form.
    fn pairs(
        &self,
        accounts: &BTreeMap<TodoId, Account>,
        dropped: &mut Vec<Dropped>,
    ) -> BTreeMap<TodoId, Vec<Pair>> {
        let mut pairs = BTreeMap::new();
        for mover in &self.movers {
            let open = |todo| {
                self.rows
                    .get(todo)
                    .filter(|entry| settlement(entry).is_none())
            };
            if open(&mover.todo).is_none() {
                continue;
            }
            let mut moved = Vec::new();
            for (goal, done) in mover.effects.moves() {
                let level = accounts.get(goal).and_then(Account::level);
                let (Some(level), Some(entry)) = (level, open(goal)) else {
                    if self
                        .rows
                        .get(goal)
                        .is_none_or(|entry| settlement(entry).is_none())
                    {
                        dropped.push(Dropped::Goal {
                            todo: mover.todo.clone(),
                            goal: goal.clone(),
                        });
                    }
                    continue;
                };
                let read = |what| self.account(entry, what).level().unwrap_or(0.0).max(FLOOR);
                let (level, full) = (level.max(FLOOR), read(What::Done(&mover.todo)));
                let likely = |from: f64| from + done.likelihood.get() * (full - from);
                let (done, missed) = match &mover.stands {
                    Stands::Recurs(_) => {
                        let none = read(What::Never(&mover.todo));
                        (likely(none), none)
                    }
                    Stands::Undone | Stands::Done(_) => {
                        let ahead = mover
                            .effects
                            .deadline()
                            .is_some_and(|end| end > self.clock.now);
                        let missed = mover.effects.missed(goal).filter(|_| ahead);
                        (
                            likely(level),
                            missed.map_or(level, |missed| missed.clamp(FLOOR, level)),
                        )
                    }
                };
                moved.push(Pair {
                    goal: goal.clone(),
                    level,
                    done,
                    missed,
                });
            }
            pairs.insert(mover.todo.clone(), moved);
        }
        pairs
    }

    /// The todos whose own level somebody reads: a goal, a member of a group,
    /// and a todo that the function of another one names.
    fn watched(&self) -> BTreeSet<TodoId> {
        let moves = self.movers.iter().flat_map(|mover| mover.effects.moves());
        let mut named: BTreeSet<String> = moves.map(|(goal, _)| goal.to_string()).collect();
        for seen in self.rows.values().flat_map(|entry| &entry.reading.seen) {
            seen.spec.cata(|layer| {
                if let TermF::Ref { entity, .. } = layer {
                    named.insert(entity);
                }
            });
        }
        self.rows
            .iter()
            .filter(|(todo, entry)| {
                named.contains(todo.as_str())
                    || self
                        .world
                        .groups
                        .groups_of(&located(entry))
                        .next()
                        .is_some()
            })
            .map(|(todo, _)| (*todo).clone())
            .collect()
    }

    /// Whether the move keeps the function of a goal, because it moves with
    /// time. The ratios say what each todo left of the goal since somebody
    /// wrote that function.
    fn kept(
        &self,
        entry: &Entry<TodoEvent<P>>,
        account: &Account,
    ) -> Option<(Term, BTreeMap<TodoId, f64>)> {
        let [seen] = &entry.reading.seen[..] else {
            return None;
        };
        let from = account.from?;
        let linked = Links::new(self.against)
            .link_term(&seen.spec, self.home)
            .whole();
        let value = fulfillment(&linked, self.clock.now, self.clock.env)?;
        let moves = !flat(&seen.spec, self.clock.now) && (value - from).abs() < CLOSE;
        if !moves || !account.steps.is_empty() && from < FLOOR {
            return None;
        }
        let mut ratios = BTreeMap::new();
        let mut before = from;
        for (todo, level) in &account.steps {
            let level = level.filter(|level| *level > 0.0)?;
            *ratios.entry(todo.clone()).or_insert(1.0) *= before / level;
            before = level;
        }
        ratios
            .values()
            .all(|ratio| *ratio <= 1.0)
            .then(|| (seen.spec.clone(), ratios))
    }

    /// How the fulfillment of an open todo reads in the new form.
    fn way(
        &self,
        mover: &Mover,
        pairs: &[Pair],
        goals: &Goals<'_>,
        watched: &BTreeSet<TodoId>,
        dropped: &mut Vec<Dropped>,
    ) -> Way {
        let Some(entry) = self.rows.get(&mover.todo) else {
            return Way::Kept(0.0);
        };
        let now = self.clock.now;
        let felt =
            self.world
                .levels()
                .fulfilled(&kernel::Plan::new(), &key_of(&located(entry)), now);
        let goal = goals.0.get(&mover.todo);
        let keeps = goal.is_none_or(|account| self.kept(entry, account).is_some());
        let kept = Way::Kept(if keeps { felt } else { 0.0 });
        let said = mover.effects.deadline();
        let own = match &courses(entry, self.against)[..] {
            [Course::Due(due)] => Some(*due),
            _ => None,
        };
        let end = match (&mover.stands, said.or(own.map(|due| due.end))) {
            (Stands::Recurs(_), _) | (_, None) => {
                dropped.extend(said.map(|_| Dropped::Deadline(mover.todo.clone())));
                return kept;
            }
            (Stands::Undone | Stands::Done(_), Some(end)) => end,
        };
        let lead = own.map_or(LEAD, |due| due.lead);
        if !watched.contains(&mover.todo) {
            return Way::Dated {
                end,
                lead,
                read: None,
            };
        }
        if keeps && own.is_some_and(|due| due.end == end) {
            return kept;
        }
        let level = goal
            .and_then(|account| account.level())
            .or_else(|| self.account(entry, What::Stands).level());
        let least = pairs.iter().map(Pair::leaves).fold(FRESH, f64::min);
        let plain = goal.is_some() || entry.reading.checklists.iter().all(|items| *items == 0);
        match level.filter(|level| *level < least && plain && end > now) {
            Some(level) => Way::Dated {
                end,
                lead,
                read: Some(level),
            },
            None => {
                dropped.push(Dropped::Deadline(mover.todo.clone()));
                kept
            }
        }
    }

    /// What a todo costs each of its goals, before the costs of one goal are
    /// made smaller together.
    fn costs(
        &self,
        mover: &Mover,
        way: Way,
        pairs: Vec<Pair>,
        dropped: &mut Vec<Dropped>,
    ) -> Vec<Share> {
        let mut costs = Vec::new();
        for pair in pairs {
            let (leaves, left) = match (way, &mover.stands) {
                (Way::Kept(felt), Stands::Recurs(_)) => {
                    let left = (pair.missed / pair.done).min(1.0);
                    (Cost { left, felt }.leaves(), left)
                }
                (Way::Kept(felt), Stands::Undone | Stands::Done(_))
                | (
                    Way::Dated {
                        read: Some(felt), ..
                    },
                    _,
                ) => {
                    let left = match pair.leaves() {
                        leaves if leaves > felt => Cost::solved(leaves, felt).max(FLOOR),
                        _ => FLOOR,
                    };
                    let left = if pair.leaves() < 1.0 { left } else { 1.0 };
                    (Cost { left, felt }.leaves(), left)
                }
                (Way::Dated { read: None, .. }, _) => {
                    (pair.leaves(), (pair.missed / pair.done).min(1.0))
                }
            };
            if left < 1.0 {
                costs.push(Share { pair, leaves, left });
            } else {
                dropped.push(Dropped::NoGain {
                    todo: mover.todo.clone(),
                    goal: pair.goal,
                });
            }
        }
        if let (true, Way::Dated { .. }, Some(_)) =
            (costs.is_empty(), way, mover.effects.deadline())
        {
            dropped.push(Dropped::Deadline(mover.todo.clone()));
        }
        costs
    }

    fn write(
        &self,
        works: &[Work],
        goals: &Goals<'_>,
        hand: Hand<'_>,
        out: &mut Migration<P>,
    ) -> Result<(), Refused> {
        let Hand {
            at, actor, note, ..
        } = hand;
        let mut dated = BTreeMap::new();
        let mut over: BTreeMap<&TodoId, BTreeMap<TodoId, f64>> = BTreeMap::new();
        let mut costs = Vec::new();
        for work in works {
            let Work {
                todo,
                way,
                costs: shares,
                ..
            } = work;
            if let (Way::Dated { end, lead, .. }, false) = (way, shares.is_empty()) {
                let spec = due(work.felt(), *end, *lead, self.clock.now)?;
                dated.insert(todo, spec);
            }
            for Share { pair, leaves, left } in shares.iter().filter(|cost| cost.left < 1.0) {
                over.entry(&pair.goal)
                    .or_default()
                    .insert(todo.clone(), *leaves);
                costs.push(mk_cost_revised(
                    todo.as_str(),
                    at,
                    actor,
                    pair.goal.clone(),
                    Left::new(*left)?,
                    note,
                )?);
            }
        }
        let mut readings = Vec::new();
        for (goal, account) in &goals.0 {
            let (Some(entry), Some(level)) = (self.rows.get(goal), account.level()) else {
                continue;
            };
            let mut over = over.remove(*goal).unwrap_or_default();
            if over.is_empty() && account.steps.is_empty() {
                continue;
            }
            let (spec, ratios) = match (dated.remove(*goal), self.kept(entry, account)) {
                (Some(spec), _) => (spec, BTreeMap::new()),
                (None, Some(kept)) => kept,
                (None, None) => {
                    if entry
                        .reading
                        .seen
                        .iter()
                        .any(|seen| !flat(&seen.spec, self.clock.now))
                    {
                        out.dropped.push(Dropped::Still((*goal).clone()));
                    }
                    (mk_flat(level)?, BTreeMap::new())
                }
            };
            for (todo, _) in &account.steps {
                over.entry(todo.clone()).or_insert(1.0);
            }
            for (todo, ratio) in ratios {
                *over.entry(todo).or_insert(1.0) *= ratio;
            }
            let over = over
                .into_iter()
                .map(|(todo, leaves)| Ok((todo, Left::new(leaves)?)))
                .collect::<Result<BTreeMap<_, _>, FplError>>()?;
            readings.push(mk_goal_read(
                goal.as_str(),
                at,
                actor,
                spec,
                Over::new(over)?,
                note,
            )?);
        }
        for (todo, spec) in dated {
            out.events
                .push(mk_spec_revised(todo.as_str(), at, actor, spec, note)?);
        }
        out.events.extend(costs);
        out.events.extend(readings);
        Ok(())
    }
}

/// The goals of the store: each todo that another one raises or holds down,
/// or that a step has moved since somebody wrote its function.
struct Goals<'a>(BTreeMap<&'a TodoId, &'a Account>);

impl<'a> Goals<'a> {
    fn of(
        accounts: &'a BTreeMap<TodoId, Account>,
        pairs: &BTreeMap<TodoId, Vec<Pair>>,
    ) -> Goals<'a> {
        let held: BTreeSet<&TodoId> = pairs
            .values()
            .flatten()
            .filter(|pair| pair.level.min(pair.missed) < pair.done)
            .map(|pair| &pair.goal)
            .collect();
        Goals(
            accounts
                .iter()
                .filter(|(goal, account)| held.contains(goal) || !account.steps.is_empty())
                .collect(),
        )
    }
}

impl Pair {
    /// What the todo leaves of the goal now.
    fn leaves(&self) -> f64 {
        (self.level / self.done).min(1.0)
    }
}

impl Share {
    /// What the todo leaves of the goal once its deadline has passed, where the
    /// goal then reads its missed level of the old form.
    fn missed(&self) -> f64 {
        self.pair.missed * self.leaves / self.pair.level
    }
}

impl Work {
    /// How much of the todo is fulfilled now.
    fn felt(&self) -> f64 {
        match self.way {
            Way::Kept(felt) => felt,
            Way::Dated { read, .. } => read.unwrap_or(self.chosen),
        }
    }

    /// Chooses the fulfillment of a dated todo whose level nobody reads, so
    /// that no goal falls below its missed level, and gives each cost the
    /// number that leaves as much of the goal now as the old form says.
    fn settle(&mut self, now: Instant) {
        if let Way::Dated {
            end, read: None, ..
        } = self.way
        {
            self.chosen = self
                .costs
                .iter()
                .map(|cost| match cost.missed() {
                    left if left < cost.leaves => (cost.leaves - left) / (1.0 - left),
                    _ => 0.0,
                })
                .fold(if end > now { FRESH } else { 0.0 }, f64::min);
        }
        let felt = self.felt();
        for cost in &mut self.costs {
            if felt < 1.0 {
                cost.left = Cost::solved(cost.leaves, felt).max(FLOOR);
            }
            cost.leaves = Cost {
                left: cost.left,
                felt,
            }
            .leaves();
        }
    }

    fn changed(&self, now: Instant) -> Vec<Changed> {
        let ahead = matches!(self.way, Way::Dated { end, .. } if end > now);
        self.costs
            .iter()
            .flat_map(|Share { pair, leaves, left }| {
                let done = pair.level / leaves;
                let changed = |when, before, after| Changed {
                    todo: self.todo.clone(),
                    goal: pair.goal.clone(),
                    when,
                    before,
                    after,
                };
                [
                    Some(changed(When::Done, pair.done, done)),
                    ahead.then(|| changed(When::Missed, pair.missed, done * left)),
                ]
            })
            .flatten()
            .filter(|changed| (changed.before - changed.after).abs() >= 0.0005)
            .collect()
    }
}

/// Makes the costs of each goal smaller together where they leave less of it
/// than its level, and gives those goals.
fn soften(works: &mut [Work]) -> BTreeMap<TodoId, f64> {
    let mut products: BTreeMap<TodoId, (f64, f64)> = BTreeMap::new();
    for cost in works.iter().flat_map(|work| &work.costs) {
        products
            .entry(cost.pair.goal.clone())
            .or_insert((cost.pair.level, 1.0))
            .1 *= cost.leaves;
    }
    products.retain(|_, (level, product)| *product < *level - CLOSE);
    for cost in works.iter_mut().flat_map(|work| &mut work.costs) {
        if let Some((level, product)) = products.get(&cost.pair.goal) {
            cost.leaves = cost.leaves.powf(level.ln() / product.ln());
        }
    }
    products
        .into_iter()
        .map(|(goal, (level, _))| (goal, level))
        .collect()
}

/// The course to the deadline `end` of a todo of which `felt` is fulfilled
/// now: nothing of it is fulfilled once the deadline has passed.
fn due(felt: f64, end: Instant, lead: Delta, now: Instant) -> Result<Term, FplError> {
    if end <= now {
        return mk_least(vec![mk_flat(felt)?, mk_decay(FRESH, 0.0, end, lead, None)?]);
    }
    Due {
        felt: None,
        last: 0.0,
        end,
        lead,
    }
    .spec(felt, now)
}
