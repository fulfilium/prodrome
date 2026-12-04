//! An index of what rests on what, which keeps the frontier of each entity
//! as objects are held and dropped.

use std::collections::{BTreeMap, BTreeSet};

use super::frontier::Frontier;
use prodrome_data::event::Hash;

/// The objects held, each with its entity and the names that it rests on,
/// and the frontier of each entity ([`Frontier`]).
///
/// An entity is a label that the caller gives each object, for example the
/// prodrome that the object is in. An object rests on a name that may be
/// held under another entity. The frontier of an entity `e` is, with `H` the
/// names held under any entity:
///
/// - `Lacks` of the names not in `H` that a held object of `e` rests on,
///   where there is any;
/// - otherwise `Heads` of the held objects of `e` that no object of `H`
///   rests on.
///
/// The index keeps this by the objects that move. [`Rests::hold`] and
/// [`Rests::forget`] each cost one step for each name that the object rests
/// on and for each held object that rests on the object, each step a search
/// in a map. Neither reads any other object of the entity. A frontier read
/// costs its size. The result does not depend on the order of the holds
/// and forgets, only on the objects held (law 139).
///
/// The index keeps, for each held object, the names that it rests on, and
/// for each name the objects that rest on it: about two sets of names for
/// each object, beside the objects themselves.
#[derive(Debug, Clone)]
pub struct Rests<K> {
    held: BTreeMap<Hash, Held<K>>,
    /// For each name, held or not, the held objects that rest on it. A name
    /// with no such object has no entry.
    resting: BTreeMap<Hash, BTreeSet<Hash>>,
    /// The part of each entity's frontier that the index keeps. An entity
    /// whose two parts are empty has no entry.
    entities: BTreeMap<K, Standing>,
}

#[derive(Debug, Clone)]
struct Held<K> {
    entity: K,
    rests_on: BTreeSet<Hash>,
}

/// What an entity keeps. Both parts stay up to date at each change, so a
/// frontier that goes from `Lacks` to `Heads`, and back, costs the objects
/// that moved.
#[derive(Debug, Clone, Default)]
struct Standing {
    /// The held objects of the entity that nothing held rests on.
    heads: BTreeSet<Hash>,
    /// Each name not held that a held object of the entity rests on, with
    /// the number of those objects.
    lacks: BTreeMap<Hash, usize>,
}

impl<K> Default for Rests<K> {
    fn default() -> Self {
        Rests {
            held: BTreeMap::new(),
            resting: BTreeMap::new(),
            entities: BTreeMap::new(),
        }
    }
}

impl<K: Ord + Clone> Rests<K> {
    /// An index that holds nothing.
    #[must_use]
    pub fn new() -> Rests<K> {
        Rests::default()
    }

    /// Holds the object `name` of `entity`, which rests on the names
    /// `rests_on`. An object that is held is held once: holding a name that
    /// is held changes nothing.
    pub fn hold(&mut self, entity: K, name: Hash, rests_on: impl IntoIterator<Item = Hash>) {
        if self.held.contains_key(&name) {
            return;
        }
        // The objects that rested on the name no longer lack it.
        for child in self.resting.get(&name).into_iter().flatten() {
            if let Some(held) = self.held.get(child) {
                if let Some(standing) = self.entities.get_mut(&held.entity) {
                    standing.lacks.remove(&name);
                }
                tidy(&mut self.entities, &held.entity);
            }
        }
        let rests_on: BTreeSet<Hash> = rests_on.into_iter().collect();
        self.held.insert(
            name.clone(),
            Held {
                entity: entity.clone(),
                rests_on: rests_on.clone(),
            },
        );
        for parent in &rests_on {
            self.resting
                .entry(parent.clone())
                .or_default()
                .insert(name.clone());
            match self.held.get(parent) {
                Some(under) => {
                    if let Some(standing) = self.entities.get_mut(&under.entity) {
                        standing.heads.remove(parent);
                    }
                    tidy(&mut self.entities, &under.entity);
                }
                None => {
                    *self
                        .entities
                        .entry(entity.clone())
                        .or_default()
                        .lacks
                        .entry(parent.clone())
                        .or_default() += 1;
                }
            }
        }
        if !self.resting.contains_key(&name) {
            self.entities.entry(entity).or_default().heads.insert(name);
        }
    }

