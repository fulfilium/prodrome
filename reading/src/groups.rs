//! The groups of a set of stores, their roots, and the price of each open
//! todo under an objective (`docs/design-plan-value.md`, SPEC §7.6).
//!
//! A group is a todo whose spec in force is a [`Group`]. A todo of the set
//! is a [`Located`]: the store that holds it, and its id. The members of a
//! group can be todos of other stores. A group that no group of its store
//! names is the root of that store. The objective of a plan is any group,
//! and the price that the kernel's [`Objective`] gives an open todo is over
//! the tree of that group. This module builds the tree and the state of
//! each todo from the entries of a fold, and it calls the kernel to evaluate
//! them. It adds no evaluator.
//!
//! Each todo that is not a group is a situation. A todo that is not open
//! reads 1, as the price of a resolved todo is a flat 1.0 in the fold. An
//! open todo has its function over the whole time axis as its course, which
//! reads `∅` where the todo is on a loop. An open todo whose function does not
//! link at the instant of the reading is not counted in the tree. The effects
//! of the todos then move the levels (SPEC §7.6). An open todo that moves a
//! todo has a price. The reader chooses which todos other todos move, and each
//! open todo outside that set also raises itself.
//!
//! The functions take rows and a set of stores to read them against, and no
//! handle that can append: a reading of other stores writes nothing.

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::instant::{instant_of, FplError};
use prodrome_fpl::breaks::Series;
use prodrome_fpl::fpl::{Env, Instant, Lack, Prodrome, Stores};
use prodrome_fpl::plan::{self as kernel, Action, Anchors, Fulfillment, Objective, PLAN_EXPONENT};
pub use prodrome_fpl::plan::{Account, Cause, Gap, Happened, Step, Unshared};
use prodrome_term::fpl::{advance, mk_absent, Delta};
use prodrome_term::term::{expand, Bodies, Expanded, KernelF, Term, TermF, LIMIT};
use prodrome_todo::event::{Effects, Level, Share, TodoEvent, TodoId};
use prodrome_todo::group::Group;
use prodrome_todo::payload::Payload;

use crate::fold;
use crate::view::Entry;

mod moves;
mod set;

pub use moves::Moves;
pub use set::{group_in, Groups};

/// A todo of a set of stores: the prodrome that holds it, a genesis or the
/// legacy chain, and its id.
pub type Located = (Prodrome, TodoId);

/// The todo that `entry` is in a set of stores: the prodrome of its genesis,
/// and its key.
#[must_use]
pub fn located<P: Payload>(entry: &Entry<TodoEvent<P>>) -> Located {
    (fold::prodrome_of(entry.genesis.as_ref()), entry.key.clone())
}

/// The group of a store that no group of the store names.
#[derive(Debug, Clone, PartialEq)]
pub enum Root {
    /// The store has no group, or each group is named by a group.
    Missing,
    /// The one group that no group names.
    One(TodoId),
    /// Two or more groups that no group names, sorted. A plan needs one of
    /// them to name the others.
    Several(Vec<TodoId>),
}

/// How the plan came to the level of one todo.
#[derive(Debug, Clone, PartialEq)]
pub enum Accounted<K> {
    /// The todo is not a group: the reading of its function, and then each
    /// todo that changed the level.
    Todo(Account<K>),
    /// The todo is a group: its level, and the account of each member that
    /// counts, in the order of the edges.
    Group {
        level: Option<f64>,
        members: Vec<(K, Accounted<K>)>,
    },
}

impl<K> Accounted<K> {
    /// The level that the account is of.
    #[must_use]
    pub fn level(&self) -> Option<f64> {
        match self {
            Accounted::Todo(account) => account.level(),
            Accounted::Group { level, .. } => *level,
        }
    }

    /// Whether a todo changed the level of this todo, or of a member.
    #[must_use]
    pub fn moved(&self) -> bool {
        match self {
            Accounted::Todo(account) => !account.steps.is_empty(),
            Accounted::Group { members, .. } => members.iter().any(|(_, member)| member.moved()),
        }
    }
}

