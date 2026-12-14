//! The groups of a store, read from the terms in force alone.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_term::term::Term;
use prodrome_todo::event::TodoId;
use prodrome_todo::group::{Group, Referent};

use super::Root;

/// The groups among some todos, the groups above each todo, and the root.
///
/// A [`Plan`](super::Plan) holds one. A program that has only the term in
/// force of each todo, and no fold or environment, builds one with
/// [`Groups::of`].
#[derive(Debug, Clone, PartialEq)]
pub struct Groups {
    groups: BTreeMap<TodoId, Group>,
    /// For each todo, the groups whose own term names it as a member.
    above: BTreeMap<TodoId, BTreeSet<TodoId>>,
    root: Root,
}

impl Groups {
    /// The groups among `terms`, each a todo with the term in force of its
    /// spec. A todo whose term is not a [`Group`] is no group.
    pub fn of<'a>(terms: impl IntoIterator<Item = (TodoId, &'a Term)>) -> Groups {
        let groups: BTreeMap<TodoId, Group> = terms
            .into_iter()
            .filter_map(|(id, term)| Some((id, Group::of_term(term)?)))
            .filter(|(_, group)| {
                group
                    .edges()
                    .iter()
                    .all(|edge| matches!(edge.member, Referent::Here(_)))
            })
            .collect();
        let mut above: BTreeMap<TodoId, BTreeSet<TodoId>> = BTreeMap::new();
        for (id, group) in &groups {
            for edge in group.edges() {
                above
                    .entry(edge.member.todo().clone())
                    .or_default()
                    .insert(id.clone());
            }
        }
        let roots: Vec<TodoId> = groups
            .keys()
            .filter(|id| !above.contains_key(id))
            .cloned()
            .collect();
        let root = match roots.as_slice() {
            [] => Root::Missing,
            [one] => Root::One(one.clone()),
            _ => Root::Several(roots),
        };
        Groups {
            groups,
            above,
            root,
        }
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

    /// The ids of the groups, in id order.
    pub fn ids(&self) -> impl Iterator<Item = &TodoId> {
        self.groups.keys()
    }

    /// The groups that name the todo `id` as a member, in id order. These are
    /// the groups directly above it, not every ancestor. A todo that no group
    /// names has none.
    pub fn groups_of(&self, id: &TodoId) -> impl Iterator<Item = &TodoId> {
        self.above.get(id).into_iter().flatten()
    }
}
