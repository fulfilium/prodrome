//! What a store has read (design §6.1): its objects, each verified once, and
//! their fold, extended by the objects it has not read yet and never rebuilt
//! from the files.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use super::twins::Twins;
use crate::snapshot::{attest, Attestation};
use crate::store::{Form, HuskObject, Sender};
use prodrome_dag::dag::{decode, Dag, Frontier, Group, Heads, Prints, Rests, Unmet, Unread};
use prodrome_dag::registers::{deps_for, fold, Folded, Genesis};
use prodrome_data::change::mk_change;
use prodrome_data::event::{parents_of, Envelope, Hash};
use prodrome_data::literal::{print_literal, readable, ProdromeError};
use prodrome_data::schema::Schema;

/// A store's objects as it last read them, and their fold.
///
/// VERIFIED, NOT TRUSTED FOR BEING HELD. An object enters only as
/// [`Verified`]: its bytes rehashed to its name, read as a husk of it at the
/// schema (SPEC §3), or sealed here. Its FILE is
/// only held: [`Seen`] is how it looked then, and a file that no longer looks
/// so is read and verified again before anything is read from memory.
///
/// The fold is the fold of the objects, always, taken the first time it is
/// asked for: an object arriving after that is [`Folded::insert`]ed where the
/// linearisation of the union puts it, and what insertion cannot do (an
/// object gone, one that something held names, one resting on another scope)
/// sets the fold aside, to be taken again from memory, never from the files.
///
/// ITS HISTORY IS THE LARGEST DOWN-SET OF WHAT IT HOLDS ([`Dag::interior`]).
/// An object resting on one it lacks (set aside, or not arrived yet) is held
/// and verified, and WAITS: it is in no reading, no tip and no fold until
/// what it rests on arrives, and then it joins as any arrival does.
///
/// A PRINT THAT IS NOT AN OBJECT IS HELD AS UNREAD, beside the objects, in
/// the same [`Dag`]: what rests on it waits, and [`Dag::excluded`] names it
/// with why and with what waits on it, as it names it for any replica.
///
/// INCREMENTAL EQUALS COLD: after any looks, admissions and forgettings, a
/// memory is what one fresh look at the same files makes, its DAG the
/// files' `interior()`, its fold `fold(&dag.nodes()?)`, its tips
/// `dag.tips()` and its geneses `dag.geneses()` (`core/tests/all/memory.rs`).
/// Its tips are kept by [`Rests`], by the objects that join and leave the
/// history, and equal what the history's tips are (law 139).
#[derive(Clone)]
pub struct Memory<E: Schema> {
    /// Every print held: the history, and the objects waiting outside it.
    dag: Arc<Dag<E>>,
    folded: Option<Arc<Folded<E>>>,
    /// What the objects of the history rest on, and each prodrome's
    /// frontier: the tips of the history, and each name that a held object
    /// rests on (a parent, a genesis) that the history does not hold.
    rests: Rests<Genesis>,
    /// Each held object's file as it was seen, `None` while a look could
    /// not tell a change from none.
    files: BTreeMap<Hash, Option<Seen>>,
    /// The objects whose events name each entity at each instant, grouped
    /// by what the events print: the twin check prints each of these once.
    twins: Twins<E>,
    /// Each held `Genesis`, and the least legacy root: [`Dag::geneses`].
    geneses: BTreeSet<Hash>,
    /// Each record of `groups/` that it read, by its name: the groups that
    /// its DAG reads ([`Dag::groups`]).
    records: BTreeMap<Hash, Group>,
}

/// An object with the print it is named by: what a replica places, sends
/// and holds.
pub type Printed<E> = (Verified<E>, Vec<u8>);

/// An object read under its name, which is the only way into a [`Memory`]:
/// a whole, whose name is the hash of its bytes, or a husk, which the
/// schema read from bytes that are not (SPEC §3).
pub struct Verified<E> {
    name: Hash,
    object: Envelope<E>,
    form: Form,
}

