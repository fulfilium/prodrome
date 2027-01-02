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
//! open todo that a cost names is a goal, and its level is what no todo
//! explains, times what each open todo leaves of it. Any other open todo
//! reads its own function over the whole time axis, which reads `∅` where the
//! todo is on a loop. An open todo whose function does not link at the instant
//! of the reading is not counted in the tree.
//!
//! The functions take rows and a set of stores to read them against, and no
//! handle that can append: a reading of other stores writes nothing.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::instant::FplError;
use prodrome_fpl::breaks::Series;
use prodrome_fpl::fpl::{Env, Instant, Lack, Prodrome, Stores};
use prodrome_fpl::plan::{self as kernel, Fulfillment, Objective, Situation, PLAN_EXPONENT};
pub use prodrome_fpl::plan::{Account, Gap, Step};
use prodrome_term::fpl::{mk_absent, Delta};
use prodrome_term::term::{expand, Bodies, Expanded, KernelF, Term, TermF, LIMIT};
use prodrome_todo::event::{TodoEvent, TodoId};
use prodrome_todo::group::Group;
use prodrome_todo::payload::Payload;

use crate::fold;
use crate::view::Entry;
use crate::work::Cost;

mod set;
pub(crate) mod state;

pub use set::{group_in, Groups};

use state::State;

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
    /// The todo is not a group: its level with every open todo done, and what
    /// each open todo leaves of it.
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
            Accounted::Todo(account) => Some(account.level()),
            Accounted::Group { level, .. } => *level,
        }
    }

    /// Whether an open todo holds down this todo, or a member.
    #[must_use]
    pub fn held_down(&self) -> bool {
        match self {
            Accounted::Todo(account) => !account.factors.is_empty(),
            Accounted::Group { members, .. } => {
                members.iter().any(|(_, member)| member.held_down())
            }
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
    /// The level of the goal at that instant with the todo done.
    pub done: Option<f64>,
    /// The level of the goal at that instant with nothing of the todo
    /// fulfilled, where the todo has a deadline or recurs. It is the level
    /// once the deadline has passed, or where nobody cares for the todo.
    pub missed: Option<f64>,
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
    /// ([`crate::view::stores_with`]). The prices are under `objective`, a
    /// group of any store of the set.
    ///
    /// A todo of the set is a node: the genesis of its store and its key.
    /// A member of a group that is a `Ref` names a todo of the group's own
    /// store, and a `RefIn` names a todo of the store that `against` reads
    /// for the name. A member that `against` does not hold reads `∅`, and
    /// [`Plan::lacks`] names it. A loop of groups across stores reads `∅` as
    /// a loop in one store does.
    ///
    /// The price of an open todo is its price under the empty plan
    /// ([`Objective::price_of`]), whichever store holds the todo. A group has
    /// no price, and an open todo that costs nothing has none where an open
    /// todo holds it down. The reading of a group is the value of the tree
    /// below it ([`Objective::value`]), `None` where no member counts.
    ///
    /// # Errors
    ///
    /// A term that a smart constructor refuses. The terms are built from
    /// groups that [`Group::new`] checked, so no store gives one.
    pub fn read_with<P: Payload>(
        set: &[Entry<TodoEvent<P>>],
        objective: &Located,
        now: Instant,
        against: &Stores,
    ) -> Result<Plan, FplError> {
        let world = World::of(set, now, against)?;
        let prices = world.prices(objective)?;
        world.into_plan(prices)
    }

    /// The gaps of `objective` over `set`, read as [`Plan::read_with`] reads
    /// it: the same rows, instant and `against`, and the empty plan.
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
        against: &Stores,
        step: Step,
    ) -> Result<BTreeMap<Located, Gap>, FplError> {
        World::of(set, now, against)?.gaps(objective, step)
    }

    /// The level of the todo `at` over `[from, to]`, as the knots of a line:
    /// at each instant, the level that a reading of `set` at `now` expects
    /// there where the todos `done` are done at `now` and nothing more is
    /// done. The level of a group is the reading of the tree below it. With no
    /// todo in `done` it is [`Plan::level`] at `now`, and with one it is the
    /// level `done` of [`Plan::moved_with`].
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
        against: &Stores,
        env_at: impl Fn(&Prodrome, Instant) -> Env,
    ) -> Result<Series, FplError> {
        let world = World::of(set, now, against)?;
        let tree = world.tree_of(at)?;
        Ok(world.objective(&tree).reading_series(
            &done.iter().map(|todo| (key_of(todo), 0)).collect(),
            from,
            to,
            env_at,
        ))
    }

    /// What each todo of `todos` does for its goals, from one reading of
    /// `set`: each open goal that the todo costs something, with its levels.
    /// It is the inverse of the writer of costs ([`crate::work::link`]), so
    /// an editor of costs starts from it. It names no goal that is a group.
    ///
    /// # Errors
    ///
    /// The refusals of [`Plan::read_with`].
    pub fn moved_with<'e, P: Payload + 'e>(
        set: &[Entry<TodoEvent<P>>],
        todos: impl IntoIterator<Item = &'e Entry<TodoEvent<P>>>,
        now: Instant,
        against: &Stores,
    ) -> Result<BTreeMap<Located, BTreeMap<TodoId, Moved>>, FplError> {
        let world = World::of(set, now, against)?;
        Ok(todos
            .into_iter()
            .map(|todo| (located(todo), world.moved(todo)))
            .collect())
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
        against: &Stores,
    ) -> Result<Plan, FplError> {
        World::of(set, now, against)?.into_plan(BTreeMap::new())
    }

    /// The account of the level of the todo `at` of `set`: its level is
    /// [`Plan::level`]. The level of a group is the mean over [`Plan::shape`]
    /// of the levels of its members, so its account holds theirs. `None`
    /// where `at` is no group and no situation, which has no level.
    ///
    /// # Errors
    ///
    /// The refusals of [`Plan::read_with`].
    pub fn account_with<P: Payload>(
        set: &[Entry<TodoEvent<P>>],
        at: &Located,
        now: Instant,
        against: &Stores,
    ) -> Result<Option<Accounted<Located>>, FplError> {
        let world = World::of(set, now, against)?;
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

    /// The level of the todo `at` at the instant of the plan: for a goal, its
    /// level with its open work done times what each open todo leaves of it, for a group,
    /// the mean of the levels of its members, and for any other todo, its own
    /// reading. `None` where the todo does not count.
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

/// A time after which each course has ended: what a todo reads where nobody
/// does it.
const CENTURY: Delta = Delta::days(36_525);

/// What a plan reads, before it prices: the groups of the set, the state of
/// its todos, and the environments of its stores.
pub(crate) struct World<'a> {
    pub groups: Groups,
    pub state: State,
    /// A tree with no situation, for a reading of single levels.
    nothing: Expanded,
    env: Env,
    envs: Vec<(Prodrome, &'a Env)>,
    now: Instant,
}

impl<'a> World<'a> {
    pub fn of<P: Payload>(
        set: &[Entry<TodoEvent<P>>],
        now: Instant,
        against: &'a Stores,
    ) -> Result<World<'a>, FplError> {
        let groups = Groups::read(set, now, against);
        let state = state::state(set, &groups, now, against)?;
        Ok(World {
            groups,
            state,
            nothing: expand(&mk_absent(), Bodies::none(), LIMIT),
            env: Env::default(),
            envs: against
                .members()
                .map(|(prodrome, member)| (prodrome.clone(), &member.env))
                .collect(),
            now,
        })
    }

    /// The kernel's objective over `tree`, at the default exponent.
    fn objective<'t>(&'t self, tree: &'t Expanded) -> Objective<'t> {
        Objective {
            tree,
            situations: &self.state.situations,
            todos: &self.state.todos,
            env: &self.env,
            envs: &self.envs,
            now: self.now,
            exponent: PLAN_EXPONENT,
        }
    }

    /// The objective for a reading of single levels, which has no tree.
    pub fn levels(&self) -> Objective<'_> {
        self.objective(&self.nothing)
    }

    /// Each open goal that the todo of `entry` costs something, with its
    /// levels.
    fn moved<P: Payload>(&self, entry: &Entry<TodoEvent<P>>) -> BTreeMap<TodoId, Moved> {
        let at = located(entry);
        let todo = key_of(&at);
        let (none, done) = (kernel::Plan::new(), [(todo.clone(), 0)].into());
        let objective = self.levels();
        let fulfilled = objective.fulfilled(&none, &todo, self.now);
        let neglected = self
            .now
            .checked_add_signed(CENTURY)
            .map_or(0.0, |end| objective.fulfilled(&none, &todo, end));
        let moves = match self.state.todos.get(&todo) {
            Some(Fulfillment::Open(courses)) => !courses.is_empty(),
            Some(Fulfillment::Done | Fulfillment::Cancelled(_)) | None => false,
        };
        entry
            .reading
            .holds_down()
            .filter_map(|(goal, left)| {
                let key = key_of(&(at.0.clone(), goal.clone()));
                match self.state.situations.get(&key)? {
                    Situation::Goal(_) => {}
                    Situation::Settled | Situation::Todo(_) => return None,
                }
                let (now, left) = (objective.level(&none, &key, self.now), left.get());
                let leaves = |felt: f64| Cost { left, felt }.leaves();
                let missed = now
                    .filter(|_| moves)
                    .map(|now| now * leaves(neglected) / leaves(fulfilled));
                let moved = Moved {
                    now,
                    done: objective.level(&done, &key, self.now),
                    missed,
                };
                Some((goal.clone(), moved))
            })
            .collect()
    }

    /// The tree below `at` as the kernel reads it.
    fn tree_of(&self, at: &Located) -> Result<Expanded, FplError> {
        let term = shape(&self.groups, at, &mut Vec::new()).term()?;
        Ok(expand(&term, Bodies::none(), LIMIT))
    }

    /// The price of each todo that has one under the objective, from one batch
    /// of the kernel ([`Objective::prices_of`]).
    fn prices(&self, objective: &Located) -> Result<BTreeMap<Located, f64>, FplError> {
        let tree = self.tree_of(objective)?;
        let keys: Vec<kernel::Key> = self.state.priced.iter().map(key_of).collect();
        let lefts: Vec<&[kernel::Key]> = keys.iter().map(std::slice::from_ref).collect();
        let prices = self
            .objective(&tree)
            .prices_of(&kernel::Plan::new(), &lefts);
        Ok(self.state.priced.iter().cloned().zip(prices).collect())
    }

    /// The gaps of the situations under the objective, from one call of
    /// [`Objective::gaps`] under the empty plan, by the todo of each
    /// situation.
    fn gaps(&self, objective: &Located, step: Step) -> Result<BTreeMap<Located, Gap>, FplError> {
        let tree = self.tree_of(objective)?;
        let gaps = self.objective(&tree).gaps(&kernel::Plan::new(), step);
        // `Objective::gaps` gives one gap for each key of the situations, in
        // the order of the keys, and `situated` has the same keys.
        Ok(self.state.situated.values().cloned().zip(gaps).collect())
    }

    /// The level of the todo `at` at the instant of the plan: the reading of
    /// the tree below it.
    fn level(&self, at: &Located) -> Result<Option<f64>, FplError> {
        let tree = self.tree_of(at)?;
        let none = kernel::Plan::new();
        Ok(self.objective(&tree).reading(&none, self.now))
    }

    /// The account of the level of the top of `shape`, `None` where that does
    /// not count. It accounts for the todos of `shape` alone.
    fn account(&self, shape: &Shape) -> Result<Option<Accounted<Located>>, FplError> {
        Ok(match shape {
            Shape::Leaf(at) => {
                let tree = self.tree_of(at)?;
                self.objective(&tree)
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
            let value = self.objective(&tree).value(&none);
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
pub(crate) fn key_of(at: &Located) -> kernel::Key {
    kernel::Key::new(at.0.clone(), at.1.as_str())
}

/// The todo that the kernel names `key`: the inverse of [`key_of`].
fn located_of(key: kernel::Key) -> Result<Located, FplError> {
    Ok((key.prodrome, TodoId::new(key.key)?))
}
