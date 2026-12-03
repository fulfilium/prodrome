//! The one order in which the store makes a file appear under its name.
//!
//! A reader learns a name by listing a directory of the store. So a name
//! must not appear before the file under it is complete and on disk. Every
//! writer of a name in `objects/`, in `groups/` or in the root goes through
//! [`publish`], and [`publish`] runs these steps in this order:
//!
//! 1. Write the bytes of every file into a temp file in the directory. A
//!    temp file has a name that is no object's name ([`super::is_temp`]).
//! 2. Make the bytes of every temp file durable: one sync for each file, or
//!    one sync of the file system for a large batch ([`Staged`]).
//! 3. Rename each temp file to its name, in the order given.
//! 4. Sync the directory, so that the renames are durable.
//!
//! A stop between two steps leaves temp files and the names renamed so
//! far. Each of these names has the whole content, because step 2 ended
//! before step 3 began. SPEC law 138 states this and tests it at each step.
//!
//! Two files of the store are not written here. The record of heads
//! (`.heads`) and the mark of the last hold (`.writes`) hold no name of a
//! file that they wait for. The record names objects that every writer
//! places first (`record.rs`), and a reader that finds a record cut short
//! reads none (SPEC laws 61 and 65).

use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use super::fault::{Cut, Step};
use super::{make_dir, sync_dir, temp_name};
use prodrome_data::literal::ProdromeError;

/// A [`publish`] that stopped: how many files it had renamed to their
/// names, and why it stopped. The files before that count are in place,
/// each whole. The files after it are not, and their temps are removed.
#[derive(Debug)]
pub(super) struct Interrupted {
    pub(super) renamed: usize,
    pub(super) why: ProdromeError,
}

/// Make each of `files`, a path in `dir` and the bytes of its file, appear
/// under its path, in the order of the list. `cut` is called before each
/// step, and a step that it refuses does not run ([`Cut`]).
///
/// An empty list writes nothing and syncs nothing.
///
/// A rename that fails after others succeeded syncs `dir` once, so that the
/// names a reader can see are the names that survive a power loss.
///
/// # Errors
///
/// The first step that fails or that `cut` refuses.
pub(super) fn publish(dir: &Path, files: &[(PathBuf, &[u8])], cut: Cut) -> Result<(), Interrupted> {
    if files.is_empty() {
        return Ok(());
    }
    let staging = Staged::begin(dir, files.len());
    let mut staged: Vec<PathBuf> = Vec::new();
    for (at, (_, bytes)) in files.iter().enumerate() {
        match cut(Step::Stage(at)).and_then(|()| staging.stage(dir, bytes)) {
            Ok(temp) => staged.push(temp),
            Err(why) => {
                unstage(&staged);
                return Err(Interrupted { renamed: 0, why });
            }
        }
    }
    if let Err(why) = cut(Step::Sync).and_then(|()| staging.sync(dir)) {
        unstage(&staged);
        return Err(Interrupted { renamed: 0, why });
    }
    for (at, (temp, (path, _))) in staged.iter().zip(files).enumerate() {
        if let Err(why) = cut(Step::Rename(at)).and_then(|()| rename_into(temp, path)) {
            unstage(&staged[at..]);
            if at > 0 {
                let _ = sync_dir(dir);
            }
            return Err(Interrupted { renamed: at, why });
        }
    }
    cut(Step::SyncDir)
        .and_then(|()| sync_dir(dir))
        .map_err(|why| Interrupted {
            renamed: files.len(),
            why,
        })
}

/// `bytes` at `path`, as a batch of one file ([`publish`]); the directory
/// of `path` is made if it is missing.
///
/// # Errors
///
/// A step that fails.
pub(super) fn put_durably(path: &Path, bytes: &[u8]) -> Result<(), ProdromeError> {
    let dir = path.parent().unwrap_or(Path::new("."));
    make_dir(dir)?;
    publish(dir, &[(path.to_path_buf(), bytes)], super::fault::seen).map_err(|stopped| stopped.why)
}

