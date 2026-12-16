//! What each old name becomes while a rewrite runs.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::dag::{Dag, Reach};
use prodrome_data::event::{rests_on, Hash};
use prodrome_data::literal::ProdromeError;

/// The old names an object names, with each left-out name replaced by the
/// names that it rested on.
enum Expanded {
    /// No name was left out.
    Whole(BTreeSet<Hash>),
    /// A left-out name was replaced, so two names can stand where one of
    /// them rests on the other.
    Spliced(BTreeSet<Hash>),
}

/// What each name of the old store becomes, for the objects that the rewrite
/// has resolved so far, which are the objects below the one it resolves now.
pub(super) struct Images<'d, E> {
    dag: &'d Dag<E>,
    /// The old history's order, to tell which of two names rests on the other.
    reach: Reach<'d>,
    /// Each name that is written again under another name.
    renamed: BTreeMap<Hash, Hash>,
    /// Each left-out name, with the nearest names that stay beneath it, by
    /// their old names.
    left: BTreeMap<Hash, Vec<Hash>>,
}

impl<'d, E> Images<'d, E> {
    /// No name changes yet.
    ///
    /// # Errors
    ///
    /// The history has a parent that no object is, or a cycle.
    pub(super) fn new(dag: &'d Dag<E>) -> Result<Images<'d, E>, ProdromeError> {
        Ok(Images {
            dag,
            reach: dag.reach()?,
            renamed: BTreeMap::new(),
            left: BTreeMap::new(),
        })
    }

    /// The name that the object held under `old` has after the rewrite, or
    /// `None` where it is left out. A name that no resolved object holds stays
    /// as it is.
    pub(super) fn one(&self, old: &Hash) -> Option<Hash> {
        if self.left.contains_key(old) {
            None
        } else {
            Some(self.renamed.get(old).copied().unwrap_or(*old))
        }
    }

    /// The names that stand for `names` after the rewrite: each name renamed,
    /// each left-out name replaced by the names beneath it, and, where a
    /// replacement happened, each name that another of them rests on dropped.
    pub(super) fn many<'n>(&self, names: impl IntoIterator<Item = &'n Hash>) -> Vec<Hash> {
        let survivors = match self.expand(names) {
            Expanded::Whole(names) => names,
            Expanded::Spliced(names) => self.nearest(names),
        };
        let renamed: BTreeSet<Hash> = survivors
            .iter()
            .map(|old| self.renamed.get(old).copied().unwrap_or(*old))
            .collect();
        renamed.into_iter().collect()
    }

    /// The nearest old names that stay beneath `names`, where each left-out
    /// name is replaced by the names beneath it. These names are the ones that
    /// an object that rests on a left-out object rests on in its place.
    pub(super) fn beneath<'n>(&self, names: impl IntoIterator<Item = &'n Hash>) -> Vec<Hash> {
        let expanded = match self.expand(names) {
            Expanded::Whole(names) | Expanded::Spliced(names) => names,
        };
        expanded.into_iter().collect()
    }

    /// Record that the object under `old` is written again under `new`.
    pub(super) fn rename(&mut self, old: Hash, new: Hash) {
        if old != new {
            self.renamed.insert(old, new);
        }
    }

    /// Record that the object under `old` is left out, and that `beneath`
    /// stand in its place.
    pub(super) fn leave(&mut self, old: Hash, beneath: Vec<Hash>) {
        self.left.insert(old, beneath);
    }

    fn expand<'n>(&self, names: impl IntoIterator<Item = &'n Hash>) -> Expanded {
        let names: Vec<&Hash> = names.into_iter().collect();
        let spliced = names.iter().any(|name| self.left.contains_key(name));
        let expanded = names
            .into_iter()
            .flat_map(|name| match self.left.get(name) {
                Some(beneath) => beneath.clone(),
                None => vec![*name],
            })
            .collect();
        if spliced {
            Expanded::Spliced(expanded)
        } else {
            Expanded::Whole(expanded)
        }
    }

    /// `names` without each name that another of them rests on.
    fn nearest(&self, names: BTreeSet<Hash>) -> BTreeSet<Hash> {
        let beneath: Vec<Reach<'d>> = names
            .iter()
            .map(|name| {
                let mut below = self.reach.clone();
                below.close(self.dag.get(name).map(rests_on).unwrap_or_default());
                below
            })
            .collect();
        names
            .iter()
            .filter(|name| !beneath.iter().any(|below| below.contains(name)))
            .copied()
            .collect()
    }
}
