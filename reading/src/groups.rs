//! The groups of a store, its root, and the price of each open todo against
//! the root (`docs/design-plan-value.md`).
//!
//! A group is a todo whose spec in force is a [`Group`]. A group that no
//! group names is a root. Where a store has one root, each open todo has a
//! price: the price that the kernel's [`Objective`] gives it over the tree of
//! the root. This module builds the tree and the state of each todo from the
//! entries of a fold, and it calls the kernel to evaluate them. It adds no
//! evaluator.
//!
//! A todo that is not open reads 1, as the price of a resolved todo is a flat
//! 1.0 in the fold. An open todo that is not a group reads its function at
//! the instant of the reading. An open todo whose function does not link at
//! that instant is not counted in the tree and has no price.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::instant::FplError;
use prodrome_fpl::fpl::{Env, Instant, Standing};
use prodrome_fpl::plan::{self as kernel, Course, Objective, PLAN_EXPONENT};
use prodrome_term::fpl::{mk_absent, mk_ref};
use prodrome_term::term::{expand, Bodies, Closed, Expanded, KernelF, Term, TermF, LIMIT};
use prodrome_todo::event::{TodoEvent, TodoId};
use prodrome_todo::group::Group;
use prodrome_todo::payload::Payload;

use crate::view::Entry;

/// The group that no group names.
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
    Leaf(TodoId),
    /// A group that is its own member, at any depth. The tree stops here and
    /// reads `∅` in its place.
    Loop(TodoId),
    Group {
        id: TodoId,
        group: Group,
        /// The shape of each member of `group`, in the order of its edges.
        members: Vec<Shape>,
    },
}

impl Shape {
    /// The todo at the top of the shape.
    #[must_use]
    pub fn id(&self) -> &TodoId {
        match self {
            Shape::Leaf(id) | Shape::Loop(id) | Shape::Group { id, .. } => id,
        }
    }

    /// The tree as one term: each subgroup stands in the place of the
    /// reference to it, and a loop reads `∅`. The references that remain name
    /// the todos that are not groups.
    ///
    /// # Errors
    ///
    /// A term that a smart constructor refuses.
    pub fn term(&self) -> Result<Term, FplError> {
        match self {
            Shape::Leaf(id) => mk_ref(id.as_str().to_owned()),
            Shape::Loop(_) => Ok(mk_absent()),
            Shape::Group { group, members, .. } => group.term_with(
                members
                    .iter()
                    .map(Shape::term)
                    .collect::<Result<Vec<_>, _>>()?,
            ),
        }
    }

    /// The todos that are not groups, below this shape.
    #[must_use]
    pub fn leaves(&self) -> BTreeSet<TodoId> {
        match self {
            Shape::Leaf(id) => BTreeSet::from([id.clone()]),
            Shape::Loop(_) => BTreeSet::new(),
            Shape::Group { members, .. } => members.iter().flat_map(Shape::leaves).collect(),
        }
    }
}

