//! Law 134: a store admits a group of objects whole or not at all, a unit
//! that it refuses leaves the store as it was, and no reading shows part of
//! a group, also after a write of the group that stopped at any step.
//!
//! The histories and the arriving objects are law 131's (`arriving.rs`):
//! objects of every shape that a rule of `verify` reads, so that a drawn
//! unit is often refused, for each reason that the check of arriving
//! objects gives. The store is a store of files at a declared schema.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use prodrome::dag::{Dag, Group};
use prodrome::declared::{Declaration, Declared};
use prodrome::event::{canonical_envelope, Envelope, Hash};
use prodrome::policy::Untrusted;
use prodrome::store::{Admission, EventStore, Sender, Unit, Why};
use proptest::prelude::*;

use crate::arriving::{a_draw, cut, policy, probes, Draw};
use crate::common::cases::cases;
use crate::store_laws::Scratch;

type Store = EventStore<Declared, Untrusted>;

/// A store at `root` that holds the files of `objects`, put there as
/// another program puts them, and that no handle has read.
fn seeded(root: &Path, schema: &Declaration, objects: &[(Hash, Envelope<Declared>)]) -> Store {
    for (name, object) in objects {
        put(root, "objects", name, canonical_envelope(object).as_bytes());
    }
    EventStore::at(root, policy(), schema.clone()).in_genesis(objects[0].0)
}

/// `bytes` as the file `<name>.py` of the directory `dir` of the store at
/// `root`.
fn put(root: &Path, dir: &str, name: &Hash, bytes: &[u8]) {
    let dir = root.join(dir);
    fs::create_dir_all(&dir).expect("the directory is made");
    fs::write(dir.join(format!("{}.py", name.to_hex())), bytes).expect("the file is written");
}

/// Every file under `root`, by its path within it, with its bytes, but the
/// mark of the last hold (`.writes`), which every hold of the lock writes
/// afresh, and the lock file, which every hold opens.
fn files(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).expect("lists").filter_map(Result::ok) {
            let path = entry.path();
            let within = path
                .strip_prefix(root)
                .expect("under the root")
                .to_string_lossy()
                .into_owned();
            if entry.file_type().expect("a type").is_dir() {
                found.insert(format!("{within}/"), Vec::new());
                pending.push(path);
            } else if within != ".writes" && within != ".lock" {
                found.insert(within, fs::read(&path).expect("reads"));
            }
        }
    }
    found
}

/// The unit of the arriving objects of a draw, `arriving`, after `drop`
/// takes one of them away; the prints that the post holds; and what the
/// check of arriving objects answers of the unit's objects that the
/// history lacks. `Drop::Print` keeps the object in the unit and takes its
/// print away; `Drop::Garble` puts bytes that are no object in place of
/// its print; `Drop::Member` takes the object and its print away, so the
/// rest can rest on it.
struct Posted {
    /// The objects before the cut, which the store holds.
    history: Vec<(Hash, Envelope<Declared>)>,
    unit: Unit,
    prints: BTreeMap<Hash, String>,
    /// Whether the post holds a readable print for every object of the
    /// unit that the history lacks, and the check refuses and finds nothing
    /// of them.
    sound: bool,
}

#[derive(Debug, Clone, Copy)]
enum Drop {
    Nothing,
    Print(usize),
    Garble(usize),
    Member(usize),
}

fn a_drop() -> impl Strategy<Value = Drop> {
    prop_oneof![
        4 => Just(Drop::Nothing),
        1 => (0usize..64).prop_map(Drop::Print),
        1 => (0usize..64).prop_map(Drop::Garble),
        1 => (0usize..64).prop_map(Drop::Member),
    ]
}