/// A new object of the writer's own: its name, and the object sealed with
/// its print ([`Verified::sealed`]).
fn to_write<E: Schema>(object: Envelope<E>) -> Result<(Hash, Option<Printed<E>>), ProdromeError> {
    let (verified, print) = Verified::sealed(object)?;
    Ok((verified.name, Some((verified, print))))
}

impl<E: Schema> Verified<E> {
    /// An object sealed here, and the print it is named by, which is what
    /// its file holds.
    ///
    /// # Errors
    ///
    /// The print nests deeper than a reader parses ([`readable`]): a store
    /// writes no object that it cannot read back (SPEC §3, law 126).
    pub fn sealed(object: Envelope<E>) -> Result<Printed<E>, ProdromeError> {
        let print = print_literal(readable(&object.to_value())?).into_bytes();
        let name = Hash::of_bytes(&print);
        Ok((
            Verified {
                name,
                object,
                form: Form::Whole,
            },
            print,
        ))
    }

    /// A husk, and the print that its file holds, kept under `name`: the
    /// hash of the whole that the husk stands for, whose bytes the store
    /// never holds.
    pub fn husked(name: Hash, husk: HuskObject<E>) -> Printed<E> {
        let print = husk.print().into_bytes();
        (
            Verified {
                name,
                object: husk.into_object(),
                form: Form::Husk,
            },
            print,
        )
    }

    pub fn name(&self) -> &Hash {
        &self.name
    }

    pub fn object(&self) -> &Envelope<E> {
        &self.object
    }

    /// `bytes` under `name`, from `sender`, rehashed, and parsed at the
    /// schema `schema` as the whole or read as its husk ([`decode`]).
    pub fn read(
        schema: &E::Vocabulary,
        name: &Hash,
        bytes: &[u8],
        sender: Sender,
    ) -> Result<Verified<E>, Unread> {
        decode(schema, name, bytes, sender).map(|stored| Verified {
            name: *name,
            form: stored.form(),
            object: stored.into_object(),
        })
    }
}

/// How long after a file changed at `modified` its `stat` may still not tell
/// a second change from none: a scheduler tick, where timestamps carry
/// fractions of a second, and FAT's two seconds where they do not (ext3 and
/// HFS+ keep one).
fn racy(modified: SystemTime) -> Duration {
    let fine = modified
        .duration_since(SystemTime::UNIX_EPOCH)
        .is_ok_and(|since| since.subsec_nanos() != 0);
    if fine {
        Duration::from_millis(50)
    } else {
        Duration::from_secs(2)
    }
}

/// A file as `stat` saw it: while it looks the same it holds the same bytes,
/// the test git's index makes of a worktree. Its size, its times and, on
/// unix, its device, inode and change time, which no writer sets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    len: u64,
    modified: Option<SystemTime>,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}

impl Seen {
    /// A file as `meta` says it looks at `now`, or `None` where that says
    /// nothing: it could not be read, or it changed within [`racy`] of
    /// `now`, so a change after this look could leave it looking the same
    /// (git's "racily clean"). A file seen as `None` is read again at the
    /// next look.
    pub fn of(meta: Option<fs::Metadata>, now: SystemTime) -> Option<Seen> {
        let meta = meta?;
        let modified = meta.modified().ok();
        let settled =
            modified.is_some_and(|at| now.duration_since(at).is_ok_and(|age| age >= racy(at)));
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec())
        };
        settled.then_some(Seen {
            len: meta.len(),
            modified,
            #[cfg(unix)]
            identity,
        })
    }
}

impl<E: Schema> Memory<E> {
    pub fn empty() -> Memory<E> {
        Memory {
            dag: Arc::new(Dag::from_iter([])),
            folded: None,
            rests: Rests::new(),
            files: BTreeMap::new(),
            twins: Twins::new(),
            geneses: BTreeSet::new(),
            records: BTreeMap::new(),
        }
    }

    /// A memory holding `dag`, whose fold is `folded`: another replica's,
    /// shared, and copied only when this one is extended.
    pub fn over(dag: Arc<Dag<E>>, folded: Arc<Folded<E>>) -> Memory<E> {
        Memory {
            rests: rests_of(&dag),
            geneses: dag.geneses(),
            files: dag.held().map(|(name, _)| (*name, None)).collect(),
            twins: Twins::of(&dag),
            folded: Some(folded),
            records: BTreeMap::new(),
            dag,
        }
    }

