//! The DAG as a value, with no files (SPEC §3). The module `store` of
//! `prodrome-core` keeps the files around a DAG.

mod arriving;
mod below;
mod canonical;
mod decode;
mod facts;
mod finding;
mod frontier;
mod group;
mod heads;
mod history;
mod index;
mod known;
mod lack;
mod places;
mod reach;
mod reference;
mod rests;

use std::collections::{BTreeMap, BTreeSet};

pub(crate) use canonical::read_canonical;
pub use decode::{decode, read_print, read_text};
pub use finding::{Absent, Excluded, Finding, Short, Unread};
pub use frontier::Frontier;
pub use group::Group;
use group::{Groups, Units};
pub use heads::Heads;
use history::History;
use known::Known;
pub use lack::Lack;
use places::Places;
pub use reach::Reach;
pub use reference::Unmet;
pub use rests::Rests;

use crate::policy::Policy;
use crate::registers::{fold, Genesis, Node};
use crate::sign::{Proof, Proved, Registrar};
use crate::spread::spread;
use prodrome_data::event::{canonical_envelope, parents_of, rests_on, Envelope, Hash};
use prodrome_data::husk::{Form, HuskObject, Sender, Stored};
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_data::schema::Schema;

/// For this library's own code; no promise.
/// What a [`Dag`] holds, let go of: every object, every print that is not
/// one, and the names of the objects held as husks.
#[doc(hidden)]
pub struct Prints<E> {
    pub objects: BTreeMap<Hash, Envelope<E>>,
    pub unread: BTreeMap<Hash, Unread>,
    pub husks: BTreeSet<Hash>,
}

/// A set of named prints read at the schema `E`, each an object or a print
/// that is not one.
///
/// In a DAG from [`Dag::interior`] or from a store, the objects outside the
/// history wait, each resting on a name that no object of the history has,
/// or held back with a [`Group`] that the DAG does not hold whole. In any
/// other DAG, no object waits. [`Dag::excluded`] depends on every
/// print held, waiting or not. A husk (SPEC §3, "A husk") reads as the object
/// that it holds, and no print under its name hashes to the name.
#[derive(Debug, Clone, PartialEq)]
pub struct Dag<E> {
    history: History<E>,
    waiting: BTreeMap<Hash, Envelope<E>>,
    unread: BTreeMap<Hash, Unread>,
    refused: BTreeMap<Hash, String>,
    husks: BTreeSet<Hash>,
    groups: Groups,
}

impl<E> FromIterator<(Hash, Envelope<E>)> for Dag<E> {
    fn from_iter<I: IntoIterator<Item = (Hash, Envelope<E>)>>(objects: I) -> Self {
        Dag {
            history: History::new(objects.into_iter().collect()),
            waiting: BTreeMap::new(),
            unread: BTreeMap::new(),
            refused: BTreeMap::new(),
            husks: BTreeSet::new(),
            groups: Groups::default(),
        }
    }
}

/// The union with more objects, the join of replicas (design §1): an object
/// is held once, and a name it is held under is no longer unread. Each
/// object given is a whole.
impl<E> Extend<(Hash, Envelope<E>)> for Dag<E> {
    fn extend<I: IntoIterator<Item = (Hash, Envelope<E>)>>(&mut self, objects: I) {
        let held = self.history.edit();
        for (name, object) in objects {
            self.unread.remove(&name);
            self.waiting.remove(&name);
            self.husks.remove(&name);
            held.insert(name, object);
        }
    }
}

impl<E> Dag<E> {
    pub fn objects(&self) -> &BTreeMap<Hash, Envelope<E>> {
        self.history.objects()
    }

    pub fn unread(&self) -> &BTreeMap<Hash, Unread> {
        &self.unread
    }

    /// The objects held, in the history or waiting, whose prints are husks
    /// (SPEC §3).
    pub fn husks(&self) -> &BTreeSet<Hash> {
        &self.husks
    }

