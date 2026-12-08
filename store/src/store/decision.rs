//! A coordinated decision (design §6, §6.1; SPEC §3, "A decision is the
//! store of record's").

use std::fs::{self, File};
use std::path::PathBuf;
use std::sync::{Arc, MutexGuard};
use std::time::SystemTime;

use super::fault::{self, Step};
use super::levelled::Levelled;
use super::memory::{Printed, Seen};
use super::publish::publish;
use super::record::{Record, Removal};
use super::EventStore;
use prodrome_dag::dag::{Dag, Group};
use prodrome_dag::policy::Policy;
use prodrome_dag::registers::Folded;
use prodrome_data::event::{Envelope, Hash};
use prodrome_data::husk::{HuskObject, Husking};
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::Schema;

/// The store of record under its lock, which [`EventStore::decide`] returns
/// (SPEC §3, "A decision is the store of record's").
///
/// While it lives, no other writer, in this process or another, finishes a
/// write. An appended object is synced to disk when `append` returns. A
/// host that appends the record of its decision before it performs the
/// effect therefore leaves, at a crash, either no record and no effect, or a
/// record that a later decision reads. Dropping it writes the record of
/// heads once, and then releases the lock.
///
/// ```
/// # use prodrome::event::{mk_completed, TodoEvent, TodoId};
/// # use prodrome::literal::Datetime;
/// # use prodrome::policy::Untrusted;
/// # use prodrome::reference::Todo;
/// # use prodrome_store::store::EventStore;
/// # fn main() -> Result<(), prodrome::literal::ProdromeError> {
/// # let dir = std::env::temp_dir().join("prodrome-decision-doc");
/// # let _ = std::fs::remove_dir_all(&dir);
/// let store = EventStore::<TodoEvent<Todo>>::new(&dir, Untrusted::none());
/// store.init("decisions")?;
/// let at = Datetime::new(2026, 10, 1, 9, 0, 0, 0)?;
/// let todo = TodoId::new("send-it")?;
/// let mut decision = store.decide()?;
/// let unsent = !decision
///     .folded()?
///     .entities()
///     .any(|(key, _)| *key == todo);
/// if unsent {
///     decision.append(mk_completed("send-it", at, "host", "sent")?)?;
/// }
/// drop(decision);
/// // Only now is the effect performed: its record is on disk.
/// # let _ = std::fs::remove_dir_all(&dir);
/// # Ok(())
/// # }
/// ```
///
/// ```compile_fail
/// use prodrome::event::TodoEvent;
/// use prodrome::reference::Todo;
/// use prodrome_store::store::{EventStore, Overlay};
///
/// type Store = EventStore<TodoEvent<Todo>>;
/// fn send(overlay: &Overlay<TodoEvent<Todo>, Store>) {
///     // An overlay writes to memory: it has no lock to decide under.
///     let decision = overlay.decide();
/// }
/// ```
///
/// ```compile_fail
/// use prodrome::event::TodoEvent;
/// use prodrome::reference::Todo;
/// use prodrome_store::store::MemoryStore;
///
/// fn send(replica: &MemoryStore<TodoEvent<Todo>>) {
///     // A store in memory has no lock any other writer takes.
///     let decision = replica.decide();
/// }
/// ```
///
/// While it lives, read through it and not through the store: the store's
/// own reads wait for it, on this thread too.
pub struct Decision<'s, E: Schema, Pol> {
    pub(super) store: &'s EventStore<E, Pol>,
    pub(super) memory: MutexGuard<'s, Levelled<E>>,
    /// What this hold did to the record of heads.
    pub(super) record: Record,
    /// Whether the memory is level with `objects/`, so that the mark that
    /// the hold writes at its end is kept.
    pub(super) level: super::Level,
    pub(super) _locked: Option<File>,
}

/// The lock is let go after the record of heads is written, since the
/// fields drop after this. A record that cannot be written is left absent,
/// which every reader reads as "derive": the objects of the hold are in the
/// store, so the hold's writes stand.
impl<E: Schema, Pol> Drop for Decision<'_, E, Pol> {
    fn drop(&mut self) {
        let level = match self.record.finish(&self.store.root, &self.memory.heads()) {
            Ok(()) => self.level,
            // The `.gitignore` or the record not written can leave a temp.
            Err(_) => super::Level::Behind,
        };
        self.store.end_hold(&mut self.memory, level);
    }
}