    pub fn dag(&self) -> &Arc<Dag<E>> {
        &self.dag
    }

    /// The genesis a writer writes into: `chosen`, which must be held, or
    /// else the only one.
    ///
    /// # Errors
    ///
    /// `chosen` not held; none held; several held and none chosen.
    pub fn writer(&self, chosen: Option<&Hash>) -> Result<Hash, ProdromeError> {
        let mut sole = self.geneses.iter();
        match (chosen, sole.next(), sole.next()) {
            (Some(mine), ..) if self.geneses.contains(mine) => Ok(*mine),
            (Some(mine), ..) => Err(ProdromeError::Store(format!(
                "the store holds no genesis {}",
                mine.to_hex()
            ))),
            (None, Some(one), None) => Ok(*one),
            (None, None, _) => Err(ProdromeError::Store(
                "the store has no genesis: `init` it first".to_owned(),
            )),
            (None, Some(_), Some(_)) => Err(ProdromeError::Store(format!(
                "the store holds {} geneses: name the writer's with `in_genesis`",
                self.geneses.len()
            ))),
        }
    }

    /// WHAT AN APPEND OF `event` WRITES, decided on what is held and the
    /// same for every replica (SPEC §3): its name, and the object sealed
    /// with its print, or no object where the writer's prodrome holds a
    /// twin, whose name it is.
    ///
    /// # Errors
    ///
    /// [`Memory::writer`]'s, and the append's refusals: a reference to a
    /// held object that is not of the constructor that the field requires,
    /// an inflationary register written below its reading, a change no
    /// constructor makes.
    pub fn change(
        &mut self,
        writer: Option<&Hash>,
        event: E,
    ) -> Result<(Hash, Option<Printed<E>>), ProdromeError> {
        let genesis = self.writer(writer)?;
        let prodrome = self.dag.key(&genesis);
        if let Some(twin) = self.twin(&prodrome, &event)? {
            return Ok((twin, None));
        }
        for reference in event.references() {
            if let Some(ref why @ Unmet::Mistyped { ref to }) = self.dag.unmet(&reference) {
                return Err(ProdromeError::invalid(format!(
                    "{}: write the name of a {to} event",
                    why.explain(reference.field, reference.named)
                )));
            }
        }
        let deps = deps_for(self.folded()?, &prodrome, &event)?;
        to_write(Envelope::Change(mk_change(genesis, deps, event)?))
    }

    /// WHAT A SNAPSHOT WRITES, decided on what is held and the same for
    /// every replica (SPEC §3, "`snapshot()`"): its name, and the object
    /// sealed with its print, or no object where nothing is new since the
    /// last snapshot, whose name it is.
    ///
    /// # Errors
    ///
    /// [`Memory::writer`]'s and [`attest`]'s.
    pub fn snapshot(
        &self,
        writer: Option<&Hash>,
    ) -> Result<(Hash, Option<Printed<E>>), ProdromeError> {
        match attest(&self.dag, self.writer(writer)?)? {
            Attestation::Standing(previous) => Ok((previous, None)),
            Attestation::Fresh(snapshot) => to_write(Envelope::Snapshot(snapshot)),
        }
    }

    /// The fold of the history: taken from memory the first time, and
    /// extended since.
    ///
    /// # Errors
    ///
    /// None the history can make, which is closed under parents and has no
    /// cycle; the type is the fold's.
    pub fn folded(&mut self) -> Result<&Arc<Folded<E>>, ProdromeError> {
        if self.folded.is_none() {
            self.folded = Some(Arc::new(fold(&self.dag.nodes()?)));
        }
        Ok(self.folded.as_ref().expect("folded above"))
    }