/// Bytes into a fresh temp file in `dir`, synced to disk: the first half of
/// a durable write, and all a crash before the rename leaves behind. The
/// two steps of [`Written`].
pub(super) fn stage(dir: &Path, bytes: &[u8]) -> Result<PathBuf, ProdromeError> {
    Written::into(dir, bytes)?.sync()
}

/// How a batch of temp files in one directory is made durable before the
/// first of them is renamed: by one sync of the file system, or by a sync
/// of each file. [`Staged::begin`] chooses.
enum Staged {
    /// One `syncfs` through `handle`, a handle on the directory opened
    /// before the first byte is staged. Each temp is closed once its bytes
    /// are written, so a batch holds one descriptor however long it is.
    OneSync { handle: File },
    /// Each temp synced as it is staged, by `fsync` (on macOS,
    /// `F_FULLFSYNC`), which reports the errors of that file.
    EachFile,
}

/// The size of a batch from which one sync costs less than a sync of each
/// file, also where another program has data on the file system that is
/// not yet synced. On the generated store of 50,000 objects (ext4, a virtual
/// disk), a sync of each file costs about 0.33 ms a print. One `syncfs`
/// costs about 1 ms with nothing else to write, and about 150 ms where
/// another program has 64 MiB to write, whatever the batch. The gain with
/// nothing else to write equals the loss under that load at about 240
/// prints.
const ONE_SYNC_FROM: usize = 256;

impl Staged {
    /// The way for a batch of `len` prints in `dir`: one sync where the
    /// batch is at least [`ONE_SYNC_FROM`], the kernel's `syncfs` reports
    /// a lost write, and the file system is one where an answer of success
    /// from `syncfs` leaves every staged byte durable ([`syncfs`]); a sync
    /// of each file everywhere else. Where `dir` cannot be opened, each
    /// file is synced, and the staging then says why it fails.
    fn begin(dir: &Path, len: usize) -> Staged {
        #[cfg(target_os = "linux")]
        if len >= ONE_SYNC_FROM {
            if let Ok(handle) = File::open(dir) {
                if super::syncfs::stands_for_each_file(&handle) {
                    return Staged::OneSync { handle };
                }
            }
        }
        let _ = (dir, len);
        Staged::EachFile
    }

    /// `bytes` in a fresh temp file in `dir`, closed where one sync follows
    /// and synced where each file is: its path.
    pub(super) fn stage(&self, dir: &Path, bytes: &[u8]) -> Result<PathBuf, ProdromeError> {
        match self {
            Staged::OneSync { .. } => Ok(Written::into(dir, bytes)?.temp),
            Staged::EachFile => stage(dir, bytes),
        }
    }

    /// Every staged byte durable. One `syncfs` reports every error of
    /// writeback on the file system after its handle was opened, which may
    /// be another program's write: then the batch is not placed.
    fn sync(self, dir: &Path) -> Result<(), ProdromeError> {
        match self {
            Staged::OneSync { handle } => {
                #[cfg(target_os = "linux")]
                return rustix::fs::syncfs(&handle).map_err(|error| {
                    ProdromeError::Store(format!(
                        "the batch was not placed: syncfs on {} reported an error of writeback \
                         on the file system, which may be another program's write: {}",
                        dir.display(),
                        std::io::Error::from(error)
                    ))
                });
                #[cfg(not(target_os = "linux"))]
                {
                    let _ = (handle, dir);
                    Ok(())
                }
            }
            Staged::EachFile => Ok(()),
        }
    }
}

/// The temps of a batch that is not placed, removed: what a staging or a
/// sync that failed made. A temp that cannot be removed is removed by the
/// next hold ([`super::EventStore::sweep`]).
fn unstage(staged: &[PathBuf]) {
    for temp in staged {
        let _ = fs::remove_file(temp);
    }
}