    /// The form of the print held under `name`: a husk where [`Dag::husks`]
    /// holds the name, and a whole for any other name.
    pub fn form(&self, name: &Hash) -> Form {
        if self.husks.contains(name) {
            Form::Husk
        } else {
            Form::Whole
        }
    }

    pub fn get(&self, name: &Hash) -> Option<&Envelope<E>> {
        self.objects().get(name)
    }

    /// For this library's own code; no promise.
    /// Every object held, in the history or waiting outside it.
    #[doc(hidden)]
    pub fn held(&self) -> impl Iterator<Item = (&Hash, &Envelope<E>)> {
        self.objects().iter().chain(&self.waiting)
    }

    /// Whether `name` is held as an object, in the history or waiting for
    /// an object that it rests on.
    #[must_use]
    pub fn holds(&self, name: &Hash) -> bool {
        self.objects().contains_key(name) || self.waiting.contains_key(name)
    }

    /// For this library's own code; no promise.
    /// Every print `name` was held as, an object or unread, let go.
    #[doc(hidden)]
    pub fn forget(&mut self, name: &Hash) -> Option<Envelope<E>> {
        self.unread.remove(name);
        self.husks.remove(name);
        self.history
            .edit()
            .remove(name)
            .or_else(|| self.waiting.remove(name))
    }

    /// For this library's own code; no promise.
    /// The prints that are not objects: `unread`, in place of those held.
    #[doc(hidden)]
    pub fn set_unread(&mut self, unread: BTreeMap<Hash, Unread>) {
        self.unread = unread;
    }

    /// Leave out of the history each object of `refused`, which the remote
    /// refused, with the words of its refusal. What rests on a refused
    /// object waits with it, as what rests on an unread print waits, and
    /// [`Dag::excluded`] names each refused object once, with the objects
    /// that rest on it. A name that is not an object of this DAG is passed
    /// over.
    ///
    /// This is the one function that makes a replica not believe an object:
    /// the reading of a replica is the [`Dag::interior`] of the DAG that
    /// has been through it (SPEC law 201). It leaves [`Dag::unread`] as it
    /// was, since a refused print is an object and not a fault of its bytes.
    /// [`Dag::verify`] of the result reads a refused object as a parent that
    /// no object is; a caller that verifies the bytes verifies the DAG
    /// before it refuses.
    pub fn refuse(&mut self, refused: BTreeMap<Hash, String>) {
        for (name, words) in refused {
            if self.forget(&name).is_some() {
                self.refused.insert(name, words);
            }
        }
    }

    /// For this library's own code; no promise.
    /// `names`, held as objects, are held as husks.
    #[doc(hidden)]
    pub fn hold_husks(&mut self, names: impl IntoIterator<Item = Hash>) {
        self.husks.extend(names);
    }

    /// The groups that this DAG reads: each holds back its members until
    /// the DAG holds every member ([`Dag::interior`]).
    #[must_use]
    pub fn groups(&self) -> &BTreeSet<Group> {
        self.groups.all()
    }

    /// For this library's own code; no promise.
    /// `groups`, in place of the groups held. The history is not grown
    /// again: a caller that gives a group a member of the history, or takes
    /// a group away, calls [`Dag::settle`] after.
    #[doc(hidden)]
    pub fn hold_groups(&mut self, groups: BTreeSet<Group>) {
        self.groups = Groups::new(groups);
    }

    /// For this library's own code; no promise.
    /// The object `name` of the history replaced by its husk. The husk of
    /// the object's own `Change` rests on what the object rests on, so the
    /// kept facts (the tips, the order and its index) are kept; a husk that
    /// rests on other names lets them go. A name the history does not hold
    /// is passed over.
    #[doc(hidden)]
    pub fn husk(&mut self, name: &Hash, husk: HuskObject<E>) {
        if self.history.replace(name, husk.into_object()).is_some() {
            self.husks.insert(*name);
        }
    }

    /// For this library's own code; no promise.
    /// Every object held, every print that is not one, and the names of the
    /// objects held as husks.
    #[doc(hidden)]
    pub fn into_prints(self) -> Prints<E> {
        let mut objects = self.history.into_objects();
        objects.extend(self.waiting);
        Prints {
            objects,
            unread: self.unread,
            husks: self.husks,
        }
    }

