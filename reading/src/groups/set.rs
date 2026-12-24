//! The groups of a set of stores, read from the terms in force alone.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_fpl::fpl::{Instant, Lack, Prodrome, Stores};
use prodrome_term::term::{expand, Term};
use prodrome_todo::event::{TodoEvent, TodoId};
use prodrome_todo::group::{Group, Referent};
use prodrome_todo::payload::Payload;

use super::{in_force, located, Located, Root};
use crate::view::Entry;

/// A group, with the todo that each of its members names, in the order of
/// its edges: the todo, or why the set of stores holds none.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Held {
    pub group: Group,
    pub members: Vec<Result<Located, Lack>>,
}

/// The groups among some todos, the groups above each todo, and the root of
/// each store.
///
/// A [`Plan`](super::Plan) holds one. A program that has only the term in
/// force of each todo, and no fold or environment, builds one with
/// [`Groups::of`].
#[derive(Debug, Clone, PartialEq)]
pub struct Groups {
    groups: BTreeMap<Located, Held>,
    /// For each todo, the groups whose own term names it as a member.
    above: BTreeMap<Located, BTreeSet<Located>>,
}

impl Groups {
    /// The groups among `terms`, each a todo with the term in force of its
    /// spec. A todo that is no group ([`group_in`]) is left out. A member that
    /// `stores` does not hold, for a `RefIn` of a store or a todo that no
    /// member of `stores` holds, names no todo.
    pub fn of<'a>(stores: &Stores, terms: impl IntoIterator<Item = (Located, &'a Term)>) -> Groups {
        let groups: BTreeMap<Located, Held> = terms
            .into_iter()
            .filter_map(|(at, term)| {
                let group = group_in(stores, &at.0, term)?;
                let members = group
                    .edges()
                    .iter()
                    .map(|edge| reach(stores, &at.0, &edge.member))
                    .collect();
                Some((at, Held { group, members }))
            })
            .collect();
        let mut above: BTreeMap<Located, BTreeSet<Located>> = BTreeMap::new();
        for (at, held) in &groups {
            for member in held.members.iter().flatten() {
                above.entry(member.clone()).or_default().insert(at.clone());
            }
        }
        Groups { groups, above }
    }

    /// The groups among the open todos of `entries`, each with the term in
    /// force at `now` of its spec, and `stores` as the set that reads the
    /// stores that a member names.
    pub fn read<P: Payload>(
        entries: &[Entry<TodoEvent<P>>],
        now: Instant,
        stores: &Stores,
    ) -> Groups {
        Groups::of(
            stores,
            entries
                .iter()
                .filter(|entry| entry.is_open())
                .map(|entry| (located(entry), in_force(entry.spec(), now))),
        )
    }

    /// The group of `store` that no group of `store` names. A group of
    /// another store that names it does not count.
    #[must_use]
    pub fn root(&self, store: &Prodrome) -> Root {
        let roots: Vec<TodoId> = self
            .groups
            .keys()
            .filter(|at| at.0 == *store)
            .filter(|at| !self.groups_of(at).any(|above| above.0 == *store))
            .map(|at| at.1.clone())
            .collect();
        match roots.as_slice() {
            [] => Root::Missing,
            [one] => Root::One(one.clone()),
            _ => Root::Several(roots),
        }
    }

    /// The group that the todo is, where it is one.
    #[must_use]
    pub fn group(&self, at: &Located) -> Option<&Group> {
        self.groups.get(at).map(|held| &held.group)
    }

    pub(super) fn held(&self, at: &Located) -> Option<&Held> {
        self.groups.get(at)
    }

    /// The todos that are groups, in order.
    pub fn nodes(&self) -> impl Iterator<Item = &Located> {
        self.groups.keys()
    }

    /// The groups that name the todo `at` as a member, in order. These are
    /// the groups directly above it, not every ancestor, and they can be in
    /// other stores. A todo that no group names has none.
    pub fn groups_of(&self, at: &Located) -> impl Iterator<Item = &Located> {
        self.above.get(at).into_iter().flatten()
    }
}

/// The group that `term`, the term in force of a todo of the store `home`, is:
/// the [`Group`] of its expansion under the bodies that `stores` holds for
/// `home`. A term with a call that does not expand is no group.
#[must_use]
pub fn group_in(stores: &Stores, home: &Prodrome, term: &Term) -> Option<Group> {
    let expanded = expand(term, stores.bodies(home), stores.limit());
    Group::of_term(&expanded.stored()?)
}

/// The todo that `member` names in a group of the store `home`: a todo of
/// `home`, or the todo of the store that a `RefIn` names, as `stores` reads
/// the names of the stores.
fn reach(stores: &Stores, home: &Prodrome, member: &Referent) -> Result<Located, Lack> {
    let node = stores.reach(
        home,
        member.store().map(TodoId::as_str),
        member.todo().as_str(),
    )?;
    Ok((node.prodrome, member.todo().clone()))
}