/// A group, with each member below it: a todo that is not a group, or a
/// group again.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// A member that is not a group.
    Leaf(Located),
    /// A group that is its own member, at any depth, also across stores.
    /// The tree stops here and reads `∅` in its place.
    Loop(Located),
    /// A member that no store of the set holds. It reads `∅`.
    Lacking(Lack),
    Group {
        at: Located,
        group: Group,
        /// The shape of each member of `group`, in the order of its edges.
        members: Vec<Shape>,
    },
}

impl Shape {
    /// The todo at the top of the shape, where the set holds one.
    #[must_use]
    pub fn at(&self) -> Option<&Located> {
        match self {
            Shape::Leaf(at) | Shape::Loop(at) | Shape::Group { at, .. } => Some(at),
            Shape::Lacking(_) => None,
        }
    }

    /// The tree as one term: each subgroup stands in the place of the
    /// reference to it, and a loop and a lack read `∅`. The references that
    /// remain name the todos that are not groups, each as [`kernel::leaf`]
    /// names it.
    ///
    /// # Errors
    ///
    /// A term that a smart constructor refuses.
    pub fn term(&self) -> Result<Term, FplError> {
        match self {
            Shape::Leaf(at) => kernel::leaf(&key_of(at)),
            Shape::Loop(_) | Shape::Lacking(_) => Ok(mk_absent()),
            Shape::Group { group, members, .. } => group.term_with(
                members
                    .iter()
                    .map(Shape::term)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        }
    }

    /// The members that no store of the set holds, in the order of the
    /// tree, each once.
    #[must_use]
    pub fn lacks(&self) -> Vec<Lack> {
        let mut found = Vec::new();
        self.collect_lacks(&mut found);
        found
    }

    fn collect_lacks(&self, found: &mut Vec<Lack>) {
        match self {
            Shape::Leaf(_) | Shape::Loop(_) => {}
            Shape::Lacking(lack) if !found.contains(lack) => found.push(lack.clone()),
            Shape::Lacking(_) => {}
            Shape::Group { members, .. } => {
                for member in members {
                    member.collect_lacks(found);
                }
            }
        }
    }
}

/// The groups of a set of stores, the price of each open todo under an
/// objective, the level of each todo, and the reading of each group.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    groups: Groups,
    prices: BTreeMap<Located, f64>,
    levels: BTreeMap<Located, f64>,
    readings: BTreeMap<Located, f64>,
}

/// What a todo does for one goal, in levels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    /// The level of the goal at the instant of the reading, `None` where the
    /// goal does not count.
    pub now: Option<f64>,
    /// The level of the goal at that instant with the todo done at the last
    /// instant that still counts: the earlier of the instant of the reading
    /// and the deadline of the todo. A judgment of the goal that was made
    /// after the deadline ends the effect of that work, so for a todo that is
    /// done once this level is then the level `now`.
    pub done: Option<f64>,
    /// The level that the goal does not exceed once the deadline of the todo
    /// passed with the todo not done, where the todo has a deadline. It is a
    /// ceiling and not the level that the goal reaches, which
    /// [`Moved::left`] gives just after the deadline.
    pub missed: Option<Level>,
    /// The level that the goal reads just after that deadline where nothing
    /// more is done, `None` where no deadline is ahead. It is the reading of
    /// the goal, and [`Moved::missed`] is the level that the link states.
    pub left: Option<f64>,
}

/// The term in force at `now` of the function `spec` of a todo.
#[must_use]
pub fn in_force(spec: &Term, now: Instant) -> &Term {
    match spec.out() {
        TermF::Kernel(KernelF::Piecewise(schedule)) => schedule.at(now),
        TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => spec,
    }
}