    /// The history: the largest down-set of the objects held, that is, every
    /// object whose ancestors are all held.
    ///
    /// Law 40: the interior is never more than the set, idempotent and
    /// monotone, so it depends on the objects alone. A cycle, which only a
    /// hash collision makes, is in no down-set.
    ///
    /// Where the DAG holds [`Group`]s, the history holds each whole or not
    /// at all (law 134): an object joins once everything it rests on is in
    /// the history, and the members of a group join together, once the DAG
    /// holds every member and everything that each member rests on outside
    /// the group is in the history. A group that rests on a second group
    /// that rests on it is in no history, as a cycle is in none.
    ///
    /// The result keeps every print of this DAG (the rest wait or stay
    /// unread), so [`Dag::excluded`] gives the same answer for both.
    #[must_use]
    pub fn interior(&self) -> Dag<E>
    where
        E: Clone,
    {
        let mut interior = self.clone();
        interior.settle();
        interior
    }

    /// For this library's own code; no promise.
    /// Make the history the interior of every object held: each one waits,
    /// and [`Dag::grow`] takes back in what rests only on the rest. The
    /// answer is the objects that were in the history and are not now: those
    /// that rest on a name that is not held, and the members of a group that
    /// the DAG does not hold whole.
    #[doc(hidden)]
    pub fn settle(&mut self) -> Vec<Hash> {
        let held = std::mem::take(self.history.edit());
        let before: Vec<Hash> = held.keys().cloned().collect();
        let after: BTreeSet<Hash> = self.grow(held).into_iter().collect();
        before
            .into_iter()
            .filter(|name| !after.contains(name))
            .collect()
    }

    /// Adds objects under their names, and gives in name order the names
    /// that joined the history. An object joins once the history holds
    /// everything that it rests on. Until then it waits, and a later call
    /// that brings the last of these brings it in and names it. An object
    /// that is held already, whole or as a husk, stays as it is.
    ///
    /// Each object must be stored under the hash of its print, as
    /// [`Dag::from_texts`] and [`seal_hash`](prodrome_data::event::seal_hash)
    /// give it. [`Proof::grow`] takes the answer.
    pub fn grow(&mut self, mut arrived: BTreeMap<Hash, Envelope<E>>) -> Vec<Hash> {
        arrived.retain(|name, _| !self.holds(name));
        for name in arrived.keys() {
            self.unread.remove(name);
        }
        let mut waiting = std::mem::take(&mut self.waiting);
        waiting.append(&mut arrived);
        let mut joins = self.joining(&waiting).into_iter();
        let (joined, still): (Vec<_>, Vec<_>) = waiting
            .into_iter()
            .partition(|_| joins.next().unwrap_or(false));
        self.waiting = still.into_iter().collect();
        let taken = joined.iter().map(|(name, _)| *name).collect();
        let history = self.history.edit();
        // A merge costs the sizes of both maps, and an insert the logarithm
        // of the larger.
        if joined.len() < history.len() {
            history.extend(joined);
        } else {
            history.append(&mut joined.into_iter().collect());
        }
        taken
    }

