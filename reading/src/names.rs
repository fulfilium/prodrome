//! The names of the bodies of each prodrome (SPEC §6, "The registers of a
//! name"): what the register of each name reads under a policy, over every
//! write that a replica holds.
//!
//! A REGISTER is the part of an entity's state that one kind of write
//! changes. The entity of a `Defined` is its name, and its one register
//! holds the `Defined` events that no later write to the name replaces.
//! The names of a body are the names whose register reads it. A call holds
//! the hash of its body and never a name (SPEC §7.5), so the names change
//! what a reader prints for a call and never what the call reads.
//!
//! The names are read at no instant: every `Defined` that the replica
//! holds counts, whatever its `at`. So the name that a reader prints beside
//! a call is the name that a write with `--call NAME` would resolve to the
//! same hash now.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::policy::Policy;
use prodrome_dag::registers::{fold, Node, Stamp};
use prodrome_data::event::{Actor, Hash, Name};
use prodrome_data::fold::sole::Only;
use prodrome_data::policy::Everything;
use prodrome_data::schema::both::{Both, Listed};
use prodrome_data::schema::Schema;
use prodrome_fpl::fpl::{Instant, Prodrome};
use prodrome_term::definitions::Definitions;

use crate::fold::{self as folds, Product};

/// The names of the bodies of each prodrome of a replica, read under one
/// policy. A prodrome that the map does not hold names no body.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Names(BTreeMap<Prodrome, Named>);

/// The names of the bodies of one prodrome: each name, with what its
/// register reads.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Named(BTreeMap<Name, Register>);

/// What the register of one name reads, and the bodies that it held before.
#[derive(Debug, Clone, PartialEq)]
struct Register {
    reads: Reads,
    /// Each body that the confirmed register held at an earlier instant and
    /// does not hold now, with the instant of the first write after which it
    /// no longer held the body.
    was: BTreeMap<Hash, Instant>,
}

/// What the register of a name reads under a policy.
#[derive(Debug, Clone, PartialEq)]
pub enum Reads {
    /// The name gives one body: the one that a call by this name calls.
    One(Hash),
    /// Two or more writers gave the name a body without seeing each other's
    /// write: a conflict, with the hash of each body, sorted.
    Conflict(Vec<Hash>),
    /// The policy binds no `Defined` of the name. Each writer whom it does
    /// not trust claims a body for the name: the hash of each body of the
    /// claimed reading, with its writer, sorted.
    Claimed(Vec<(Hash, Actor)>),
}

/// The names of one body in one prodrome.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Naming<'n> {
    /// The names whose register reads this body and no other, sorted.
    pub names: Vec<&'n Name>,
    /// The names whose register reads this body among others, a conflict,
    /// with the hash of each body that the register reads.
    pub conflicts: Vec<(&'n Name, &'n [Hash])>,
    /// The names that a writer whom the policy does not trust claims for
    /// this body, where the policy binds no `Defined` of the name, with the
    /// writer.
    pub claims: Vec<(&'n Name, &'n Actor)>,
    /// The name that held this body last, where no name holds it now, with
    /// the instant from which it no longer held it.
    pub was: Option<(&'n Name, Instant)>,
}

