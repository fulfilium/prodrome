//! The pull request check on the roadmap store,
//! `.github/scripts/verify-roadmap.sh`, run over fixture stores.
//!
//! The CI runs the script with the binary that a pull request builds and the
//! store on the `roadmap-data` branch. These tests run it with the binary of
//! this build and stores that they make. Each fixture holds only the files
//! that a git checkout of a store holds, and not the local files `.writes`
//! and `.heads`, because a store's `.gitignore` names those.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A new empty directory for one test.
fn a_directory() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "prodrome-roadmap-check-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("makes the directory");
    root
}

fn prodrome(args: &[&str]) {
    let out = Command::new(env!("CARGO_BIN_EXE_prodrome"))
        .args(args)
        .env_remove("PRODROME_UNTRUSTED")
        .output()
        .expect("the binary starts");
    assert_eq!(out.status.code(), Some(0), "{args:?}: {out:?}");
}

/// A store with one item, written by `ada`, as a fresh checkout holds it.
fn a_checkout() -> PathBuf {
    let written = a_directory().join("written");
    let text = written.display().to_string();
    prodrome(&["init", &text]);
    prodrome(&[
        "add",
        "publish",
        "--store",
        &text,
        "--body",
        "publish the crate",
        "--priority",
        "70",
        "--actor",
        "ada",
        "--at",
        "2026-09-08T09:00:00",
    ]);
    let checkout = written.with_file_name("checkout");
    copy(&written, &checkout);
    for local in [".writes", ".heads"] {
        std::fs::remove_file(checkout.join(local)).expect("the write made the local file");
    }
    checkout
}

fn copy(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("makes the directory");
    for entry in std::fs::read_dir(from).expect("lists") {
        let entry = entry.expect("an entry");
        let path = entry.path();
        if path.is_dir() {
            copy(&path, &to.join(entry.file_name()));
        } else {
            std::fs::copy(&path, to.join(entry.file_name())).expect("copies");
        }
    }
}

/// Each file below `root`, by its path, with its bytes.
fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut left = vec![root.to_path_buf()];
    while let Some(dir) = left.pop() {
        for entry in std::fs::read_dir(&dir).expect("lists") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                left.push(path);
            } else {
                let bytes = std::fs::read(&path).expect("reads");
                found.insert(path, bytes);
            }
        }
    }
    found
}

/// Run the script over `store`, and check that it wrote nothing to `store`.
fn check(store: &Path) -> Output {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/scripts/verify-roadmap.sh");
    let before = files(store);
    let out = Command::new("bash")
        .arg(script)
        .arg(env!("CARGO_BIN_EXE_prodrome"))
        .arg(store)
        .env_remove("PRODROME_UNTRUSTED")
        .output()
        .expect("bash starts");
    assert_eq!(files(store), before, "the check changed the store");
    out
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("UTF-8")
}

/// A store that verifies as checked out and after a write passes the check.
#[test]
fn a_store_that_verifies_passes() {
    let out = check(&a_checkout());
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(!text(&out.stdout).contains("::error::"), "{out:?}");
}

/// A store whose `.gitignore` does not name `/.writes` verifies as a fresh
/// checkout holds it, because the checkout has no `.writes`. The check fails
/// all the same, because the copy that takes a write fails `verify` (law 81).
/// The output names the finding and the state.
#[test]
fn a_store_that_fails_only_after_a_write_fails_the_check() {
    let store = a_checkout();
    std::fs::write(store.join(".gitignore"), "/.heads\n").expect("writes");
    let out = check(&store);
    let said = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(said.contains("add the line /.writes"), "{said}");
    assert!(
        said.contains("::error::prodrome verify refused the store")
            && said.contains("after one write"),
        "{said}"
    );
}

/// A store with an object that does not hash to its filename fails the check
/// as a fresh checkout holds it, before any write.
#[test]
fn a_damaged_store_fails_as_checked_out() {
    let store = a_checkout();
    let object = std::fs::read_dir(store.join("objects"))
        .expect("lists")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| std::fs::read_to_string(path).is_ok_and(|text| text.contains("Created(")))
        .expect("the item's creation is a file");
    let mut bytes = std::fs::read(&object).expect("reads");
    bytes.push(b' ');
    std::fs::write(&object, bytes).expect("damages");
    let out = check(&store);
    let said = text(&out.stdout);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(said.contains("does not hash"), "{said}");
    assert!(said.contains("as a fresh checkout holds it"), "{said}");
    assert!(!said.contains("after one write"), "{said}");
}