    /// Which of `waiting`, in its order, join the history: each object
    /// that rests only on the history and on objects of `waiting` that
    /// join, where the members of a group join together, and only once
    /// every member is held. Kahn's walk over units of `waiting`: an object
    /// that no group names is a unit, and the waiting members of groups
    /// that share a member are one unit. A unit waits for each name outside
    /// it that its objects rest on, and a unit with a member that neither
    /// the history nor `waiting` holds never joins. An edge costs a binary
    /// search among the names, and no name is copied.
    fn joining(&self, waiting: &BTreeMap<Hash, Envelope<E>>) -> Vec<bool> {
        let names: Vec<&Hash> = waiting.keys().collect();
        let units = Units::of(&names, &self.groups, |name| {
            self.objects().contains_key(name)
        });
        let mut short = vec![0_usize; names.len()];
        let mut above: Vec<Vec<usize>> = vec![Vec::new(); names.len()];
        for (at, object) in waiting.values().enumerate() {
            let unit = units.unit[at];
            for parent in rests_on(object) {
                match names.binary_search(&parent) {
                    Ok(under) if units.unit[under] == unit => {}
                    Ok(under) => {
                        above[units.unit[under]].push(unit);
                        short[unit] += 1;
                    }
                    // Missing: the object waits until it arrives.
                    Err(_) if !self.objects().contains_key(parent) => short[unit] += 1,
                    Err(_) => {}
                }
            }
        }
        for &unit in &units.lacking {
            short[unit] += 1;
        }
        let mut ready: Vec<usize> = (0..names.len())
            .filter(|&at| units.unit[at] == at && short[at] == 0)
            .collect();
        let mut joins = vec![false; names.len()];
        while let Some(unit) = ready.pop() {
            for &at in &units.members[unit] {
                joins[at] = true;
            }
            for &over in &above[unit] {
                short[over] -= 1;
                if short[over] == 0 {
                    ready.push(over);
                }
            }
        }
        joins
    }

    /// This DAG if every print it holds is an object; a write over the DAG
    /// refuses with the same error.
    ///
    /// # Errors
    ///
    /// The first print, by name, that is not an object. A print that fails
    /// its hash gives [`Unread::refusal`], which names the `fsck` that sets
    /// it aside; any other gives [`Finding::Unread`] as text.
    pub fn whole(&self) -> Result<&Dag<E>, ProdromeError> {
        match self.unread.iter().next() {
            Some((name, why @ Unread::Tampered(_))) => Err(why.refusal(name)),
            Some((name, why)) => Err(ProdromeError::Store(
                Finding::Unread {
                    name: *name,
                    why: why.clone(),
                }
                .to_string(),
            )),
            None => Ok(self),
        }
    }

    /// The objects that no object rests on ([`parents_of`]).
    ///
    /// The DAG derives the tips on the first call and keeps them until the
    /// objects change, so a later call makes no pass over the objects
    /// (law 59: a kept fact equals the fresh one).
    pub fn tips(&self) -> BTreeSet<Hash> {
        self.history.tips().clone()
    }

    /// The tips and the count of objects of the history.
    ///
    /// Law 65: for a DAG that a store holds, the store records these heads,
    /// so a host that places its own files derives its record here.
    #[must_use]
    pub fn heads(&self) -> Heads {
        Heads::new(self.tips(), self.objects().len())
    }

    /// `seeds` and everything they rest on. A name that this DAG lacks is in
    /// the result, and the walk stops there.
    pub fn closure(&self, seeds: impl IntoIterator<Item = Hash>) -> BTreeSet<Hash> {
        self.known().closure(seeds)
    }

    /// `seeds` and every object that rests on them, the dual of
    /// [`Dag::closure`]. A seed that this DAG lacks is in the result, and the
    /// walk continues from the objects that name it as a parent.
    #[must_use]
    pub fn above(&self, seeds: impl IntoIterator<Item = Hash>) -> BTreeSet<Hash> {
        up(&self.children(), seeds)
    }

    /// Each name the objects held rest on, and the objects naming it as a
    /// parent.
    fn children(&self) -> BTreeMap<Hash, Vec<&Hash>> {
        let mut children: BTreeMap<Hash, Vec<&Hash>> = BTreeMap::new();
        for (name, object) in self.held() {
            for parent in parents_of(object) {
                children.entry(parent).or_default().push(name);
            }
        }
        children
    }

    /// [`Dag::children`], and each member of a group with the other
    /// members held: an object waits for each name that it rests on, and
    /// for each other member of its groups.
    fn waits_on(&self) -> BTreeMap<Hash, Vec<&Hash>> {
        let mut waits = self.children();
        for group in self.groups.all() {
            for member in group.members() {
                let others = group
                    .members()
                    .iter()
                    .filter(|other| *other != member)
                    .filter_map(|other| {
                        self.objects()
                            .get_key_value(other)
                            .or_else(|| self.waiting.get_key_value(other))
                    })
                    .map(|(held, _)| held);
                waits.entry(*member).or_default().extend(others);
            }
        }
        waits
    }

