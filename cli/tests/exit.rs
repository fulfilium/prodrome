//! The exit status of the binary, one test for each status.
//!
//! These tests start the binary: the status is made in `main`, and a test of
//! the library would not see it. Each test also reads the standard output and
//! the standard error, because a program that relies on a status relies on
//! what comes with it.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A new store, with one todo created and one completed.
fn a_store() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "prodrome-exit-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    let root_text = root.display().to_string();
    for args in [
        vec!["init", &root_text],
        vec![
            "add",
            "publish",
            "--body",
            "publish the crate",
            "--priority",
            "70",
            "--actor",
            "ada",
            "--at",
            "2026-09-08T09:00:00",
        ],
        vec![
            "add",
            "ship",
            "--body",
            "ship the cli",
            "--priority",
            "35",
            "--actor",
            "ada",
            "--at",
            "2026-09-09T09:00:00",
        ],
        vec![
            "done",
            "ship",
            "--actor",
            "ada",
            "--at",
            "2026-09-10T09:00:00",
        ],
    ] {
        let out = prodrome(&root, &args);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {out:?}");
    }
    root
}

fn prodrome(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_prodrome"))
        .args(args)
        .arg("--store")
        .arg(root)
        .env_remove("PRODROME_UNTRUSTED")
        .output()
        .expect("the binary starts")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("UTF-8")
}

/// Break the object that completes `ship`, so that the store does not verify.
fn damage(root: &Path) {
    let completed = std::fs::read_dir(root.join("objects"))
        .expect("lists")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| std::fs::read_to_string(path).is_ok_and(|text| text.contains("Completed(")))
        .expect("the completion is a file");
    let mut bytes = std::fs::read(&completed).expect("reads");
    bytes.push(b' ');
    std::fs::write(&completed, bytes).expect("damages");
}

/// 0: the answer is on the standard output, and the standard error is empty.
#[test]
fn status_0_is_an_answer() {
    let root = a_store();
    for args in [
        &["list", "--json"][..],
        &["show", "ship", "--json"][..],
        &["list"][..],
        &["show", "ship"][..],
        &["verify"][..],
    ] {
        let out = prodrome(&root, args);
        assert_eq!(out.status.code(), Some(0), "{args:?}");
        assert!(!out.stdout.is_empty(), "{args:?}");
        assert_eq!(text(&out.stderr), "", "{args:?}");
    }
}