impl Plan {
    /// The plan of `set`, the rows of the stores of a universe, each a fold
    /// at `now` read against `against`, the set of those stores
    /// ([`crate::view::stores_with`]). The todos that `moves` holds do not
    /// raise themselves ([`Moves::of`] gives the todos that the effects of
    /// each store move). The prices are under `objective`, a group of any
    /// store of the set.
    ///
    /// A todo of the set is a node: the genesis of its store and its key.
    /// A member of a group that is a `Ref` names a todo of the group's own
    /// store, and a `RefIn` names a todo of the store that `against` reads
    /// for the name. A member that `against` does not hold reads `∅`, and
    /// [`Plan::lacks`] names it. A loop of groups across stores reads `∅` as
    /// a loop in one store does.
    ///
    /// The price of an open todo that is an action is the price of the action
    /// under the empty plan ([`Objective::price_of`]), whichever store holds
    /// the todo. A group has no price. An action whose
    /// effects register holds several candidates, because two writers
    /// revised it, has the least price over its candidates, and the other
    /// actions read their first candidate meanwhile. The reading of a group
    /// is the value of the tree below it ([`Objective::value`]), `None`
    /// where no member counts.
    ///
    /// # Errors
    ///
    /// A term that a smart constructor refuses. The terms are built from
    /// groups that [`Group::new`] checked, so no store gives one.
    pub fn read_with<P: Payload>(
        set: &[Entry<TodoEvent<P>>],
        objective: &Located,
        now: Instant,
        moves: &Moves,
        against: &Stores,
    ) -> Result<Plan, FplError> {
        let world = World::of(set, now, moves, against)?;
        let prices = world.prices(objective)?;
        world.into_plan(prices)
    }

    /// The gaps of `objective` over `set`, read as [`Plan::read_with`] reads
    /// it: the same rows, instant, `moves` and `against`, and the empty plan.
    /// The result holds the pull and the cover ([`Objective::gaps`], with the
    /// rise `step`) of each situation that counts, by the todo of the
    /// situation. The `situation` of each [`Gap`] is the key that the kernel
    /// names that todo by. A situation that the objective
    /// does not reach has the pull 1 and the cover 0, as the kernel gives.
    ///
    /// This reading is separate from [`Plan::read_with`], because a reader
    /// that needs only prices does not pay for one value per situation.
    ///
    /// # Errors
    ///
    /// The refusals of [`Plan::read_with`].
    pub fn gaps_with<P: Payload>(
        set: &[Entry<TodoEvent<P>>],
        objective: &Located,
        now: Instant,
        moves: &Moves,
        against: &Stores,
        step: Step,
    ) -> Result<BTreeMap<Located, Gap>, FplError> {
        World::of(set, now, moves, against)?.gaps(objective, step)
    }

    /// The level of the todo `at` over `[from, to]`, as the knots of a line:
    /// at each instant, the level that a reading of `set` at `now` expects
    /// there where the todos `done` are done at `now` and nothing more is
    /// done. The level of a group is the reading of the tree below it. With no
    /// todo in `done` it is [`Plan::level`] at `now`, and with one it is the
    /// level `done` of [`Plan::moved_with`]. Each uncertain move holds in
    /// this line, as in [`Plan::level`].
    ///
    /// `env_at` gives the history of a prodrome as it was believed at an
    /// instant ([`Objective::reading_series`]).
    ///
    /// # Errors
    ///
    /// The refusals of [`Plan::read_with`].
    pub fn level_series_with<P: Payload>(
        set: &[Entry<TodoEvent<P>>],
        (at, done): (&Located, &BTreeSet<Located>),
        (from, to): (Instant, Instant),
        now: Instant,
        moves: &Moves,
        against: &Stores,
        env_at: impl Fn(&Prodrome, Instant) -> Env,
    ) -> Result<Series, FplError> {
        let world = World::of(set, now, moves, against)?;
        let tree = world.tree_of(at)?;
        Ok(world.objective(&tree, &world.state.actions).reading_series(
            &done.iter().map(|todo| (key_of(todo), 0)).collect(),
            from,
            to,
            env_at,
        ))
    }