    /// Forgets the object `name`: the index holds it no longer. A name that
    /// is not held changes nothing. An object that rested on it stays held,
    /// and lacks it.
    pub fn forget(&mut self, name: &Hash) {
        let Some(Held { entity, rests_on }) = self.held.remove(name) else {
            return;
        };
        if let Some(standing) = self.entities.get_mut(&entity) {
            standing.heads.remove(name);
        }
        for parent in &rests_on {
            let childless = self.resting.get_mut(parent).is_some_and(|children| {
                children.remove(name);
                children.is_empty()
            });
            if childless {
                self.resting.remove(parent);
            }
            match self.held.get(parent) {
                Some(under) if childless => {
                    self.entities
                        .entry(under.entity.clone())
                        .or_default()
                        .heads
                        .insert(parent.clone());
                }
                Some(_) => {}
                None => {
                    if let Some(standing) = self.entities.get_mut(&entity) {
                        if let Some(count) = standing.lacks.get_mut(parent) {
                            *count -= 1;
                            if *count == 0 {
                                standing.lacks.remove(parent);
                            }
                        }
                    }
                }
            }
        }
        tidy(&mut self.entities, &entity);
        // The objects that rest on the name lack it now.
        for child in self.resting.get(name).into_iter().flatten() {
            if let Some(held) = self.held.get(child) {
                *self
                    .entities
                    .entry(held.entity.clone())
                    .or_default()
                    .lacks
                    .entry(name.clone())
                    .or_default() += 1;
            }
        }
    }

    /// The frontier of `entity`.
    #[must_use]
    pub fn frontier(&self, entity: &K) -> Frontier {
        match self.entities.get(entity) {
            None => Frontier::Heads(BTreeSet::new()),
            Some(standing) if standing.lacks.is_empty() => Frontier::Heads(standing.heads.clone()),
            Some(standing) => Frontier::Lacks(standing.lacks.keys().cloned().collect()),
        }
    }

    /// The held objects, of every entity, that no held object rests on.
    #[must_use]
    pub fn tips(&self) -> BTreeSet<Hash> {
        self.entities
            .values()
            .flat_map(|standing| standing.heads.iter().cloned())
            .collect()
    }

    /// Is `name` a name that a held object rests on, and that no object
    /// held is?
    #[must_use]
    pub fn awaited(&self, name: &Hash) -> bool {
        !self.held.contains_key(name) && self.resting.contains_key(name)
    }

    /// The held objects that rest on a name of `names`, directly or through
    /// other held objects. A name of `names` is in the answer only where it
    /// is held and rests on a name of `names`, or on an object of the answer.
    #[must_use]
    pub fn above<'a>(&self, names: impl IntoIterator<Item = &'a Hash>) -> BTreeSet<Hash> {
        let mut found = BTreeSet::new();
        let mut pending: Vec<&Hash> = names.into_iter().collect();
        while let Some(name) = pending.pop() {
            for child in self.resting.get(name).into_iter().flatten() {
                if found.insert(child.clone()) {
                    pending.push(child);
                }
            }
        }
        found
    }
}

/// Removes the entry of `entity` where it keeps nothing, so that an entity
/// that nothing held reaches costs nothing.
fn tidy<K: Ord>(entities: &mut BTreeMap<K, Standing>, entity: &K) {
    if entities
        .get(entity)
        .is_some_and(|standing| standing.heads.is_empty() && standing.lacks.is_empty())
    {
        entities.remove(entity);
    }
}
