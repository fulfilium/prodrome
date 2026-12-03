//! The objects that a check reads, and the rules of `verify` that read one
//! object and the objects that it rests on (SPEC §3, "`verify`").

use std::collections::{BTreeMap, BTreeSet};

use super::places::Places;
use super::{Finding, Unmet};
use crate::registers::{Genesis, Node};
use prodrome_data::change::Change;
use prodrome_data::event::{parents_of, Envelope, Hash};
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::reference::Reference;
use prodrome_data::schema::Schema;

/// The objects that a check reads: the objects of a DAG's history, and
/// objects that arrive, which the history does not hold.
///
/// [`super::Dag::verify`] reads a history with no object arriving. The
/// check of arriving objects ([`super::Dag::would_find`]) reads the history
/// with the arriving objects added, and copies no object of either.
pub(super) struct Known<'a, E> {
    history: &'a BTreeMap<Hash, Envelope<E>>,
    /// The arriving objects, in name order.
    arriving: &'a [(&'a Hash, &'a Envelope<E>)],
}

impl<'a, E> Known<'a, E> {
    /// The objects of `history`, and the objects of `arriving`, which must
    /// be in name order, and of which `history` holds none.
    pub(super) fn new(
        history: &'a BTreeMap<Hash, Envelope<E>>,
        arriving: &'a [(&'a Hash, &'a Envelope<E>)],
    ) -> Known<'a, E> {
        Known { history, arriving }
    }

    /// The object `name`, under the name as it is held.
    pub(super) fn get(&self, name: &Hash) -> Option<(&'a Hash, &'a Envelope<E>)> {
        self.history.get_key_value(name).or_else(|| {
            self.arriving
                .binary_search_by(|(held, _)| (*held).cmp(name))
                .ok()
                .map(|at| self.arriving[at])
        })
    }

    /// `seeds` and everything they rest on. A name that no object is, is in
    /// the result, and the walk stops there.
    pub(super) fn closure(&self, seeds: impl IntoIterator<Item = Hash>) -> BTreeSet<Hash> {
        let mut found = BTreeSet::new();
        let mut pending: Vec<Hash> = seeds.into_iter().collect();
        while let Some(name) = pending.pop() {
            if let Some((_, object)) = self.get(&name).filter(|_| !found.contains(&name)) {
                pending.extend(parents_of(object));
            }
            found.insert(name);
        }
        found
    }

    /// Is `name` a legacy root, a `Sealed` with no `prev`?
    pub(super) fn is_root(&self, name: &Hash) -> bool {
        matches!(
            self.get(name),
            Some((_, Envelope::Sealed { prev: None, .. }))
        )
    }

    /// The registers' key for the prodrome that `genesis` starts: `None` for
    /// a legacy root.
    pub(super) fn key(&self, genesis: &Hash) -> Genesis {
        (!self.is_root(genesis)).then(|| genesis.clone())
    }

    /// The prodrome `object` is in: a signature's is what it signs'.
    pub(super) fn prodrome(&self, name: &Hash, object: &Envelope<E>) -> Genesis {
        match object {
            Envelope::Sealed { .. } | Envelope::Woven { .. } => None,
            Envelope::Genesis(_) => self.key(name),
            Envelope::Signed(signed) => self
                .get(&signed.object)
                .and_then(|(name, object)| self.prodrome(name, object)),
            other => other.genesis().and_then(|genesis| self.key(genesis)),
        }
    }

    /// §3: a `Signed` whose signature does not verify.
    pub(super) fn forged(name: &Hash, object: &Envelope<E>) -> Option<Finding> {
        matches!(object, Envelope::Signed(signed) if !signed.verifies()).then(|| Finding::Forged {
            signed: name.clone(),
        })
    }
}

impl<E: Clone> Known<'_, E> {
    /// One object as the registers read it, in the prodromes of these
    /// objects.
    pub(super) fn node(&self, name: &Hash) -> Option<Node<E>> {
        let (name, object) = self.get(name)?;
        Some(Node::placed(
            name.clone(),
            object,
            self.prodrome(name, object),
        ))
    }
}