impl<E: Schema, Pol: Policy<E>> Decision<'_, E, Pol> {
    /// Every object the store holds, as of the lock.
    #[must_use]
    pub fn dag(&self) -> &Arc<Dag<E>> {
        self.memory.dag()
    }

    /// The fold of every object the store holds ([`EventStore::folded`]).
    ///
    /// # Errors
    ///
    /// A cycle among what is held, which only a hash collision could make.
    pub fn folded(&mut self) -> Result<&Arc<Folded<E>>, ProdromeError> {
        self.memory.folded()
    }

    /// [`EventStore::append`] under this lock; the object is on disk,
    /// synced, when this returns.
    ///
    /// # Errors
    ///
    /// [`EventStore::append`]'s.
    pub fn append(&mut self, event: E) -> Result<Hash, ProdromeError> {
        let mut run = Run::Nothing;
        let name = self.decide(&mut run, event)?;
        self.place_run(run)?;
        Ok(name)
    }

    /// Append each event as [`Decision::append`] does, over the changes
    /// decided before it, and answer each event's name: the change written, or
    /// the twin that stands for it. Law 76: the run writes the objects that one
    /// append after another writes.
    ///
    /// # Errors
    ///
    /// [`Stopped`] at the first event refused, with the names of the placed
    /// events before it; or where the placement fails, with no names, and
    /// the objects renamed into place before the failure are in the store.
    pub fn append_all(
        &mut self,
        events: impl IntoIterator<Item = E>,
    ) -> Result<Vec<Hash>, Stopped> {
        let mut run = Run::Nothing;
        let mut names = Vec::new();
        let mut refusal = None;
        for event in events {
            match self.decide(&mut run, event) {
                Ok(name) => names.push(name),
                Err(why) => {
                    refusal = Some(why);
                    break;
                }
            }
        }
        self.place_run(run).map_err(|why| Stopped {
            placed: Vec::new(),
            why,
        })?;
        match refusal {
            None => Ok(names),
            Some(why) => Err(Stopped { placed: names, why }),
        }
    }

    /// One event of a run decided over the memory, and its name answered:
    /// the change, [`Decision::take`]n into `run`, or the twin that stands
    /// for it.
    fn decide(&mut self, run: &mut Run, event: E) -> Result<Hash, ProdromeError> {
        let (name, sealed) = self.memory.change(self.store.genesis.as_ref(), event)?;
        if let Some(printed) = sealed {
            self.take(run, printed)?;
        }
        Ok(name)
    }

    /// One object, sealed here or received, into `run`. Where the store
    /// keeps its name, in the history or waiting outside it, nothing is
    /// taken when what it keeps is the same object: the same bytes, or a
    /// husk of it, whose whole is never written back (SPEC §3). Other bytes
    /// under the name are a sha256 collision, and the object is refused
    /// rather than clobber them.
    /// Otherwise it is admitted to the memory, so that what is decided next
    /// sees it, and its print joins what `run` places. Before the first, the
    /// record of heads is removed, so that the memory is never ahead of the
    /// disk while a record is due.
    fn take(&mut self, run: &mut Run, (verified, print): Printed<E>) -> Result<(), ProdromeError> {
        let name = verified.name().clone();
        if self.memory.holds(&name) {
            return Ok(());
        }
        if self.memory.keeps(&name) {
            // Held outside the history, waiting for a parent: its husk, or
            // the same bytes, are already placed, and other bytes are a
            // collision.
            if self.memory.dag().husks().contains(&name) {
                return Ok(());
            }
            let path = self.store.object_path(&name);
            let held = fs::read(&path).map_err(|e| ProdromeError::io(&path, &e))?;
            if held == print {
                return Ok(());
            }
            return Err(ProdromeError::Store(format!(
                "object {} exists with different bytes — sha256 collision or corruption",
                name.to_hex()
            )));
        }
        match run {
            Run::Nothing => {
                let removal = self.record.remove(&self.store.root)?;
                self.record = removal.placing();
                *run = Run::Placing(removal, vec![(name, print)]);
            }
            Run::Placing(_, prints) => prints.push((name, print)),
        }
        self.memory.admit(&[], vec![(verified, None)]);
        Ok(())
    }

    /// The prints of `run` onto disk, in order, with one directory sync
    /// ([`EventStore::place`]), and each file then seen in the memory; the
    /// record of heads is due after. A placement that fails leaves the
    /// memory as a cold read of the files reads them (SPEC law 79): what the
    /// run admitted is forgotten, and the files are looked at again, since
    /// the objects renamed into place before the failure are in the store.
    /// The record stays removed for the rest of the hold.
    ///
    /// # Errors
    ///
    /// The placement's. Where `objects/` then cannot be listed either, the
    /// refusal names both, and the memory holds what it held before the run
    /// until the next look.
    fn place_run(&mut self, run: Run) -> Result<(), ProdromeError> {
        match run {
            Run::Nothing => Ok(()),
            Run::Placing(removal, prints) => {
                let placed = self
                    .store
                    .place(prints.iter().map(|(name, print)| (name, print.as_slice())));
                match placed {
                    Ok(()) => {
                        self.reseen(prints.into_iter().map(|(name, _)| name));
                        self.record = removal.placed();
                        Ok(())
                    }
                    Err(why) => {
                        // A temp can be left: the hold keeps no mark, so
                        // the next decision lists and removes it.
                        self.level = super::Level::Behind;
                        self.forget(prints);
                        match self.store.look(&mut self.memory) {
                            Ok(()) => Err(why),
                            Err(looked) => Err(ProdromeError::Store(format!(
                                "{why}; and objects/ was not listed after it: {looked}"
                            ))),
                        }
                    }
                }
            }
        }
    }

    /// What `run` admitted, forgotten, and nothing placed: a run given up
    /// before its placement.
    fn give_up(&mut self, run: Run) {
        match run {
            Run::Nothing => {}
            Run::Placing(_, prints) => self.forget(prints),
        }
    }

    /// The objects of a run's `prints`, admitted to the memory, forgotten.
    fn forget(&mut self, prints: Vec<(Hash, Vec<u8>)>) {
        let names: Vec<Hash> = prints.into_iter().map(|(name, _)| name).collect();
        self.memory.admit(&names, Vec::new());
    }

    /// [`EventStore::husk`] under this lock, in the files and in the memory;
    /// answers the names husked.
    ///
    /// # Errors
    ///
    /// A file not written or not renamed. The files renamed before it are
    /// husks, and the memory holds them so.
    pub fn husk(
        &mut self,
        names: impl IntoIterator<Item = Hash>,
    ) -> Result<Vec<Hash>, ProdromeError>
    where
        E: Husking,
    {
        let dag = self.memory.dag();
        let husks: Vec<(Hash, HuskObject<E>)> = names
            .into_iter()
            .filter(|name| !dag.husks().contains(name))
            .filter_map(|name| {
                let husk = match dag.get(&name)? {
                    Envelope::Change(change) => HuskObject::of(change),
                    Envelope::Sealed { .. }
                    | Envelope::Woven { .. }
                    | Envelope::Genesis(_)
                    | Envelope::Snapshot(_)
                    | Envelope::Signed(_)
                    | Envelope::KeyAdded(_)
                    | Envelope::KeyRevoked(_) => None,
                }?;
                Some((name, husk))
            })
            .collect();
        let dir = self.store.objects_dir();
        let prints: Vec<(PathBuf, Vec<u8>)> = husks
            .iter()
            .map(|(name, husk)| (self.store.object_path(name), husk.print().into_bytes()))
            .collect();
        let files: Vec<(PathBuf, &[u8])> = prints
            .iter()
            .map(|(path, bytes)| (path.clone(), bytes.as_slice()))
            .collect();
        let (renamed, failed) = match publish(&dir, &files, fault::seen) {
            Ok(()) => (husks.len(), None),
            Err(stopped) => (stopped.renamed, Some(stopped.why)),
        };
        let done: Vec<(Hash, HuskObject<E>)> = husks.into_iter().take(renamed).collect();
        let names = done.iter().map(|(name, _)| name.clone()).collect();
        let now = SystemTime::now();
        let husked = done
            .into_iter()
            .map(|(name, husk)| {
                let seen = Seen::of(fs::metadata(self.store.object_path(&name)).ok(), now);
                (name, husk, seen)
            })
            .collect();
        self.memory.husk(husked);
        let result = match failed {
            Some(why) => Err(why),
            None => Ok(names),
        };
        if result.is_err() {
            // A temp can be left: the hold keeps no mark, so the next
            // decision lists and removes it.
            self.level = super::Level::Behind;
        }
        result
    }
}