/// 1: a verdict that failed. `verify` prints each finding, as it always did.
#[test]
fn status_1_is_a_verdict_that_failed() {
    let root = a_store();
    damage(&root);
    let out = prodrome(&root, &["verify"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(text(&out.stdout).contains("does not hash"));
}

/// 2: a refusal. Nothing is on the standard output.
#[test]
fn status_2_is_a_refusal() {
    let root = a_store();
    for args in [
        &["list", "--at", "yesterday"][..],
        &["list", "--json", "--at", "yesterday"][..],
        &["show", "Not An Id", "--json"][..],
    ] {
        let out = prodrome(&root, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert_eq!(text(&out.stdout), "", "{args:?}");
        assert!(text(&out.stderr).starts_with("prodrome: "), "{args:?}");
    }
}

/// 3: the store holds no such todo, with `--json` and without, and the
/// message is the one that the text mode has always printed.
#[test]
fn status_3_is_no_such_todo() {
    let root = a_store();
    for args in [&["show", "nope"][..], &["show", "nope", "--json"][..]] {
        let out = prodrome(&root, args);
        assert_eq!(out.status.code(), Some(3), "{args:?}");
        assert_eq!(text(&out.stdout), "", "{args:?}");
        assert_eq!(
            text(&out.stderr),
            "prodrome: no todo \"nope\" in this store\n",
            "{args:?}"
        );
    }
}

/// 4: the store does not verify. `--json` prints nothing and names what the
/// reading leaves out. The text mode prints its answer with the same notes on
/// the standard error, and its status is 0, as before.
#[test]
fn status_4_is_a_store_that_does_not_verify() {
    let root = a_store();
    damage(&root);
    for args in [&["list", "--json"][..], &["show", "ship", "--json"][..]] {
        let out = prodrome(&root, args);
        assert_eq!(out.status.code(), Some(4), "{args:?}");
        assert_eq!(text(&out.stdout), "", "{args:?}");
        assert!(
            text(&out.stderr).contains("does not hash to its filename"),
            "{args:?}"
        );
    }
    for args in [&["list"][..], &["show", "ship"][..]] {
        let out = prodrome(&root, args);
        assert_eq!(out.status.code(), Some(0), "{args:?}");
        assert!(!out.stdout.is_empty(), "{args:?}");
        assert!(text(&out.stderr).contains("left out"), "{args:?}");
    }
}

/// 3 is also the status of every write verb that names a todo the store does
/// not hold, and its message is the one these verbs always printed.
#[test]
fn status_3_is_also_a_write_on_no_such_todo() {
    let root = a_store();
    for args in [
        &["done", "nope", "--actor", "ada"][..],
        &["cancel", "nope", "--actor", "ada"][..],
        &["reopen", "nope", "--actor", "ada"][..],
        &["revise", "nope", "--priority", "10", "--actor", "ada"][..],
    ] {
        let out = prodrome(&root, args);
        assert_eq!(out.status.code(), Some(3), "{args:?}");
        assert_eq!(
            text(&out.stderr),
            "prodrome: no todo \"nope\" in this store\n",
            "{args:?}"
        );
    }
}

/// 4 is what `prodrome verify` says, and not only what a reading leaves out:
/// after `fsck` sets the damaged completion aside, the reading leaves nothing
/// out and reads `ship` as open, and `verify` still reports the file.
#[test]
fn status_4_follows_verify_after_fsck_sets_an_object_aside() {
    let root = a_store();
    damage(&root);
    assert_eq!(prodrome(&root, &["fsck"]).status.code(), Some(1));
    let verify = prodrome(&root, &["verify"]);
    assert_eq!(verify.status.code(), Some(1));
    for args in [&["list", "--json"][..], &["show", "ship", "--json"][..]] {
        let out = prodrome(&root, args);
        assert_eq!(out.status.code(), Some(4), "{args:?}");
        assert_eq!(text(&out.stdout), "", "{args:?}");
    }
    let listed = prodrome(&root, &["list"]);
    assert_eq!(listed.status.code(), Some(0));
    assert!(text(&listed.stdout).contains("ship"));
}

/// An unreadable store is reported before a missing todo, in every verb that
/// checks the todo. The file that holds the `Created` of `ship` is damaged,
/// so the store cannot say whether `ship` exists. A write refuses with 2, and
/// `show --json` says that the store does not verify, with 4. Neither says 3.
#[test]
fn an_unreadable_store_is_reported_before_no_such_todo() {
    let root = a_store();
    let created = std::fs::read_dir(root.join("objects"))
        .expect("lists")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| std::fs::read_to_string(path).is_ok_and(|text| text.contains("Created(")))
        .expect("the creation is a file");
    let mut bytes = std::fs::read(&created).expect("reads");
    bytes.push(b' ');
    std::fs::write(&created, bytes).expect("damages");

    for args in [
        &["done", "ship", "--actor", "ada"][..],
        &["done", "nope", "--actor", "ada"][..],
        &["cancel", "ship", "--actor", "ada"][..],
        &["link", "ship", "nope", "--done", "1", "--actor", "ada"][..],
        &["reopen", "ship", "--actor", "ada"][..],
        &["revise", "ship", "--priority", "10", "--actor", "ada"][..],
        &["add", "ship", "--body", "again", "--actor", "ada"][..],
    ] {
        let out = prodrome(&root, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert_eq!(text(&out.stdout), "", "{args:?}");
        assert!(
            text(&out.stderr).contains("a write refuses while the store leaves objects out"),
            "{args:?}"
        );
    }
    for args in [
        &["show", "ship", "--json"][..],
        &["show", "nope", "--json"][..],
    ] {
        assert_eq!(prodrome(&root, args).status.code(), Some(4), "{args:?}");
    }
}

/// A store that cannot be listed gives `verify` and `fsck` one finding, and
/// their status is 1, as their help says. `list` refuses with 2.
#[test]
fn verify_and_fsck_report_a_store_that_cannot_be_listed_with_1() {
    let root = a_store();
    let other = std::env::temp_dir().join(format!("prodrome-exit-file-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&other);
    std::fs::create_dir_all(&other).expect("creates");
    std::fs::write(other.join("objects"), "").expect("writes");
    drop(root);
    for verb in ["verify", "fsck"] {
        let out = prodrome(&other, &[verb]);
        assert_eq!(out.status.code(), Some(1), "{verb}");
        assert!(text(&out.stdout).contains("Not a directory"), "{verb}");
    }
    assert_eq!(prodrome(&other, &["list"]).status.code(), Some(2));
}
