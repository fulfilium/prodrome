//! The positions of a history's linear order, and of objects placed after
//! it: the integers that the deps rule and the check of arriving objects
//! walk.

use std::collections::BTreeMap;

use super::facts::missing;
use super::index::Index;
use prodrome_data::bitset::BitSet;
use prodrome_data::event::Hash;
use prodrome_data::literal::ProdromeError;

/// The positions of the linear order of a history ([`Index`]), and of
/// objects that rest on the history and that are placed after the whole
/// order.
///
/// Each object lies after its parents. The order of the history keeps this
/// rule, and [`Places::then`] places an object only after each of its
/// parents has a position. So a walk down from a position meets only
/// smaller positions, and the walks below can take the greatest position
/// first.
#[derive(Debug, Clone)]
pub(crate) struct Places<'d> {
    order: &'d [Hash],
    index: &'d Index,
    /// The names placed after the order, in the order of their positions.
    after: Vec<&'d Hash>,
    /// The position of each name of `after`.
    by_name: BTreeMap<&'d Hash, usize>,
    /// The parents of each name of `after`, as positions.
    parents: Vec<Vec<usize>>,
}

impl<'d> Places<'d> {
    /// The positions of `order`, which `index` indexes, with nothing placed
    /// after it.
    pub(crate) fn of(order: &'d [Hash], index: &'d Index) -> Places<'d> {
        Places {
            order,
            index,
            after: Vec::new(),
            by_name: BTreeMap::new(),
            parents: Vec::new(),
        }
    }

    /// Place `name`, which rests on `parents`, after every position.
    ///
    /// # Errors
    ///
    /// A parent that has no position, named in the refusal of the order.
    pub(crate) fn then<'p>(
        &mut self,
        name: &'d Hash,
        parents: impl IntoIterator<Item = &'p Hash>,
    ) -> Result<(), ProdromeError> {
        let parents = parents
            .into_iter()
            .map(|parent| self.position(parent).ok_or_else(|| missing(parent, name)))
            .collect::<Result<_, _>>()?;
        self.by_name
            .insert(name, self.order.len() + self.after.len());
        self.after.push(name);
        self.parents.push(parents);
        Ok(())
    }

    /// The position of `name`, or `None` when no position holds it.
    pub(crate) fn position(&self, name: &Hash) -> Option<usize> {
        self.index
            .position(self.order, name)
            .or_else(|| self.by_name.get(name).copied())
    }

    /// The name at the position `at`, which is a position of these places.
    pub(crate) fn name(&self, at: usize) -> &'d Hash {
        match at.checked_sub(self.order.len()) {
            None => &self.order[at],
            Some(after) => self.after[after],
        }
    }

    /// The parents of the object at `at`, as positions.
    fn parents(&self, at: usize) -> &[usize] {
        match at.checked_sub(self.order.len()) {
            None => self.index.parents(at),
            Some(after) => &self.parents[after],
        }
    }

    /// The positions that `seeds` rest on, `seeds` included, from the
    /// greatest down. The walk visits each position of the result once.
    pub(crate) fn down(&self, seeds: impl IntoIterator<Item = usize>) -> Vec<usize> {
        let mut found = BitSet::default();
        let mut reached = Vec::new();
        let mut pending: Vec<usize> = seeds.into_iter().collect();
        while let Some(at) = pending.pop() {
            if !found.contains(at) {
                found.insert(at);
                reached.push(at);
                pending.extend(self.parents(at));
            }
        }
        reached.sort_unstable_by(|a, b| b.cmp(a));
        reached
    }

    /// Which of the positions `tops` lie beneath which. For each top, the
    /// answer is the set of indices into `tops` of the tops that rest on
    /// it, directly or through other objects.
    ///
    /// One walk goes down from every top at once. It carries a label for
    /// each position that it reaches: the set of tops above that position.
    /// It takes the greatest position first. Each object lies after its
    /// parents, so every object above a position is taken before it, and a
    /// label is complete when the walk takes it. The walk takes each
    /// position once. It does not go below the least top, because no top
    /// lies there. So the walk reaches only the positions between the least
    /// top and the others, and from one top it reaches none.
    pub(crate) fn beneath(&self, tops: &[usize]) -> Vec<BitSet> {
        let mut found = vec![BitSet::default(); tops.len()];
        let Some(&floor) = tops.iter().min() else {
            return found;
        };
        let mut at_top: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        let mut labels: BTreeMap<usize, BitSet> = BTreeMap::new();
        for (top, &at) in tops.iter().enumerate() {
            at_top.entry(at).or_default().push(top);
            for &parent in self.parents(at).iter().filter(|&&parent| parent >= floor) {
                labels.entry(parent).or_default().insert(top);
            }
        }
        while let Some((at, above)) = labels.pop_last() {
            for &top in at_top.get(&at).into_iter().flatten() {
                found[top].union_with(&above);
            }
            for &parent in self.parents(at).iter().filter(|&&parent| parent >= floor) {
                labels.entry(parent).or_default().union_with(&above);
            }
        }
        found
    }
}