    /// The first object, in the linearisation's order, of the prodrome
    /// `prodrome` whose event prints as `event` does: what an append of
    /// `event` answers instead of writing.
    ///
    /// # Errors
    ///
    /// [`Memory::folded`]'s.
    pub fn twin(&mut self, prodrome: &Genesis, event: &E) -> Result<Option<Hash>, ProdromeError> {
        let twins = self.twins.of_event(&self.dag, event);
        if twins.is_empty() {
            return Ok(None);
        }
        Ok(self
            .folded()?
            .stream(prodrome, event.key())
            .iter()
            .find(|stamp| twins.contains(&stamp.name))
            .map(|stamp| stamp.name))
    }

    /// Is `name` in the history? A waiting object is not, so a walk that
    /// stops at what is held walks on through it to what it waits for.
    pub fn holds(&self, name: &Hash) -> bool {
        self.dag.get(name).is_some()
    }

    /// Does it keep `name`, whole or husk, in the history or waiting? A
    /// receipt never replaces what it keeps (SPEC §3).
    pub fn keeps(&self, name: &Hash) -> bool {
        self.dag.holds(name)
    }

    /// `taken`, without what it keeps.
    pub fn unkept(&self, taken: Vec<Printed<E>>) -> Vec<Printed<E>> {
        taken
            .into_iter()
            .filter(|(verified, _)| !self.keeps(verified.name()))
            .collect()
    }

    pub fn tips(&self) -> BTreeSet<Hash> {
        self.rests.tips()
    }

    /// The frontier of the prodrome `prodrome`: where the history holds
    /// everything that its objects rest on, its tips.
    pub fn frontier(&self, prodrome: &Genesis) -> Frontier {
        self.rests.frontier(prodrome)
    }

    /// The tips of the history and the count of its objects.
    pub fn heads(&self) -> Heads {
        Heads::new(self.tips(), self.dag.objects().len())
    }

    /// Every prodrome's genesis, as [`Dag::geneses`] answers it.
    pub fn geneses(&self) -> &BTreeSet<Hash> {
        &self.geneses
    }

    /// The held names, each with its file as it was seen.
    pub fn files(&self) -> &BTreeMap<Hash, Option<Seen>> {
        &self.files
    }

    /// The records of groups that it read, by name.
    pub fn records(&self) -> &BTreeMap<Hash, Group> {
        &self.records
    }

    /// The groups of `records`, in place of the groups held. Where every
    /// group held stays, and no member of a new group is in the history,
    /// the history stays as it is: each new group only holds back objects
    /// that have not joined. Otherwise the history is grown again from
    /// nothing, as after an object gone ([`Memory::admit`]).
    pub fn regroup(&mut self, records: BTreeMap<Hash, Group>) {
        if records == self.records {
            return;
        }
        let kept = self.records.keys().all(|name| records.contains_key(name))
            && records
                .iter()
                .filter(|(name, _)| !self.records.contains_key(*name))
                .all(|(_, group)| group.members().iter().all(|member| !self.holds(member)));
        let dag = Arc::make_mut(&mut self.dag);
        dag.hold_groups(records.values().cloned().collect());
        self.records = records;
        if !kept {
            dag.settle();
            self.folded = None;
            self.rests = rests_of(dag);
            self.geneses = dag.geneses();
        }
    }

    /// A held object's file, read again and found to hold its bytes, as it
    /// looks now.
    pub fn reseen(&mut self, name: &Hash, seen: Option<Seen>) {
        if let Some(held) = self.files.get_mut(name) {
            *held = seen;
        }
    }

