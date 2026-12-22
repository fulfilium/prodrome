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
//! The reader chooses which todos are situations. A situation that is not
//! open reads 1, as the price of a resolved todo is a flat 1.0 in the fold.
//! An open situation reads its function at the instant of the reading, and
//! an open situation whose function does not link at that instant is not
//! counted in the tree. The own reading of a group ([`Group::own`]) is read in
//! the store of the group, at each instant at which the plan reads the tree,
//! and no action moves it. Each open todo that is not a situation or a group is
//! an action with the effects in force of its effects register, and it has a
//! price.
//!
//! The functions take rows and a set of stores to read them against, and no
//! handle that can append: a reading of other stores writes nothing.

use std::collections::BTreeMap;

use prodrome_data::instant::FplError;
use prodrome_fpl::fpl::{Env, Instant, Lack, Links, Prodrome, Stores};
use prodrome_fpl::plan::{self as kernel, Objective, PLAN_EXPONENT};
pub use prodrome_fpl::plan::{Anchors, Gap, Step};
use prodrome_term::fpl::{mk_absent, mk_flat, mk_piecewise};
use prodrome_term::term::{expand, Bodies, Expanded, KernelF, Term, TermF, LIMIT};
use prodrome_todo::event::{TodoEvent, TodoId};
use prodrome_todo::group::Group;
use prodrome_todo::payload::Payload;

use crate::fold;
use crate::goal;
use crate::view::Entry;

mod anchors;
mod moves;
mod set;