/// The objects of one admitted unit ([`Decision::admit`]), as they are
/// placed.
pub(super) enum Placement<E> {
    /// No object, or one: placed as a run places it.
    Loose(Vec<Printed<E>>),
    /// Two or more objects, placed after the record of their group.
    Grouped(Group, Vec<Printed<E>>),
}

/// What a run of appends places: nothing yet, or, once the record of heads
/// is removed, the print of each change decided, in order.
enum Run {
    Nothing,
    Placing(Removal, Vec<(Hash, Vec<u8>)>),
}

/// A run of appends that stopped ([`Decision::append_all`]): the names of
/// the events placed before it stopped, and why it stopped.
#[derive(Debug, Clone, PartialEq)]
pub struct Stopped {
    pub placed: Vec<Hash>,
    pub why: ProdromeError,
}

impl<E: Schema, Pol: Policy<E>> Decision<'_, E, Pol> {
    /// One object sealed here onto disk and into the memory, as a run of
    /// one takes and places it ([`Decision::take`]): content-addressed and
    /// idempotent, and nothing is read back.
    pub(super) fn write(&mut self, printed: Printed<E>) -> Result<Hash, ProdromeError> {
        let name = printed.0.name().clone();
        self.place(vec![printed])?;
        Ok(name)
    }

    /// Each object onto disk, parents first in the order given, and into
    /// the memory, as a run takes and places them. One that is refused
    /// gives the run up: nothing is placed, and the memory forgets what it
    /// admitted.
    pub(super) fn place(&mut self, taken: Vec<Printed<E>>) -> Result<(), ProdromeError> {
        let mut run = Run::Nothing;
        for printed in taken {
            if let Err(why) = self.take(&mut run, printed) {
                self.give_up(run);
                return Err(why);
            }
        }
        self.place_run(run)
    }

    /// The objects of `placement` onto disk and into the memory. A group's
    /// record goes first, after the record of heads is removed: it is
    /// placed durably, in `groups/`, and the memory takes it, so that each
    /// member waits as it is admitted until the last one is. Then the
    /// members are placed as a run places them, in name order: the record
    /// holds back every member until the last is placed, so the order among
    /// them does not change what a reader reads. A stop at any step leaves
    /// the record and some members, which every reading holds back (SPEC
    /// §3, "A group", law 134).
    pub(super) fn place_unit(&mut self, placement: Placement<E>) -> Result<(), ProdromeError> {
        let (group, taken) = match placement {
            Placement::Loose(taken) => return self.place(taken),
            Placement::Grouped(group, taken) => (group, taken),
        };
        let removal = self.record.remove(&self.store.root)?;
        self.record = removal.placing();
        if let Err(why) = fault::at(Step::Group).and_then(|()| self.store.put_group(&group)) {
            // A temp, or the record, can be left: the hold keeps no mark,
            // so the next read lists.
            self.level = super::Level::Behind;
            return Err(why);
        }
        let mut records = self.memory.records().clone();
        records.insert(group.name(), group);
        self.memory.regroup(records);
        let mut run = Run::Placing(removal, Vec::new());
        for printed in taken {
            if let Err(why) = self.take(&mut run, printed) {
                self.give_up(run);
                return Err(why);
            }
        }
        self.place_run(run)
    }

    /// Each of `names`, held, with its file as it is now seen.
    fn reseen(&mut self, names: impl IntoIterator<Item = Hash>) {
        let now = SystemTime::now();
        for name in names {
            let seen = Seen::of(fs::metadata(self.store.object_path(&name)).ok(), now);
            self.memory.reseen(&name, seen);
        }
    }
}
