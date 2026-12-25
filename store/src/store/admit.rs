//! The admission of a posted unit (SPEC §3, "A group"): one object, or a
//! group of objects that the store takes whole or not at all.

use std::collections::BTreeMap;

use super::decision::{Decision, Placement};
use super::memory::{Printed, Verified};
use super::EventStore;
use prodrome_dag::dag::{Finding, Group, Unread};
use prodrome_dag::policy::Policy;
use prodrome_data::event::{Envelope, Hash};
use prodrome_data::husk::Sender;
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::Schema;

/// What a writer posts as one unit: the name of one object, or a group of
/// objects that the writer made as one act.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unit {
    One(Hash),
    Group(Group),
}

impl Unit {
    /// The names of the unit's objects, in name order.
    #[must_use]
    pub fn members(&self) -> Vec<&Hash> {
        match self {
            Unit::One(name) => vec![name],
            Unit::Group(group) => group.members().iter().collect(),
        }
    }
}

/// The answer to a unit: taken whole, or refused whole.
#[derive(Debug, Clone, PartialEq)]
pub enum Admission {
    /// Every object of the unit is in the store's history. The names are
    /// those of the unit's objects that the history did not hold before,
    /// in name order.
    Taken(Vec<Hash>),
    /// No object of the unit was placed, and the store is as it was.
    Refused(Refused),
}

/// A unit that the store refused, and why.
#[derive(Debug, Clone, PartialEq)]
pub struct Refused {
    pub unit: Unit,
    pub why: Why,
}

/// Why a store refused a unit. Each reason names the object that refused
/// it.
#[derive(Debug, Clone, PartialEq)]
pub enum Why {
    /// The post holds no print for this object of the unit.
    Missing(Hash),
    /// The print of this object of the unit is no object at the store's
    /// schema. This is also the answer to an event that the schema's own rule
    /// refuses (`Body::admits`), and `why` then holds the text of the refusal.
    Unread { object: Hash, why: Unread },
    /// The store holds one history, because its handle names no genesis
    /// ([`EventStore::in_genesis`]), and this unit would begin a second one
    /// at the genesis `arriving`. `held` is the genesis of the other one,
    /// which the store holds, or which arrives in the same unit.
    SecondHistory { held: Hash, arriving: Hash },
    /// An object of the unit rests on a name that neither the history nor
    /// the unit holds, or the unit's objects make a cycle
    /// ([`prodrome_dag::dag::Dag::would_find`]'s refusal). The error names
    /// the object.
    Unordered(ProdromeError),
    /// The check of arriving objects found these of the unit's objects:
    /// `finding`, and `more` after it. [`Finding::object`] names the object
    /// of each.
    Found {
        finding: Box<Finding>,
        more: Vec<Finding>,
    },
}

impl<E: Schema, Pol: Policy<E>> EventStore<E, Pol> {
    /// Admit `unit`, whose prints are in `prints`, under the store's lock
    /// ([`Decision::admit`]).
    ///
    /// # Errors
    ///
    /// The decision not taken, or a file not written: see
    /// [`Decision::admit`].
    pub fn admit(
        &self,
        prints: &BTreeMap<Hash, String>,
        unit: Unit,
        sender: Sender,
    ) -> Result<Admission, ProdromeError> {
        self.decision()?.admit(prints, unit, sender)
    }
}

impl<E: Schema, Pol: Policy<E>> Decision<'_, E, Pol> {
    /// Judge `unit` as one, and take all of it or none (SPEC §3, "A group",
    /// law 134). `prints` maps a name to its print; `sender` is the party
    /// that sent them ([`Sender`]).
    ///
    /// An object of the unit that the history holds is passed over. Every
    /// other object must have a print in `prints` that reads at the store's
    /// schema, and must rest only on the history and on the unit's other
    /// objects. The check of arriving objects ([`Dag::would_find`]) then
    /// judges these objects together, at the store's policy at its history,
    /// as `verify` asks it. Any refusal or finding refuses the whole unit,
    /// and nothing is written. Otherwise the objects are placed: where two
    /// or more are new, the record of their group first, durably, and then
    /// the objects. A unit of one object is judged and placed as one
    /// object.
    ///
    /// [`Dag::would_find`]: prodrome_dag::dag::Dag::would_find
    ///
    /// # Errors
    ///
    /// The record of the group or an object not written. The record stays,
    /// and holds back the objects of the group that were placed, until a
    /// later admission of the same group places the rest.
    pub fn admit(
        &mut self,
        prints: &BTreeMap<Hash, String>,
        unit: Unit,
        sender: Sender,
    ) -> Result<Admission, ProdromeError> {
        let taken = match self.read(prints, &unit, sender) {
            Ok(taken) => taken,
            Err(why) => return Ok(Admission::Refused(Refused { unit, why })),
        };
        if let Err(second) = self.store.histories.admits(self.memory.dag(), &taken) {
            let why = Why::SecondHistory {
                held: second.held,
                arriving: second.arriving,
            };
            return Ok(Admission::Refused(Refused { unit, why }));
        }
        let arriving: BTreeMap<Hash, Envelope<E>> = taken
            .iter()
            .map(|(verified, _)| (*verified.name(), verified.object().clone()))
            .collect();
        let dag = self.memory.dag();
        let policy = self.store.policy.at(dag);
        let found = dag.would_find(&arriving, policy.as_ref().unwrap_or(&self.store.policy));
        let why = match found.map(Vec::into_iter) {
            Err(why) => Some(Why::Unordered(why)),
            Ok(mut findings) => findings.next().map(|finding| Why::Found {
                finding: Box::new(finding),
                more: findings.collect(),
            }),
        };
        if let Some(why) = why {
            return Ok(Admission::Refused(Refused { unit, why }));
        }
        let names: Vec<Hash> = arriving.into_keys().collect();
        let placement = match Group::new(names.iter().cloned().collect()) {
            Ok(group) => Placement::Grouped(group, taken),
            Err(_) => Placement::Loose(taken),
        };
        self.place_unit(placement)?;
        Ok(Admission::Taken(names))
    }

    /// Each object of `unit` that the history does not hold, read from
    /// its print in `prints`, in name order.
    fn read(
        &self,
        prints: &BTreeMap<Hash, String>,
        unit: &Unit,
        sender: Sender,
    ) -> Result<Vec<Printed<E>>, Why> {
        unit.members()
            .into_iter()
            .filter(|name| !self.memory.holds(name))
            .map(|name| {
                let print = prints.get(name).ok_or(Why::Missing(*name))?;
                let bytes = print.as_bytes();
                Verified::read(&self.store.schema, name, bytes, sender)
                    .map(|verified| (verified, bytes.to_vec()))
                    .map_err(|why| Why::Unread { object: *name, why })
            })
            .collect()
    }
}