    /// What each todo of `todos` does for its goals, from one reading of
    /// `set`: for each candidate of its effects, in the order of the register,
    /// each goal that the candidate moves, with its levels. It is the inverse
    /// of the writer of links, which turns a level into a share
    /// ([`Plan::share_with`]). A writer shows these levels to a person, and an
    /// editor of links starts from them. It names no goal that is a group, and
    /// none that is not open. Each of `todos` is a row of `set`, and the effects
    /// that the answer reads are those of that row.
    ///
    /// # Errors
    ///
    /// The refusals of [`Plan::read_with`].
    pub fn moved_with<'e, P: Payload + 'e>(
        set: &[Entry<TodoEvent<P>>],
        todos: impl IntoIterator<Item = &'e Entry<TodoEvent<P>>>,
        now: Instant,
        moves: &Moves,
        against: &Stores,
    ) -> Result<BTreeMap<Located, Vec<BTreeMap<TodoId, Moved>>>, FplError> {
        let world = World::of(set, now, moves, against)?;
        Ok(todos
            .into_iter()
            .map(|todo| {
                let at = located(todo);
                let key = key_of(&at);
                let moved = match world.state.candidates.get(&key) {
                    // No candidate of the todo moves a todo.
                    None => vec![BTreeMap::new(); todo.reading.effects.len()],
                    Some(candidates) => candidates
                        .iter()
                        .enumerate()
                        .map(|(place, (effects, action))| {
                            let actions = world.holding(&key, place, action);
                            world.moved(&actions, &at, effects)
                        })
                        .collect(),
                };
                (at, moved)
            })
            .collect())
    }

    /// The share of the link that takes the todo `goal` to the level `done`
    /// when `todo` is done now, whatever the effects of `todo` in `set` do to
    /// `goal` ([`Objective::share`]).
    ///
    /// # Errors
    ///
    /// The refusals of [`Plan::read_with`], and [`Unshared`].
    pub fn share_with<P: Payload>(
        set: &[Entry<TodoEvent<P>>],
        (todo, goal): (&Located, &Located),
        done: Level,
        now: Instant,
        against: &Stores,
    ) -> Result<Share, Unshared> {
        let world = World::of(set, now, &Moves::of(set), against).map_err(Unshared::Refused)?;
        let tree = expand(&mk_absent(), Bodies::none(), LIMIT);
        world
            .objective(&tree, &world.state.actions)
            .share(&key_of(todo), &key_of(goal), done)
    }

    /// The plan of `set` as [`Plan::read_with`] gives it, with no objective:
    /// the levels and the readings of the groups, and no price. A reader that finds no one
    /// root in a store has no objective to give.
    ///
    /// # Errors
    ///
    /// The refusals of [`Plan::read_with`].
    pub fn read_unpriced<P: Payload>(
        set: &[Entry<TodoEvent<P>>],
        now: Instant,
        moves: &Moves,
        against: &Stores,
    ) -> Result<Plan, FplError> {
        World::of(set, now, moves, against)?.into_plan(BTreeMap::new())
    }

    /// The account of the level of the todo `at` of `set`: its level is
    /// [`Plan::level`]. The level of a group is the mean over [`Plan::shape`]
    /// of the levels of its members, so its account holds theirs. `None`
    /// where `at` is no group and no situation of `moves`, which has no
    /// level.
    ///
    /// # Errors
    ///
    /// The refusals of [`Plan::read_with`].
    pub fn account_with<P: Payload>(
        set: &[Entry<TodoEvent<P>>],
        at: &Located,
        now: Instant,
        moves: &Moves,
        against: &Stores,
    ) -> Result<Option<Accounted<Located>>, FplError> {
        let world = World::of(set, now, moves, against)?;
        world.account(&shape(&world.groups, at, &mut Vec::new()))
    }

    /// The group of `store` that no group of `store` names.
    #[must_use]
    pub fn root(&self, store: &Prodrome) -> Root {
        self.groups.root(store)
    }

    /// The group that the todo is, where it is one.
    #[must_use]
    pub fn group(&self, at: &Located) -> Option<&Group> {
        self.groups.group(at)
    }