impl<E: Schema> Known<'_, E> {
    /// §3: an object names a genesis that is held, and rests on nothing of
    /// another. The edge to a stranger is that finding alone.
    pub(super) fn genesis_findings(&self, name: &Hash, object: &Envelope<E>) -> Vec<Finding> {
        let stranger = object.genesis().filter(|genesis| {
            !self.is_root(genesis) && !matches!(self.get(genesis), Some((_, Envelope::Genesis(_))))
        });
        let prodrome = self.prodrome(name, object);
        let crossings = parents_of(object).into_iter().filter(|parent| {
            Some(parent) != stranger
                && self
                    .get(parent)
                    .is_some_and(|(parent, held)| self.prodrome(parent, held) != prodrome)
        });
        stranger
            .map(|genesis| Finding::Stranger {
                object: name.clone(),
                genesis: genesis.clone(),
            })
            .into_iter()
            .chain(crossings.map(|parent| Finding::Crossing {
                object: name.clone(),
                parent,
            }))
            .collect()
    }

    /// §3: each dep is a write to the change's entity, and no dep rests on
    /// another. `places` are the positions of the objects, or the refusal
    /// of their order.
    pub(super) fn deps_findings(
        &self,
        name: &Hash,
        change: &Change<E>,
        places: Result<&Places<'_>, &ProdromeError>,
    ) -> Vec<Finding> {
        let above = self.deps_above(&change.deps, places);
        let mut findings = Vec::new();
        for dep in &change.deps {
            let held = self.get(dep);
            if held
                .is_some_and(|(_, held)| held.event().map(Schema::key) != Some(change.event.key()))
            {
                findings.push(Finding::Foreign {
                    change: name.clone(),
                    dep: dep.clone(),
                });
            }
            for &other in above.get(dep).into_iter().flatten() {
                findings.push(Finding::Redundant {
                    change: name.clone(),
                    dep: dep.clone(),
                    beneath: other.clone(),
                });
            }
        }
        findings
    }

    /// For each of `deps`, the deps that it lies beneath, in the order of
    /// `deps`. A dep lies beneath `other` when it is in the closure of the
    /// parents of `other` ([`Known::closure`]).
    ///
    /// Where the objects have positions, they have no cycle, so no dep lies
    /// beneath itself, and a change with fewer than two deps has no pair to
    /// find. For more deps, one walk over the positions answers for all of
    /// them ([`Places::beneath`]), and it reaches only the objects between
    /// the least dep and the others. Where the objects have no linear
    /// order, because a parent is missing or the objects make a cycle, the
    /// closure of each dep's parents answers. In a cycle, a dep can lie
    /// beneath itself, and this answer keeps that pair.
    fn deps_above<'c>(
        &self,
        deps: &'c [Hash],
        places: Result<&Places<'_>, &ProdromeError>,
    ) -> BTreeMap<&'c Hash, Vec<&'c Hash>> {
        match (places, deps) {
            (Ok(_), [] | [_]) => BTreeMap::new(),
            (Ok(places), _) => {
                // The positions hold every parent, so each dep has one.
                let placed: Vec<(&Hash, usize)> = deps
                    .iter()
                    .filter_map(|dep| places.position(dep).map(|at| (dep, at)))
                    .collect();
                let tops: Vec<usize> = placed.iter().map(|&(_, at)| at).collect();
                placed
                    .iter()
                    .zip(places.beneath(&tops))
                    .map(|(&(dep, _), above)| {
                        (dep, above.iter().map(|top| placed[top].0).collect())
                    })
                    .collect()
            }
            (Err(_), _) => {
                let below: Vec<BTreeSet<Hash>> = deps
                    .iter()
                    .map(|other| {
                        let parents = self
                            .get(other)
                            .map(|(_, other)| parents_of(other))
                            .unwrap_or_default();
                        self.closure(parents)
                    })
                    .collect();
                deps.iter()
                    .map(|dep| {
                        let above: Vec<&Hash> = deps
                            .iter()
                            .zip(&below)
                            .filter(|(_, below)| below.contains(dep))
                            .map(|(other, _)| other)
                            .collect();
                        (dep, above)
                    })
                    .collect()
            }
        }
    }

    /// Why these objects do not meet `reference`, if they do not.
    pub(super) fn unmet(&self, reference: &Reference<'_>) -> Option<Unmet> {
        let Some((_, held)) = self.get(reference.named) else {
            return Some(Unmet::Unheld);
        };
        let to = reference.to;
        let of_to = held.event().is_some_and(|event| {
            event
                .to_value()
                .as_call()
                .is_some_and(|call| call.name == to)
        });
        (!of_to).then(|| Unmet::Mistyped { to: to.to_owned() })
    }

    /// Each reference of the event of `object` that these objects do not
    /// meet, as a finding.
    pub(super) fn unmet_findings(&self, name: &Hash, object: &Envelope<E>) -> Vec<Finding> {
        let Some(event) = object.event() else {
            return Vec::new();
        };
        event
            .references()
            .into_iter()
            .filter_map(|reference| {
                self.unmet(&reference).map(|why| Finding::Unmet {
                    object: name.clone(),
                    field: reference.field.to_owned(),
                    named: reference.named.clone(),
                    why,
                })
            })
            .collect()
    }
}
