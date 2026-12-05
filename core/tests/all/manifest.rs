//! The manifest `index.json` of a store, and what `verify` reports of it
//! (SPEC §3, "The manifest"; law 141).

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use prodrome::dag::Finding;
use prodrome::event::{Hash, TodoEvent};
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::store::EventStore;
use proptest::prelude::*;

type Store = EventStore<TodoEvent<Todo>, Untrusted>;

/// A fresh directory for one store.
fn scratch() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "prodrome-manifest-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(root.join("objects")).expect("creates the store");
    root
}

fn store(root: &Path) -> Store {
    Store::new(root, Untrusted::none())
}

/// The name that 32 bytes spell.
fn name(digest: [u8; 32]) -> Hash {
    Hash::of_digest(digest)
}

/// A file of `objects/` under `name`. Its bytes are not the object of the
/// name, which the manifest does not read.
fn put(root: &Path, name: &Hash) {
    fs::write(root.join("objects").join(format!("{name}.py")), b"bytes").expect("writes");
}

fn remove(root: &Path, name: &Hash) {
    fs::remove_file(root.join("objects").join(format!("{name}.py"))).expect("removes");
}

fn manifest_text(root: &Path) -> String {
    fs::read_to_string(root.join("index.json")).expect("reads the manifest")
}

/// The findings about the manifest, and the findings about everything else.
fn split(root: &Path) -> (Vec<Finding>, Vec<Finding>) {
    store(root).verify().into_iter().partition(|finding| {
        matches!(
            finding,
            Finding::Manifest(_) | Finding::Unlisted(_) | Finding::Unheld(_)
        )
    })
}

/// The file the manifest should be for `names`, written out with no help
/// from the store: the names as text, sorted as text.
fn expected(names: &BTreeSet<Hash>) -> String {
    let mut texts: Vec<String> = names.iter().map(|n| format!("\"{n}\"")).collect();
    texts.sort();
    format!("[{}]\n", texts.join(","))
}

fn names() -> impl Strategy<Value = BTreeSet<Hash>> {
    proptest::collection::btree_set(any::<[u8; 32]>().prop_map(name), 0..8)
}

proptest! {
    #![proptest_config(crate::common::cases::cases(64))]

    /// Law 141: the manifest and `verify` agree on the files of `objects/`.
    #[test]
    fn law_141_the_manifest_and_verify_agree_on_the_files_of_objects(
        first in names(), added in names(), removed in proptest::collection::vec(any::<bool>(), 8),
        text in "[ -~]{0,16}",
    ) {
        let root = scratch();
        for held in &first {
            put(&root, held);
        }
        let (_, others) = split(&root);
        let store = store(&root);

        // The file is the sorted array of the names, in the exact bytes.
        prop_assert_eq!(store.manifest().expect("writes"), first.len());
        prop_assert_eq!(manifest_text(&root), expected(&first));
        let (about, after) = split(&root);
        prop_assert_eq!(about, Vec::new());
        prop_assert_eq!(&after, &others);

        // Each added file is unlisted, and nothing else is found of the file.
        let added: BTreeSet<Hash> = added.difference(&first).cloned().collect();
        for held in &added {
            put(&root, held);
        }
        let (about, _) = split(&root);
        let unlisted: Vec<Finding> = added.iter().cloned().map(Finding::Unlisted).collect();
        prop_assert_eq!(about, unlisted);
        store.manifest().expect("writes");

        // Each removed file is unheld.
        let gone: BTreeSet<Hash> = first
            .iter()
            .zip(&removed)
            .filter(|(_, gone)| **gone)
            .map(|(held, _)| held.clone())
            .collect();
        for held in &gone {
            remove(&root, held);
        }
        let (about, _) = split(&root);
        let unheld: Vec<Finding> = gone.iter().cloned().map(Finding::Unheld).collect();
        prop_assert_eq!(about, unheld);

        // A file that is no array of names is one finding.
        fs::write(root.join("index.json"), format!("{{\"{text}\":1}}")).expect("writes");
        let (about, _) = split(&root);
        prop_assert!(matches!(about.as_slice(), [Finding::Manifest(_)]), "{about:?}");
        fs::remove_dir_all(&root).expect("removes the store");
    }
}

/// A store with no `index.json` has no finding about it, and a store whose
/// manifest was just written has none either.
#[test]
fn a_store_with_no_manifest_verifies_as_before() {
    let root = scratch();
    let store = store(&root);
    store.init("notes").expect("writes the genesis");
    assert_eq!(store.verify(), Vec::new());
    assert_eq!(store.manifest().expect("writes"), 1);
    assert_eq!(store.verify(), Vec::new());
    fs::remove_file(root.join("index.json")).expect("removes");
    assert_eq!(store.verify(), Vec::new());
    fs::remove_dir_all(&root).expect("removes the store");
}

/// A manifest that lists a name twice, or out of order, reads as the set
/// of its names.
#[test]
fn the_order_and_the_repeats_of_the_array_carry_no_meaning() {
    let root = scratch();
    let (a, b) = (name([1; 32]), name([2; 32]));
    put(&root, &a);
    put(&root, &b);
    fs::write(
        root.join("index.json"),
        format!("[\"{b}\", \"{a}\", \"{b}\"]"),
    )
    .expect("writes");
    assert_eq!(split(&root).0, Vec::new());
    fs::remove_dir_all(&root).expect("removes the store");
}

/// A name that is not 64 lowercase hex digits makes the file no manifest.
#[test]
fn a_name_that_is_no_object_name_is_a_manifest_finding() {
    let root = scratch();
    fs::write(root.join("index.json"), "[\"ABC\"]").expect("writes");
    assert!(matches!(split(&root).0.as_slice(), [Finding::Manifest(_)]));
    fs::remove_dir_all(&root).expect("removes the store");
}
