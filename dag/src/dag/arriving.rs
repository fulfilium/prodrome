//! The check of objects that a DAG does not hold yet (SPEC §3, "The check
//! of arriving objects", law 131): the findings that `verify` makes of them
//! once the DAG holds them, without a second DAG.

use std::collections::BTreeMap;

use super::facts::cycle;
use super::known::Known;
use super::places::Places;
use super::{backdated, below, Dag, Finding};
use crate::policy::Policy;
use crate::registers::{fold, Node};
use prodrome_data::event::{rests_on, Envelope, Hash};
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_data::schema::Schema;
use prodrome_data::topo;

impl<E: Schema> Dag<E> {
    /// The findings that [`Dag::verify`] makes of the objects of
    /// `arriving` once this DAG holds them, of the kinds that one object and
    /// the objects that it rests on decide (law 131). An object of
    /// `arriving` that the history holds is passed over. A program that
    /// admits objects from another program calls this before it stores
    /// them, and refuses an object that the check finds.
    ///
    /// The check reports the kinds `stranger`, `crossing`, `foreign`,
    /// `redundant`, `forged`, `dated`, `below` and `unmet`, each of an
    /// arriving object. It reports no `broken` and no `incomplete`: it
    /// refuses an object that rests on a name that neither the history nor
    /// `arriving` holds, so every parent and everything that a snapshot
    /// attests is held. It reports no `unsigned`, because that kind depends
    /// on objects that no arriving object rests on: a signature rests on
    /// the object that it signs, and a key of the actor can lie anywhere in
    /// the prodrome. It reports no kind of a file of a store. A finding
    /// about an object that the history holds is not reported, even where
    /// an arriving object changes it.
    ///
    /// The findings come object by object, in name order, and then the
    /// writes that fall below what they rest on.
    ///
    /// The check reads the linear order of the history and its index, which
    /// the DAG keeps (law 59), and places each arriving object after the
    /// whole order. For each arriving object, the deps rule walks only the
    /// positions between its least dep and its other deps, and the other
    /// rules look up each parent and each reference once. Two rules walk
    /// down from the object: `dated`, for an event that the policy does not
    /// confirm, and `below`, for a write to an inflationary register. Each
    /// such walk reaches what the object rests on, which for a change is
    /// the writes to its entity beneath it and its genesis.
    ///
    /// # Errors
    ///
    /// The refusal of [`Dag::linearise`]: the history lacks a parent, or
    /// its objects make a cycle; call this on [`Dag::interior`]. The
    /// refusal of a cycle among the arriving objects, which only names
    /// that are not the hashes of the objects make. An arriving object that
    /// rests on a name that neither the history nor `arriving` holds.
    pub fn would_find(
        &self,
        arriving: &BTreeMap<Hash, Envelope<E>>,
        policy: &impl Policy<E>,
    ) -> Result<Vec<Finding>, ProdromeError> {
        let (order, index) = self.history.indexed()?;
        let new: Vec<(&Hash, &Envelope<E>)> = arriving
            .iter()
            .filter(|(name, _)| !self.objects().contains_key(*name))
            .collect();
        let known = Known::new(self.objects(), &new);
        // Each arriving object by its rank in `new`, which is its rank by
        // name, with the arriving objects that it rests on.
        let ranks: Vec<usize> = (0..new.len()).collect();
        let among: BTreeMap<&usize, Vec<&usize>> = new
            .iter()
            .zip(&ranks)
            .map(|((_, object), rank)| {
                let parents = rests_on(object)
                    .into_iter()
                    .filter_map(|parent| rank_of(&new, parent))
                    .map(|parent| &ranks[parent])
                    .collect();
                (rank, parents)
            })
            .collect();
        let mut places = Places::of(order, index);
        for &rank in topo::linear(&among).map_err(|&stuck| cycle(new[stuck].0))? {
            let (name, object) = new[rank];
            places.then(name, rests_on(object))?;
        }
        let mut findings = Vec::new();
        for &(name, object) in &new {
            findings.extend(known.genesis_findings(name, object));
            if let Envelope::Change(change) = object {
                findings.extend(known.deps_findings(name, change, Ok(&places)));
            }
            findings.extend(Known::forged(name, object));
            if let Some(event) = object.event().filter(|event| !policy.confirms(name, event)) {
                findings.extend(
                    behind(&known, &places, object)
                        .and_then(|behind| backdated(name, event, behind, policy)),
                );
            }
            findings.extend(known.unmet_findings(name, object));
        }
        if below::climbs(&known, new.iter().copied()) {
            let writes = new
                .iter()
                .filter(|(_, object)| object.event().is_some())
                .filter_map(|(name, _)| places.position(name));
            let nodes: Vec<Node<E>> = places
                .down(writes)
                .into_iter()
                .rev()
                .filter_map(|at| known.node(places.name(at)))
                .collect();
            findings.extend(
                below::findings(&fold(&nodes))
                    .into_iter()
                    .filter(|finding| {
                        finding
                            .object()
                            .is_some_and(|write| rank_of(&new, write).is_some())
                    }),
            );
        }
        Ok(findings)
    }
}

/// The rank of `name` among `new`, which is in name order.
fn rank_of<E>(new: &[(&Hash, &Envelope<E>)], name: &Hash) -> Option<usize> {
    new.binary_search_by(|(held, _)| (*held).cmp(name)).ok()
}

/// The latest stamp of an event that `object` rests on, directly or
/// through other objects, or `None` where it rests on no event.
fn behind<E: Schema>(
    known: &Known<'_, E>,
    places: &Places<'_>,
    object: &Envelope<E>,
) -> Option<Datetime> {
    let parents = rests_on(object)
        .into_iter()
        .filter_map(|parent| places.position(parent));
    places
        .down(parents)
        .into_iter()
        .filter_map(|at| known.get(places.name(at)))
        .filter_map(|(_, object)| object.event().map(Schema::at))
        .max()
}