/// The unit that a writer posts of `draw`, or none where no object arrives.
fn posted(schema: &Declaration, draw: &Draw, drop: Drop) -> Option<Posted> {
    let (objects, at, mut arriving) = cut(schema, draw);
    let mut prints: BTreeMap<Hash, String> = arriving
        .iter()
        .map(|(name, object)| (*name, canonical_envelope(object)))
        .collect();
    let pick = |at: usize, arriving: &BTreeMap<Hash, Envelope<Declared>>| {
        arriving.keys().nth(at % arriving.len().max(1)).cloned()
    };
    let history: Dag<Declared> = objects[..at].iter().cloned().collect();
    let mut unreadable = false;
    match drop {
        Drop::Nothing => {}
        Drop::Print(at) => {
            if let Some(name) = pick(at, &arriving) {
                prints.remove(&name);
                unreadable = !history.objects().contains_key(&name);
            }
        }
        Drop::Garble(at) => {
            if let Some(name) = pick(at, &arriving) {
                prints.insert(name, "Garbled()".to_owned());
                unreadable = !history.objects().contains_key(&name);
            }
        }
        Drop::Member(at) => {
            if let Some(name) = pick(at, &arriving) {
                arriving.remove(&name);
                prints.remove(&name);
            }
        }
    }
    let members: BTreeSet<Hash> = arriving.keys().cloned().collect();
    let unit = match Group::new(members.clone()) {
        Ok(group) => Unit::Group(group),
        Err(_) => Unit::One(members.into_iter().next()?),
    };
    let new: BTreeMap<Hash, Envelope<Declared>> = arriving
        .into_iter()
        .filter(|(name, _)| !history.objects().contains_key(name))
        .filter(|(name, _)| prints.contains_key(name))
        .collect();
    let sound = !unreadable
        && history
            .would_find(&new, &policy())
            .is_ok_and(|found| found.is_empty());
    Some(Posted {
        history: objects[..at].to_vec(),
        unit,
        prints,
        sound,
    })
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 134: the store takes every object of a unit, or none. It takes
    /// a unit exactly when the post holds a print of each object that the
    /// history lacks, and the check of arriving objects (law 131) refuses
    /// and finds nothing of them; then a fresh handle reads every object
    /// of the unit in the history. A refusal names an object of the unit.
    #[test]
    fn a_unit_is_taken_whole_or_refused_whole(draw in a_draw(), drop in a_drop()) {
        let schema = probes();
        let Some(posted) = posted(&schema, &draw, drop) else {
            return Ok(());
        };
        let scratch = Scratch::new();
        let root = scratch.fresh();
        let store = seeded(&root, &schema, &posted.history);
        let answer = store
            .admit(&posted.prints, posted.unit.clone(), Sender::Stranger)
            .expect("the store is written");
        let read = EventStore::<Declared, Untrusted>::at(&root, policy(), schema.clone())
            .dag()
            .expect("reads");
        let members: Vec<&Hash> = posted.unit.members();
        match &answer {
            Admission::Taken(names) => {
                prop_assert!(posted.sound, "taken: {answer:?}");
                for member in &members {
                    prop_assert!(read.objects().contains_key(*member), "{member} is read");
                }
                for name in names {
                    prop_assert!(members.contains(&name), "{name} is of the unit");
                }
            }
            Admission::Refused(refused) => {
                prop_assert!(!posted.sound, "refused: {refused:?}");
                prop_assert_eq!(&refused.unit, &posted.unit);
                let object = match &refused.why {
                    Why::Missing(object) | Why::Unread { object, .. } => Some(*object),
                    Why::Found { finding, .. } => finding.object().cloned(),
                    Why::SecondHistory { arriving, .. } => Some(*arriving),
                    Why::Unordered(_) => None,
                };
                if let Some(object) = object {
                    prop_assert!(members.contains(&&object), "{object} is of the unit");
                }
                let held: BTreeSet<&Hash> = posted.history.iter().map(|(name, _)| name).collect();
                for member in members.iter().filter(|member| !held.contains(*member)) {
                    let file = root.join("objects").join(format!("{}.py", member.to_hex()));
                    prop_assert!(!file.exists(), "{member} is not placed");
                    prop_assert!(!read.objects().contains_key(*member), "{member} is not read");
                }
            }
        }
    }

    /// Law 134: a unit that the store refuses leaves every file of the
    /// store byte for byte as it was, but the mark of the last hold, which
    /// every hold of the lock writes afresh (SPEC §3).
    #[test]
    fn a_refused_unit_leaves_the_store_byte_identical(draw in a_draw(), drop in a_drop()) {
        let schema = probes();
        let Some(posted) = posted(&schema, &draw, drop) else {
            return Ok(());
        };
        let scratch = Scratch::new();
        let root = scratch.fresh();
        let store = seeded(&root, &schema, &posted.history);
        // One write first, so that the store's own files (the record of
        // heads, `.gitattributes`, `.gitignore`) are there before the post.
        store.record_heads().expect("records");
        let before = files(&root);
        let answer = store
            .admit(&posted.prints, posted.unit.clone(), Sender::Stranger)
            .expect("the store is written");
        if let Admission::Refused(_) = answer {
            prop_assert_eq!(files(&root), before);
        }
    }

    /// Law 134: a write of a group places its record before its first
    /// member, and a reader lists `objects/` before `groups/`, so a reader
    /// that finds a member finds the record. Every state that a reader can
    /// then find, a stop of the write included, is the history with the
    /// record and any members, or with neither. In each, a fresh handle,
    /// and a handle that had read the history before, read every member of
    /// the group in the history, or none: all of them only where every
    /// member is there. A later admission of the same group completes it.
    #[test]
    fn a_reading_shows_no_part_of_a_group(
        draw in a_draw(),
        recorded in any::<bool>(),
        there in prop::collection::vec(any::<bool>(), 16),
    ) {
        let schema = probes();
        let Some(posted) = posted(&schema, &draw, Drop::Nothing) else {
            return Ok(());
        };
        let scratch = Scratch::new();
        let root = scratch.fresh();
        let store = seeded(&root, &schema, &posted.history);
        let before = store.dag().expect("reads");
        let history: BTreeSet<&Hash> = posted.history.iter().map(|(name, _)| name).collect();
        // The record that an admission writes: the members that the
        // history lacks, where they are two or more.
        let new: BTreeSet<Hash> = posted
            .unit
            .members()
            .into_iter()
            .filter(|name| !history.contains(name))
            .cloned()
            .collect();
        let Ok(group) = Group::new(new.clone()) else {
            return Ok(());
        };
        let placed: Vec<&Hash> = new
            .iter()
            .zip(there.iter().cycle())
            .filter(|(_, &is)| recorded && is)
            .map(|(member, _)| member)
            .collect();
        if recorded {
            put(&root, "groups", &group.name(), group.print().as_bytes());
        }
        for member in &placed {
            put(&root, "objects", member, posted.prints[*member].as_bytes());
        }
        let whole = placed.len() == new.len();
        let fresh = EventStore::<Declared, Untrusted>::at(&root, policy(), schema.clone());
        for (handle, read) in [("fresh", fresh.dag()), ("incremental", store.dag())] {
            let read = read.expect("reads");
            let shown = new.iter().filter(|member| read.objects().contains_key(*member)).count();
            let expected = if whole { new.len() } else { 0 };
            prop_assert_eq!(shown, expected, "{}: {} placed of {}", handle, placed.len(), new.len());
            for name in before.objects().keys() {
                prop_assert!(read.objects().contains_key(name), "{handle}: the history stays");
            }
        }
        if posted.sound {
            let answer = store
                .admit(&posted.prints, posted.unit.clone(), Sender::Stranger)
                .expect("the store is written");
            prop_assert!(matches!(answer, Admission::Taken(_)), "{answer:?}");
            let read = store.dag().expect("reads");
            for member in &new {
                prop_assert!(read.objects().contains_key(member), "{member} completes");
            }
        }
    }
}