    /// Each name, in name order, that is held, rested on or named by a
    /// group, but is not an object here, with the objects that wait for it:
    /// those that rest on it, and the other members of its groups, and
    /// what rests on those.
    ///
    /// A name is an [`Unread`] print, a parent that no print has, or a
    /// member of a group that no print has. Apart from a cycle,
    /// [`Dag::interior`] is exactly the objects that no `resting` set
    /// names. The answer depends only on the prints and the groups (law
    /// 40), so a DAG and its interior give the same answer. [`Dag::verify`] reports these names,
    /// and every reading of a replica leaves them out (laws 44 and 45).
    #[must_use]
    pub fn excluded(&self) -> Vec<Excluded> {
        let children = self.waits_on();
        let lacking: BTreeSet<&Hash> = self
            .unread
            .keys()
            .chain(self.refused.keys())
            .chain(children.keys())
            .filter(|name| !self.holds(name))
            .collect();
        lacking
            .into_iter()
            .map(|name| {
                let mut resting = up(&children, [*name]);
                resting.remove(name);
                Excluded {
                    name: *name,
                    why: match (self.refused.get(name), self.unread.get(name)) {
                        (Some(words), _) => Absent::Refused(words.clone()),
                        (None, Some(why)) => Absent::Unread(why.clone()),
                        (None, None) => Absent::NotHeld,
                    },
                    resting,
                }
            })
            .collect()
    }

    /// The print of a whole object, made from the object. It is `None` for a
    /// husk, for a name that is not held, and where the reader of the schema
    /// kept less than the stored print holds, so that the print has another
    /// hash. A program with such a schema takes the prints from its store.
    pub fn print(&self, name: &Hash) -> Option<Vec<u8>>
    where
        E: Schema,
    {
        let print = canonical_envelope(self.get(name)?);
        (Hash::of_bytes(print.as_bytes()) == *name).then(|| print.into_bytes())
    }

    /// The causal order: parents first, and incomparable objects in name
    /// order (Kahn's algorithm with a min-heap on the name).
    ///
    /// The DAG derives the order on the first call and keeps it until the
    /// objects change, as for [`Dag::tips`] (law 59).
    ///
    /// # Errors
    ///
    /// A parent that no object of the history is, or a cycle.
    pub fn linearise(&self) -> Result<&[Hash], ProdromeError> {
        self.history.order()
    }

    /// The empty [`Reach`] over the order of [`Dag::linearise`], with an
    /// index of the order that the DAG keeps (law 64).
    ///
    /// # Errors
    ///
    /// The errors of [`Dag::linearise`].
    pub fn reach(&self) -> Result<Reach<'_>, ProdromeError> {
        let (order, index) = self.history.indexed()?;
        Ok(Reach::empty(order, index))
    }

    /// For this library's own code; no promise.
    /// `among`, parents first, by Kahn's walk over them alone: a parent
    /// outside them is passed over. A cycle is a refusal.
    #[doc(hidden)]
    pub fn order_among(&self, among: &BTreeSet<&Hash>) -> Result<Vec<Hash>, ProdromeError> {
        self.history.order_among(among)
    }

    /// For this library's own code; no promise.
    /// Is `name` a legacy root, a `Sealed` with no `prev`?
    #[doc(hidden)]
    pub fn is_root(&self, name: &Hash) -> bool {
        self.known().is_root(name)
    }

    /// The genesis of every prodrome: each `Genesis`, and the least legacy
    /// root, whose prodrome holds every legacy object (SPEC §3).
    pub fn geneses(&self) -> BTreeSet<Hash> {
        let genesis = self
            .objects()
            .iter()
            .filter(|(_, object)| matches!(object, Envelope::Genesis(_)))
            .map(|(name, _)| *name);
        let root = self
            .objects()
            .keys()
            .find(|name| self.is_root(name))
            .cloned();
        genesis.chain(root).collect()
    }

    /// The registers' key for the prodrome that `genesis` starts: `None` for
    /// a legacy root.
    pub fn key(&self, genesis: &Hash) -> Genesis {
        self.known().key(genesis)
    }

    /// For this library's own code; no promise.
    /// The prodrome `object`, held under `name`, is in: a signature's is
    /// what it signs'.
    #[doc(hidden)]
    pub fn prodrome(&self, name: &Hash, object: &Envelope<E>) -> Genesis {
        self.known().prodrome(name, object)
    }

    /// The objects of the history, with no object arriving.
    fn known(&self) -> Known<'_, E> {
        Known::new(self.objects(), &[])
    }

    /// The genesis of the prodrome of the object `name` (SPEC §3); for the
    /// legacy prodrome, its least root. `None` if the DAG lacks the object.
    #[must_use]
    pub fn genesis_of(&self, name: &Hash) -> Option<Hash> {
        let object = self.objects().get(name)?;
        match self.prodrome(name, object) {
            Some(genesis) => Some(genesis),
            None => self
                .objects()
                .keys()
                .find(|name| self.is_root(name))
                .cloned(),
        }
    }

    /// The tips of one prodrome's objects.
    pub fn tips_in(&self, prodrome: &Genesis) -> BTreeSet<Hash> {
        self.tips()
            .into_iter()
            .filter(|tip| self.prodrome(tip, &self.objects()[tip]) == *prodrome)
            .collect()
    }
}