pub use moves::Moves;
pub use set::Groups;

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

    /// The tree as the kernel reads it at `now`: each subgroup stands in the
    /// place of the reference to it, and a loop and a lack read `∅`. The own
    /// reading of each group stands as its level at each instant of the
    /// horizon. The references that remain name the todos that are not
    /// groups, each as [`kernel::leaf`] names it.
    fn term(&self, links: &mut Links<'_>, now: Instant) -> Result<Term, FplError> {
        match self {
            Shape::Leaf(at) => kernel::leaf(&key_of(at)),
            Shape::Loop(_) | Shape::Lacking(_) => Ok(mk_absent()),
            Shape::Group { at, group, members } => {
                let own = sampled(goal::levels(links, group.own(), &at.0), now)?;
                let members = members
                    .iter()
                    .map(|member| member.term(links, now))
                    .collect::<Result<Vec<_>, _>>()?;
                group.term_with(own, members)
            }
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

/// The function `level` as a term that a plan at `now` reads: the level at
/// each instant of the horizon, and `Absent` where there is none. A plan reads
/// its tree at no other instant.
fn sampled(level: impl Fn(Instant) -> Option<f64>, now: Instant) -> Result<Term, FplError> {
    let at = |instant| level(instant).map_or_else(|| Ok(mk_absent()), mk_flat);
    let pieces = kernel::horizon(now)
        .into_iter()
        .map(|instant| Ok((instant, at(instant)?)))
        .collect::<Result<BTreeMap<_, _>, FplError>>()?;
    mk_piecewise(at(now)?, pieces.into_iter().collect())
}

/// The groups of a set of stores, the price of each open todo under an
/// objective, and the reading of each group.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    groups: Groups,
    prices: BTreeMap<Located, f64>,
    readings: BTreeMap<Located, Option<f64>>,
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
    /// ([`crate::view::stores_with`]), with the todos that `moves` holds as
    /// its situations ([`Moves::of`] gives the todos that the effects of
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
    /// The price of an open todo that is not a situation or a group is the
    /// price of its action under the empty plan ([`Objective::price_of`]),
    /// whichever store holds the todo. A group has no price. An action whose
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
    /// rise `step`) of each situation that `moves` holds and that counts, by
    /// the todo of the situation. The `situation` of each [`Gap`] is the key
    /// that the kernel names that todo by. A situation that the objective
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

    /// The anchors of the link reading ([`prodrome_fpl::plan::Gains::Link`])
    /// over `set`, read as [`Plan::read_with`] reads it: the same rows,
    /// instant, `moves` and `against`. See the judgments of each situation and
    /// the fulfillment of each action in [`Anchors`].
    #[must_use]
    pub fn anchors_with<P: Payload>(
        set: &[Entry<TodoEvent<P>>],
        now: Instant,
        moves: &Moves,
        against: &Stores,
    ) -> Anchors {
        anchors::read(moves, set, &Groups::read(set, now, against), now, against)
    }

    /// The plan of `set` as [`Plan::read_with`] gives it, with no objective:
    /// the readings of the groups, and no price. A reader that finds no one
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
    /// does not link.
    #[must_use]
    pub fn price(&self, at: &Located) -> Option<f64> {
        self.prices.get(at).copied()
    }

    /// The reading of the group `at`: the value of the tree below it, over
    /// the next 32 days. `None` where `at` is no group, and where no member
    /// of the group counts.
    #[must_use]
    pub fn reading(&self, at: &Located) -> Option<f64> {
        self.readings.get(at).copied().flatten()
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
    against: &'a Stores,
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
            against,
            now,
        })
    }

    /// The kernel's objective over `tree`, at the default exponent.
    fn objective<'t>(&'t self, tree: &'t Expanded, actions: &'t kernel::Actions) -> Objective<'t> {
        Objective {
            tree,
            situations: &self.state.situations,
            actions,
            env: &self.env,
            envs: &self.envs,
            now: self.now,
            exponent: PLAN_EXPONENT,
        }
    }

    /// The tree below `at` as the kernel reads it. `links` holds the links
    /// that the trees of one reading share.
    fn tree_of(&self, links: &mut Links<'a>, at: &Located) -> Result<Expanded, FplError> {
        let term = shape(&self.groups, at, &mut Vec::new()).term(links, self.now)?;
        Ok(expand(&term, Bodies::none(), LIMIT))
    }

    /// The price of each open action under the objective, from one batch of
    /// the kernel ([`Objective::prices_of`]). An action in conflict is also
    /// priced once for each of its other candidates, and has the least price.
    fn prices(&self, objective: &Located) -> Result<BTreeMap<Located, f64>, FplError> {
        let tree = self.tree_of(&mut Links::new(self.against), objective)?;
        let none = kernel::Plan::new();
        let objective = self.objective(&tree, &self.state.actions);
        let keys: Vec<kernel::Key> = self.state.priced.iter().map(key_of).collect();
        let lefts: Vec<&[kernel::Key]> = keys.iter().map(std::slice::from_ref).collect();
        let prices = objective.prices_of(&none, &lefts);
        let mut least = BTreeMap::new();
        for ((at, key), price) in self.state.priced.iter().zip(&keys).zip(prices) {
            let rivals = self.state.rivals.get(key).into_iter().flatten();
            let price = rivals.fold(price, |least, rival| {
                let actions = self.state.actions.replacing(key, rival.clone());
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
        let tree = self.tree_of(&mut Links::new(self.against), objective)?;
        let gaps = self
            .objective(&tree, &self.state.actions)
            .gaps(&kernel::Plan::new(), step);
        // `Objective::gaps` gives one gap for each key of the situations, in
        // the order of the keys, and `situated` has the same keys.
        Ok(self.state.situated.values().cloned().zip(gaps).collect())
    }

    fn into_plan(self, prices: BTreeMap<Located, f64>) -> Result<Plan, FplError> {
        let none = kernel::Plan::new();
        let mut links = Links::new(self.against);
        let mut readings = BTreeMap::new();
        for at in self.groups.nodes() {
            let tree = self.tree_of(&mut links, at)?;
            readings.insert(
                at.clone(),
                self.objective(&tree, &self.state.actions).value(&none),
            );
        }
        Ok(Plan {
            groups: self.groups,
            prices,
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