/// The groups of a reading, its root, the price of each open todo against
/// the root, and the reading of each group.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    groups: BTreeMap<TodoId, Group>,
    /// For each todo, the groups whose own term names it as a member.
    above: BTreeMap<TodoId, BTreeSet<TodoId>>,
    root: Root,
    prices: BTreeMap<TodoId, f64>,
    readings: BTreeMap<TodoId, Option<f64>>,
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
    /// The plan of `entries`, a fold at `now`, read against `env`, the
    /// environment of the store's prodrome.
    ///
    /// The price of an open todo is the price of the todo under the empty
    /// plan ([`Objective::price_of`]). The price of an open group is the price
    /// of the todos below it together. A todo that the tree of the root does
    /// not name has the price 1. The reading of a group is the value of the
    /// tree below it ([`Objective::value`]), `None` where no member counts.
    ///
    /// The prices are empty unless the store has one root.
    ///
    /// # Errors
    ///
    /// A term that a smart constructor refuses. The terms are built from
    /// groups that [`Group::new`] checked, so no store gives one.
    pub fn read<P: Payload>(
        entries: &[Entry<TodoEvent<P>>],
        env: &Env,
        now: Instant,
    ) -> Result<Plan, FplError> {
        let groups: BTreeMap<TodoId, Group> = entries
            .iter()
            .filter(|entry| entry.is_open())
            .filter_map(|entry| {
                let group = Group::of_term(in_force(entry.spec(), now))?;
                Some((entry.key.clone(), group))
            })
            .collect();
        let above = above_of(&groups);
        let root = root_of(&groups, &above);
        let todos = todos_of(entries, &groups, now);
        let none = kernel::Plan::new();
        let tree_of = |id: &TodoId| -> Result<Expanded, FplError> {
            let term = shape(&groups, id, &mut Vec::new()).term()?;
            Ok(expand(&term, Bodies::none(), LIMIT))
        };
        let mut readings = BTreeMap::new();
        for id in groups.keys() {
            let tree = tree_of(id)?;
            readings.insert(id.clone(), objective(&tree, &todos, env, now).value(&none));
        }
        let mut prices = BTreeMap::new();
        if let Root::One(top) = &root {
            let tree = tree_of(top)?;
            let objective = objective(&tree, &todos, env, now);
            for entry in entries.iter().filter(|entry| entry.is_open()) {
                let is_group = groups.contains_key(&entry.key);
                let below = if is_group {
                    shape(&groups, &entry.key, &mut Vec::new()).leaves()
                } else {
                    BTreeSet::from([entry.key.clone()])
                };
                // A todo that does not link is not in the tree's todos, and it
                // does not count in a group.
                let keys: Vec<kernel::Key> = below
                    .iter()
                    .map(key_of)
                    .filter(|key| todos.contains_key(key))
                    .collect();
                if is_group || !keys.is_empty() {
                    prices.insert(entry.key.clone(), objective.price_of(&none, &keys));
                }
            }
        }
        Ok(Plan {
            groups,
            above,
            root,
            prices,
            readings,
        })
    }

    /// The group that no group names.
    #[must_use]
    pub fn root(&self) -> &Root {
        &self.root
    }

    /// The group that the todo is, where it is one.
    #[must_use]
    pub fn group(&self, id: &TodoId) -> Option<&Group> {
        self.groups.get(id)
    }

    /// The groups that name the todo `id` as a member, in id order. These are
    /// the groups directly above it, not every ancestor. A todo that no group
    /// names has none.
    pub fn groups_of(&self, id: &TodoId) -> impl Iterator<Item = &TodoId> {
        self.above.get(id).into_iter().flatten()
    }

    /// The tree below the group `id`, where `id` is a group.
    #[must_use]
    pub fn shape(&self, id: &TodoId) -> Option<Shape> {
        self.groups.contains_key(id).then(|| self.shape_of(id))
    }

    /// The price of the open todo `id` against the root. A low price means
    /// that the todo is urgent. The todo has none where the store has no one
    /// root, where the todo is not open, and where its function does not
    /// link.
    #[must_use]
    pub fn price(&self, id: &TodoId) -> Option<f64> {
        self.prices.get(id).copied()
    }

    /// The reading of the group `id`: the value of the tree below it, over
    /// the next 32 days. `None` where `id` is no group, and where no member
    /// of the group counts.
    #[must_use]
    pub fn reading(&self, id: &TodoId) -> Option<f64> {
        self.readings.get(id).copied().flatten()
    }

    fn shape_of(&self, id: &TodoId) -> Shape {
        shape(&self.groups, id, &mut Vec::new())
    }
}

/// The shape below `id`, where `path` holds the groups from the top to it.
fn shape(groups: &BTreeMap<TodoId, Group>, id: &TodoId, path: &mut Vec<TodoId>) -> Shape {
    match groups.get(id) {
        None => Shape::Leaf(id.clone()),
        Some(_) if path.contains(id) => Shape::Loop(id.clone()),
        Some(group) => {
            path.push(id.clone());
            let members = group
                .edges()
                .iter()
                .map(|edge| shape(groups, &edge.member, path))
                .collect();
            path.pop();
            Shape::Group {
                id: id.clone(),
                group: group.clone(),
                members,
            }
        }
    }
}

/// For each todo that a group names, the groups that name it.
fn above_of(groups: &BTreeMap<TodoId, Group>) -> BTreeMap<TodoId, BTreeSet<TodoId>> {
    let mut above: BTreeMap<TodoId, BTreeSet<TodoId>> = BTreeMap::new();
    for (id, group) in groups {
        for edge in group.edges() {
            above
                .entry(edge.member.clone())
                .or_default()
                .insert(id.clone());
        }
    }
    above
}

fn root_of(groups: &BTreeMap<TodoId, Group>, above: &BTreeMap<TodoId, BTreeSet<TodoId>>) -> Root {
    let roots: Vec<TodoId> = groups
        .keys()
        .filter(|id| !above.contains_key(id))
        .cloned()
        .collect();
    match roots.as_slice() {
        [] => Root::Missing,
        [one] => Root::One(one.clone()),
        _ => Root::Several(roots),
    }
}

/// The kernel's objective over `tree`, at the default exponent.
fn objective<'a>(
    tree: &'a Expanded,
    todos: &'a kernel::Todos,
    env: &'a Env,
    now: Instant,
) -> Objective<'a> {
    Objective {
        tree,
        todos,
        env,
        now,
        exponent: PLAN_EXPONENT,
    }
}

fn key_of(id: &TodoId) -> kernel::Key {
    (None, id.as_str().to_owned())
}

/// The state of each todo that is not a group, as the kernel reads it.
fn todos_of<P: Payload>(
    entries: &[Entry<TodoEvent<P>>],
    groups: &BTreeMap<TodoId, Group>,
    now: Instant,
) -> kernel::Todos {
    let mut todos = kernel::Todos::new();
    for entry in entries
        .iter()
        .filter(|entry| !groups.contains_key(&entry.key))
    {
        if !entry.is_open() {
            todos.insert(key_of(&entry.key), kernel::Todo::Done);
            continue;
        }
        match entry.linked().at(now) {
            Standing::Term(closed) => {
                todos.insert(key_of(&entry.key), kernel::Todo::Live(course(closed)));
            }
            Standing::OnLoop | Standing::Unknown(_) => {}
        }
    }
    todos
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