/// The word that a reader prints for a call of one body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Head<'n> {
    /// The first name whose register reads the body alone.
    Name(&'n Name),
    /// No name reads the body alone, and this name reads it in a conflict.
    /// A reader prints it with `?` after it.
    InConflict(&'n Name),
    /// No name reads the body. A reader prints `#` and the first 8
    /// characters of the hash.
    Unnamed,
}

static NONE: Named = Named(BTreeMap::new());

impl Names {
    /// The names of the bodies of each prodrome of `nodes`, which come
    /// parents first: the register of each name of the definitions side,
    /// read under `policy` over every write, and under [`Everything`] for
    /// the claims.
    #[must_use]
    pub fn read<A>(nodes: &[Node<Both<A, Definitions>>], policy: &impl Policy<Definitions>) -> Names
    where
        A: Schema<Vocabulary: Listed>,
    {
        let defined = fold(&Node::right(nodes.to_vec()));
        Names(
            defined
                .prodromes()
                .iter()
                .map(|(genesis, prodrome)| {
                    let named = prodrome
                        .iter()
                        .map(|(name, stream)| (name.clone(), Register::read(stream, policy)))
                        .collect();
                    (folds::prodrome_of(genesis.as_ref()), Named(named))
                })
                .collect(),
        )
    }

    /// The names of the bodies of `prodrome`: none where it holds no
    /// `Defined`.
    #[must_use]
    pub fn of(&self, prodrome: &Prodrome) -> &Named {
        self.0.get(prodrome).unwrap_or(&NONE)
    }

    /// Each prodrome that holds a `Defined`, with its names.
    pub fn iter(&self) -> impl Iterator<Item = (&Prodrome, &Named)> {
        self.0.iter()
    }
}

impl Named {
    /// The names of no body.
    #[must_use]
    pub fn none() -> &'static Named {
        &NONE
    }

    /// What the register of `name` reads, or `None` where no `Defined` of
    /// the prodrome has the name.
    #[must_use]
    pub fn reads(&self, name: &Name) -> Option<&Reads> {
        self.0.get(name).map(|register| &register.reads)
    }

    /// Each name with what its register reads, by name.
    pub fn iter(&self) -> impl Iterator<Item = (&Name, &Reads)> {
        self.0
            .iter()
            .map(|(name, register)| (name, &register.reads))
    }

    /// The names of the body whose hash is `hash`.
    #[must_use]
    pub fn naming(&self, hash: &Hash) -> Naming<'_> {
        let mut naming = Naming::default();
        for (name, register) in &self.0 {
            match &register.reads {
                Reads::One(one) if one == hash => naming.names.push(name),
                Reads::Conflict(hashes) if hashes.contains(hash) => {
                    naming.conflicts.push((name, hashes));
                }
                Reads::Claimed(claims) => {
                    if let Some((_, actor)) = claims.iter().find(|(claimed, _)| claimed == hash) {
                        naming.claims.push((name, actor));
                    }
                }
                Reads::One(_) | Reads::Conflict(_) => {}
            }
        }
        if naming.names.is_empty() && naming.conflicts.is_empty() {
            naming.was = self
                .0
                .iter()
                .filter_map(|(name, register)| register.was.get(hash).map(|until| (name, *until)))
                .max_by_key(|(name, until)| (*until, std::cmp::Reverse(*name)));
        }
        naming
    }

    /// The first name whose register reads the body `hash` and no other
    /// body: the name that a call by name resolves to `hash`.
    #[must_use]
    pub fn reads_alone(&self, hash: &Hash) -> Option<&Name> {
        match self.head(hash) {
            Head::Name(name) => Some(name),
            Head::InConflict(_) | Head::Unnamed => None,
        }
    }

    /// The word for a call of the body whose hash is `hash`.
    #[must_use]
    pub fn head(&self, hash: &Hash) -> Head<'_> {
        let naming = self.naming(hash);
        match (naming.names.first(), naming.conflicts.first()) {
            (Some(name), _) => Head::Name(name),
            (None, Some((name, _))) => Head::InConflict(name),
            (None, None) => Head::Unnamed,
        }
    }
}

impl Register {
    fn read(stream: &[Stamp<Definitions>], policy: &impl Policy<Definitions>) -> Register {
        let confirmed = hashes(&folds::read(stream, None, policy).reading(Only));
        let reads = match confirmed.as_slice() {
            [] => Reads::Claimed(
                folds::read(stream, None, &Everything)
                    .reading(Only)
                    .into_iter()
                    .map(|stamp| (hash_of(stamp).clone(), stamp.event.actor().clone()))
                    .collect::<BTreeSet<_>>()
                    .into_iter()
                    .collect(),
            ),
            [one] => Reads::One(one.clone()),
            [..] => Reads::Conflict(confirmed.clone()),
        };
        // The bodies that the confirmed register held at each instant at
        // which a write is dated, in time order.
        let mut was = BTreeMap::new();
        let mut before: Vec<Hash> = Vec::new();
        for (instant, registers) in folds::readings(stream, None, policy).into_parts().1 {
            let now = hashes(&registers.reading(Only));
            for gone in before.iter().filter(|hash| !now.contains(hash)) {
                was.insert(gone.clone(), instant);
            }
            for back in &now {
                was.remove(back);
            }
            before = now;
        }
        Register { reads, was }
    }
}

/// The hash of the body of each stamp, sorted, each once.
fn hashes(stamps: &[&Stamp<Definitions>]) -> Vec<Hash> {
    stamps
        .iter()
        .map(|stamp| hash_of(stamp).clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn hash_of(stamp: &Stamp<Definitions>) -> &Hash {
    stamp.event.body().body().hash()
}