impl<E: Schema> Dag<E> {
    /// Decodes each print with [`decode`], and keeps each print that is not
    /// an object as [`Unread`]. A print that does not hash to its name is a
    /// husk only from the keeper of record (SPEC §3, "A husk").
    pub fn from_prints(
        schema: &E::Vocabulary,
        prints: impl IntoIterator<Item = (Hash, Result<Vec<u8>, ProdromeError>)>,
        sender: Sender,
    ) -> Dag<E> {
        Dag::decoded(prints.into_iter().collect(), |(name, bytes)| {
            let read = bytes
                .map_err(Unread::Io)
                .and_then(|bytes| decode(schema, &name, &bytes, sender));
            (name, read)
        })
    }

    /// Reads each of `texts` with [`read_text`]: what a stranger sent, such
    /// as the prints of an [`exchange::Letter`](crate::exchange::Letter).
    /// A text that is no object is kept as [`Unread`] under its own name. An
    /// object can come without one that it rests on, so read the history of
    /// the result with [`Dag::interior`].
    pub fn from_texts(
        schema: &E::Vocabulary,
        texts: impl IntoIterator<Item = impl Into<Vec<u8>>>,
    ) -> Dag<E> {
        Dag::decoded(
            texts.into_iter().map(Into::into).collect(),
            |text: Vec<u8>| {
                let (name, read) = read_text(schema, &text);
                (name, read.map(Stored::Whole))
            },
        )
    }

    /// For this library's own code; no promise.
    /// [`Dag::from_prints`] of the prints `read` answers for `names`. Each
    /// print is read on the thread that decodes it, so the bytes of a print
    /// are let go once it is decoded, and the reads of a large store run on
    /// every core as the decoding does.
    #[doc(hidden)]
    pub fn read_prints(
        schema: &E::Vocabulary,
        names: Vec<Hash>,
        read: impl Fn(&Hash) -> Result<Vec<u8>, ProdromeError> + Sync,
    ) -> Dag<E> {
        Dag::decoded(names, |name| {
            let read = read(&name)
                .map_err(Unread::Io)
                .and_then(|bytes| decode(schema, &name, &bytes, Sender::Keeper));
            (name, read)
        })
    }

    /// Each item decoded by `decode` ([`spread`] over the cores), an object
    /// held under its name and a print that is not one kept with why.
    fn decoded<T: Send>(
        items: Vec<T>,
        decode: impl Fn(T) -> (Hash, Result<Stored<E>, Unread>) + Sync,
    ) -> Dag<E> {
        let mut dag: Dag<E> = Dag::from_iter([]);
        for (name, read) in spread(items, decode) {
            match read {
                Ok(Stored::Whole(object)) => {
                    dag.history.edit().insert(name, object);
                }
                Ok(Stored::Husk(husk)) => {
                    dag.history.edit().insert(name, husk.into_object());
                    dag.husks.insert(name);
                }
                Err(why) => {
                    dag.unread.insert(name, why);
                }
            }
        }
        dag
    }