    /// Level with a look at the files: `gone`, the held names no longer
    /// listed, forgotten; `read`, every listed file not held as it looks
    /// now, read by [`Dag::from_prints`], each with its file as it was seen
    /// before it was read (`seen`). An object read under a held name is that
    /// file seen again; one read under a new name is [`Memory::admit`]ted. A
    /// held name read as no object leaves the history, and what rests on it
    /// with it.
    ///
    /// The unread prints held are `read`'s: a file that is no object is
    /// never held as one, so every look reads it again, and its repair (its
    /// bytes restored, the file set aside) is seen at the next.
    pub fn level(
        &mut self,
        mut gone: Vec<Hash>,
        read: Dag<E>,
        seen: &BTreeMap<Hash, Option<Seen>>,
    ) {
        let Prints {
            objects,
            unread,
            husks,
        } = read.into_prints();
        gone.extend(
            unread
                .keys()
                .filter(|name| self.files.contains_key(*name))
                .cloned(),
        );
        let mut fresh = Vec::new();
        for (name, object) in objects {
            let at = seen.get(&name).cloned().flatten();
            let form = if husks.contains(&name) {
                Form::Husk
            } else {
                Form::Whole
            };
            if self.files.contains_key(&name) && self.dag.form(&name) == form {
                self.reseen(&name, at);
            } else {
                // A held file now read in the other form (a whole replaced
                // by its husk, or the reverse by another door) is the held
                // object gone and the object read arrived.
                if self.files.contains_key(&name) {
                    gone.push(name);
                }
                fresh.push((Verified { name, object, form }, at));
            }
        }
        self.admit(&gone, fresh);
        if self.dag.unread() != &unread {
            Arc::make_mut(&mut self.dag).set_unread(unread);
        }
    }

    /// Forget `gone` and take in `fresh`, each with its file as it was seen
    /// before it was read. What joins the history is what [`Dag::grow`]
    /// takes: the fresh objects and the waiting ones that now rest only on
    /// the history. The tips, the geneses and the fold follow, each joining
    /// object in turn, parents first: the fold by [`Folded::insert`]. Where
    /// that cannot say (an object gone, one a held object names, one resting
    /// on another scope), the history is grown again from nothing, the
    /// geneses taken again from it, and the fold set aside until it is asked
    /// for. The tips follow every object that joins or leaves the history,
    /// in any order ([`Rests`]).
    pub fn admit(&mut self, gone: &[Hash], fresh: Vec<(Verified<E>, Option<Seen>)>) {
        if gone.is_empty() && fresh.is_empty() {
            return;
        }
        // A memory that held nothing derives its tips and geneses from the
        // history in one pass, which costs less than placing every object
        // in turn.
        let extends = gone.is_empty()
            && self.dag.held().next().is_some()
            && fresh
                .iter()
                .all(|(verified, _)| !self.rests.awaited(&verified.name));
        let dag = Arc::make_mut(&mut self.dag);
        for name in gone {
            self.rests.forget(name);
        }
        for name in gone {
            let object = dag.forget(name);
            if let Some(event) = object.as_ref().and_then(Envelope::event) {
                self.twins.remove(event, name);
            }
            self.files.remove(name);
        }
        let mut arrived = BTreeMap::new();
        let mut husks = Vec::new();
        for (Verified { name, object, form }, seen) in fresh {
            if form == Form::Husk {
                husks.push(name);
            }
            if let Some(event) = object.event() {
                self.twins.insert(event, name);
            }
            self.files.insert(name, seen);
            arrived.insert(name, object);
        }
        let names = dag.grow(arrived);
        dag.hold_husks(husks);
        if !gone.is_empty() {
            // What rested on a gone object, and the members of a group that
            // the history no longer holds whole, leave the history.
            for name in dag.settle() {
                self.rests.forget(&name);
            }
        }
        for name in &names {
            if let Some(object) = dag.get(name) {
                self.rests
                    .hold(dag.prodrome(name, object), *name, parents_of(object));
            }
        }
        let placed = if extends {
            dag.order_among(&names.iter().collect()).ok()
        } else {
            None
        };
        let order = match placed {
            Some(order) => order,
            None => {
                self.folded = None;
                self.geneses = dag.geneses();
                return;
            }
        };
        for name in &order {
            let object = dag.get(name).expect("admitted above");
            match object {
                Envelope::Genesis(_) => {
                    self.geneses.insert(*name);
                }
                // A legacy root: `geneses` keeps the least.
                Envelope::Sealed { prev: None, .. } => {
                    let root = self.geneses.iter().find(|held| dag.is_root(held)).cloned();
                    if root.as_ref().is_none_or(|root| name < root) {
                        self.geneses.insert(*name);
                        if let Some(root) = root {
                            self.geneses.remove(&root);
                        }
                    }
                }
                _ => {}
            }
        }
        if let Some(folded) = &mut self.folded {
            let folded = Arc::make_mut(folded);
            let placed = order
                .iter()
                .filter_map(|name| dag.node(name))
                .all(|node| folded.insert(&node).is_ok());
            if !placed {
                self.folded = None;
            }
        }
    }
}