    /// The groups that name the todo `at` as a member. See
    /// [`Groups::groups_of`].
    pub fn groups_of(&self, at: &Located) -> impl Iterator<Item = &Located> {
        self.groups.groups_of(at)
    }

    /// The tree below the group `at`, where `at` is a group.
    #[must_use]
    pub fn shape(&self, at: &Located) -> Option<Shape> {
        self.groups
            .group(at)
            .is_some()
            .then(|| shape(&self.groups, at, &mut Vec::new()))
    }

    /// The price of the open todo `at` under the objective. A low price
    /// means that the todo is urgent. The todo has none where the plan has
    /// no objective, where the todo is not open, and where its function
    /// does not link at the instant of the reading. A todo on a loop has a
    /// price.
    #[must_use]
    pub fn price(&self, at: &Located) -> Option<f64> {
        self.prices.get(at).copied()
    }

    /// The level of the todo `at` at the instant of the plan: its own
    /// reading with the effect of the work that was finished or missed since
    /// its latest judgment, or, for a group, the mean of the levels of its
    /// members. `None` where the todo does not count.
    #[must_use]
    pub fn level(&self, at: &Located) -> Option<f64> {
        self.levels.get(at).copied()
    }

    /// The reading of the group `at`: the value of the tree below it, over
    /// the next 32 days. `None` where `at` is no group, and where no member
    /// of the group counts.
    #[must_use]
    pub fn reading(&self, at: &Located) -> Option<f64> {
        self.readings.get(at).copied()
    }

    /// The members that no store of the set holds, which the tree below the
    /// group `at` reads as `∅`. See [`Shape::lacks`].
    #[must_use]
    pub fn lacks(&self, at: &Located) -> Vec<Lack> {
        self.shape(at).map_or_else(Vec::new, |shape| shape.lacks())
    }
}

/// What a plan reads, before it prices: the groups of the set, the state of
/// its todos, and the environments of its stores.
struct World<'a> {
    groups: Groups,
    state: moves::State,
    env: Env,
    envs: Vec<(Prodrome, &'a Env)>,
    now: Instant,
}