    /// The objects as the registers read them, in the order of
    /// [`Dag::linearise`].
    ///
    /// # Errors
    ///
    /// A DAG that lacks a parent refuses; call this on its [`Dag::interior`].
    pub fn nodes(&self) -> Result<Vec<Node<E>>, ProdromeError> {
        Ok(self
            .linearise()?
            .iter()
            .filter_map(|name| self.node(name))
            .collect())
    }

    /// For this library's own code; no promise.
    /// One object as the registers read it, in this DAG's prodromes.
    #[doc(hidden)]
    pub fn node(&self, name: &Hash) -> Option<Node<E>> {
        self.known().node(name)
    }

    /// The findings of SPEC §3, "`verify`": every print that is not an
    /// object, by name; then every parent that no object is, or
    /// else a cycle; then the genesis, deps and snapshot rules, object by
    /// object; then the dating rule and the inflationary registers, both
    /// over the history ([`Dag::interior`]); then each reference of an
    /// event that the history does not meet.
    ///
    /// The answer depends only on the prints and the group records, so the
    /// interior of a DAG verifies as the DAG does.
    pub fn verify(&self, policy: &impl Policy<E>) -> Vec<Finding> {
        if !self.waiting.is_empty() {
            let mut held = self.clone();
            let waiting = std::mem::take(&mut held.waiting);
            held.history.edit().extend(waiting);
            return held.verify(policy);
        }
        let excluded = self.excluded();
        let mut findings: Vec<Finding> = excluded
            .iter()
            .filter_map(|lacked| match &lacked.why {
                Absent::Unread(why) => Some(Finding::Unread {
                    name: lacked.name,
                    why: why.clone(),
                }),
                Absent::NotHeld | Absent::Refused(_) => None,
            })
            .collect();
        // A name something rests on is a parent no object is.
        let broken: Vec<Finding> = excluded
            .into_iter()
            .filter(|lacked| !lacked.resting.is_empty())
            .map(|lacked| Finding::Broken {
                at: lacked.name,
                why: match lacked.why {
                    Absent::Unread(why) => Some(why),
                    Absent::NotHeld | Absent::Refused(_) => None,
                },
            })
            .collect();
        if broken.is_empty() {
            findings.extend(self.linearise().err().map(Finding::Cycle));
        }
        findings.extend(broken);
        findings.extend(self.signature_findings());
        let known = self.known();
        let places = self
            .history
            .indexed()
            .map(|(order, index)| Places::of(order, index));
        for (name, object) in self.objects() {
            findings.extend(known.genesis_findings(name, object));
            match object {
                Envelope::Change(change) => {
                    findings.extend(known.deps_findings(name, change, places.as_ref()));
                }
                Envelope::Snapshot(_) => findings.extend(
                    self.closure(parents_of(object))
                        .into_iter()
                        .filter(|held| !self.objects().contains_key(held))
                        .map(|missing| Finding::Incomplete {
                            snapshot: *name,
                            missing,
                        }),
                ),
                _ => {}
            }
        }
        findings.extend(self.history_findings(policy));
        findings.extend(self.reference_findings());
        findings
    }

    /// §3, the two rules that compare an event with everything it rests on,
    /// over the history: `dated`, and §6's rule that each write to an
    /// inflationary register stands at or above the reading of the writes it
    /// rests on, as the append requires ([`below::findings`]).
    fn history_findings(&self, policy: &impl Policy<E>) -> Vec<Finding> {
        // A DAG with no group and with an order is its own interior.
        let interior;
        let history = if self.groups().is_empty() && self.linearise().is_ok() {
            self
        } else {
            interior = self.interior();
            &interior
        };
        // A history holds every parent and no cycle, so it has an order.
        let Ok(order) = history.linearise() else {
            return Vec::new();
        };
        let mut findings = history.dated(order, policy);
        if below::climbs(&history.known(), history.objects()) {
            let nodes: Vec<Node<E>> = order.iter().filter_map(|name| history.node(name)).collect();
            findings.extend(below::findings(&fold(&nodes)));
        }
        findings
    }