impl<E: Schema> Memory<E> {
    /// Each object of `husked`, held whole in the history, replaced by its
    /// husk, with its file as it is now seen. The husk rests on what the
    /// whole rests on, and its event keeps every clear field, so the tips,
    /// the geneses, the order and the twins are as they were; the fold's
    /// stamp of each takes the husk's event, so no reading holds a sealed
    /// part of it again.
    pub fn husk(&mut self, husked: Vec<(Hash, HuskObject<E>, Option<Seen>)>) {
        if husked.is_empty() {
            return;
        }
        let dag = Arc::make_mut(&mut self.dag);
        let mut folded = self.folded.as_mut().map(Arc::make_mut);
        for (name, husk, seen) in husked {
            if let (Some(folded), Some(event)) = (folded.as_deref_mut(), husk.object().event()) {
                folded.rewrite(&name, event);
            }
            dag.husk(&name, husk);
            if let Some(held) = self.files.get_mut(&name) {
                *held = seen;
            }
        }
    }
}

/// What the objects of the history of `dag` rest on, held by prodrome.
fn rests_of<E>(dag: &Dag<E>) -> Rests<Genesis> {
    let mut rests = Rests::new();
    for (name, object) in dag.objects() {
        rests.hold(dag.prodrome(name, object), *name, parents_of(object));
    }
    rests
}

/// WHAT A REPLICA LACKS of what `seeds` rest on, VERIFIED ON RECEIPT: a
/// walk down from `seeds` through what each object names (its parents and
/// its genesis), ending each branch at an object `held` holds, since a
/// replica is closed under parents, and reading every other one by
/// `print_of` and rehashing it against its name. Parents first, so every
/// prefix of the answer, placed, is closed under parents. A print that does
/// not hash to its name is read as a husk only where `sender` is the keeper
/// of record (SPEC §3).
///
/// # Errors
///
/// A name `print_of` has no print for ("missing object …, named as a
/// parent"), and a print that does not hash to its name and is no husk from
/// the keeper, or does not parse, at the schema `schema`. Nothing is answered unless
/// everything verified.
pub fn receive<E: Schema>(
    schema: &E::Vocabulary,
    held: impl Fn(&Hash) -> bool,
    seeds: impl IntoIterator<Item = Hash>,
    print_of: impl Fn(&Hash) -> Option<Vec<u8>>,
    sender: Sender,
) -> Result<Vec<Printed<E>>, ProdromeError> {
    /// A depth-first walk, emitting an object once its parents are.
    enum Visit<E> {
        Enter(Hash),
        Leave(Verified<E>, Vec<u8>),
    }
    let mut entered: BTreeSet<Hash> = BTreeSet::new();
    let mut taken = Vec::new();
    let mut pending: Vec<Visit<E>> = seeds.into_iter().map(Visit::Enter).collect();
    while let Some(visit) = pending.pop() {
        let name = match visit {
            Visit::Leave(verified, print) => {
                taken.push((verified, print));
                continue;
            }
            Visit::Enter(name) => name,
        };
        if !entered.insert(name) || held(&name) {
            continue;
        }
        let Some(print) = print_of(&name) else {
            return Err(ProdromeError::Store(format!(
                "missing object {}, named as a parent",
                name.to_hex()
            )));
        };
        let verified =
            Verified::read(schema, &name, &print, sender).map_err(|why| why.refusal(&name))?;
        let names = parents_of(verified.object());
        pending.push(Visit::Leave(verified, print));
        pending.extend(names.into_iter().map(Visit::Enter));
    }
    Ok(taken)
}

/// Counts, not contents: a memory is the whole store.
impl<E: Schema> fmt::Debug for Memory<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Memory")
            .field("objects", &self.files.len())
            .field("tips", &self.rests.tips().len())
            .finish_non_exhaustive()
    }
}