impl<'a> World<'a> {
    fn of<P: Payload>(
        set: &[Entry<TodoEvent<P>>],
        now: Instant,
        moves: &Moves,
        against: &'a Stores,
    ) -> Result<World<'a>, FplError> {
        let groups = Groups::read(set, now, against);
        let state = moves::state(moves, set, &groups, now)?;
        Ok(World {
            groups,
            state,
            env: Env::default(),
            envs: against
                .members()
                .map(|(prodrome, member)| (prodrome.clone(), &member.env))
                .collect(),
            now,
        })
    }

    /// The kernel's objective over `tree`, at the default exponent.
    fn objective<'t>(&'t self, tree: &'t Expanded, actions: &'t kernel::Actions) -> Objective<'t> {
        Objective {
            tree,
            situations: &self.state.situations,
            actions,
            anchors: &self.state.anchors,
            env: &self.env,
            envs: &self.envs,
            now: self.now,
            exponent: PLAN_EXPONENT,
        }
    }

    /// The actions of the state where the todo `key` holds the candidate at
    /// `place`, whose action is `action`.
    fn holding(
        &self,
        key: &kernel::Key,
        place: usize,
        action: &Action,
    ) -> Cow<'_, kernel::Actions> {
        match place {
            0 => Cow::Borrowed(&self.state.actions),
            _ => Cow::Owned(self.state.actions.replacing(key, action.clone())),
        }
    }

    /// The history of the state, and the environment of the prodrome `store`,
    /// where the open todo `action` of that prodrome was also done at
    /// `instant`, before now: a pass at that instant for a todo that recurs,
    /// and the completion for a todo that is done once.
    fn done_at(&self, action: &kernel::Key, store: &Prodrome, instant: Instant) -> (Anchors, Env) {
        let mut anchors = self.state.anchors.clone();
        let held = self.envs.iter().find(|(prodrome, _)| prodrome == store);
        let mut env = held.map_or(&self.env, |(_, env)| *env).clone();
        match anchors.fulfillments.get(action) {
            Some(Fulfillment::Recurring { todo, .. }) => {
                env.tended.entry(todo.clone()).or_default().insert(instant);
            }
            Some(Fulfillment::Once | Fulfillment::Done { .. }) | None => {
                let done = Fulfillment::Done { at: instant };
                anchors.fulfillments.insert(action.clone(), done);
            }
        }
        (anchors, env)
    }

    /// Each goal of `effects`, which the todo `at` holds in `actions`, with
    /// its levels.
    fn moved(
        &self,
        actions: &kernel::Actions,
        at: &Located,
        effects: &Effects,
    ) -> BTreeMap<TodoId, Moved> {
        let action = key_of(at);
        let (none, done) = (kernel::Plan::new(), [(action.clone(), 0)].into());
        let tree = expand(&mk_absent(), Bodies::none(), LIMIT);
        let objective = self.objective(&tree, actions);
        // A deadline that passed is the last instant at which doing the todo
        // still counts. With none, that instant is the instant of the reading,
        // which is day 0 of the plan `done`.
        let passed = match effects {
            Effects::Open { .. } => None,
            Effects::Due { deadline, .. } => {
                Some(instant_of(*deadline)).filter(|deadline| *deadline < self.now)
            }
        };
        let in_time = passed.map(|deadline| self.done_at(&action, &at.0, deadline));
        let envs: Vec<(Prodrome, &Env)>;
        let with_done = match &in_time {
            None => objective,
            Some((anchors, env)) => {
                // The first entry of a prodrome is the one that is read.
                envs = std::iter::once((at.0.clone(), env))
                    .chain(self.envs.iter().cloned())
                    .collect();
                Objective {
                    anchors,
                    envs: &envs,
                    ..objective
                }
            }
        };
        let goals: Vec<(&TodoId, Option<(Instant, Level)>)> = match effects {
            Effects::Open { moves } => moves.keys().map(|goal| (goal, None)).collect(),
            Effects::Due { deadline, moves } => moves
                .iter()
                .map(|(goal, outcome)| (goal, Some((instant_of(*deadline), outcome.missed()))))
                .collect(),
        };
        goals
            .into_iter()
            .map(|(goal, missed)| (goal, key_of(&(at.0.clone(), goal.clone())), missed))
            .filter(|(_, key, _)| actions.moves(&action, key))
            .map(|(goal, key, missed)| {
                let left = missed
                    .map(|(deadline, _)| advance(deadline, Delta::microseconds(1)))
                    .filter(|after| *after > self.now)
                    .and_then(|after| objective.level(&none, &key, after));
                let moved = Moved {
                    now: objective.level(&none, &key, self.now),
                    done: with_done.level(&done, &key, self.now),
                    missed: missed.map(|(_, level)| level),
                    left,
                };
                (goal.clone(), moved)
            })
            .collect()
    }

    /// The tree below `at` as the kernel reads it.
    fn tree_of(&self, at: &Located) -> Result<Expanded, FplError> {
        let term = shape(&self.groups, at, &mut Vec::new()).term()?;
        Ok(expand(&term, Bodies::none(), LIMIT))
    }

    /// The price of each open action under the objective, from one batch of
    /// the kernel ([`Objective::prices_of`]). An action in conflict is also
    /// priced once for each of its other candidates, and has the least price.
    fn prices(&self, objective: &Located) -> Result<BTreeMap<Located, f64>, FplError> {
        let tree = self.tree_of(objective)?;
        let none = kernel::Plan::new();
        let objective = self.objective(&tree, &self.state.actions);
        let keys: Vec<kernel::Key> = self.state.priced.iter().map(key_of).collect();
        let lefts: Vec<&[kernel::Key]> = keys.iter().map(std::slice::from_ref).collect();
        let prices = objective.prices_of(&none, &lefts);
        let mut least = BTreeMap::new();
        for ((at, key), price) in self.state.priced.iter().zip(&keys).zip(prices) {
            let candidates = self.state.candidates.get(key).into_iter().flatten();
            let rivals = candidates.enumerate().skip(1);
            let price = rivals.fold(price, |least, (place, (_, rival))| {
                let actions = self.holding(key, place, rival);
                let price = self.objective(&tree, &actions).price(&none, key);
                least.min(price)
            });
            least.insert(at.clone(), price);
        }
        Ok(least)
    }

    /// The gaps of the situations under the objective, from one call of
    /// [`Objective::gaps`] under the empty plan, by the todo of each
    /// situation.
    fn gaps(&self, objective: &Located, step: Step) -> Result<BTreeMap<Located, Gap>, FplError> {
        let tree = self.tree_of(objective)?;
        let gaps = self
            .objective(&tree, &self.state.actions)
            .gaps(&kernel::Plan::new(), step);
        // `Objective::gaps` gives one gap for each key of the situations, in
        // the order of the keys, and `situated` has the same keys.
        Ok(self.state.situated.values().cloned().zip(gaps).collect())
    }

    /// The level of the todo `at` at the instant of the plan: the reading of
    /// the tree below it.
    fn level(&self, at: &Located) -> Result<Option<f64>, FplError> {
        let tree = self.tree_of(at)?;
        let none = kernel::Plan::new();
        Ok(self
            .objective(&tree, &self.state.actions)
            .reading(&none, self.now))
    }

    /// The account of the level of the top of `shape`, `None` where that does
    /// not count. It accounts for the todos of `shape` alone.
    fn account(&self, shape: &Shape) -> Result<Option<Accounted<Located>>, FplError> {
        Ok(match shape {
            Shape::Leaf(at) => {
                let tree = self.tree_of(at)?;
                self.objective(&tree, &self.state.actions)
                    .account(&key_of(at), self.now)
                    .map(|account| account.try_map(located_of))
                    .transpose()?
                    .map(Accounted::Todo)
            }
            Shape::Group { at, members, .. } => {
                let mut counted = Vec::new();
                for member in members {
                    if let (Some(at), Some(account)) = (member.at(), self.account(member)?) {
                        counted.push((at.clone(), account));
                    }
                }
                Some(Accounted::Group {
                    level: self.level(at)?,
                    members: counted,
                })
            }
            Shape::Loop(_) | Shape::Lacking(_) => None,
        })
    }

    fn into_plan(self, prices: BTreeMap<Located, f64>) -> Result<Plan, FplError> {
        let none = kernel::Plan::new();
        let mut levels = BTreeMap::new();
        for at in self.state.situated.values().chain(self.groups.nodes()) {
            levels.extend(self.level(at)?.map(|level| (at.clone(), level)));
        }
        let mut readings = BTreeMap::new();
        for at in self.groups.nodes() {
            let tree = self.tree_of(at)?;
            let value = self.objective(&tree, &self.state.actions).value(&none);
            readings.extend(value.map(|value| (at.clone(), value)));
        }
        Ok(Plan {
            groups: self.groups,
            prices,
            levels,
            readings,
        })
    }
}

/// The shape below `at`, where `path` holds the groups from the top to it.
fn shape(groups: &Groups, at: &Located, path: &mut Vec<Located>) -> Shape {
    match groups.held(at) {
        None => Shape::Leaf(at.clone()),
        Some(_) if path.contains(at) => Shape::Loop(at.clone()),
        Some(held) => {
            path.push(at.clone());
            let members = held
                .members
                .iter()
                .map(|member| match member {
                    Ok(member) => shape(groups, member, path),
                    Err(lack) => Shape::Lacking(lack.clone()),
                })
                .collect();
            path.pop();
            Shape::Group {
                at: at.clone(),
                group: held.group.clone(),
                members,
            }
        }
    }
}

/// The key that the kernel names the todo `at` by.
fn key_of(at: &Located) -> kernel::Key {
    kernel::Key::new(at.0.clone(), at.1.as_str())
}

/// The todo that the kernel names `key`: the inverse of [`key_of`].
fn located_of(key: kernel::Key) -> Result<Located, FplError> {
    Ok((key.prodrome, TodoId::new(key.key)?))
}