/// A temp file written and not yet synced: the first step of a durable
/// write. Each step is a value, so a stop between any two can be made and
/// read (SPEC law 75).
///
/// The name is RANDOM and the file is created EXCLUSIVELY, never a fixed
/// `<name>.tmp`: two writers placing the same object would otherwise write
/// into one temp together, and one of them rename the other's half. A temp
/// is not named like an object, so no read takes it for one.
pub(super) struct Written {
    pub(super) temp: PathBuf,
    file: File,
}

impl Written {
    /// `bytes` written into a fresh temp file in `dir`.
    pub(super) fn into(dir: &Path, bytes: &[u8]) -> Result<Written, ProdromeError> {
        loop {
            let temp = dir.join(temp_name());
            match File::options().write(true).create_new(true).open(&temp) {
                Ok(mut file) => {
                    file.write_all(bytes)
                        .map_err(|e| ProdromeError::io(&temp, &e))?;
                    return Ok(Written { temp, file });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(ProdromeError::io(&temp, &error)),
            }
        }
    }

    /// The temp synced to disk, the second step: its path, which the
    /// caller renames into place.
    pub(super) fn sync(self) -> Result<PathBuf, ProdromeError> {
        self.file
            .sync_all()
            .map_err(|e| ProdromeError::io(&self.temp, &e))?;
        Ok(self.temp)
    }
}

/// `from` renamed to `to`, and `to`'s directory synced when it is not
/// `from`'s, whose sync the caller owes (one per batch).
pub(super) fn rename_into(from: &Path, to: &Path) -> Result<(), ProdromeError> {
    fs::rename(from, to).map_err(|e| ProdromeError::io(from, &e))?;
    match to.parent() {
        Some(dir) if Some(dir) != from.parent() => sync_dir(dir),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    //! SPEC law 138, at each step of the writes of generated histories.

    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;
    use std::rc::Rc;

    use proptest::prelude::*;

    use super::super::fault::{self, Step};
    use super::super::record;
    use super::super::tests::{at, roster, scratch};
    use super::publish;
    use crate::store::{sync, EventStore, Replica, Sender, Unit};
    use prodrome::event::{mk_reopened, Hash, TodoEvent};
    use prodrome::reference::Todo;
    use prodrome_dag::dag::Group;

    type Event = TodoEvent<Todo>;
    type Store = EventStore<Event>;

    /// May `step` follow `prev` in the writes of one hold? The steps of one
    /// [`publish`] run in the order stage, sync, rename, sync of the
    /// directory, and the record of heads is written only where the hold
    /// placed nothing or after a sync of a directory.
    fn follows(prev: Option<Step>, step: Step) -> bool {
        match prev {
            None | Some(Step::SyncDir | Step::Heads) => {
                matches!(step, Step::Stage(0) | Step::Group | Step::Heads)
            }
            Some(Step::Group) => step == Step::Stage(0),
            Some(Step::Stage(done)) => step == Step::Stage(done + 1) || step == Step::Sync,
            Some(Step::Sync) => step == Step::Rename(0),
            Some(Step::Rename(done)) => step == Step::Rename(done + 1) || step == Step::SyncDir,
        }
    }

    /// The names that a reader of the files at `root` can learn, and cannot
    /// resolve to the whole content: an entry of `objects/` that reads as no
    /// object, a tip of the record of heads that is not an object, a record
    /// of a group that does not read, and a member of a group shown in the
    /// history before every member is there. `reader` is a handle that has
    /// read the store before.
    fn unresolved(root: &Path, reader: &Store) -> Vec<String> {
        let fresh = Store::new(root, roster());
        let mut found = Vec::new();
        for handle in [&fresh, reader] {
            let dag = handle.dag().expect("a store lists");
            found.extend(
                dag.unread()
                    .iter()
                    .map(|(name, why)| format!("objects/{name} is unread: {why:?}")),
            );
            for tip in handle.heads().expect("heads read").tips() {
                if handle.load(tip).is_err() {
                    found.push(format!("the heads name {tip}, which does not load"));
                }
            }
        }
        if let Some(recorded) = record::read(root) {
            for tip in recorded.tips() {
                if fresh.load(tip).is_err() {
                    found.push(format!(".heads names {tip}, which does not load"));
                }
            }
        }
        let held = fresh.dag().expect("a store lists");
        for entry in fs::read_dir(root.join("groups"))
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
        {
            let file = entry.file_name().to_string_lossy().into_owned();
            let Some(Ok(name)) = file.strip_suffix(".py").map(Hash::new) else {
                continue;
            };
            let group = fs::read(entry.path())
                .map_err(|e| e.to_string())
                .and_then(|bytes| Group::read(&name, &bytes).map_err(|e| e.to_string()));
            match group {
                Err(why) => found.push(format!("groups/{file} does not read: {why}")),
                Ok(group) => {
                    let shown = group
                        .members()
                        .iter()
                        .filter(|member| held.objects().contains_key(*member))
                        .count();
                    let present = group
                        .members()
                        .iter()
                        .filter(|member| root.join("objects").join(format!("{member}.py")).exists())
                        .count();
                    if shown > 0 && present < group.members().len() {
                        found.push(format!("groups/{file} is shown with {present} members"));
                    }
                }
            }
        }
        found
    }

    /// One write of a generated script.
    #[derive(Debug, Clone)]
    enum Write {
        /// One event, appended.
        Append,
        /// This many events, appended as one run.
        Run(usize),
        /// This many new objects of another store, adopted.
        Adopt(usize),
        /// This many new objects of another store, admitted as one group.
        Group(usize),
    }

    fn a_write() -> impl Strategy<Value = Write> {
        prop_oneof![
            2 => Just(Write::Append),
            2 => (1usize..4).prop_map(Write::Run),
            2 => (1usize..4).prop_map(Write::Adopt),
            3 => (2usize..5).prop_map(Write::Group),
        ]
    }

    /// A step at which the write fails, or none.
    fn a_fault() -> impl Strategy<Value = Option<Step>> {
        prop::option::of(prop_oneof![
            Just(Step::Group),
            (0usize..4).prop_map(Step::Stage),
            Just(Step::Sync),
            (0usize..4).prop_map(Step::Rename),
            Just(Step::SyncDir),
        ])
    }

    /// Run the writes of `script` on a store of files, each cut by its
    /// fault. Before each step of each write, and after each write, look at
    /// the files as a second reader does, and check the names it can learn
    /// ([`unresolved`]) and the order of the steps ([`follows`]). The
    /// answer is every violation.
    fn violations(script: &[(Write, Option<Step>)]) -> Vec<String> {
        let source = Store::new(scratch("names-source"), roster());
        let genesis = source.init("names").expect("begins");
        let store = Store::new(scratch("names-store"), roster());
        store
            .adopt(&source, &genesis, Sender::Stranger)
            .expect("adopts");
        let root = store.root().to_path_buf();
        let reader = Store::new(&root, roster());
        let trace: Rc<RefCell<Vec<Step>>> = Rc::default();
        let found: Rc<RefCell<Vec<String>>> = Rc::default();
        let look: fault::Look = {
            let (root, reader) = (root.clone(), reader.clone());
            let (trace, found) = (Rc::clone(&trace), Rc::clone(&found));
            Rc::new(move |step| {
                if !follows(trace.borrow().last().copied(), step) {
                    found
                        .borrow_mut()
                        .push(format!("{step:?} after {:?}", trace.borrow().last()));
                }
                trace.borrow_mut().push(step);
                found.borrow_mut().extend(
                    unresolved(&root, &reader)
                        .into_iter()
                        .map(|why| format!("before {step:?}: {why}")),
                );
            })
        };
        let next = std::cell::Cell::new(0u32);
        let event = || -> Event {
            next.set(next.get() + 1);
            mk_reopened(
                &format!("todo-{}", next.get()),
                at(1 + next.get() % 28),
                "ada",
                "",
            )
            .expect("a valid event")
        };
        fault::inject(None);
        fault::look(None);
        for (write, fault) in script {
            trace.borrow_mut().clear();
            // The new objects of the other store, written before the cut.
            let new: Vec<Hash> = match write {
                Write::Adopt(n) | Write::Group(n) => {
                    sync(&source, &store, Sender::Stranger).expect("syncs");
                    (0..*n)
                        .map(|_| source.append(event()).expect("appends"))
                        .collect()
                }
                Write::Append | Write::Run(_) => Vec::new(),
            };
            fault::look(Some(Rc::clone(&look)));
            fault::inject(*fault);
            match write {
                Write::Append => drop(store.append(event())),
                Write::Run(n) => drop(store.append_all((0..*n).map(|_| event()))),
                Write::Adopt(_) => drop(sync(&source, &store, Sender::Stranger)),
                Write::Group(_) => {
                    let prints: BTreeMap<Hash, String> = new
                        .iter()
                        .map(|name| {
                            let bytes = source.kept(name).expect("kept");
                            (name.clone(), String::from_utf8(bytes).expect("text"))
                        })
                        .collect();
                    let group = Group::new(new.into_iter().collect()).expect("two or more");
                    drop(store.admit(&prints, Unit::Group(group), Sender::Stranger));
                }
            }
            fault::inject(None);
            fault::look(None);
            found.borrow_mut().extend(
                unresolved(&root, &reader)
                    .into_iter()
                    .map(|why| format!("after {write:?} cut at {fault:?}: {why}")),
            );
        }
        let _ = fs::remove_dir_all(&root);
        let _ = fs::remove_dir_all(source.root());
        found.take()
    }

    proptest! {
        #![proptest_config(crate::cases::cases(64))]

        /// Law 138: a reader learns a name only where its content is whole.
        /// A script of appends, runs, adoptions and groups is written to a
        /// store of files, each write cut by a fault at a step or not. At
        /// each step of each write, and after it, a fresh handle and a
        /// handle that read the store before find every entry of `objects/`
        /// to be an object, every tip of the record of heads to load, every
        /// record of a group to read, and no member of a group in the
        /// history before all of them are there. The steps of each write
        /// follow the order of [`publish`], and the record of heads is
        /// written after the last sync of a directory.
        #[test]
        fn a_name_appears_only_where_its_content_is_whole(
            script in prop::collection::vec((a_write(), a_fault()), 1..6)
        ) {
            prop_assert_eq!(violations(&script), Vec::<String>::new());
        }
    }

    /// A batch of no files touches nothing, not even a directory that is
    /// missing.
    #[test]
    fn a_batch_of_no_files_syncs_nothing() {
        let dir = scratch("empty-batch");
        publish(&dir, &[], fault::seen).expect("an empty batch is nothing");
        assert!(!dir.exists());
    }

    /// The order of [`follows`] refuses a rename before the sync of the
    /// bytes, a sync before the last stage's turn, and a record of heads in
    /// the middle of a batch.
    #[test]
    fn the_order_refuses_a_name_before_its_bytes_are_synced() {
        let steps = |trace: &[Step]| {
            trace
                .iter()
                .enumerate()
                .all(|(at, step)| follows(at.checked_sub(1).map(|before| trace[before]), *step))
        };
        let whole = [
            Step::Stage(0),
            Step::Stage(1),
            Step::Sync,
            Step::Rename(0),
            Step::Rename(1),
            Step::SyncDir,
            Step::Heads,
        ];
        assert!(steps(&whole));
        for bad in [
            vec![Step::Stage(0), Step::Rename(0)],
            vec![Step::Stage(0), Step::Sync, Step::Rename(1)],
            vec![Step::Stage(0), Step::Heads],
            vec![Step::Stage(0), Step::Sync, Step::Rename(0), Step::Heads],
            vec![Step::Rename(0)],
        ] {
            assert!(!steps(&bad), "{bad:?}");
        }
    }
}