    /// §3 and §5: a signature that does not verify, and an object whose
    /// actor has a key and which no key of its actor's signed, keys read as
    /// they are written ([`Registrar::Anyone`]).
    fn signature_findings(&self) -> Vec<Finding> {
        let proof = Proof::of(self, &Registrar::Anyone);
        let mut findings = Vec::new();
        for (name, object) in self.objects() {
            findings.extend(Known::forged(name, object));
            if let Some(event) = object.event() {
                match proof.standing(name) {
                    Proved::Proven | Proved::Vouched => {}
                    Proved::Unsigned => {
                        if proof.keyed(&self.prodrome(name, object), event.actor()) {
                            findings.push(Finding::Unsigned {
                                object: *name,
                                actor: event.actor().clone(),
                            });
                        }
                    }
                }
            }
        }
        findings
    }

    /// An event the policy does not confirm, dated before the latest stamp
    /// anywhere beneath it: a forced clock that ran backwards.
    fn dated(&self, order: &[Hash], policy: &impl Policy<E>) -> Vec<Finding> {
        let mut high: BTreeMap<&Hash, Datetime> = BTreeMap::new();
        let mut findings = Vec::new();
        for name in order {
            let (name, object) = self
                .objects()
                .get_key_value(name)
                .expect("the order names objects");
            let behind = parents_of(object)
                .iter()
                .filter_map(|parent| high.get(parent).copied())
                .max();
            let event = object.event();
            if let (Some(event), Some(behind)) = (event, behind) {
                findings.extend(backdated(name, event, behind, policy));
            }
            if let Some(stamp) = behind.into_iter().chain(event.map(Schema::at)).max() {
                high.insert(name, stamp);
            }
        }
        findings
    }
}

/// §3: `event`, of the object `name`, that the policy does not confirm,
/// dated before `behind`, the latest stamp anywhere beneath it: a forced
/// clock that ran backwards.
fn backdated<E: Schema>(
    name: &Hash,
    event: &E,
    behind: Datetime,
    policy: &impl Policy<E>,
) -> Option<Finding> {
    (!policy.confirms(name, event) && event.at() < behind).then(|| Finding::Dated {
        name: *name,
        at: event.at(),
        behind,
    })
}

/// The tips of a graph given as each name with the parents it names: the
/// names no parent list names. Both lists of names are sorted and merged
/// once, so a parent costs no lookup.
pub(crate) fn tips_among<'a>(
    graph: impl IntoIterator<Item = (&'a Hash, Vec<&'a Hash>)>,
) -> BTreeSet<Hash> {
    let mut names: Vec<&Hash> = Vec::new();
    let mut named: Vec<&Hash> = Vec::new();
    for (name, parents) in graph {
        names.push(name);
        named.extend(parents);
    }
    for list in [&mut names, &mut named] {
        list.sort_unstable();
        list.dedup();
    }
    let mut named = named.into_iter().peekable();
    names
        .into_iter()
        .filter(|name| {
            while named.next_if(|parent| parent < name).is_some() {}
            named.next_if_eq(name).is_none()
        })
        .cloned()
        .collect()
}

/// `seeds` and everything above them, through each name's `children`.
fn up(
    children: &BTreeMap<Hash, Vec<&Hash>>,
    seeds: impl IntoIterator<Item = Hash>,
) -> BTreeSet<Hash> {
    let mut found = BTreeSet::new();
    let mut pending: Vec<Hash> = seeds.into_iter().collect();
    while let Some(name) = pending.pop() {
        if !found.contains(&name) {
            pending.extend(
                children
                    .get(&name)
                    .into_iter()
                    .flatten()
                    .map(|&child| *child),
            );
            found.insert(name);
        }
    }
    found
}
