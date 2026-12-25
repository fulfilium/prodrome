//! The verbs, driven end to end against a store on disk.
//!
//! Through `Cli::try_parse_from` and never through a spawned process: the
//! command line's grammar is part of what is being tested, and the answer is a
//! value the library returned rather than bytes scraped off a pipe.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use prodrome::event::{canonical_envelope, mk_created, mk_sealed, mk_spec_revised, seal_hash};
use prodrome::event::{
    mk_effects_revised, Bound, Effects, Level, Likelihood, Move, TodoEvent, TodoId,
};
use prodrome::fpl::{mk_flat, mk_ref};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::mk_authored;
use prodrome::reference::Todo;
use prodrome::store::{EventStore, Sender};
use prodrome_cli::command::Cli;
use prodrome_cli::{run, Outcome};

use clap::Parser;

#[path = "../../core/tests/common/cases.rs"]
mod cases;

/// A program that writes a store of todos at the todo schema alone. The
/// command line opens each directory that it writes at the todo schema
/// composed with definitions, and a directory that holds no `Defined` reads
/// alike at both (SPEC law 110).
type Store = EventStore<TodoEvent<Todo>, Untrusted>;

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn a_store() -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "prodrome-cli-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&root);
    root
}

/// One invocation. `--store` is always named, because a test that fell back to
/// `./roadmap` would be reading the repository's own store.
fn prodrome(root: &Path, args: &[&str]) -> Result<Outcome, prodrome_cli::Error> {
    let mut argv: Vec<String> = vec!["prodrome".to_owned()];
    argv.extend(args.iter().map(|arg| (*arg).to_owned()));
    argv.push("--store".to_owned());
    argv.push(root.display().to_string());
    run(&Cli::try_parse_from(argv).expect("the arguments parse"))
}

fn said(root: &Path, args: &[&str]) -> String {
    prodrome(root, args).expect("the verb answers").text
}

/// A seeded store: two todos, one of them completed, all of it backdated so
/// the time-machine assertions below have a past to ask about.
fn seeded() -> PathBuf {
    let root = a_store();
    said(&root, &["init", &root.display().to_string()]);
    said(
        &root,
        &[
            "add",
            "publish",
            "--body",
            "publish the crate",
            "--priority",
            "70",
            "--actor",
            "bob",
            "--at",
            "2026-09-08T09:00:00",
        ],
    );
    said(
        &root,
        &[
            "add",
            "ship-the-cli",
            "--body",
            "a command line over a store",
            "--detail",
            "the verbs, and a roadmap seeded with them",
            "--priority",
            "35",
            "--actor",
            "bob",
            "--at",
            "2026-09-09T09:00:00",
        ],
    );
    said(
        &root,
        &[
            "done",
            "ship-the-cli",
            "--actor",
            "bob",
            "--at",
            "2026-09-10T09:00:00",
        ],
    );
    root
}

#[test]
fn init_makes_a_store_once() {
    let root = a_store();
    let dir = root.display().to_string();
    assert!(said(&root, &["init", &dir]).contains("initialised"));
    assert!(root.join("objects").is_dir());
    assert!(
        prodrome(&root, &["init", &dir]).is_err(),
        "twice is a refusal"
    );
}

#[test]
fn list_is_ascending_in_fulfillment() {
    let root = seeded();
    let text = said(&root, &["list", "--at", "2026-09-09T12:00:00"]);
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines[0].starts_with("2 open at 2026-09-09T12:00:00"),
        "{text}"
    );
    assert!(lines[1].starts_with("0.350  ship-the-cli"), "{text}");
    assert!(lines[2].starts_with("0.700  publish"), "{text}");
}

#[test]
fn a_todo_is_absent_before_it_was_created() {
    let root = seeded();
    let text = said(&root, &["list", "--at", "2026-09-08T12:00:00"]);
    assert!(text.starts_with("1 open"), "{text}");
    assert!(text.contains("publish"), "{text}");
    assert!(!text.contains("ship-the-cli"), "{text}");
}

#[test]
fn a_completed_todo_leaves_the_list() {
    let root = seeded();
    let text = said(&root, &["list", "--at", "2026-09-10T12:00:00"]);
    assert!(text.starts_with("1 open"), "{text}");
    assert!(!text.contains("ship-the-cli"), "{text}");
}

#[test]
fn reopen_brings_it_back() {
    let root = seeded();
    said(
        &root,
        &[
            "reopen",
            "ship-the-cli",
            "--actor",
            "bob",
            "--at",
            "2026-09-10T10:00:00",
        ],
    );
    let text = said(&root, &["list", "--at", "2026-09-10T12:00:00"]);
    assert!(text.starts_with("2 open"), "{text}");
}

#[test]
fn cancel_closes_a_todo_too() {
    let root = seeded();
    said(
        &root,
        &[
            "cancel",
            "publish",
            "--actor",
            "bob",
            "--at",
            "2026-09-10T10:00:00",
        ],
    );
    let text = said(&root, &["show", "publish", "--at", "2026-09-10T12:00:00"]);
    assert!(text.contains("state      cancelled"), "{text}");
}

#[test]
fn revise_reprices_from_its_instant_on() {
    let root = seeded();
    said(
        &root,
        &[
            "revise",
            "publish",
            "--priority",
            "20",
            "--actor",
            "bob",
            "--at",
            "2026-09-10T09:00:00",
        ],
    );
    let before = said(&root, &["list", "--at", "2026-09-10T08:00:00"]);
    let after = said(&root, &["list", "--at", "2026-09-10T12:00:00"]);
    assert!(before.contains("0.700  publish"), "{before}");
    assert!(after.contains("0.200  publish"), "{after}");
}

#[test]
fn revise_without_a_price_is_a_refusal() {
    let root = seeded();
    assert!(prodrome(&root, &["revise", "publish", "--actor", "bob"]).is_err());
}

#[test]
fn an_unpriced_todo_reads_absent_and_lists_after_every_priced_one() {
    let root = seeded();
    said(
        &root,
        &[
            "add",
            "a-note",
            "--body",
            "no claim on attention",
            "--actor",
            "bob",
            "--at",
            "2026-09-08T08:00:00",
        ],
    );
    let list = said(&root, &["list", "--at", "2026-09-09T12:00:00"]);
    let rows: Vec<&str> = list.lines().skip(1).collect();
    assert_eq!(rows.len(), 3, "{list}");
    assert!(rows[0].starts_with("0.350  ship-the-cli"), "{list}");
    assert!(rows[1].starts_with("0.700  publish"), "{list}");
    assert!(rows[2].starts_with("  ∅    a-note"), "{list}");
    let show = said(&root, &["show", "a-note", "--at", "2026-09-09T12:00:00"]);
    assert!(show.contains("price      absent"), "{show}");
    assert!(show.contains("spec       Absent()"), "{show}");
}

#[test]
fn a_verb_refuses_an_id_the_store_does_not_hold() {
    let root = seeded();
    assert!(prodrome(&root, &["done", "nope", "--actor", "bob"]).is_err());
    assert!(prodrome(&root, &["show", "nope"]).is_err());
    assert!(prodrome(
        &root,
        &["add", "publish", "--body", "again", "--actor", "bob"]
    )
    .is_err());
}

/// Law 87, at the command line: an item that content records alone make,
/// with no `Created`, is listed from its first record on, as `show` reads
/// it, and a revised record keeps one row with the latest body.
#[test]
fn an_item_made_by_content_records_alone_is_listed() {
    let root = a_store();
    said(&root, &["init", &root.display().to_string()]);
    let store = Store::new(&root, Untrusted::none());
    let at = |day| Datetime::new(2026, 11, day, 9, 0, 0, 0).expect("an instant");
    for (day, body) in [
        (4, "write the parser"),
        (5, "write the parser and its errors"),
    ] {
        let record = mk_authored(
            "parser",
            at(day),
            "ada",
            "todo",
            at(4),
            body,
            Some(mk_flat(0.55).expect("a fulfillment")),
            vec![],
            "",
            "",
            "",
            None,
            vec![],
            vec![],
            "",
        )
        .expect("an event");
        store.append(record).expect("writes");
    }
    let before = said(&root, &["list", "--at", "2026-11-03T12:00:00"]);
    assert!(before.starts_with("0 open"), "{before}");
    let text = said(&root, &["list", "--at", "2026-11-06T12:00:00"]);
    assert!(text.starts_with("1 open"), "{text}");
    assert!(
        text.contains("0.550  parser  write the parser and its errors"),
        "{text}"
    );
    let shown = said(&root, &["show", "parser", "--at", "2026-11-06T12:00:00"]);
    assert!(shown.contains("state      open"), "{shown}");
    assert!(shown.contains("created    2026-11-04T09:00:00"), "{shown}");
}

/// A todo that content records alone make is known to the write verbs, as it
/// is to `show`: `revise --priority` writes its new priority.
#[test]
fn a_write_verb_accepts_a_todo_made_by_content_records_alone() {
    let root = a_store();
    said(&root, &["init", &root.display().to_string()]);
    let store = Store::new(&root, Untrusted::none());
    let at = Datetime::new(2026, 11, 4, 9, 0, 0, 0).expect("an instant");
    let record = mk_authored(
        "parser",
        at,
        "ada",
        "todo",
        at,
        "write the parser",
        Some(mk_flat(0.55).expect("a fulfillment")),
        vec![],
        "",
        "",
        "",
        None,
        vec![],
        vec![],
        "",
    )
    .expect("an event");
    store.append(record).expect("writes");
    said(
        &root,
        &[
            "revise",
            "parser",
            "--priority",
            "80",
            "--actor",
            "ada",
            "--at",
            "2026-11-05T09:00:00",
        ],
    );
    let shown = said(&root, &["show", "parser", "--at", "2026-11-06T12:00:00"]);
    assert!(shown.contains("0.800"), "{shown}");
}

/// A loop of two todos, written by a program, as `show` and `list` print it,
/// and the revise that ends it. `core/tests/all/loop_vectors.rs` checks the
/// text of the path on the seven cases of `docs/design-loops-heal.md`.
#[test]
fn show_prints_a_loop_and_the_revise_that_ends_it() {
    let root = a_store();
    said(&root, &["init", &root.display().to_string()]);
    for (id, body, priority) in [("a", "write a", "20"), ("b", "write b", "50")] {
        said(
            &root,
            &[
                "add",
                id,
                "--body",
                body,
                "--priority",
                priority,
                "--actor",
                "ada",
                "--at",
                "2026-09-01T12:00:00",
            ],
        );
    }
    let store = Store::new(&root, Untrusted::none());
    let at = Datetime::new(2026, 9, 2, 12, 0, 0, 0).expect("an instant");
    for (id, to) in [("a", "b"), ("b", "a")] {
        let spec = mk_ref(to.to_owned()).expect("a reference");
        store
            .append(mk_spec_revised(id, at, "ada", spec, "").expect("an event"))
            .expect("writes");
    }

    let shown = said(&root, &["show", "a", "--at", "2026-09-03T12:00:00"]);
    assert_eq!(
        field(&shown, "price"),
        "absent: on a loop: a → b → a; to end the loop, revise a or b to remove its reference"
    );
    let listed = said(&root, &["list", "--at", "2026-09-03T12:00:00"]);
    assert_eq!(
        listed.lines().skip(1).collect::<Vec<_>>(),
        [
            "  ∅    a  write a  [on a loop]",
            "  ∅    b  write b  [on a loop]"
        ],
        "{listed}"
    );

    said(
        &root,
        &[
            "revise",
            "b",
            "--priority",
            "40",
            "--actor",
            "ada",
            "--at",
            "2026-09-04T12:00:00",
        ],
    );
    let shown = said(&root, &["show", "a", "--at", "2026-09-05T12:00:00"]);
    assert_eq!(field(&shown, "price"), "0.400");
    let listed = said(&root, &["list", "--at", "2026-09-05T12:00:00"]);
    assert!(!listed.contains("[on a loop]"), "{listed}");
}

#[test]
fn show_carries_the_record_and_the_stream() {
    let root = seeded();
    let text = said(
        &root,
        &["show", "ship-the-cli", "--at", "2026-09-10T12:00:00"],
    );
    assert!(text.contains("state      completed"), "{text}");
    assert!(text.contains("created    2026-09-09T09:00:00"), "{text}");
    assert!(text.contains("detail     the verbs"), "{text}");
    assert!(text.contains("confidence confirmed"), "{text}");
    // Created, SpecRevised, the record, and the completion.
    assert_eq!(text.matches("stream").count(), 1, "{text}");
}

#[test]
fn an_untrusted_writer_claims_and_the_row_says_so() {
    let root = seeded();
    let text = said(
        &root,
        &["list", "--at", "2026-09-10T12:00:00", "--untrusted", "bob"],
    );
    assert!(text.contains("untrusted: bob"), "{text}");
    // The completion only CLAIMS, so the confirmed reading still has it open,
    // and the row carries the claim rather than hiding it.
    assert!(text.contains("ship-the-cli"), "{text}");
    assert!(
        text.contains("[claimed completed, content unconfirmed]"),
        "{text}"
    );
}

#[test]
fn verify_passes_a_store_the_verbs_wrote() {
    let root = seeded();
    let outcome = prodrome(&root, &["verify"]).expect("verify answers");
    assert!(outcome.ok, "{}", outcome.text);
    assert!(outcome.text.starts_with("ok: "), "{}", outcome.text);
}

#[test]
fn verify_fails_a_tampered_object() {
    let root = seeded();
    let objects = std::fs::read_dir(root.join("objects")).expect("the store has objects");
    let victim = objects
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .next()
        .expect("at least one object");
    std::fs::write(&victim, "Sealed(prev=None, event=None)").expect("tampers");
    let outcome = prodrome(&root, &["verify"]).expect("verify answers with findings");
    assert!(!outcome.ok, "{}", outcome.text);
    assert!(outcome.text.contains("does not hash"), "{}", outcome.text);
}

/// The names of the files in `objects/`, sorted.
fn object_names(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root.join("objects"))
        .expect("the store has objects")
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let file = entry.file_name().to_string_lossy().into_owned();
            file.strip_suffix(".py").map(str::to_owned)
        })
        .collect();
    names.sort();
    names
}

/// Law 141: the verb writes the sorted names of `objects/`, and `verify`
/// accepts the file.
#[test]
fn manifest_writes_the_sorted_names_of_the_objects() {
    let root = seeded();
    let names = object_names(&root);
    let outcome = prodrome(&root, &["manifest"]).expect("manifest answers");
    assert!(outcome.ok, "{}", outcome.text);
    assert_eq!(outcome.text, format!("index.json: {} names", names.len()));
    let quoted: Vec<String> = names.iter().map(|name| format!("\"{name}\"")).collect();
    assert_eq!(
        std::fs::read_to_string(root.join("index.json")).expect("the manifest is there"),
        format!("[{}]\n", quoted.join(","))
    );
    let verified = prodrome(&root, &["verify"]).expect("verify answers");
    assert!(verified.ok, "{}", verified.text);
}

/// Law 141: after the manifest, an object that a later write adds is not
/// listed, and `verify` names it.
#[test]
fn verify_refuses_an_object_that_the_manifest_does_not_list() {
    let root = seeded();
    said(&root, &["manifest"]);
    let before = object_names(&root);
    said(
        &root,
        &["add", "later", "--body", "a later todo", "--actor", "ada"],
    );
    let added: Vec<String> = object_names(&root)
        .into_iter()
        .filter(|name| !before.contains(name))
        .collect();
    assert_eq!(added.len(), 1);
    let outcome = prodrome(&root, &["verify"]).expect("verify answers with findings");
    assert!(!outcome.ok, "{}", outcome.text);
    assert!(
        outcome
            .text
            .contains(&format!("object {} is not listed in index.json", added[0])),
        "{}",
        outcome.text
    );
    said(&root, &["manifest"]);
    assert!(prodrome(&root, &["verify"]).expect("verify answers").ok);
}

/// Law 141: a name that the manifest lists and the store lacks.
#[test]
fn verify_refuses_a_name_that_the_manifest_lists_and_the_store_lacks() {
    let root = seeded();
    said(&root, &["manifest"]);
    let lacking = "ab".repeat(32);
    let file = root.join("index.json");
    let text = std::fs::read_to_string(&file).expect("the manifest is there");
    std::fs::write(&file, text.replacen('[', &format!("[\"{lacking}\","), 1)).expect("writes");
    let outcome = prodrome(&root, &["verify"]).expect("verify answers with findings");
    assert!(!outcome.ok, "{}", outcome.text);
    assert!(
        outcome.text.contains(&format!(
            "index.json lists {lacking}, and objects/ does not hold it"
        )),
        "{}",
        outcome.text
    );
}

/// A damaged tip stops every write until `fsck` sets it aside; then the store
/// writes again, and `verify` fails on the receipt alone. A healthy store's
/// `fsck` moves nothing and passes.
#[test]
fn fsck_sets_a_damaged_object_aside_and_the_store_writes_again() {
    let root = seeded();
    let healthy = prodrome(&root, &["fsck"]).expect("fsck answers");
    assert!(healthy.ok, "{}", healthy.text);
    let store = Store::new(&root, Untrusted::none());
    // A tip that is neither the genesis nor what names a todo, so the store
    // still knows `publish` once it is set aside.
    let tip = store
        .tips()
        .expect("the tips derive")
        .into_iter()
        .find(|tip| {
            store
                .load(tip)
                .expect("loads")
                .event()
                .is_some_and(|event| event.kind_name() != "Created")
        })
        .expect("a tip");
    let victim = root.join("objects").join(format!("{}.py", tip.to_hex()));
    std::fs::write(&victim, "Sealed(prev=None, event=None)").expect("damages");

    let done = ["done", "publish", "--actor", "bob"];
    let refusal = prodrome(&root, &done).expect_err("no honest tips");
    assert!(refusal.to_string().contains("prodrome fsck"), "{refusal}");

    let outcome = prodrome(&root, &["fsck"]).expect("fsck answers");
    assert!(!outcome.ok, "the report names what it set aside");
    assert_eq!(outcome.text.lines().count(), 1, "{}", outcome.text);
    assert!(
        outcome
            .text
            .starts_with(&format!("quarantine/{}.py", tip.to_hex())),
        "{}",
        outcome.text
    );
    assert!(!victim.exists());
    let outcome = prodrome(&root, &["verify"]).expect("verify answers");
    assert!(!outcome.ok);
    assert_eq!(outcome.text.lines().count(), 1, "{}", outcome.text);
    assert!(outcome.text.starts_with("quarantine/"), "{}", outcome.text);
    assert_eq!(said(&root, &done).len(), 64, "the store writes again");
}

/// A snapshot names the store as it stands: asked again with nothing new it
/// is the same one, and after a write it is a new one chained to it.
#[test]
fn snapshot_attests_the_store_and_chains() {
    let root = seeded();
    let first = said(&root, &["snapshot"]);
    assert_eq!(first.len(), 64, "{first}");
    assert_eq!(
        said(&root, &["snapshot"]),
        first,
        "nothing new, nothing written"
    );
    said(
        &root,
        &[
            "reopen",
            "ship-the-cli",
            "--actor",
            "bob",
            "--at",
            "2026-09-11T09:00:00",
        ],
    );
    let second = said(&root, &["snapshot"]);
    assert_ne!(second, first);
    let print = std::fs::read_to_string(root.join("objects").join(format!("{second}.py")))
        .expect("the snapshot");
    assert!(print.contains(&format!("previous='{first}'")), "{print}");
    let outcome = prodrome(&root, &["verify"]).expect("verify answers");
    assert!(outcome.ok, "{}", outcome.text);
}

/// Weaving is a legacy store's: a store of changes has nothing to weave, and
/// a legacy store's two heads are settled into one.
#[test]
fn weave_settles_a_legacy_store_s_two_heads_and_is_a_no_op_on_changes() {
    assert!(said(&seeded(), &["weave"]).contains("nothing to weave"));

    // Two histories on one root, the way two replicas wrote before changes.
    let root = a_store();
    let store = Store::new(&root, Untrusted::none());
    let at = |hour| Datetime::new(2026, 9, 10, hour, 0, 0, 0).expect("an instant");
    let root_object: prodrome::event::Envelope<
        prodrome::event::TodoEvent<prodrome::reference::Todo>,
    > = mk_sealed(
        None,
        mk_created("publish", at(9), "bob", "publish the crate", "").expect("an event"),
    );
    let elder = seal_hash(&root_object);
    let branches = ["a-first-branch", "a-second-branch"].map(|todo| {
        mk_sealed(
            Some(elder),
            mk_created(todo, at(11), "bob", "written elsewhere", "").expect("an event"),
        )
    });
    for object in [&root_object].into_iter().chain(&branches) {
        let name = seal_hash(object);
        store
            .adopt_objects(
                &[(name, canonical_envelope(object))].into(),
                &name,
                Sender::Stranger,
            )
            .expect("writes");
    }
    assert_eq!(
        store.tips().expect("the tips derive").len(),
        2,
        "the store has forked"
    );

    let merge = said(&root, &["weave"]);
    assert_eq!(merge.len(), 64, "a weave answers with the object it wrote");
    assert_eq!(
        store.tips().expect("the tips derive").len(),
        1,
        "and the store is one history again"
    );
    assert!(store.verify().is_empty(), "{:?}", store.verify());
    assert!(said(&root, &["weave"]).contains("nothing to weave"));

    let text = said(&root, &["list", "--at", "2026-09-10T12:00:00"]);
    assert!(text.contains("a-second-branch"), "{text}");
}

/// A READING OMITS, AND SAYS SO. The object completing a todo is damaged on
/// disk: `list` and `show` still answer, reading the todo as open since what
/// closed it is left out, and each says what it left out, by name and why,
/// for the standard error; a write refuses, naming the file.
#[test]
fn a_reading_says_what_it_left_out() {
    let root = seeded();
    let healthy = prodrome(&root, &["list", "--at", "2026-09-10T12:00:00"]).expect("answers");
    assert!(healthy.warnings.is_empty(), "{:?}", healthy.warnings);
    let completed = std::fs::read_dir(root.join("objects"))
        .expect("lists")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| std::fs::read_to_string(path).is_ok_and(|text| text.contains("Completed(")))
        .expect("the completion is a file");
    let name = completed
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("a name")
        .to_owned();
    let mut bytes = std::fs::read(&completed).expect("reads");
    bytes.push(b' ');
    std::fs::write(&completed, bytes).expect("damages");

    let listed = prodrome(&root, &["list", "--at", "2026-09-10T12:00:00"]).expect("answers");
    assert!(listed.text.contains("ship-the-cli"), "{}", listed.text);
    let shown = prodrome(&root, &["show", "ship-the-cli"]).expect("answers");
    for outcome in [&listed, &shown] {
        assert_eq!(outcome.warnings.len(), 1, "{:?}", outcome.warnings);
        let line = &outcome.warnings[0];
        assert!(line.contains(&name), "{line}");
        assert!(line.contains("does not hash to its filename"), "{line}");
        assert!(line.contains("0 objects resting on it"), "{line}");
    }
    let refusal = prodrome(&root, &["done", "publish", "--actor", "bob"])
        .expect_err("a write does not guess")
        .to_string();
    assert!(refusal.contains(&name), "{refusal}");
}

// --- `--json` ----------------------------------------------------------------

/// The seeded store and a third todo with no price, so that a reading has a
/// number, an absent value and a completed row.
fn seeded_with_a_note() -> PathBuf {
    let root = seeded();
    said(
        &root,
        &[
            "add",
            "a-note",
            "--body",
            "write it down",
            "--actor",
            "bob",
            "--at",
            "2026-09-09T10:00:00",
        ],
    );
    root
}

/// `args`, with `--json`, parsed. The test fails where the output is not one
/// JSON document on one line.
fn json(root: &Path, args: &[&str]) -> serde_json::Value {
    let mut argv = args.to_vec();
    argv.push("--json");
    let text = said(root, &argv);
    assert_eq!(text.lines().count(), 1, "one line: {text}");
    serde_json::from_str(&text).expect("the output is JSON")
}

/// The rows of `list`'s text: each row's price column and id.
fn text_rows(list: &str) -> Vec<(String, String)> {
    list.lines()
        .skip(1)
        .map(|line| {
            let id = line[7..].split_whitespace().next().expect("an id");
            (line[..5].trim().to_owned(), id.to_owned())
        })
        .collect()
}

/// A row's `value` as the text prints it: three decimals, `∅` for `absent`,
/// `—` where the function does not link.
fn value_as_text(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Number(number) => {
            format!("{:.3}", number.as_f64().expect("a float"))
        }
        serde_json::Value::String(text) if text == "absent" => "∅".to_owned(),
        serde_json::Value::Null => "—".to_owned(),
        other => panic!("not a value: {other}"),
    }
}

/// The text of one field of `show`'s output.
fn field(show: &str, name: &str) -> String {
    show.lines()
        .find_map(|line| line.strip_prefix(&format!("{name:<10} ")))
        .unwrap_or_else(|| panic!("no {name} line in {show}"))
        .to_owned()
}

/// `list --json` holds the rows that `list` prints, in the order it prints
/// them, with the prices it prints and the instant it names.
#[test]
fn list_json_is_the_reading_the_text_shows() {
    let root = seeded_with_a_note();
    let at = "2026-09-10T12:00:00";
    let text = said(&root, &["list", "--at", at]);
    let answer = json(&root, &["list", "--at", at]);

    assert_eq!(answer["at"], at);
    let rows = text_rows(&text);
    assert_eq!(rows.len(), 2, "{text}");
    let order: Vec<&str> = answer["order"]
        .as_array()
        .expect("an array")
        .iter()
        .map(|id| id.as_str().expect("an id"))
        .collect();
    assert_eq!(
        order,
        rows.iter().map(|(_, id)| id.as_str()).collect::<Vec<_>>()
    );
    let entries = answer["entries"].as_array().expect("an array");
    assert_eq!(entries.len(), rows.len());
    for (price, id) in &rows {
        let row = entries
            .iter()
            .find(|row| row["todo"] == id.as_str())
            .expect("a row for the id");
        assert_eq!(&value_as_text(&row["value"]), price, "{id}");
        assert_eq!(row["state"], "open", "{id}");
    }
    // The completed todo is not in a list of what is open.
    assert!(entries.iter().all(|row| row["todo"] != "ship-the-cli"));
    // The body of a todo with no record is the text of its `Created`.
    assert_eq!(answer["created"]["a-note"]["text"], "write it down");
    assert_eq!(answer["created"]["a-note"]["at"], "2026-09-09T10:00:00");
}

/// A row has the seventeen keys that the wasm module prints, whatever the
/// todo: the thirteen of release 0.11.0, and `shown`, `calls`, `unexpanded`
/// and `waits`.
#[test]
fn a_json_row_has_the_keys_of_the_wasm_row() {
    let root = seeded_with_a_note();
    let answer = json(&root, &["list", "--at", "2026-09-10T12:00:00"]);
    let keys: Vec<&str> = answer["entries"][0]
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    let mut keys = keys;
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "at",
            "begun",
            "calls",
            "claimed",
            "conflicts",
            "content",
            "loop",
            "shown",
            "spec",
            "state",
            "stream",
            "todo",
            "unconfirmed",
            "unexpanded",
            "unlinked",
            "value",
            "waits",
        ]
    );
    let answer_keys: Vec<&str> = answer
        .as_object()
        .expect("an object")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        answer_keys,
        [
            "at",
            "created",
            "definitions",
            "entries",
            "order",
            "records"
        ]
    );
}

/// `show --json` holds the one row that `show` prints, and says the same of
/// each field the text names.
#[test]
fn show_json_is_the_reading_the_text_shows() {
    let root = seeded_with_a_note();
    let at = "2026-09-10T12:00:00";
    let text = said(&root, &["show", "ship-the-cli", "--at", at]);
    let answer = json(&root, &["show", "ship-the-cli", "--at", at]);

    assert_eq!(answer["order"], serde_json::json!(["ship-the-cli"]));
    let entries = answer["entries"].as_array().expect("an array");
    assert_eq!(entries.len(), 1);
    let row = &entries[0];
    assert_eq!(row["todo"], field(&text, "todo").as_str());
    assert_eq!(answer["at"], field(&text, "read at").as_str());
    assert_eq!(row["state"], field(&text, "state").as_str());
    assert_eq!(row["at"], field(&text, "since").as_str());
    assert_eq!(value_as_text(&row["value"]), field(&text, "price"));
    assert_eq!(row["spec"], field(&text, "spec").as_str());
    assert_eq!(row["begun"], field(&text, "created").as_str());
    assert_eq!(row["unconfirmed"], false);
    assert_eq!(field(&text, "confidence"), "confirmed");
    assert_eq!(
        answer["created"]["ship-the-cli"]["text"],
        field(&text, "body").as_str()
    );
    let content = row["content"].as_str().expect("one record");
    assert_eq!(field(&text, "content"), content);
    assert_eq!(
        answer["records"][content]["detail"],
        field(&text, "detail").as_str()
    );
    let stream: Vec<&str> = row["stream"]
        .as_array()
        .expect("an array")
        .iter()
        .map(|name| name.as_str().expect("a name"))
        .collect();
    let printed: Vec<String> = text
        .lines()
        .skip_while(|line| !line.starts_with("stream"))
        .map(|line| line[11..].to_owned())
        .collect();
    assert_eq!(stream, printed);
    // Only the todo asked for: no other todo's row, record or `Created`.
    assert_eq!(answer["records"].as_object().expect("an object").len(), 1);
    assert_eq!(answer["created"].as_object().expect("an object").len(), 1);
}

/// A past reading has the shape of a present one: `list --json --at` holds
/// what `list --at` prints, and `show --json --at` reads a todo that is not
/// yet created as the text does.
#[test]
fn json_composes_with_at() {
    let root = seeded_with_a_note();
    let at = "2026-09-08T12:00:00";
    let text = said(&root, &["list", "--at", at]);
    let answer = json(&root, &["list", "--at", at]);
    assert_eq!(answer["at"], at);
    assert_eq!(text_rows(&text).len(), 1, "{text}");
    assert_eq!(answer["order"], serde_json::json!(["publish"]));

    let shown = said(&root, &["show", "ship-the-cli", "--at", at]);
    let row = &json(&root, &["show", "ship-the-cli", "--at", at])["entries"][0];
    assert_eq!(row["state"], field(&shown, "state").as_str());
    assert_eq!(row["begun"], field(&shown, "created").as_str());
    assert_eq!(row["state"], "open");
}

/// A policy has the shape of no policy: the same keys, and the row says what
/// the text says: the completion only claims, the confirmed reading is open,
/// and the row is unconfirmed.
#[test]
fn json_composes_with_untrusted() {
    let root = seeded_with_a_note();
    let at = "2026-09-10T12:00:00";
    let text = said(&root, &["list", "--at", at, "--untrusted", "bob"]);
    let trusting = json(&root, &["show", "ship-the-cli", "--at", at]);
    let answer = json(
        &root,
        &["show", "ship-the-cli", "--at", at, "--untrusted", "bob"],
    );
    let row = &answer["entries"][0];
    assert_eq!(row["state"], "open");
    assert_eq!(row["claimed"], "completed");
    assert_eq!(row["unconfirmed"], true);
    assert!(
        text.contains("[claimed completed, content unconfirmed]"),
        "{text}"
    );
    let keys = |value: &serde_json::Value| -> Vec<String> {
        value
            .as_object()
            .expect("an object")
            .keys()
            .cloned()
            .collect()
    };
    assert_eq!(keys(row), keys(&trusting["entries"][0]));
    assert_eq!(keys(&answer), keys(&trusting));
    assert_eq!(trusting["entries"][0]["state"], "completed");
}

/// A todo the store never mentioned is `NoSuchTodo`, and its message is the
/// one the text mode gave before `--json` existed.
#[test]
fn show_json_refuses_an_id_the_store_does_not_hold() {
    let root = seeded();
    for args in [&["show", "nope"][..], &["show", "nope", "--json"][..]] {
        let refusal = prodrome(&root, args).expect_err("no such todo");
        assert!(
            matches!(refusal, prodrome_cli::Error::NoSuchTodo(_)),
            "{refusal:?}"
        );
        assert_eq!(refusal.to_string(), "no todo \"nope\" in this store");
    }
}

/// `--json` has no place for what a reading leaves out, so it prints no
/// answer from one, and the text mode still answers.
#[test]
fn json_refuses_a_reading_that_leaves_an_object_out() {
    let root = seeded();
    let completed = std::fs::read_dir(root.join("objects"))
        .expect("lists")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| std::fs::read_to_string(path).is_ok_and(|text| text.contains("Completed(")))
        .expect("the completion is a file");
    let mut bytes = std::fs::read(&completed).expect("reads");
    bytes.push(b' ');
    std::fs::write(&completed, bytes).expect("damages");

    for args in [
        &["list", "--json"][..],
        &["show", "ship-the-cli", "--json"][..],
        &["show", "nope", "--json"][..],
    ] {
        let refusal = prodrome(&root, args).expect_err("an incomplete reading");
        assert!(
            matches!(
                refusal,
                prodrome_cli::Error::Unverified(prodrome_cli::Of::Store, _)
            ),
            "{refusal:?}"
        );
    }
    assert!(prodrome(&root, &["list"]).is_ok());
    assert!(prodrome(&root, &["show", "ship-the-cli"]).is_ok());
}

/// Every verb lists its exit statuses in `--help`.
#[test]
fn every_verb_lists_its_exit_status() {
    use clap::CommandFactory;
    for verb in Cli::command().get_subcommands() {
        let help = verb.clone().render_long_help().to_string();
        assert!(help.contains("Exit status:"), "{}: {help}", verb.get_name());
        assert!(help.contains("\n  0  "), "{}: {help}", verb.get_name());
    }
    let help = |name: &str| {
        Cli::command()
            .find_subcommand(name)
            .expect("a verb")
            .clone()
            .render_long_help()
            .to_string()
    };
    for verb in ["done", "cancel", "reopen", "revise", "show"] {
        assert!(help(verb).contains("\n  3  "), "{verb}");
    }
    for verb in ["verify", "fsck"] {
        assert!(help(verb).contains("\n  1  "), "{verb}");
    }
    assert!(help("list").contains("\n  4  "));
}

/// Two prodromes that each hold a todo `ship`: `list --json` and `show --json`
/// refuse with `Ambiguous`, as the answer has no key that tells the two rows
/// apart, and the text still lists both rows.
#[test]
fn json_refuses_a_todo_that_two_prodromes_hold() {
    use prodrome::change::mk_change;
    use prodrome::event::{mk_created, Envelope};
    use prodrome::genesis::mk_genesis;

    let root = a_store();
    said(&root, &["init", &root.display().to_string()]);
    said(
        &root,
        &[
            "add",
            "ship",
            "--body",
            "ship v1",
            "--actor",
            "ada",
            "--at",
            "2026-09-01T09:00:00",
        ],
    );
    let genesis: Envelope<prodrome::event::TodoEvent<Todo>> =
        Envelope::Genesis(mk_genesis("other", &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let store = Store::new(&root, Untrusted::none()).in_genesis(name);
    let created = mk_created(
        "ship",
        Datetime::new(2026, 9, 2, 9, 0, 0, 0).expect("an instant"),
        "ada",
        "ship v2",
        "",
    )
    .expect("an event");
    let change = Envelope::Change(mk_change(name, vec![], created).expect("a change"));
    for object in [&genesis, &change] {
        let digest = seal_hash(object);
        store
            .adopt_objects(
                &[(digest, canonical_envelope(object))].into(),
                &digest,
                Sender::Stranger,
            )
            .expect("writes");
    }
    let verified = prodrome(&root, &["verify"]).expect("verifies");
    assert!(verified.ok, "{}", verified.text);

    let text = said(&root, &["list", "--at", "2026-09-03T00:00:00"]);
    assert_eq!(text.lines().count(), 3, "{text}");
    for args in [&["list", "--json"][..], &["show", "ship", "--json"][..]] {
        let refusal = prodrome(&root, args).expect_err("ambiguous");
        assert!(
            matches!(refusal, prodrome_cli::Error::Ambiguous(_)),
            "{refusal:?}"
        );
        assert_eq!(prodrome_cli::exit::Exit::of(&Err(refusal)).code(), 2);
    }
}

// --- `--as` -------------------------------------------------------------------

/// `dN` at noon, in September 2026, as `--at` takes it.
fn day(n: u32) -> String {
    format!("2026-09-{n:02}T12:00:00")
}

/// `dN` at noon, in September 2026, as an event's `at`.
fn noon(n: u32) -> Datetime {
    Datetime::new(2026, 9, n, 12, 0, 0, 0).expect("an instant")
}

/// A store with the todos `ids`, each priced `--priority 30`, written by
/// `ada` on day 1.
fn store_of(ids: &[&str]) -> PathBuf {
    let root = a_store();
    said(&root, &["init", &root.display().to_string()]);
    for id in ids {
        write(
            &root,
            &[
                "add",
                id,
                "--body",
                &format!("write {id}"),
                "--priority",
                "30",
            ],
            1,
        );
    }
    root
}

/// A write by `ada` on day `n`, answered by the names it wrote.
fn write(root: &Path, args: &[&str], n: u32) -> String {
    let at = day(n);
    let mut argv = args.to_vec();
    argv.extend(["--actor", "ada", "--at", &at]);
    said(root, &argv)
}

/// The refusal of a write by `ada` on day `n`, with its exit status.
fn refused(root: &Path, args: &[&str], n: u32) -> (String, u8) {
    let at = day(n);
    let mut argv = args.to_vec();
    argv.extend(["--actor", "ada", "--at", &at]);
    let run = prodrome(root, &argv);
    let status = prodrome_cli::exit::Exit::of(&run).code();
    (run.expect_err("a refusal").to_string(), status)
}

/// The names of the objects of the store.
fn objects(root: &Path) -> std::collections::BTreeSet<String> {
    std::fs::read_dir(root.join("objects"))
        .expect("the store has objects")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect()
}

/// `show` of `id` on day `n`.
fn shown(root: &Path, id: &str, n: u32) -> String {
    said(root, &["show", id, "--at", &day(n)])
}

/// The lines of the field `name` of `show`: its first line and the lines
/// indented under it.
fn field_lines(show: &str, name: &str) -> Vec<String> {
    let mut lines = show
        .lines()
        .skip_while(|line| !line.starts_with(&format!("{name:<10} ")));
    let Some(first) = lines.next() else {
        return Vec::new();
    };
    std::iter::once(first[11..].to_owned())
        .chain(
            lines
                .take_while(|line| line.starts_with("           "))
                .map(|line| line[11..].to_owned()),
        )
        .collect()
}

/// A program's write of `spec` as the spec of `id`, by `ada` on day `n`: a
/// write that the command line does not check.
fn program_writes(root: &Path, id: &str, spec: prodrome::term::Term, n: u32) {
    Store::new(root, Untrusted::none())
        .append(mk_spec_revised(id, noon(n), "ada", spec, "").expect("an event"))
        .expect("writes");
}

fn reference(id: &str) -> prodrome::term::Term {
    mk_ref(id.to_owned()).expect("a reference")
}

/// One `--as` writes the reference itself, several write the `Least` of
/// the references sorted by id, and `show` prints the words and what each
/// todo reads: `docs/design-cli-references.md`, section 2.
#[test]
fn as_writes_a_reference_and_show_prints_what_it_waits_on() {
    let root = store_of(&["a"]);
    write(
        &root,
        &["add", "b", "--body", "write b", "--priority", "50"],
        1,
    );
    write(&root, &["add", "n", "--body", "a note, with no price"], 1);
    write(
        &root,
        &["add", "p", "--body", "as urgent as a", "--as", "a"],
        2,
    );
    write(
        &root,
        &[
            "add",
            "q",
            "--body",
            "the most urgent of b and a",
            "--as",
            "b",
            "--as",
            "a",
        ],
        2,
    );
    write(&root, &["add", "r", "--body", "as n", "--as", "n"], 2);

    let p = shown(&root, "p", 3);
    assert_eq!(field(&p, "price"), "0.300");
    assert_eq!(field(&p, "spec"), "Ref(todo='a')");
    assert_eq!(field(&p, "stated"), "--as a");
    assert_eq!(field_lines(&p, "waits on"), ["a  0.300"]);

    let q = shown(&root, "q", 3);
    assert_eq!(field(&q, "price"), "0.300");
    assert_eq!(
        field(&q, "spec"),
        "Least(terms=(Ref(todo='a'), Ref(todo='b')))"
    );
    assert_eq!(field(&q, "stated"), "--as a --as b");
    assert_eq!(field_lines(&q, "waits on"), ["a  0.300", "b  0.500"]);

    let r = shown(&root, "r", 3);
    assert_eq!(field(&r, "price"), "absent");
    assert_eq!(field_lines(&r, "waits on"), ["n  absent: n has no price"]);

    let a = shown(&root, "a", 3);
    assert_eq!(field(&a, "stated"), "--priority 30");
    assert_eq!(field_lines(&a, "waits on"), Vec::<String>::new());
    assert_eq!(field(&a, "waited on by"), "p, q (of this store)");
    assert_eq!(
        field(&shown(&root, "b", 3), "waited on by"),
        "q (of this store)"
    );
}

/// The order of the words changes no byte: `--as a --as b` and `--as b
/// --as a` write one object, so the second write answers its name and adds
/// nothing.
#[test]
fn the_order_of_as_changes_no_byte() {
    let root = store_of(&["a", "b", "p"]);
    let first = write(&root, &["revise", "p", "--as", "a", "--as", "b"], 2);
    let before = objects(&root);
    let second = write(&root, &["revise", "p", "--as", "b", "--as", "a"], 2);
    assert_eq!(first, second);
    assert_eq!(objects(&root), before);
}

/// The round trip of the words, end to end: after a write of each form,
/// `show` prints the words `stated`, and a `revise` with those words stores
/// a spec that prints, byte for byte, as the first one. `show --json` prints
/// the same function before and after, because the second piece repeats the
/// first.
#[test]
fn show_states_words_that_write_the_same_spec() {
    let forms: [&[&str]; 5] = [
        &["--priority", "40"],
        &["--deadline", "2026-09-20"],
        &[
            "--deadline",
            "2026-09-20",
            "--start",
            "70",
            "--end",
            "0",
            "--lead-up-days",
            "2.5",
        ],
        &["--as", "a"],
        &["--as", "b", "--as", "a"],
    ];
    for form in forms {
        let root = store_of(&["a", "b"]);
        let mut add = vec!["add", "p", "--body", "write p"];
        add.extend(form);
        write(&root, &add, 2);
        let json = |n| json(&root, &["show", "p", "--at", &day(n)])["entries"][0]["spec"].clone();
        let before = json(3);
        let stated = field(&shown(&root, "p", 3), "stated");
        let mut revise = vec!["revise", "p"];
        revise.extend(stated.split(' '));
        write(&root, &revise, 4);

        let specs: Vec<String> = Store::new(&root, Untrusted::none())
            .events()
            .expect("the events")
            .into_iter()
            .filter_map(|event| {
                let prodrome::event::EventKind::SpecRevised { spec, .. } = event.kind else {
                    return None;
                };
                (event.header.todo.as_str() == "p").then(|| prodrome::fpl::print_term(&spec))
            })
            .collect();
        assert_eq!(specs.len(), 2, "{form:?}");
        assert_eq!(specs[0], specs[1], "{form:?} stated as {stated}");
        assert_eq!(json(5), before, "{form:?}");
    }
}

/// Each refusal of a price with `--as`, with its words, its exit status 2,
/// and no object written (`docs/design-cli-references.md`, section 3).
#[test]
fn as_refuses_what_it_can_prove_wrong_and_writes_nothing() {
    let root = store_of(&["a", "b"]);
    let before = objects(&root);
    let cases: [(&[&str], &str); 6] = [
        (
            &["add", "p", "--body", "write p", "--as", "ghost"],
            "--as ghost: the store holds no todo ghost; add it first with `prodrome add ghost --body <text>`, or give --as a todo that the store holds",
        ),
        (
            &["revise", "a", "--as", "b", "--as", "ghost"],
            "--as ghost: the store holds no todo ghost; add it first with `prodrome add ghost --body <text>`, or give --as a todo that the store holds",
        ),
        (
            &["revise", "a", "--as", "a"],
            "--as a: a todo cannot be priced as itself; price a with --priority or --deadline, or give --as another todo",
        ),
        (
            &["add", "p", "--body", "write p", "--as", "b", "--as", "p"],
            "--as p: a todo cannot be priced as itself; price p with --priority or --deadline, or give --as another todo",
        ),
        (
            &["revise", "a", "--as", "b", "--as", "b"],
            "--as b is given twice, and the second changes nothing; give --as b once",
        ),
        (
            &["revise", "a", "--as", "Claim 9"],
            "--as Claim 9: todo id must match ^[a-z0-9_-]+$ (nonempty), got \"Claim 9\"",
        ),
    ];
    for (args, message) in cases {
        assert_eq!(refused(&root, args, 2), (message.to_owned(), 2), "{args:?}");
        assert_eq!(objects(&root), before, "{args:?} wrote nothing");
    }
    // The group holds one form: clap refuses two of them, and the status
    // of a refusal of the words is 2 as well.
    for args in [
        &["prodrome", "revise", "a", "--as", "b", "--priority", "40"][..],
        &[
            "prodrome",
            "revise",
            "a",
            "--deadline",
            "2026-09-20",
            "--as",
            "b",
        ][..],
        &[
            "prodrome",
            "revise",
            "a",
            "--priority",
            "40",
            "--deadline",
            "2026-09-20",
        ][..],
    ] {
        let refusal = Cli::try_parse_from(args).expect_err("two forms");
        assert_eq!(refusal.kind(), clap::error::ErrorKind::ArgumentConflict);
        assert_eq!(refusal.exit_code(), 2);
    }
    assert!(Cli::try_parse_from([
        "prodrome",
        "revise",
        "a",
        "--deadline",
        "2026-09-20",
        "--start",
        "40",
        "--end",
        "0",
        "--lead-up-days",
        "2"
    ])
    .is_ok());
}

/// The loop check, as a courtesy: a price that puts its todo on a loop at
/// the write's own instant is refused, and nothing is written. The check
/// reads no clock: the same command with the same `--at` gives the same
/// answer at any time, and an instant at which the other todo does not yet
/// refer back is no loop.
#[test]
fn as_refuses_a_loop_that_it_can_see() {
    let root = store_of(&["a", "b", "c"]);
    write(&root, &["revise", "b", "--as", "a"], 3);
    write(&root, &["revise", "c", "--as", "b"], 3);
    let before = objects(&root);
    let looped = "--as c: nothing was written, because at 2026-09-04T12:00:00 the new price would put a on a loop: a → c → b → a; to end the loop, revise a, c or b to remove its reference";
    for _ in 0..2 {
        assert_eq!(
            refused(&root, &["revise", "a", "--as", "c"], 4),
            (looped.to_owned(), 2)
        );
        assert_eq!(objects(&root), before);
    }
    let several = "--as b --as c: nothing was written, because at 2026-09-04T12:00:00 the new price would put a on a loop: a → b → a; to end the loop, revise a or b to remove its reference";
    assert_eq!(
        refused(&root, &["revise", "a", "--as", "c", "--as", "b"], 4),
        (several.to_owned(), 2)
    );
    assert_eq!(objects(&root), before);
    // On day 2, `b` and `c` are still priced by number, so `a` reads `c`.
    write(&root, &["revise", "a", "--as", "c"], 2);
    assert_eq!(field(&shown(&root, "a", 2), "price"), "0.300");
}

/// `show` of a todo on a loop, of a todo that refers to a todo that was
/// never written, and of a todo whose spec is in conflict, each written by a
/// program, since the command line refuses the first two. On a loop, the
/// line `waits on` shows the row's own loop, from the row.
#[test]
fn show_prints_the_waits_that_a_program_wrote() {
    use prodrome::store::{Overlay, Replica};

    let root = store_of(&["a", "b", "g", "c"]);
    program_writes(&root, "a", reference("b"), 2);
    program_writes(&root, "b", reference("a"), 2);
    program_writes(&root, "g", reference("ghost"), 2);
    // Two writes of `c` that do not see each other.
    let store = Store::new(&root, Untrusted::none());
    let (one, two) = (Overlay::new(&store), Overlay::new(&store));
    one.append(mk_spec_revised("c", noon(2), "ada", reference("b"), "").expect("an event"))
        .expect("writes");
    two.append(
        mk_spec_revised("c", noon(2), "bo", mk_flat(0.4).expect("a value"), "").expect("an event"),
    )
    .expect("writes");
    one.flush().expect("flushes");
    two.flush().expect("flushes");

    let a = shown(&root, "a", 3);
    let looped =
        "absent: on a loop: a → b → a; to end the loop, revise a or b to remove its reference";
    assert_eq!(field(&a, "price"), looped);
    assert_eq!(field(&a, "stated"), "--as b");
    assert_eq!(field_lines(&a, "waits on"), [format!("b  {looped}")]);
    assert_eq!(field(&a, "waited on by"), "b (of this store)");
    let b = shown(&root, "b", 3);
    assert_eq!(
        field_lines(&b, "waits on"),
        ["a  absent: on a loop: b → a → b; to end the loop, revise b or a to remove its reference"]
    );
    assert_eq!(field(&b, "waited on by"), "a, c (of this store)");

    let g = shown(&root, "g", 3);
    let ghost = "does not link: Ref(\"ghost\") names no known todo";
    assert_eq!(field(&g, "price"), ghost);
    assert_eq!(field_lines(&g, "waits on"), [format!("ghost  {ghost}")]);

    let c = shown(&root, "c", 3);
    assert_eq!(field(&c, "price"), "0.400");
    assert!(
        !c.contains("\nstated "),
        "two candidates have no words: {c}"
    );
    assert_eq!(
        field_lines(&c, "waits on"),
        ["b  absent: on a loop: b → a → b; to end the loop, revise b or a to remove its reference (from 1 of 2 specs in conflict)"]
    );
}

/// `revise` with `--as`, as `docs/design-cli-references.md` section 5
/// gives it: from the revise's instant on the todo reads the other todo,
/// and before it the earlier spec; a revise to a number replaces the
/// reference from its instant on; a revise of the other todo moves the
/// referring todo with no write to it; and a completed todo, or a reference
/// revised away, waits on nothing and is named by no `waited on by`.
#[test]
fn revise_as_reprices_from_its_instant_on() {
    let root = store_of(&["x", "p", "q"]);
    write(&root, &["revise", "x", "--priority", "60"], 1);
    write(&root, &["revise", "p", "--as", "x"], 2);
    write(&root, &["revise", "q", "--as", "x"], 2);
    write(&root, &["revise", "p", "--priority", "40"], 4);
    write(&root, &["done", "q"], 4);

    assert_eq!(field(&shown(&root, "p", 1), "price"), "0.300");
    assert_eq!(field(&shown(&root, "p", 3), "price"), "0.600");
    assert_eq!(
        field(&shown(&root, "x", 3), "waited on by"),
        "p, q (of this store)"
    );
    let p = shown(&root, "p", 5);
    assert_eq!(field(&p, "price"), "0.400");
    assert_eq!(field(&p, "stated"), "--priority 40");
    assert_eq!(field_lines(&p, "waits on"), Vec::<String>::new());
    let q = shown(&root, "q", 5);
    assert_eq!(field(&q, "price"), "1.000");
    assert_eq!(field(&q, "stated"), "--as x", "a reopen restores it");
    assert_eq!(field_lines(&q, "waits on"), Vec::<String>::new());
    assert!(!shown(&root, "x", 5).contains("waited on by"));

    // A revise of `x` moves `p` on day 3, and writes no object of `p`.
    let stream = field_lines(&shown(&root, "p", 5), "stream");
    write(&root, &["revise", "x", "--priority", "20"], 3);
    assert_eq!(field(&shown(&root, "p", 3), "price"), "0.200");
    assert_eq!(field_lines(&shown(&root, "p", 5), "stream"), stream);
}

/// The five sequences of `docs/design-cli-references.md`, "The result",
/// each of which hid a loop from a check at write time. Each test says
/// what the command line does now and what a reader reads after. A loop
/// that the check does not see reads `absent` where it stands, and a revise
/// ends it (`docs/design-loops-heal.md`, section 4).
#[test]
fn the_five_sequences_that_hid_a_loop() {
    let loop_of = |path: &str, revise: &str| {
        format!(
            "absent: on a loop: {path}; to end the loop, revise {revise} to remove its reference"
        )
    };

    // 1. A closed todo's piece is `Flat(1.0)`. `revise p --as p` is now
    //    refused whatever the state of `p`, so a reopen reveals no loop.
    let root = store_of(&["p"]);
    write(&root, &["done", "p"], 2);
    let (refusal, status) = refused(&root, &["revise", "p", "--as", "p"], 3);
    assert_eq!(status, 2);
    assert!(refusal.contains("cannot be priced as itself"), "{refusal}");
    write(&root, &["reopen", "p"], 4);
    assert_eq!(field(&shown(&root, "p", 5), "price"), "0.300");

    // 2. Dates out of order. The check folds at the write's own instant, so
    //    `revise a --as b --at d3` sees `b`'s piece of day 2 and is refused.
    let root = store_of(&[]);
    write(
        &root,
        &["add", "a", "--body", "write a", "--priority", "20"],
        1,
    );
    write(
        &root,
        &["add", "b", "--body", "write b", "--priority", "50"],
        1,
    );
    write(&root, &["revise", "b", "--as", "a"], 2);
    write(&root, &["revise", "b", "--priority", "50"], 4);
    assert_eq!(
        refused(&root, &["revise", "a", "--as", "b"], 3),
        ("--as b: nothing was written, because at 2026-09-03T12:00:00 the new price would put a on a loop: a → b → a; to end the loop, revise a or b to remove its reference".to_owned(), 2)
    );
    let at = "2026-09-03T18:00:00";
    for (id, price) in [("a", "0.200"), ("b", "0.200")] {
        assert_eq!(
            field(&said(&root, &["show", id, "--at", at]), "price"),
            price
        );
    }
    assert_eq!(field(&shown(&root, "b", 5), "price"), "0.500");

    // 3. A policy that binds more writes. Under the writer's policy, which
    //    binds `bo`'s completion, `x` is closed and the check sees no loop.
    //    A writer who does not trust `bo` sees it and is refused. A reader
    //    who does not trust `bo` reads the loop, and a revise ends it.
    let root = store_of(&["x"]);
    write(&root, &["add", "p", "--body", "as x", "--as", "x"], 1);
    said(&root, &["done", "x", "--actor", "bo", "--at", &day(2)]);
    let (refusal, status) = refused(&root, &["revise", "x", "--as", "p", "--untrusted", "bo"], 3);
    assert_eq!(status, 2);
    assert!(
        refusal.contains("would put x on a loop: x → p → x"),
        "{refusal}"
    );
    write(&root, &["revise", "x", "--as", "p"], 3);
    let untrusting = |id: &str, n| {
        field(
            &said(&root, &["show", id, "--at", &day(n), "--untrusted", "bo"]),
            "price",
        )
    };
    assert_eq!(field(&shown(&root, "x", 4), "price"), "1.000");
    assert_eq!(field(&shown(&root, "p", 4), "price"), "1.000");
    assert_eq!(untrusting("p", 4), loop_of("p → x → p", "p or x"));
    assert_eq!(untrusting("x", 4), loop_of("x → p → x", "x or p"));
    write(&root, &["revise", "p", "--priority", "40"], 5);
    assert_eq!(untrusting("p", 6), "0.400");
    assert_eq!(untrusting("x", 6), "0.400");
    assert_eq!(field(&shown(&root, "p", 6), "price"), "0.400");

    // 4. Two processes on one store. Process A writes `revise p --as x`.
    //    Process B checked `revise x --as p` before A's append, so its
    //    check passed, and its append lands after A's. A check after A's
    //    append is refused. The reader reads the loop, and a revise ends it.
    let root = store_of(&["p"]);
    write(
        &root,
        &["add", "x", "--body", "write x", "--priority", "60"],
        1,
    );
    write(&root, &["revise", "p", "--as", "x"], 2);
    let (refusal, _) = refused(&root, &["revise", "x", "--as", "p"], 2);
    assert!(
        refusal.contains("would put x on a loop: x → p → x"),
        "{refusal}"
    );
    program_writes(&root, "x", reference("p"), 2);
    let p = shown(&root, "p", 3);
    assert_eq!(field(&p, "price"), loop_of("p → x → p", "p or x"));
    assert_eq!(
        field_lines(&p, "waits on"),
        [format!("x  {}", loop_of("p → x → p", "p or x"))]
    );
    write(&root, &["revise", "x", "--priority", "60"], 4);
    assert_eq!(field(&shown(&root, "x", 5), "price"), "0.600");
    assert_eq!(field(&shown(&root, "p", 5), "price"), "0.600");

    // 5. A loop across two stores. `c` in `C` reads `p` in `P`, and `a` in
    //    `P` reads `c`, each written with the directory form, which the
    //    check reads through. `revise p --as a` in `P` opens no other store,
    //    so its check does not see `C/c → P/p`, and it is written. A reader
    //    that gives `--with C` reads the loop across the two stores; a
    //    reader that does not reads `∅` with no loop, and the mark names
    //    the store that it did not read. A revise of `p` ends the loop.
    let (store_p, store_c) = (store_of(&["p", "a"]), store_of(&["c"]));
    let (gp, gc) = (genesis(&store_p), genesis(&store_c));
    write(&store_c, &["revise", "c", "--as", &as_in(&store_p, "p")], 2);
    write(&store_p, &["revise", "a", "--as", &as_in(&store_c, "c")], 2);
    write(&store_p, &["revise", "p", "--as", "a"], 3);
    let path = format!("p → a → {gc}/c → p");
    let p = with_shown(&store_p, "p", 4, &[&store_c]);
    assert_eq!(
        field(&p, "price"),
        loop_of(&path, &format!("p, a or {gc}/c"))
    );
    assert_eq!(
        field_lines(&p, "waits on"),
        [format!("a  {}", loop_of(&path, &format!("p, a or {gc}/c")))]
    );
    let listed = with_listed(&store_p, 4, &[&store_c]);
    assert!(
        listed.contains("  ∅    p  write p  [on a loop]"),
        "{listed}"
    );
    let alone = shown(&store_p, "p", 4);
    assert_eq!(field(&alone, "price"), "absent");
    assert_eq!(
        field_lines(&alone, "waits on"),
        [format!(
            "a  absent: waits on a store not read: {}…/c",
            &gc[..8]
        )]
    );
    assert!(said(&store_p, &["list", "--at", &day(4)])
        .contains("  ∅    p  write p  [waits on a store not read]"));
    let c = said(
        &store_c,
        &[
            "show",
            "c",
            "--at",
            &day(4),
            "--with",
            &store_p.display().to_string(),
        ],
    );
    assert_eq!(
        field(&c, "price"),
        loop_of(
            &format!("c → {gp}/p → {gp}/a → c"),
            &format!("c, {gp}/p or {gp}/a")
        )
    );
    write(&store_p, &["revise", "p", "--priority", "40"], 5);
    assert_eq!(
        field(&with_shown(&store_p, "p", 6, &[&store_c]), "price"),
        "0.400"
    );
    assert_eq!(
        field(&with_shown(&store_p, "a", 6, &[&store_c]), "price"),
        "0.400"
    );
}

/// The help of `add` and `revise` names `--as` and what it refuses.
#[test]
fn the_help_of_a_price_names_as() {
    use clap::CommandFactory;
    for verb in ["add", "revise"] {
        let help = Cli::command()
            .find_subcommand(verb)
            .expect("a verb")
            .clone()
            .render_long_help()
            .to_string();
        assert!(help.contains("--as <[STORE/]TODO>"), "{verb}: {help}");
        assert!(help.contains("GENESIS/TODO"), "{verb}: {help}");
        assert!(help.contains("most urgent"), "{verb}: {help}");
        assert!(help.contains("loop"), "{verb}: {help}");
    }
}

/// The directory of the fixtures that this crate shares with the others.
fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/fixtures")
}

/// A new store that holds the objects of the fixture store `name`.
fn a_copy_of_the_fixture(name: &str) -> PathBuf {
    let root = a_store();
    std::fs::create_dir_all(root.join("objects")).expect("a directory");
    for file in std::fs::read_dir(fixtures().join(name).join("objects")).expect("the fixture") {
        let file = file.expect("a file").path();
        std::fs::copy(
            &file,
            root.join("objects").join(file.file_name().expect("a name")),
        )
        .expect("copies");
    }
    root
}

/// The answer recorded in the fixture file `name`, without its last line end.
fn recorded(name: &str) -> String {
    let text = std::fs::read_to_string(fixtures().join(name)).expect("a recorded answer");
    text.strip_suffix('\n').unwrap_or(&text).to_owned()
}

/// `answer`, the JSON of `list --json`, keeps every key of `old`, the
/// answer of release 0.11.0, with the same value, so that a program that
/// reads 0.11.0's keys reads it. The answer adds only `definitions`, which is
/// empty for a store with no `Defined`, and each row adds only `shown`,
/// which is `spec` for a price with no call, `calls`, which is empty,
/// `unexpanded`, which is `null`, and `waits`, the references in force.
fn assert_keeps(answer: &str, old: &str) {
    let mut answer: serde_json::Value = serde_json::from_str(answer).expect("JSON");
    let old: serde_json::Value = serde_json::from_str(old).expect("JSON");
    let keys = answer.as_object_mut().expect("an answer");
    assert_eq!(keys.remove("definitions"), Some(serde_json::json!([])));
    for row in keys["entries"].as_array_mut().expect("rows") {
        let row = row.as_object_mut().expect("a row");
        assert_eq!(row.remove("shown"), row.get("spec").cloned(), "{row:?}");
        assert_eq!(row.remove("calls"), Some(serde_json::json!([])), "{row:?}");
        assert_eq!(row.remove("unexpanded"), Some(serde_json::Value::Null));
        let waits = row.remove("waits").expect("waits");
        assert!(waits.is_array(), "{waits:?}");
    }
    assert_eq!(answer, old);
}

/// A STORE WITH DEFINITIONS AND CALLS LISTS AS RECORDED (SPEC law 97, with
/// `wasm/src/defined.rs`, which reads the same answers). The fixture
/// `core/tests/fixtures/todos-defined` holds the bodies `not`, `or`,
/// `claim` and `d1` to `d4` by `ada`, a body `half` by the untrusted actor
/// `triage`, a second body of `or` by `ben` that `ada` did not see, and
/// seven todos: a call that links (`claimed`), a call of a body that the
/// store does not hold (`orphan`), a call that does not fit its body
/// (`misfit`), a call that costs more than the limit (`huge`), a todo
/// priced as `orphan` (`follows`), a call of `half` (`halved`), and a flat
/// price (`plain`). The command line answers `list --json` as recorded,
/// under no roster and under the roster `triage`, and `verify` finds
/// nothing.
#[test]
fn a_store_with_definitions_lists_as_recorded() {
    let root = a_copy_of_the_fixture("todos-defined");
    let at = "2026-09-10T12:00:00";
    assert_eq!(
        said(&root, &["list", "--json", "--at", at]),
        recorded("todos-defined.list.json")
    );
    assert_eq!(
        said(
            &root,
            &["--untrusted", "triage", "list", "--json", "--at", at]
        ),
        recorded("todos-defined.untrusted.json")
    );
    assert_eq!(said(&root, &["verify"]), "ok: 24 objects, 16 heads");
    let _ = std::fs::remove_dir_all(&root);
}

/// A STORE WRITTEN BEFORE DEFINITIONS READS AS IT DID (SPEC law 110). The
/// command line of release 0.11.0 wrote the store
/// `core/tests/fixtures/todos-0.11` and recorded its answers beside it. This
/// command line opens a copy at the todo schema composed with definitions,
/// and gives the same answers byte for byte: `list`, `list` under a roster,
/// `show` and `verify`. Its `list --json` holds every key of 0.11.0's with
/// the same value, and the keys that name calls, each empty
/// ([`assert_keeps`]).
#[test]
fn a_store_written_by_release_0_11_reads_as_it_did() {
    let root = a_copy_of_the_fixture("todos-0.11");
    let at = "2027-01-10T09:00:00";
    assert_eq!(
        said(&root, &["list", "--at", at]),
        recorded("todos-0.11.list.txt")
    );
    assert_keeps(
        &said(&root, &["list", "--json", "--at", at]),
        &recorded("todos-0.11.list.json"),
    );
    assert_eq!(
        said(&root, &["--untrusted", "triage", "list", "--at", at]),
        recorded("todos-0.11.untrusted.txt")
    );
    assert_eq!(
        said(&root, &["show", "both", "--at", at]),
        recorded("todos-0.11.show.txt")
    );
    assert_eq!(said(&root, &["verify"]), "ok: 14 objects, 5 heads");
    let _ = std::fs::remove_dir_all(&root);
}

// --- Another store: `--as STORE/TODO` and `--with` ----------------------------

/// The one genesis of the store at `root`.
fn genesis(root: &Path) -> String {
    let dag = prodrome_cli::open(root, Untrusted::none())
        .expect("opens")
        .dag()
        .expect("reads");
    let (geneses, _) = prodrome_cli::others::geneses(&dag);
    let [one] = &geneses.into_iter().collect::<Vec<_>>()[..] else {
        panic!("one prodrome")
    };
    one.to_hex()
}

/// The value of `--as` for the todo `todo` of the store at `root`, in the
/// directory form.
fn as_in(root: &Path, todo: &str) -> String {
    format!("{}/{todo}", root.display())
}

/// The arguments `--with DIR` for each store of `with`.
fn with_args(with: &[&PathBuf]) -> Vec<String> {
    with.iter()
        .flat_map(|dir| ["--with".to_owned(), dir.display().to_string()])
        .collect()
}

/// `show` of `id` on day `n`, with the stores `with`.
fn with_shown(root: &Path, id: &str, n: u32, with: &[&PathBuf]) -> String {
    let at = day(n);
    let mut args = vec!["show".to_owned(), id.to_owned(), "--at".to_owned(), at];
    args.extend(with_args(with));
    said(root, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

/// `list` on day `n`, with the stores `with`.
fn with_listed(root: &Path, n: u32, with: &[&PathBuf]) -> String {
    let at = day(n);
    let mut args = vec!["list".to_owned(), "--at".to_owned(), at];
    args.extend(with_args(with));
    said(root, &args.iter().map(String::as_str).collect::<Vec<_>>())
}

/// A new directory that holds a copy of every object of each store of
/// `from`: the union of their objects, as a sync would leave it.
fn union_of(from: &[&PathBuf]) -> PathBuf {
    let root = a_store();
    std::fs::create_dir_all(root.join("objects")).expect("makes a directory");
    for dir in from {
        for entry in std::fs::read_dir(dir.join("objects")).expect("lists") {
            let entry = entry.expect("an entry");
            std::fs::copy(entry.path(), root.join("objects").join(entry.file_name()))
                .expect("copies");
        }
    }
    root
}

/// A store whose one object is the root of a legacy chain.
fn legacy_store() -> PathBuf {
    let root = a_store();
    let store = Store::new(&root, Untrusted::none());
    let object: prodrome::event::Envelope<prodrome::event::TodoEvent<prodrome::reference::Todo>> =
        mk_sealed(
            None,
            mk_created("c", noon(1), "ada", "a todo of a chain", "").expect("an event"),
        );
    let name = seal_hash(&object);
    store
        .adopt_objects(
            &[(name, canonical_envelope(&object))].into(),
            &name,
            Sender::Stranger,
        )
        .expect("writes");
    root
}

/// The specs of the `SpecRevised` events of `todo` in the store at `root`,
/// as they print.
fn specs_of(root: &Path, todo: &str) -> Vec<String> {
    Store::new(root, Untrusted::none())
        .events()
        .expect("the events")
        .into_iter()
        .filter_map(|event| {
            let prodrome::event::EventKind::SpecRevised { spec, .. } = event.kind else {
                return None;
            };
            (event.header.todo.as_str() == todo).then(|| prodrome::fpl::print_term(&spec))
        })
        .collect()
}

/// `--as DIR/TODO` and `--as GENESIS/TODO` write one term, `RefIn` with the
/// whole genesis, and never the directory. The genesis form is not checked,
/// and the write says so on the standard error. A reader that is not given
/// the other store reads `absent`, and its line says how to give it; a
/// reader that is given it with `--with` reads the other todo, and no
/// object of the store changed between the two readings.
#[test]
fn as_names_a_todo_of_another_store_and_with_reads_it() {
    let claims = store_of(&[]);
    write(
        &claims,
        &["add", "claim-9", "--body", "a claim", "--priority", "20"],
        1,
    );
    let g = genesis(&claims);
    let predictions = store_of(&["predict-1"]);
    let by_dir = prodrome(
        &predictions,
        &[
            "add",
            "predict-3",
            "--body",
            "a prediction",
            "--as",
            &as_in(&claims, "claim-9"),
            "--as",
            "predict-1",
            "--actor",
            "ada",
            "--at",
            &day(2),
        ],
    )
    .expect("writes");
    assert!(by_dir.warnings.is_empty(), "{:?}", by_dir.warnings);
    let by_genesis = prodrome(
        &predictions,
        &[
            "add",
            "predict-4",
            "--body",
            "a prediction",
            "--as",
            &format!("{g}/claim-9"),
            "--actor",
            "ada",
            "--at",
            &day(2),
        ],
    )
    .expect("writes");
    let short = &g[..8];
    assert_eq!(
        by_genesis.warnings,
        [format!("--as {g}/claim-9: not checked: no store with the genesis {short}… was read; a reader that does not hold it reads absent, and a loop through that store cannot be found")]
    );
    assert_eq!(
        specs_of(&predictions, "predict-3"),
        [format!(
            "Least(terms=(Ref(todo='predict-1'), RefIn(store='{g}', entity='claim-9')))"
        )]
    );
    assert_eq!(
        specs_of(&predictions, "predict-4"),
        [format!("RefIn(store='{g}', entity='claim-9')")]
    );
    let stored: String = objects(&predictions)
        .iter()
        .map(|name| std::fs::read_to_string(predictions.join("objects").join(name)).expect("reads"))
        .collect();
    assert!(
        !stored.contains(&claims.display().to_string()),
        "no path is stored"
    );

    let before = objects(&predictions);
    let alone = shown(&predictions, "predict-3", 3);
    assert_eq!(field(&alone, "price"), "0.300");
    assert_eq!(
        field(&alone, "stated"),
        format!("--as predict-1 --as {g}/claim-9")
    );
    assert_eq!(
        field_lines(&alone, "waits on"),
        [
            "predict-1  0.300".to_owned(),
            format!(
                "{short}…/claim-9  absent: no store with the genesis {short}… was read (--with)"
            ),
        ]
    );
    let four = shown(&predictions, "predict-4", 3);
    assert_eq!(field(&four, "price"), "absent");
    assert_eq!(field(&four, "stated"), format!("--as {g}/claim-9"));
    let listed = said(&predictions, &["list", "--at", &day(3)]);
    assert!(
        listed.contains("0.300  predict-3  a prediction  [waits on a store not read]"),
        "{listed}"
    );
    assert!(
        listed.contains("  ∅    predict-4  a prediction  [waits on a store not read]"),
        "{listed}"
    );

    let with = with_shown(&predictions, "predict-3", 3, &[&claims]);
    assert_eq!(field(&with, "price"), "0.200");
    assert_eq!(
        field_lines(&with, "waits on"),
        [
            "predict-1  0.300".to_owned(),
            format!("{short}…/claim-9  0.200"),
        ]
    );
    let listed = with_listed(&predictions, 3, &[&claims]);
    assert!(
        listed.contains("0.200  predict-3  a prediction\n"),
        "{listed}"
    );
    assert!(
        listed.contains("0.200  predict-4  a prediction\n"),
        "{listed}"
    );
    assert!(
        !listed.contains("claim-9"),
        "the list holds the todos of --store only"
    );
    assert_eq!(objects(&predictions), before, "a reading writes nothing");

    let claim = said(
        &claims,
        &[
            "show",
            "claim-9",
            "--at",
            &day(3),
            "--with",
            &predictions.display().to_string(),
        ],
    );
    let gp = &genesis(&predictions)[..8];
    assert_eq!(
        field(&claim, "waited on by"),
        format!("{gp}…/predict-3, {gp}…/predict-4 (of the stores read)")
    );
    assert!(!shown(&claims, "claim-9", 3).contains("waited on by"));
}

/// The round trip of the words across stores, end to end: after a write in
/// the directory form, the genesis form, or both forms with a todo of this
/// store, `show --with` prints the words `stated`, and a `revise` with those
/// words stores a spec that prints, byte for byte, as the first one. The
/// order of the words changes no byte.
#[test]
fn the_words_of_another_store_write_the_same_spec() {
    let claims = store_of(&["c", "d"]);
    let g = genesis(&claims);
    let forms: [Vec<String>; 4] = [
        vec!["--as".into(), as_in(&claims, "c")],
        vec!["--as".into(), format!("{g}/c")],
        vec![
            "--as".into(),
            as_in(&claims, "d"),
            "--as".into(),
            "a".into(),
            "--as".into(),
            format!("{g}/c"),
        ],
        vec![
            "--as".into(),
            "a".into(),
            "--as".into(),
            as_in(&claims, "c"),
            "--as".into(),
            "b".into(),
        ],
    ];
    for form in &forms {
        let root = store_of(&["a", "b"]);
        let mut add = vec!["add", "p", "--body", "write p"];
        add.extend(form.iter().map(String::as_str));
        write(&root, &add, 2);
        let stated = field(&with_shown(&root, "p", 3, &[&claims]), "stated");
        let mut revise = vec!["revise", "p"];
        revise.extend(stated.split(' '));
        write(&root, &revise, 4);
        let specs = specs_of(&root, "p");
        assert_eq!(specs.len(), 2, "{form:?}");
        assert_eq!(specs[0], specs[1], "{form:?} stated as {stated}");
        // The same words in the reverse order write the same object.
        let mut reversed: Vec<&str> = vec!["revise", "p"];
        let pairs: Vec<&[String]> = form.chunks(2).collect();
        for pair in pairs.into_iter().rev() {
            reversed.extend(pair.iter().map(String::as_str));
        }
        let before = objects(&root);
        let again = write(&root, &reversed, 4);
        assert_eq!(objects(&root), before, "{form:?}: {again}");
    }
}

/// Each refusal of `--as STORE/TODO`, with its words, its exit status 2, and
/// no object written (`docs/design-cli-references.md`, section 3).
#[test]
fn as_refuses_a_store_that_it_can_prove_wrong_and_writes_nothing() {
    let root = store_of(&["a"]);
    let home = genesis(&root);
    let claims = store_of(&["c"]);
    let g = genesis(&claims);
    let both = union_of(&[&claims, &store_of(&["c"])]);
    let legacy = legacy_store();
    let missing = a_store();
    let cafe = root.join("cafe");
    let damaged = store_of(&["c"]);
    let victim = objects(&damaged)
        .into_iter()
        .next_back()
        .expect("an object");
    let mut bytes = std::fs::read(damaged.join("objects").join(&victim)).expect("reads");
    bytes.push(b' ');
    std::fs::write(damaged.join("objects").join(&victim), bytes).expect("damages");
    let before = objects(&root);
    let geneses: Vec<String> = {
        let dag = prodrome_cli::open(&both, Untrusted::none())
            .expect("opens")
            .dag()
            .expect("reads");
        prodrome_cli::others::geneses(&dag)
            .0
            .into_iter()
            .map(|g| g.to_hex())
            .collect()
    };
    let cases: Vec<(Vec<String>, String)> = vec![
        (
            vec![as_in(&missing, "c")],
            format!("--as {0}/c: {0} is not a store, because it holds no objects/ directory; give the directory of a store, as --store takes it", missing.display()),
        ),
        (
            vec![as_in(&cafe, "c")],
            format!("--as {0}/c: {0} is not a store, because it holds no objects/ directory; give the directory of a store, as --store takes it", cafe.display()),
        ),
        (
            vec!["cafe/c".to_owned()],
            "--as cafe/c: cafe is not a store, because it holds no objects/ directory; give the directory of a store, as --store takes it; to name a store by its genesis, type all 64 characters".to_owned(),
        ),
        (
            vec![as_in(&legacy, "c")],
            format!("--as {0}/c: the store at {0} is a legacy chain, and a reference names a store by its genesis, which a legacy chain does not have", legacy.display()),
        ),
        (
            vec![as_in(&root, "a")],
            format!("--as {}/a: this is the store you write to; write --as a", root.display()),
        ),
        (
            vec![format!("{home}/a")],
            format!("--as {home}/a: this is the store you write to; write --as a"),
        ),
        (
            vec![as_in(&claims, "ghost")],
            format!("--as {0}/ghost: the store at {0} holds no todo ghost; give --as a todo that `prodrome list --store {0}` shows", claims.display()),
        ),
        (
            vec![as_in(&both, "c")],
            format!("--as {0}/c: two stores at {0} hold a todo c, with the geneses {1} and {2}; name one by its genesis: --as {1}/c or --as {2}/c", both.display(), geneses[0], geneses[1]),
        ),
        (
            vec![as_in(&claims, "c"), format!("{g}/c")],
            format!("--as {g}/c is given twice, and the second changes nothing; give --as {g}/c once"),
        ),
    ];
    for (values, message) in cases {
        let mut args = vec!["revise", "a"];
        for value in &values {
            args.extend(["--as", value]);
        }
        assert_eq!(refused(&root, &args, 2), (message, 2), "{values:?}");
        assert_eq!(objects(&root), before, "{values:?} wrote nothing");
    }
    let (refusal, status) = refused(&root, &["revise", "a", "--as", &as_in(&damaged, "c")], 2);
    assert_eq!(status, 2);
    assert!(
        refusal.starts_with(&format!(
            "--as {0}/c: the store at {0} leaves objects out, so it cannot say which todos it holds: left out object {victim}",
            damaged.display(),
            victim = victim.trim_end_matches(".py")
        )),
        "{refusal}"
    );
    assert_eq!(objects(&root), before);
}

/// The refusals of `--with`: a directory that is no store, a legacy chain,
/// and a copy of the store of `--store`, each with the status 2. Two
/// directories of one other store are not refused: they are one member.
#[test]
fn with_refuses_a_store_that_would_change_the_rows_of_store() {
    let root = store_of(&["a"]);
    let home = genesis(&root);
    let copy = union_of(&[&root]);
    let legacy = legacy_store();
    let missing = a_store();
    for (dir, message) in [
        (
            &missing,
            format!("--with {0}: {0} is not a store, because it holds no objects/ directory; give the directory of a store, as --store takes it", missing.display()),
        ),
        (
            &legacy,
            format!("--with {0}: the store at {0} is a legacy chain, and a reference names a store by its genesis, which a legacy chain does not have", legacy.display()),
        ),
        (
            &copy,
            format!("--with {}: the directory holds a copy of the store {}… of --store, and a copy read beside --store would change its rows; to read the two copies together, sync them into one store first", copy.display(), &home[..8]),
        ),
    ] {
        for verb in [&["list"][..], &["show", "a"][..], &["list", "--json"][..]] {
            let mut args = verb.to_vec();
            let shown = dir.display().to_string();
            args.extend(["--with", &shown]);
            let run = prodrome(&root, &args);
            let status = prodrome_cli::exit::Exit::of(&run).code();
            assert_eq!(
                (run.expect_err("a refusal").to_string(), status),
                (message.clone(), 2),
                "{verb:?}"
            );
        }
    }
}

/// Law 114 through the command line: `list --store P --with C` gives each
/// row of `P` the value that `view::entries` gives it over the union of `P`
/// and `C`; a todo id that both stores hold gives one row, of `P`; and a row
/// with no qualified reference reads as without `--with`. A `--with` store
/// that does not verify refuses `--json` with the status 4, and the refusal
/// names its directory.
#[test]
fn a_reading_with_another_store_is_the_reading_of_the_union() {
    use prodrome::view::entries;

    let claims = store_of(&["shared", "c"]);
    write(&claims, &["revise", "c", "--priority", "15"], 2);
    let root = store_of(&["shared", "p"]);
    write(
        &root,
        &[
            "revise",
            "p",
            "--as",
            &as_in(&claims, "c"),
            "--as",
            "shared",
        ],
        2,
    );
    let at = 3;
    let listed = json(
        &root,
        &[
            "list",
            "--at",
            &day(at),
            "--with",
            &claims.display().to_string(),
        ],
    );
    let union = union_of(&[&root, &claims]);
    let dag = Store::new(&union, Untrusted::none()).dag().expect("reads");
    let home = Some(prodrome::event::Hash::new(genesis(&root)).expect("a genesis"));
    let rows = entries(
        &dag.nodes().expect("whole"),
        &prodrome::fpl::Library::new(),
        noon(at),
        &Untrusted::none(),
    )
    .expect("reads");
    let ours: Vec<_> = rows.iter().filter(|row| row.genesis == home).collect();
    let listed_rows = listed["entries"].as_array().expect("rows");
    assert_eq!(listed_rows.len(), ours.len(), "{listed}");
    for row in &ours {
        let json_row = listed_rows
            .iter()
            .find(|entry| entry["todo"] == row.key.as_str())
            .expect("the row is listed");
        let value = match row.value().expect("links") {
            Some(value) => serde_json::json!(value),
            None => serde_json::json!("absent"),
        };
        assert_eq!(json_row["value"], value, "{}", row.key.as_str());
    }
    let text = with_listed(&root, at, &[&claims]);
    assert!(text.contains("0.150  p "), "{text}");
    assert_eq!(
        text.lines()
            .filter(|line| line.contains("  shared  "))
            .count(),
        1,
        "{text}"
    );
    assert_eq!(
        field(&with_shown(&root, "shared", at, &[&claims]), "price"),
        field(&shown(&root, "shared", at), "price"),
    );

    let victim = objects(&claims).into_iter().next_back().expect("an object");
    let mut bytes = std::fs::read(claims.join("objects").join(&victim)).expect("reads");
    bytes.push(b' ');
    std::fs::write(claims.join("objects").join(&victim), bytes).expect("damages");
    let run = prodrome(
        &root,
        &[
            "list",
            "--json",
            "--at",
            &day(at),
            "--with",
            &claims.display().to_string(),
        ],
    );
    assert_eq!(prodrome_cli::exit::Exit::of(&run).code(), 4);
    let refusal = run.expect_err("a store that does not verify").to_string();
    assert!(
        refusal.starts_with(&format!(
            "the store at {} (--with) does not verify, so --json prints no answer: ",
            claims.display()
        )),
        "{refusal}"
    );
    let text = prodrome(
        &root,
        &[
            "list",
            "--at",
            &day(at),
            "--with",
            &claims.display().to_string(),
        ],
    )
    .expect("the text is printed");
    assert_eq!(text.warnings.len(), 1, "{:?}", text.warnings);
    assert!(
        text.warnings[0].starts_with(&format!("--with {}: left out ", claims.display())),
        "{:?}",
        text.warnings
    );
}

/// Two directories of one store are one member, their objects joined, and
/// not a member that the last directory replaces (issue 125). Two copies of
/// `C` diverged and were not synced: each revised `c` to another number.
/// The reading through both is the reading of their union, in either order:
/// the revisions are in conflict, and the reference reads the more urgent.
#[test]
fn two_directories_of_one_store_are_one_member() {
    let one = store_of(&["c", "d"]);
    let two = union_of(&[&one]);
    write(&one, &["revise", "c", "--priority", "20"], 2);
    write(&two, &["revise", "c", "--priority", "60"], 3);
    write(&two, &["revise", "d", "--priority", "10"], 3);
    let union = union_of(&[&one, &two]);
    let g = genesis(&one);
    let root = store_of(&["p"]);
    write(
        &root,
        &["add", "q", "--body", "as c", "--as", &format!("{g}/c")],
        2,
    );
    write(
        &root,
        &["add", "r", "--body", "as d", "--as", &format!("{g}/d")],
        2,
    );
    for id in ["q", "r"] {
        let joined = with_shown(&root, id, 4, &[&union]);
        for with in [[&one, &two], [&two, &one]] {
            let both = with_shown(&root, id, 4, &with);
            assert_eq!(field(&both, "price"), field(&joined, "price"), "{id}");
            assert_eq!(
                field_lines(&both, "waits on"),
                field_lines(&joined, "waits on"),
                "{id}"
            );
        }
    }
    assert_eq!(
        field(&with_shown(&root, "q", 4, &[&one, &two]), "price"),
        "0.200"
    );
    assert_eq!(
        field(&with_shown(&root, "r", 4, &[&one, &two]), "price"),
        "0.100"
    );
    assert_eq!(field(&with_shown(&root, "r", 4, &[&one]), "price"), "0.300");
    let listed = |with: &[&PathBuf]| {
        let mut args = vec!["list".to_owned(), "--at".to_owned(), day(4)];
        args.extend(with_args(with));
        json(&root, &args.iter().map(String::as_str).collect::<Vec<_>>())
    };
    assert_eq!(listed(&[&one, &two]), listed(&[&union]));
    assert_eq!(listed(&[&two, &one]), listed(&[&union]));
}

/// The lines and the mark across stores. A wait on a store not read, at any
/// depth, gives the mark and the reason `waits on a store not read`; a
/// reference to a store that is read and holds no such todo reads `absent`
/// with no mark; a completed todo and a reference revised away give no
/// `waits on` line, no mark, and no `waited on by` entry; a todo of a
/// `--with` store is named with its genesis in `waited on by`.
#[test]
fn the_waits_are_the_references_in_force_across_stores() {
    let claims = store_of(&["c"]);
    let g = genesis(&claims);
    let short = &g[..8];
    let root = store_of(&["x"]);
    write(
        &root,
        &["add", "q", "--body", "as c", "--as", &format!("{g}/c")],
        2,
    );
    write(&root, &["add", "p", "--body", "as q", "--as", "q"], 2);
    write(
        &root,
        &[
            "add",
            "s",
            "--body",
            "as ghost",
            "--as",
            &format!("{g}/ghost"),
        ],
        2,
    );
    write(
        &root,
        &[
            "add",
            "t",
            "--body",
            "as c, then not",
            "--as",
            &as_in(&claims, "c"),
        ],
        2,
    );
    write(&root, &["revise", "t", "--priority", "40"], 3);
    write(
        &root,
        &[
            "add",
            "u",
            "--body",
            "as c, then done",
            "--as",
            &as_in(&claims, "c"),
        ],
        2,
    );
    write(&root, &["done", "u"], 3);

    let p = shown(&root, "p", 4);
    assert_eq!(
        field_lines(&p, "waits on"),
        [format!("q  absent: waits on a store not read: {short}…/c")]
    );
    let listed = said(&root, &["list", "--at", &day(4)]);
    assert!(
        listed.contains("p  as q  [waits on a store not read]"),
        "{listed}"
    );
    assert!(
        listed.contains("q  as c  [waits on a store not read]"),
        "{listed}"
    );
    assert!(
        listed.contains("s  as ghost  [waits on a store not read]"),
        "{listed}"
    );
    assert!(listed.contains("0.400  t  as c, then not\n"), "{listed}");

    let with = with_listed(&root, 4, &[&claims]);
    assert!(!with.contains("[waits on a store not read]"), "{with}");
    let s = with_shown(&root, "s", 4, &[&claims]);
    assert_eq!(field(&s, "price"), "absent");
    assert_eq!(
        field_lines(&s, "waits on"),
        [format!(
            "{short}…/ghost  absent: the store {short}… holds no todo ghost"
        )]
    );
    for id in ["t", "u"] {
        assert_eq!(
            field_lines(&with_shown(&root, id, 4, &[&claims]), "waits on"),
            Vec::<String>::new()
        );
    }
    let gp = &genesis(&root)[..8];
    let c = said(
        &claims,
        &[
            "show",
            "c",
            "--at",
            &day(4),
            "--with",
            &root.display().to_string(),
        ],
    );
    assert_eq!(
        field(&c, "waited on by"),
        format!("{gp}…/q (of the stores read)")
    );
    let c = said(
        &claims,
        &[
            "show",
            "c",
            "--at",
            &day(2),
            "--with",
            &root.display().to_string(),
        ],
    );
    assert_eq!(
        field(&c, "waited on by"),
        format!("{gp}…/q, {gp}…/t, {gp}…/u (of the stores read)")
    );
}

/// A store that arrives later: a reference written with the genesis form
/// before the other store is given reads `absent`. After the store is given
/// with `--with`, it reads the other store's todo, and no object of the
/// store changed. A revise of the other todo moves it, and writes no object
/// of the store.
#[test]
fn a_reference_to_a_store_given_later_reads_it_then() {
    let claims = store_of(&["c"]);
    let g = genesis(&claims);
    let root = store_of(&[]);
    write(
        &root,
        &["add", "p", "--body", "as c", "--as", &format!("{g}/c")],
        2,
    );
    let before = objects(&root);
    assert_eq!(field(&shown(&root, "p", 3), "price"), "absent");
    assert_eq!(
        field(&with_shown(&root, "p", 3, &[&claims]), "price"),
        "0.300"
    );
    write(&claims, &["revise", "c", "--priority", "70"], 3);
    assert_eq!(
        field(&with_shown(&root, "p", 4, &[&claims]), "price"),
        "0.700"
    );
    assert_eq!(
        field(&with_shown(&root, "p", 2, &[&claims]), "price"),
        "0.300"
    );
    assert_eq!(objects(&root), before);
}

/// The loop check reads through the stores that the words open: a price
/// whose other store's todo refers back is refused, with the path that the
/// library prints, which names the other store's todo `genesis/key`. The
/// genesis form opens no store, so the same price is written, with the line
/// that says it was not checked, and a reader that gives the store reads
/// the loop.
#[test]
fn as_refuses_a_loop_through_the_store_that_it_opens() {
    let root = store_of(&["p"]);
    let claims = store_of(&["c"]);
    let g = genesis(&claims);
    write(&claims, &["revise", "c", "--as", &as_in(&root, "p")], 2);
    let before = objects(&root);
    let looped = format!(
        "--as {g}/c: nothing was written, because at 2026-09-03T12:00:00 the new price would put p on a loop: p → {g}/c → p; to end the loop, revise p or {g}/c to remove its reference"
    );
    assert_eq!(
        refused(&root, &["revise", "p", "--as", &as_in(&claims, "c")], 3),
        (looped, 2)
    );
    assert_eq!(objects(&root), before);
    let written = prodrome(
        &root,
        &[
            "revise",
            "p",
            "--as",
            &format!("{g}/c"),
            "--actor",
            "ada",
            "--at",
            &day(3),
        ],
    )
    .expect("an unchecked write");
    assert_eq!(written.warnings.len(), 1, "{:?}", written.warnings);
    assert_eq!(
        field(&with_shown(&root, "p", 4, &[&claims]), "price"),
        format!("absent: on a loop: p → {g}/c → p; to end the loop, revise p or {g}/c to remove its reference")
    );
}

/// TWO COPIES OF ONE STORE, EACH WITH ITS OWN `Defined`, READ AS ONE (SPEC
/// §7.5, "The bodies of a prodrome"). The store `shared` prices its todo `a`
/// with a call of the body `unit`; one copy holds a `Defined` of `not`, and
/// the other a `Defined` of `unit`. The todo `item` of another store is
/// priced as `shared/a`. Read with the first copy alone, `item` waits on the
/// body of `unit`; read with both copies, whose objects are joined, it reads
/// the call's value.
#[test]
fn a_call_read_through_with_calls_the_bodies_of_every_copy() {
    use prodrome::definitions::mk_defined;
    use prodrome::event::{mk_created, Actor};
    use prodrome::fpl::{parse_body, parse_term};
    use prodrome::schema::{both::Both, side::Side};

    let unit = parse_body("Flat(value=Arg(index=0, sort='unit'))").expect("a body");
    let not = parse_body(
        "Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))",
    )
    .expect("a body");
    let defined = |name: &str, body: &prodrome::term::Body| {
        Both::of(Side::Right(mk_defined(
            prodrome::word::Word::new("name", name).expect("a word"),
            noon(1),
            Actor::new("ada").expect("an actor"),
            body.clone(),
            "",
        )))
    };
    let shared = a_store();
    said(&shared, &["init", &shared.display().to_string()]);
    let open = |root: &Path| prodrome_cli::open(root, Untrusted::none()).expect("opens");
    let call = parse_term(&format!(
        "Call(definition='{}', args=(0.25,))",
        unit.hash().to_hex()
    ))
    .expect("a call");
    for event in [
        mk_created("a", noon(1), "ada", "a", "").expect("an event"),
        mk_spec_revised("a", noon(1), "ada", call, "").expect("an event"),
    ] {
        open(&shared)
            .append(Both::of(Side::Left(event)))
            .expect("appends");
    }
    let copy = union_of(&[&shared]);
    open(&shared).append(defined("not", &not)).expect("appends");
    open(&copy).append(defined("unit", &unit)).expect("appends");

    let home = store_of(&[]);
    write(
        &home,
        &[
            "add",
            "item",
            "--body",
            "item",
            "--as",
            &format!("{}/a", shared.display()),
        ],
        2,
    );
    let alone = with_shown(&home, "item", 3, &[&shared]);
    assert!(
        field(&alone, "price").contains(&format!("definition not held: {}", unit.hash().to_hex())),
        "{alone}"
    );
    assert_eq!(
        field(&with_shown(&home, "item", 3, &[&shared, &copy]), "price"),
        "0.250"
    );
}

// --- `define` and `--call` ----------------------------------------------------

/// The complement, the design note's `not` (`docs/design-kernel-definitions.md`,
/// section 6).
const NOT: &str =
    "Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))";
/// `or(a, b) = not(Conj([not(a), not(b)], p=0))`, with `not` by its word.
const OR: &str = "Call(definition='not', args=(Conj(terms=(Call(definition='not', args=(Arg(index=0, sort='term'),)), Call(definition='not', args=(Arg(index=1, sort='term'),))), p=0.0),))";
/// `claim(s, u) = or(s, not(u))`, with `or` and `not` by their words.
const CLAIM: &str = "Call(definition='or', args=(Flat(value=Arg(index=0, sort='unit')), Call(definition='not', args=(Flat(value=Arg(index=1, sort='unit')),))))";
/// The hashes of the three bodies, as `conformance/define.py` holds them.
const NOT_HASH: &str = "1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67";
const OR_HASH: &str = "607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e";
const CLAIM_HASH: &str = "8d007a77d9c152e23ff64eb28971d739d56618c5e251b4de8fe90265401d7e2a";
/// A body with a parameter of each sort: entity, instant, span, term, unit
/// and real.
const EVERY: &str = "Least(terms=(After(event=Arg(index=0, sort='entity'), anchor=Arg(index=1, sort='instant'), term=Shift(delta=Arg(index=2, sort='span'), term=Arg(index=3, sort='term')), pending=Flat(value=Arg(index=4, sort='unit')), needs=None), Offset(delta=Arg(index=5, sort='real'), term=Flat(value=0.5))))";

/// Append the todo `id` with the spec `term` on day 2, as another program
/// writes it: `add` refuses a `--term` that holds a call.
fn append_todo(root: &Path, id: &str, term: &str) {
    let store = prodrome_cli::open(root, Untrusted::none()).expect("opens");
    let term = prodrome::fpl::parse_term(term).expect("a term");
    for event in [
        mk_created(id, noon(2), "ada", id, "").expect("an event"),
        mk_spec_revised(id, noon(2), "ada", term, "").expect("an event"),
    ] {
        store
            .append(prodrome::schema::both::Both::of(
                prodrome::schema::side::Side::Left(event),
            ))
            .expect("writes");
    }
}

/// A store with the todos `ids` and the words `not`, `or` and `claim`,
/// defined by `ada` on day 1.
fn store_with_words(ids: &[&str]) -> PathBuf {
    let root = store_of(ids);
    assert_eq!(
        write(&root, &["define", "not", NOT, "--start-definitions"], 1),
        NOT_HASH
    );
    assert_eq!(write(&root, &["define", "or", OR], 1), OR_HASH);
    assert_eq!(write(&root, &["define", "claim", CLAIM], 1), CLAIM_HASH);
    root
}

/// The canonical print of each spec that a `SpecRevised` of `id` stored,
/// in the order of the store's events.
fn stored_specs(root: &Path, id: &str) -> Vec<String> {
    let store = prodrome_cli::open(root, Untrusted::none()).expect("opens");
    store
        .events()
        .expect("the events")
        .into_iter()
        .filter_map(|event| {
            let prodrome::schema::side::Side::Left(event) = event.into_side() else {
                return None;
            };
            let prodrome::event::EventKind::SpecRevised { spec, .. } = event.kind else {
                return None;
            };
            (event.header.todo.as_str() == id).then(|| prodrome::fpl::print_term(&spec))
        })
        .collect()
}

/// A WORD, CALLED: `define` prints the hash of the body, a todo priced by
/// `--call claim --arg 0.7 --arg 0.4` reads the claim's price, `show`
/// prints the call by its word and the words that write it again, and the
/// JSON names the call. `list` ends with the words of the store.
#[test]
fn a_word_is_defined_and_a_call_prices_by_it() {
    let root = store_with_words(&["a"]);
    let added = prodrome(
        &root,
        &[
            "add",
            "claim-9",
            "--body",
            "a claim",
            "--call",
            "claim",
            "--arg",
            "0.7",
            "--arg",
            "0.4",
            "--actor",
            "ada",
            "--at",
            &day(2),
        ],
    )
    .expect("adds");
    assert_eq!(
        added.warnings,
        ["claim = 8d007a77…"],
        "the word that --call resolved"
    );
    let claim = prodrome(
        &root,
        &["define", "claim2", CLAIM, "--actor", "ada", "--at", &day(2)],
    )
    .expect("defines");
    assert_eq!(
        claim.warnings,
        ["or = 607fe2b0…", "not = 1767cb11…"],
        "the words that the body resolved, in their order"
    );
    let show = shown(&root, "claim-9", 3);
    assert_eq!(field(&show, "price"), "0.654");
    assert_eq!(field(&show, "spec"), "claim(0.7, 0.4)");
    assert_eq!(
        field(&show, "calls"),
        "claim: 8d007a77…, also named: claim2"
    );
    assert_eq!(field(&show, "stated"), "--call claim --arg 0.7 --arg 0.4");
    let list = said(&root, &["list", "--at", &day(3)]);
    assert_eq!(list.lines().last(), Some("defined: claim, claim2, not, or"));

    let answer = json(&root, &["show", "claim-9", "--at", &day(3)]);
    let row = &answer["entries"][0];
    assert_eq!(
        row["spec"],
        format!("Call(definition='{CLAIM_HASH}', args=(0.7, 0.4))")
    );
    assert_eq!(row["shown"], "claim(0.7, 0.4)");
    assert_eq!(
        row["calls"],
        serde_json::json!([{
            "definition": CLAIM_HASH,
            "head": {"kind": "name", "word": "claim"},
            "names": ["claim", "claim2"],
            "text": "claim: 8d007a77…, also named: claim2",
        }])
    );
    assert_eq!(row["unexpanded"], serde_json::Value::Null);
    assert_eq!(
        answer["definitions"],
        serde_json::json!([{
            "genesis": genesis(&root),
            "names": {
                "claim": [CLAIM_HASH],
                "claim2": [CLAIM_HASH],
                "not": [NOT_HASH],
                "or": [OR_HASH],
            },
        }])
    );
}

/// THE ROUND TRIP OF THE WORDS OF A CALL, with an argument of each sort:
/// `add` writes a call, `show` states its words, and the words written
/// again by `add` and by `revise` store the same term, byte for byte. A
/// term argument that names a todo writes `Ref`, and the JSON row names it
/// in `reads`. After a later `define` of the word, the stated words name
/// the hash, and they still write the same term.
#[test]
fn the_words_of_a_call_of_each_sort_write_the_same_term() {
    let root = store_with_words(&["a", "b"]);
    write(&root, &["define", "every", EVERY], 1);
    let args: [&str; 6] = ["b", "2026-09-04T09:00:00", "-2d", "a", "0.25", "-0.5"];
    let mut add = vec!["add", "p", "--body", "write p", "--call", "every"];
    for arg in args {
        add.extend(["--arg", arg]);
    }
    write(&root, &add, 2);
    let stated = field(&shown(&root, "p", 3), "stated");
    assert_eq!(
        stated,
        "--call every --arg b --arg 2026-09-04T09:00:00 --arg -2d --arg a --arg 0.25 --arg -0.5"
    );
    let mut again = vec!["add", "q", "--body", "write q"];
    again.extend(stated.split(' '));
    write(&root, &again, 3);
    let mut revise = vec!["revise", "p"];
    revise.extend(stated.split(' '));
    write(&root, &revise, 4);
    let p = stored_specs(&root, "p");
    let q = stored_specs(&root, "q");
    assert_eq!(p.len(), 2);
    assert_eq!(p[0], p[1], "revise --call {stated}");
    assert_eq!(p[0], q[0], "add --call {stated}");
    let row = json(&root, &["show", "p", "--at", &day(5)]);
    assert_eq!(
        row["entries"][0]["waits"],
        serde_json::json!([{"store": null, "entity": "a"}])
    );

    write(&root, &["define", "every", "Arg(index=0, sort='term')"], 5);
    let stated = field(&shown(&root, "p", 6), "stated");
    let hash = stated.split(' ').nth(1).expect("a hash").to_owned();
    assert_eq!(hash.len(), 64, "{stated}");
    let mut revise = vec!["revise", "p"];
    revise.extend(stated.split(' '));
    write(&root, &revise, 6);
    let p = stored_specs(&root, "p");
    assert_eq!(p[2], p[0], "revise {stated}");
}

/// A LATER `define` CHANGES NO CALL: the call holds the hash, so the todo
/// reads the first body after `claim` names another. `show` prints the call
/// by its hash, says which word held the body and until when, and states
/// the words with the hash. The command warns on the standard error, and a
/// `revise --call claim` follows the new body.
#[test]
fn a_later_define_changes_no_call() {
    let root = store_with_words(&[]);
    write(
        &root,
        &[
            "add", "claim-9", "--body", "a claim", "--call", "claim", "--arg", "0.7", "--arg",
            "0.4",
        ],
        2,
    );
    let again = prodrome(
        &root,
        &[
            "define",
            "claim",
            "Call(definition='or', args=(Flat(value=Arg(index=0, sort='unit')), Flat(value=Arg(index=1, sort='unit'))))",
            "--actor",
            "ada",
            "--at",
            &day(3),
        ],
    )
    .expect("defines");
    let new = again.text.clone();
    assert_eq!(
        again.warnings,
        [
            "or = 607fe2b0…",
            "claim named the body 8d007a77…; each call written before keeps that body, and a todo follows the new body only after `prodrome revise <ID> --call claim …`",
        ]
    );
    let show = shown(&root, "claim-9", 4);
    assert_eq!(field(&show, "price"), "0.654");
    assert_eq!(field(&show, "spec"), "#8d007a77(0.7, 0.4)");
    assert_eq!(
        field(&show, "calls"),
        format!(
            "#8d007a77: 8d007a77… was claim until 2026-09-03T12:00:00; claim now reads {}…",
            &new[..8]
        )
    );
    assert_eq!(
        field(&show, "stated"),
        format!("--call {CLAIM_HASH} --arg 0.7 --arg 0.4")
    );
    write(
        &root,
        &[
            "revise", "claim-9", "--call", "claim", "--arg", "0.7", "--arg", "0.4",
        ],
        5,
    );
    let show = shown(&root, "claim-9", 6);
    assert_eq!(field(&show, "spec"), "Piecewise(head=#8d007a77(0.7, 0.4), pieces=(Piece(at=datetime(2026, 9, 5, 12, 0, 0), term=claim(0.7, 0.4)),))");
    // The new body reads `or(0.7, 0.4)` = 1 - M_0(0.3, 0.6).
    assert_eq!(field(&show, "price"), "0.576");
}

/// A WORD IN CONFLICT: two writers define `or` without seeing each other.
/// `--call or` is refused with both hashes; a call by hash writes, and
/// `show` prints it `or?(…)` with the conflict, and its words name the hash.
#[test]
fn a_word_in_conflict_is_refused_and_a_call_by_hash_shows_it() {
    let root = store_of(&[]);
    write(&root, &["define", "not", NOT, "--start-definitions"], 1);
    let copy = |from: &Path, to: &Path| {
        std::fs::create_dir_all(to.join("objects")).expect("a directory");
        for file in std::fs::read_dir(from.join("objects")).expect("objects") {
            let file = file.expect("a file").path();
            std::fs::copy(
                &file,
                to.join("objects").join(file.file_name().expect("a name")),
            )
            .expect("copies");
        }
    };
    let other = a_store();
    copy(&root, &other);
    write(&root, &["define", "or", OR], 2);
    let ben = said(
        &other,
        &[
            "define",
            "or",
            "Flat(value=Arg(index=0, sort='unit'))",
            "--actor",
            "ben",
            "--at",
            &day(2),
        ],
    );
    copy(&other, &root);
    let mut hashes = [OR_HASH.to_owned(), ben.clone()];
    hashes.sort();
    let before = objects(&root);
    let (refusal, status) = refused(
        &root,
        &[
            "add", "q", "--body", "q", "--call", "or", "--arg", "0.7", "--arg", "0.4",
        ],
        3,
    );
    assert_eq!(status, 2);
    assert_eq!(
        refusal,
        format!(
            "--call or: or has 2 definitions, which writers wrote without seeing each other: {}, {}; give --call the hash of the one you mean, or define or again",
            hashes[0], hashes[1]
        )
    );
    assert_eq!(objects(&root), before, "nothing was written");
    write(
        &root,
        &[
            "add", "q", "--body", "q", "--call", OR_HASH, "--arg", "0.7", "--arg", "0.4",
        ],
        3,
    );
    let show = shown(&root, "q", 4);
    assert_eq!(field(&show, "spec"), "or?(0.7, 0.4)");
    assert_eq!(
        field(&show, "calls"),
        format!(
            "or?: or has 2 definitions: {}…, {}…",
            &hashes[0][..8],
            &hashes[1][..8]
        )
    );
    assert_eq!(
        field(&show, "stated"),
        format!("--call {OR_HASH} --arg 0.7 --arg 0.4")
    );
    let list = said(&root, &["list", "--at", &day(4)]);
    assert_eq!(
        list.lines().last().map(str::to_owned),
        Some(format!(
            "defined: not, or (in conflict: {}…, {}…)",
            &hashes[0][..8],
            &hashes[1][..8]
        ))
    );
    // A `define` of the word replaces both writes: its change rests on
    // both, and the warning names what it rests on.
    let settled = prodrome(
        &root,
        &["define", "or", OR, "--actor", "ada", "--at", &day(5)],
    )
    .expect("defines");
    assert_eq!(
        settled.warnings,
        [
            "not = 1767cb11…".to_owned(),
            format!(
                "or had 2 definitions ({}…, {}…); this one replaces them, and each call written before keeps its body",
                &hashes[0][..8],
                &hashes[1][..8]
            ),
        ]
    );
    assert_eq!(field(&shown(&root, "q", 6), "spec"), "or(0.7, 0.4)");
}

/// AN UNTRUSTED DEFINITION IS A CLAIM: under a roster that names its
/// writer, the word names no body, `--call` by the word is refused with the
/// claimed hash, and `show` prints a call of the body by its hash with the
/// claim. Without the roster, the word names the body.
#[test]
fn an_untrusted_definition_is_a_claim() {
    let root = store_with_words(&[]);
    let half = said(
        &root,
        &[
            "define",
            "half",
            "Offset(delta=-0.5, term=Arg(index=0, sort='term'))",
            "--actor",
            "triage",
            "--at",
            &day(2),
        ],
    );
    write(
        &root,
        &["add", "h", "--body", "h", "--call", "half", "--arg", "0.8"],
        2,
    );
    let roster = |args: &[&str]| {
        let mut argv = vec!["--untrusted", "triage"];
        argv.extend(args);
        argv.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>()
    };
    let at = day(3);
    let show = said(
        &root,
        &roster(&["show", "h", "--at", &at])
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    assert_eq!(field(&show, "spec"), format!("#{}(0.8)", &half[..8]));
    assert_eq!(
        field(&show, "calls"),
        format!(
            "#{}: {}… has no name under this reading; triage claims the name half",
            &half[..8],
            &half[..8]
        )
    );
    assert_eq!(field(&show, "price"), "0.400");
    let run = prodrome(
        &root,
        &roster(&[
            "add", "i", "--body", "i", "--call", "half", "--arg", "0.8", "--actor", "ada",
        ])
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>(),
    );
    assert_eq!(prodrome_cli::exit::Exit::of(&run).code(), 2);
    assert_eq!(
        run.expect_err("a refusal").to_string(),
        format!("--call half: no Defined of half binds under this reading, because the policy does not trust its writer: triage claims {half}; give --call that hash to call the body anyway")
    );
    assert_eq!(field(&shown(&root, "h", 3), "spec"), "half(0.8)");
}

/// A CALL THAT DOES NOT EXPAND: over the fixture `todos-defined`, `show`
/// prints the finding of each call in the library's words, with the word
/// beside the hash where a word names the body: a body that the store does
/// not hold, a call that does not fit its body, and a call that costs more
/// than the limit.
#[test]
fn show_prints_each_finding_with_its_word() {
    let root = a_copy_of_the_fixture("todos-defined");
    let at = "2026-09-10T12:00:00";
    let show = |id: &str| said(&root, &["show", id, "--at", at]);
    let orphan = show("orphan");
    assert_eq!(
        field(&orphan, "price"),
        "does not link: definition not held: ca09899d9e48342345c173ffc0920744dc8404323df6790fc71d42b64cec98c8"
    );
    assert_eq!(field(&orphan, "spec"), "#ca09899d(0.5)");
    assert_eq!(
        field(&orphan, "calls"),
        "#ca09899d: definition not held: no Defined of this store gives ca09899d…"
    );
    assert!(field_lines(&orphan, "stated").is_empty(), "{orphan}");
    let misfit = show("misfit");
    assert_eq!(
        field(&misfit, "price"),
        "does not link: the call does not fit definition 1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67 (not): argument 0 is not of sort term"
    );
    assert_eq!(field(&misfit, "spec"), "not(0.5)");
    let huge = show("huge");
    assert_eq!(
        field(&huge, "price"),
        "does not link: the call of definition 13b2a3373698d0b7561b73f58ee08cde6368bc0c98e1704f3c4dbf8c5a71b197 (d4) costs 196606 nodes, more than the limit"
    );
    assert_eq!(field(&huge, "spec"), "d4(0.5)");
    let _ = std::fs::remove_dir_all(&root);
}

/// THE FIRST `Defined` OF A STORE IS A ONE-WAY DOOR: without
/// `--start-definitions`, `define` refuses, says what a program at the todo
/// schema alone loses, and writes nothing. With it, it writes, and a later
/// `define` needs no flag.
#[test]
fn the_first_define_asks_for_start_definitions() {
    let root = store_of(&["a"]);
    let before = objects(&root);
    let (refusal, status) = refused(&root, &["define", "not", NOT], 1);
    assert_eq!(status, 2);
    assert_eq!(refusal, prodrome_cli::define::FIRST);
    assert_eq!(
        refusal,
        "nothing was written: this would be the first Defined event of the store. After it, a program that opens the store at the todo schema alone, such as prodrome 0.11.0, reads the Defined event as a file that does not parse, leaves out every write that rests on it, and refuses every write to the store. To write it, run the same command with --start-definitions"
    );
    assert_eq!(objects(&root), before);
    assert_eq!(
        write(&root, &["define", "not", NOT, "--start-definitions"], 1),
        NOT_HASH
    );
    assert_eq!(write(&root, &["define", "or", OR], 1), OR_HASH);
}

/// Each refusal of `define` and of `--call`, with its words, its exit
/// status 2, and no object written. The store itself refuses none of them.
#[test]
fn define_and_call_refuse_what_they_can_prove_wrong_and_write_nothing() {
    let root = store_with_words(&["a"]);
    write(
        &root,
        &["add", "b", "--body", "b", "--call", "not", "--arg", "a"],
        1,
    );
    let before = objects(&root);
    let hex = "c".repeat(64);
    let unheld = format!(
        "{}{}",
        "ca09899d9e48342345c173ffc0920744", "dc8404323df6790fc71d42b64cec98c8"
    );
    let cases: Vec<(Vec<&str>, String)> = vec![
        (
            vec!["define", "1st", NOT],
            "NAME must be an identifier, got \"1st\"".to_owned(),
        ),
        (
            vec!["define", &hex, NOT],
            format!("NAME must not read as a hash, 64 lowercase hex characters, got \"{hex}\""),
        ),
        (
            vec!["define", "x", "Gate(gate="],
            "the body does not parse: parse_literal: expected an expression, got end of text".to_owned(),
        ),
        (
            vec!["define", "x", "Flat(value=Arg(index=1, sort='unit'))"],
            "the body is refused: parameter 0 is not used, but a later one is".to_owned(),
        ),
        (
            vec!["define", "x", "Call(definition='nope', args=(Arg(index=0, sort='term'),))"],
            "the body calls nope: the store defines no word nope; define it first with `prodrome define nope '<a body>'`, or write the hash of a body".to_owned(),
        ),
        (
            vec!["define", "x", "Call(definition='not', args=(0.5,))"],
            format!("the body holds a call that can never fit: the call does not fit definition {NOT_HASH} (not): argument 0 is not of sort term"),
        ),
        (
            vec!["add", "p", "--body", "p", "--call", "nope"],
            "--call nope: the store defines no word nope; define it first with `prodrome define nope '<a body>'`, or give --call the hash of a body".to_owned(),
        ),
        (
            vec!["add", "p", "--body", "p", "--call", &unheld],
            format!("--call {unheld}: the store holds no body {unheld}; define it first with `prodrome define <NAME> '<a body>'`"),
        ),
        (
            vec!["add", "p", "--body", "p", "--call", "claim", "--arg", "0.7"],
            "--call claim: the body takes 2 arguments (unit, unit), and 1 --arg was given; give one --arg for each, in order".to_owned(),
        ),
        (
            vec!["add", "p", "--body", "p", "--call", "claim", "--arg", "high", "--arg", "0.4"],
            "--arg high: argument 0 has the sort unit, which takes a number".to_owned(),
        ),
        (
            vec!["revise", "a", "--call", "claim", "--arg", "1.5", "--arg", "0.4"],
            format!("--call claim: nothing was written: the call does not fit definition {CLAIM_HASH} (claim): argument 0: a unit must be in [0, 1], got 1.5"),
        ),
        (
            vec!["add", "p", "--body", "p", "--call", "not", "--arg", "ghost"],
            "--arg ghost: the store holds no todo ghost; add it first with `prodrome add ghost --body <text>`, or give --arg a todo that the store holds".to_owned(),
        ),
        (
            vec!["revise", "a", "--call", "not", "--arg", "b"],
            format!("--call not --arg b: nothing was written, because at {} the new price would put a on a loop: a → b → a; to end the loop, revise a or b to remove its reference", day(1)),
        ),
    ];
    for (args, words) in &cases {
        let (refusal, status) = refused(&root, args, 1);
        assert_eq!(&refusal, words, "{args:?}");
        assert_eq!(status, 2, "{args:?}");
        assert_eq!(objects(&root), before, "{args:?} wrote nothing");
    }
    for clashing in [
        vec![
            "add",
            "p",
            "--body",
            "p",
            "--call",
            "not",
            "--priority",
            "3",
        ],
        vec!["add", "p", "--body", "p", "--call", "not", "--as", "a"],
        vec![
            "add",
            "p",
            "--body",
            "p",
            "--call",
            "not",
            "--deadline",
            "2026-09-20",
        ],
        vec!["add", "p", "--body", "p", "--arg", "0.5"],
    ] {
        let mut argv = vec!["prodrome".to_owned()];
        argv.extend(clashing.iter().map(|arg| (*arg).to_owned()));
        assert!(Cli::try_parse_from(argv).is_err(), "{clashing:?}");
    }
}

/// The help of `add` and `revise` names `--call` and says that the store
/// refuses no call; the help of `define` names the first `Defined`.
#[test]
fn the_help_names_call_and_define() {
    use clap::CommandFactory;
    for verb in ["add", "revise"] {
        let help = Cli::command()
            .find_subcommand_mut(verb)
            .expect("a verb")
            .clone()
            .render_long_help()
            .to_string();
        assert!(help.contains("--call <NAME|HASH>"), "{verb}: {help}");
        assert!(help.contains("--arg <V>"), "{verb}: {help}");
        assert!(
            help.contains("The store itself refuses none"),
            "{verb}: {help}"
        );
    }
    let help = Cli::command()
        .find_subcommand_mut("define")
        .expect("define")
        .clone()
        .render_long_help()
        .to_string();
    assert!(help.contains("--start-definitions"), "{help}");
    assert!(
        help.contains("The store itself refuses no `Defined`"),
        "{help}"
    );
}

/// Law 120 (SPEC §7.2, "Depth"): `list` and `show` of a store whose todos
/// form a chain of 3,000, each the least of a flat and the next, and of a
/// store whose todos form a ring of 1,200, each the reference to the next,
/// answer on a stack of one MiB. The walk of a loop path overflowed one MiB
/// at about 1,019 todos before it kept its own stack; the ring is no longer,
/// because `list` prints the path of every row, which costs the square of
/// its length. The head of the chain does not link, for a
/// term too deep, and a row that does not link asks the walk of `lacks`
/// what it waits on; each row of the ring is on a loop of 1,200 steps.
#[test]
fn a_long_chain_and_a_long_ring_list_and_show_on_one_mib() {
    let at = Datetime::new(2026, 11, 4, 9, 0, 0, 0).expect("an instant");
    for (ring, n) in [(false, 3_000), (true, 1_200)] {
        let root = a_store();
        said(&root, &["init", &root.display().to_string()]);
        let store = Store::new(&root, Untrusted::none());
        let records = (0..n).map(|i| {
            let next = mk_ref(format!("t{}", (i + 1) % n)).expect("a todo id");
            let spec = match (ring, i + 1 == n) {
                (true, _) => next,
                (false, true) => mk_flat(0.5).expect("a fulfillment"),
                (false, false) => {
                    prodrome::fpl::mk_least(vec![mk_flat(0.5).expect("a fulfillment"), next])
                        .expect("a least")
                }
            };
            mk_authored(
                &format!("t{i}"),
                at,
                "ada",
                "todo",
                at,
                "a step",
                Some(spec),
                vec![],
                "",
                "",
                "",
                None,
                vec![],
                vec![],
                "",
            )
            .expect("an event")
        });
        store.append_all(records).expect("writes");
        let (list, shown) = std::thread::scope(|scope| {
            std::thread::Builder::new()
                .stack_size(1 << 20)
                .spawn_scoped(scope, || {
                    (
                        said(&root, &["list", "--at", "2026-11-05T12:00:00"]),
                        said(&root, &["show", "t0", "--at", "2026-11-05T12:00:00"]),
                    )
                })
                .expect("a thread")
                .join()
                .expect("the verbs answer on a stack of one MiB")
        });
        assert!(list.starts_with(&format!("{n} open")), "{list}");
        let expected = if ring {
            "on a loop"
        } else {
            "nests deeper than 192 levels"
        };
        assert!(shown.contains(expected), "{shown}");
    }
}

/// A CALL TOO DEEP FOR THE BOUND ON THE DEPTH OF A TERM (SPEC §7.5,
/// "Nesting"): over a chain of words, each a call of the one before over an
/// `Offset`, `--call` refuses the deep call in the library's words with the
/// word beside the hash, and `show` of a call that a program wrote prints
/// the same finding on its line `price`.
#[test]
fn a_call_too_deep_is_refused_and_shown_with_its_word() {
    let root = store_of(&[]);
    let mut hash = write(
        &root,
        &[
            "define",
            "b0",
            "Arg(index=0, sort='term')",
            "--start-definitions",
        ],
        1,
    );
    for k in 1..=100 {
        hash = write(
            &root,
            &[
                "define",
                &format!("b{k}"),
                &format!("Call(definition='{hash}', args=(Offset(delta=0.0, term=Arg(index=0, sort='term')),))"),
            ],
            1,
        );
    }
    let words = format!("the call of definition {hash} (b100) nests deeper than 192 levels");
    let before = objects(&root);
    let (refusal, status) = refused(
        &root,
        &[
            "add", "deep", "--body", "deep", "--call", "b100", "--arg", "0.5",
        ],
        2,
    );
    assert_eq!(status, 2);
    assert_eq!(
        refusal,
        format!("--call b100: nothing was written: {words}")
    );
    assert_eq!(objects(&root), before);
    append_todo(
        &root,
        "deep",
        &format!("Call(definition='{hash}', args=(Flat(value=0.5),))"),
    );
    let show = shown(&root, "deep", 3);
    assert_eq!(field(&show, "price"), format!("does not link: {words}"));
    assert_eq!(field(&show, "spec"), "b100(0.5)");
}

// --- restate ------------------------------------------------------------------

/// Copy every object file of the store `from` into the store `to`. This is
/// the union of two copies of a store (SPEC §3, "Tips are derived").
fn join_objects(from: &Path, to: &Path) {
    for entry in std::fs::read_dir(from.join("objects")).expect("the store has objects") {
        let path = entry.expect("an entry").path();
        let file = path.file_name().expect("a file name").to_owned();
        std::fs::copy(&path, to.join("objects").join(file)).expect("copies");
    }
}

/// The reading of `id` on day `n`: its lines `conflict:content`, `body`
/// and `detail`.
struct Content {
    conflict: Vec<String>,
    body: String,
    detail: Option<String>,
    records: usize,
}

fn content_of(root: &Path, id: &str, n: u32) -> Content {
    let show = shown(root, id, n);
    let line = |name: &str| {
        show.lines()
            .find_map(|line| line.strip_prefix(&format!("{name:<10} ")))
            .map(str::to_owned)
    };
    Content {
        conflict: line("conflict:content")
            .map(|hashes| hashes.split(' ').map(str::to_owned).collect())
            .unwrap_or_default(),
        body: line("body").unwrap_or_default(),
        detail: line("detail"),
        records: line("content").map_or(0, |hashes| hashes.split(' ').count()),
    }
}

/// Two copies of one store that each add the todo `t` under one id, with
/// the bodies `first` and `second` and a detail each, and with different
/// prices, then are joined into the store that this answers: `first`'s
/// copy takes `second`'s objects, or `second`'s takes `first`'s.
fn two_copies_that_added_one_id(first: &str, second: &str, into_first: bool) -> PathBuf {
    let (one, two) = (a_store(), a_store());
    said(&one, &["init", &one.display().to_string()]);
    std::fs::create_dir_all(two.join("objects")).expect("creates");
    join_objects(&one, &two);
    for (root, actor, body, price) in [(&one, "ada", first, "30"), (&two, "lin", second, "40")] {
        said(
            root,
            &[
                "add",
                "t",
                "--body",
                body,
                "--detail",
                "a detail of the first",
                "--priority",
                price,
                "--actor",
                actor,
                "--at",
                &day(2),
            ],
        );
    }
    let (kept, other) = if into_first { (one, two) } else { (two, one) };
    join_objects(&other, &kept);
    let _ = std::fs::remove_dir_all(&other);
    kept
}

/// Law 140: two copies add one id with different bodies and are joined, and
/// the todo reads `conflict:content` and `conflict:spec`. `restate` then
/// leaves one content record, with the body that it was given and no
/// `conflict:content`, whichever copy took the other's objects. It writes
/// no price, so `conflict:spec` stays until a `revise` settles it. The
/// store verifies, with one head.
fn restate_settles_a_content_conflict(first: &str, second: &str, into_first: bool, body: &str) {
    let root = two_copies_that_added_one_id(first, second, into_first);
    let before = content_of(&root, "t", 3);
    assert_eq!(before.conflict.len(), 2, "two writers, two candidates");
    assert_eq!(before.records, 2);
    assert!(shown(&root, "t", 3).contains("conflict:spec"));

    write(
        &root,
        &["restate", "t", "--body", body, "--note", "both read"],
        4,
    );
    let after = content_of(&root, "t", 5);
    assert_eq!(after.conflict, Vec::<String>::new());
    assert_eq!(after.records, 1);
    assert_eq!(after.body, body);
    assert_eq!(after.detail, None, "a detail that is not given is empty");
    assert!(shown(&root, "t", 5).contains("conflict:spec"));
    let verified = said(&root, &["verify"]);
    assert!(verified.ends_with("1 head"), "{verified}");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn restate_settles_the_content_conflict_of_two_copies_that_added_one_id() {
    for into_first in [true, false] {
        restate_settles_a_content_conflict(
            "write it one way",
            "write it another",
            into_first,
            "settled",
        );
    }
}

/// Law 140 over generated bodies and both directions of the join.
mod law_140 {
    use super::*;
    use proptest::prelude::*;

    fn text() -> impl Strategy<Value = String> {
        "[a-z]{1,8}( [a-z]{1,8}){0,2}"
    }

    fn property(
        first: &str,
        second: &str,
        into_first: bool,
        body: &str,
    ) -> Result<(), TestCaseError> {
        prop_assume!(first != second);
        restate_settles_a_content_conflict(first, second, into_first, body);
        Ok(())
    }

    proptest! {
        #![proptest_config(cases::cases(64))]

        #[test]
        fn restate_settles_a_content_conflict_for_any_bodies(
            first in text(), second in text(), into_first in any::<bool>(), body in text()
        ) {
            property(&first, &second, into_first, &body)?;
        }
    }

    /// Law 140 over 20,000 pairs of copies, run once before a change to the
    /// content register is ready: `cargo test --release -p prodrome-cli
    /// --test verbs -- --ignored restate`.
    #[test]
    #[ignore = "run once before a change to the content register is ready"]
    fn a_long_run_of_restates() {
        let mut runner = proptest::test_runner::TestRunner::new(cases::cases(20_000));
        let draws = (text(), text(), any::<bool>(), text());
        if let Err(failure) = runner.run(&draws, |(a, b, into_first, body)| {
            property(&a, &b, into_first, &body)
        }) {
            panic!("{failure}");
        }
    }
}

/// Law 282: two copies each add one id with a short text and no detail, and
/// are joined. `show` reads both texts and `conflict:content`, and `restate`
/// settles the two.
#[test]
fn two_short_texts_for_one_id_are_a_content_conflict() {
    for into_first in [true, false] {
        let (one, two) = (a_store(), a_store());
        said(&one, &["init", &one.display().to_string()]);
        std::fs::create_dir_all(two.join("objects")).expect("creates");
        join_objects(&one, &two);
        for (root, actor, body) in [(&one, "ada", "buy milk"), (&two, "lin", "buy oat milk")] {
            said(
                root,
                &[
                    "add",
                    "t",
                    "--body",
                    body,
                    "--actor",
                    actor,
                    "--at",
                    &day(2),
                ],
            );
        }
        let (kept, other) = if into_first { (one, two) } else { (two, one) };
        join_objects(&other, &kept);

        let before = content_of(&kept, "t", 3);
        assert_eq!(before.conflict.len(), 2, "{}", shown(&kept, "t", 3));
        assert!(before.body.contains("buy milk"), "{}", before.body);
        assert!(before.body.contains("buy oat milk"), "{}", before.body);
        assert_eq!(before.records, 0);
        // The JSON answer has the same two texts for a page to show. It
        // refuses a store whose `.heads` does not list the joined objects.
        std::fs::remove_file(kept.join(".heads")).expect("the store has .heads");
        let json = said(&kept, &["show", "t", "--json", "--at", &day(3)]);
        let json: serde_json::Value = serde_json::from_str(&json).expect("JSON");
        assert_eq!(json["created"]["t"]["text"], before.body.as_str());

        write(&kept, &["restate", "t", "--body", "buy either milk"], 4);
        let after = content_of(&kept, "t", 5);
        assert_eq!(after.conflict, Vec::<String>::new());
        assert_eq!(after.body, "buy either milk");
        let _ = std::fs::remove_dir_all(&kept);
        let _ = std::fs::remove_dir_all(&other);
    }
}

/// Law 282: an empty short text states no text, so a later write that has one
/// replaces no text of the todo.
#[test]
fn an_empty_short_text_replaces_no_text() {
    let root = store_of(&["t"]);
    Store::new(&root, Untrusted::none())
        .append(mk_created("t", noon(2), "ada", "", "").expect("an event"))
        .expect("writes");
    assert_eq!(content_of(&root, "t", 3).body, "write t");
    let json = said(&root, &["show", "t", "--json", "--at", &day(3)]);
    let json: serde_json::Value = serde_json::from_str(&json).expect("JSON");
    assert_eq!(json["created"]["t"]["text"], "write t");
    let _ = std::fs::remove_dir_all(&root);
}

/// Law 140: on a todo with no conflict, `restate` changes the text like an
/// edit: the body and the detail read as given, and the todo reads no
/// conflict. Its record is dated and attributed as any write is.
#[test]
fn restate_edits_the_text_of_a_todo_with_no_conflict() {
    let root = store_of(&["t"]);
    write(
        &root,
        &[
            "restate",
            "t",
            "--body",
            "a better body",
            "--detail",
            "more",
        ],
        3,
    );
    let now = content_of(&root, "t", 4);
    assert_eq!(now.body, "a better body");
    assert_eq!(now.detail.as_deref(), Some("more"));
    assert_eq!(now.conflict, Vec::<String>::new());
    assert_eq!(now.records, 1);
    // An earlier reading is unchanged: the record is dated by `--at`.
    assert_eq!(content_of(&root, "t", 2).records, 0);

    write(&root, &["restate", "t", "--body", "the last body"], 5);
    let last = content_of(&root, "t", 6);
    assert_eq!(last.body, "the last body");
    assert_eq!(last.detail, None);
    assert_eq!(last.records, 1);
    assert!(said(&root, &["verify"]).starts_with("ok:"));
}

/// Law 140: `restate` is refused on an id that the store does not hold, with
/// exit status 3, and on an empty body, with exit status 2. Neither writes
/// an object.
#[test]
fn restate_is_refused_on_an_unknown_id_and_on_an_empty_body() {
    let root = store_of(&["t"]);
    let before = objects(&root);
    let (message, status) = refused(&root, &["restate", "ghost", "--body", "x"], 3);
    assert_eq!(
        (status, message.as_str()),
        (3, "no todo \"ghost\" in this store")
    );
    let (_, status) = refused(&root, &["restate", "t", "--body", "  "], 3);
    assert_eq!(status, 2);
    assert_eq!(objects(&root), before);
}

/// A store of three todos at the instant of the reading: the report is due
/// on the 15th, and the other two have a priority.
fn planned() -> PathBuf {
    let root = a_store();
    said(&root, &["init", &root.display().to_string()]);
    for (id, price) in [
        ("report", ["--deadline", "2026-09-15"]),
        ("hotel", ["--priority", "60"]),
        ("plants", ["--priority", "80"]),
    ] {
        said(
            &root,
            &[
                "add",
                id,
                "--body",
                id,
                price[0],
                price[1],
                "--actor",
                "ada",
                "--at",
                "2026-09-08T09:00:00",
            ],
        );
    }
    root
}

#[test]
fn a_store_with_no_group_lists_as_a_list_without_a_root() {
    let root = planned();
    let list = said(&root, &["list", "--at", "2026-09-14"]);
    assert!(!list.contains("priced against"), "{list}");
    // The row's own reading is the number, as before groups existed.
    assert!(list
        .lines()
        .nth(1)
        .expect("a row")
        .starts_with("0.335  report"));
    let outcome = prodrome(&root, &["list", "--groups", "--at", "2026-09-14"]).expect("answers");
    assert_eq!(outcome.text, list, "with no group, --groups is the list");
    assert!(outcome.warnings.iter().any(|line| line.contains("no root")));
}

#[test]
fn groups_are_made_with_add_and_revise_and_the_list_is_priced_against_the_root() {
    let root = planned();
    const AT: [&str; 4] = ["--actor", "ada", "--at", "2026-09-08T10:00:00"];
    let with = |args: &[&'static str]| [args, &AT[..]].concat();
    said(
        &root,
        &with(&["add", "work", "--body", "work", "--all-of", "report"]),
    );
    said(
        &root,
        &with(&[
            "add", "home", "--body", "home", "--all-of", "plants", "--offset", "0.5",
        ]),
    );
    said(
        &root,
        &with(&["add", "week", "--body", "week", "--all-of", "work,home"]),
    );
    // `revise` adds a member to the group, and a second one with a weight.
    said(
        &root,
        &with(&["revise", "work", "--all-of", "hotel", "--weight", "2"]),
    );

    let list = said(&root, &["list", "--at", "2026-09-14"]);
    let header = list.lines().next().expect("a header");
    assert!(header.ends_with("priced against the root week"), "{header}");
    let order: Vec<&str> = list
        .lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().nth(1))
        .collect();
    // No todo states what it does, so each todo that is not a group moves
    // only itself, and its own course gives its price: the report is due
    // soon, so it comes first. A group has no price, so the groups come
    // after the todos.
    assert_eq!(order[..3], ["report", "hotel", "plants"], "{list}");
    assert_eq!(order[3..], ["home", "week", "work"], "{list}");

    let tree = said(&root, &["list", "--groups", "--at", "2026-09-14"]);
    assert!(
        tree.contains("work  all of report, hotel (weight 2)  [reads "),
        "{tree}"
    );
    assert!(
        tree.contains("home  all of plants (offset 0.5)  [reads "),
        "{tree}"
    );
    let shown = said(&root, &["show", "work", "--at", "2026-09-14"]);
    assert!(
        shown.contains("rule       all of report, hotel (weight 2)"),
        "{shown}"
    );
    // A group has no price. A todo that is not a group has one.
    assert!(!shown.contains("plan price"), "{shown}");
    let hotel = said(&root, &["show", "hotel", "--at", "2026-09-14"]);
    assert!(hotel.contains("plan price"), "{hotel}");

    // Doing the report changes the prices, and the report leaves the tree.
    said(
        &root,
        &[
            "done",
            "report",
            "--actor",
            "ada",
            "--at",
            "2026-09-14T10:00:00",
        ],
    );
    let after = said(&root, &["list", "--groups", "--at", "2026-09-14T12:00:00"]);
    // The rule still names the report. Its line is gone from the tree.
    assert!(!after.contains("  report  report"), "{after}");
    assert_ne!(after.lines().nth(1), tree.lines().nth(1));
}

/// A group whose one member is a call that expands to a `Ref` is a group: `show`
/// prints its rule, and the store is priced against it (SPEC §7.6).
#[test]
fn a_group_of_a_call_is_a_root() {
    let root = store_of(&["a", "b"]);
    let same = write(
        &root,
        &[
            "define",
            "same",
            "Arg(index=0, sort='term')",
            "--start-definitions",
        ],
        1,
    );
    append_todo(
        &root,
        "goal",
        &format!("Mean(members=(Member(weight=1.0, term=Call(definition='{same}', args=(Ref(todo='a'),))),), p=-4.0)"),
    );
    assert_eq!(field(&shown(&root, "goal", 3), "rule"), "all of a");
    let list = said(&root, &["list", "--at", &day(3)]);
    let header = list.lines().next().expect("a header");
    assert!(header.ends_with("priced against the root goal"), "{header}");
}

/// Law 207: where the store has one root, each row of `list --json` and of
/// `show --json` has a `price`, the number that `list` prints in its price
/// column, at full precision, and `null` where the row has no number. A store
/// with no root adds no key.
#[test]
fn json_rows_carry_the_price_that_the_list_prints() {
    let root = planned();
    let at = "2026-09-14";
    assert!(json(&root, &["list", "--at", at])["entries"]
        .as_array()
        .expect("rows")
        .iter()
        .all(|row| row.get("price").is_none()));

    const AT: [&str; 4] = ["--actor", "ada", "--at", "2026-09-08T10:00:00"];
    let with = |args: &[&'static str]| [args, &AT[..]].concat();
    said(
        &root,
        &with(&["add", "week", "--body", "week", "--all-of", "report,plants"]),
    );
    said(
        &root,
        &with(&["add", "draft", "--body", "draft", "--priority", "50"]),
    );
    said(
        &root,
        &with(&[
            "effects",
            "draft",
            "Open(moves=(('report', Move(bound=AtLeast(level=1.0), likelihood=1.0)),))",
        ]),
    );
    let text = said(&root, &["list", "--at", at]);
    let answer = json(&root, &["list", "--at", at]);
    let rows = answer["entries"].as_array().expect("rows");
    assert_eq!(rows.len(), 5, "{text}");
    let mut numbers = 0;
    for (column, id) in text_rows(&text) {
        let row = rows
            .iter()
            .find(|row| row["todo"] == id.as_str())
            .expect("a row");
        let price = &row["price"];
        match price.as_f64() {
            Some(number) => {
                assert_eq!(format!("{number:.3}"), column, "{id}");
                numbers += 1;
            }
            None => {
                assert!(price.is_null(), "{id}: {price}");
                assert!(["∅", "—"].contains(&column.as_str()), "{id}: {column}");
            }
        }
    }
    assert!(numbers >= 3, "{text}");
    let draft = json(&root, &["show", "draft", "--at", at]);
    let row = &draft["entries"][0];
    let listed = rows
        .iter()
        .find(|row| row["todo"] == "draft")
        .expect("a row");
    assert_eq!(row["price"], listed["price"]);
    assert!(row["price"].is_number());
}

/// Law 207: in a store with no root, `list` prints the level of a goal whose
/// todo was done after its judgment, `show` names the level, and the JSON row
/// has it as `level`. The row's `value` stays the goal's own reading. A row
/// that no work changes has no such key.
#[test]
fn a_goal_shows_the_level_that_finished_work_gives() {
    let root = a_store();
    let fixture = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/effects-form/.");
    let copied = std::process::Command::new("cp")
        .args(["-r", fixture])
        .arg(&root)
        .status()
        .expect("cp starts");
    assert!(copied.success(), "the fixture is copied");
    let goal = |day| {
        let text = said(&root, &["list", "--at", day]);
        let answer = json(&root, &["list", "--at", day]);
        let row = answer["entries"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|row| row["todo"] == "release")
            .expect("a row")
            .clone();
        let column = text_rows(&text).into_iter().find(|(_, id)| id == "release");
        assert_eq!(row["value"], 0.4);
        assert!(row.get("price").is_none());
        (column.expect("a line").0, row.get("level").cloned())
    };
    assert_eq!(goal("2026-12-06"), ("0.400".to_owned(), None));
    let level = |level: f64| Some(serde_json::json!(level));
    assert_eq!(goal("2026-12-11"), ("0.300".to_owned(), level(0.3)));
    for todo in ["docs", "tests"] {
        let at = ["--actor", "ada", "--at", "2026-12-06T10:00:00"];
        said(&root, &[&["done", todo][..], &at[..]].concat());
    }
    assert_eq!(goal("2026-12-11"), ("1.000".to_owned(), level(1.0)));
    let shown = said(&root, &["show", "release", "--at", "2026-12-11"]);
    assert!(shown.contains("\nlevel      1.000"), "{shown}");
}

/// Law 208: `show` names the effects in force of a todo as the literals that
/// `prodrome effects` takes, in the line `effects` and in the key `effects`
/// of `show --json`. A todo that no `EffectsRevised` wrote has no line, and
/// the key holds the literal of effects that move nothing. A literal that
/// `show` prints, given again to `effects`, writes the same effects.
#[test]
fn show_names_the_effects_in_force_as_the_literals_that_effects_takes() {
    let root = planned();
    let at = "2026-09-14";
    let none = said(&root, &["show", "hotel", "--at", at]);
    assert!(!none.contains("\neffects"), "{none}");
    assert_eq!(
        json(&root, &["show", "hotel", "--at", at])["effects"],
        serde_json::json!(["Open(moves=())"])
    );

    const AT: [&str; 4] = ["--actor", "ada", "--at", "2026-09-08T10:00:00"];
    let with = |args: &[&'static str]| [args, &AT[..]].concat();
    let open = "Open(moves=(('report', Move(bound=AtLeast(level=1.0), likelihood=1.0)),))";
    // A store with no effects in force takes a link from `effects`, so the
    // first effects are written as the last release wrote them.
    let store = Store::new(&root, Untrusted::none());
    let moves = std::iter::once((
        TodoId::new("report").expect("an id"),
        Move {
            bound: Bound::AtLeast {
                level: Level::new(1.0).expect("a level"),
            },
            likelihood: Likelihood::new(1.0).expect("a likelihood"),
        },
    ))
    .collect();
    let seeded = mk_effects_revised(
        "hotel",
        Datetime::new(2026, 9, 8, 10, 0, 0, 0).expect("an instant"),
        "ada",
        Effects::Open { moves },
        "",
    )
    .expect("an event");
    store.append(seeded).expect("writes");
    let due = "Due(deadline=datetime(2026, 9, 20, 0, 0, 0), moves=(('plants', Outcome(done=Move(bound=AtMost(level=0.25), likelihood=0.5), missed=0.75)),))";
    for (todo, literal) in [("hotel", open), ("plants", due)] {
        if todo != "hotel" {
            said(&root, &with(&["effects", todo, literal]));
        }
        let text = said(&root, &["show", todo, "--at", at]);
        assert_eq!(field(&text, "effects"), literal, "{text}");
        assert_eq!(
            json(&root, &["show", todo, "--at", at])["effects"],
            serde_json::json!([literal])
        );
    }

    // The literal that `show` prints is one that `effects` takes.
    let printed = field(&said(&root, &["show", "hotel", "--at", at]), "effects");
    let mut argv = vec!["effects", "report", printed.as_str()];
    argv.extend(AT);
    said(&root, &argv);
    assert_eq!(
        field(&said(&root, &["show", "report", "--at", at]), "effects"),
        open
    );
}

/// `list` orders the todos of a store with a root by their prices, and a todo
/// that another todo's effects move has no price and comes after the priced
/// todos.
#[test]
fn list_orders_by_the_price_that_the_effects_state() {
    let root = planned();
    const AT: [&str; 4] = ["--actor", "ada", "--at", "2026-09-08T10:00:00"];
    let with = |args: &[&'static str]| [args, &AT[..]].concat();
    said(
        &root,
        &with(&["add", "week", "--body", "week", "--all-of", "report,plants"]),
    );
    said(
        &root,
        &with(&["add", "draft", "--body", "draft", "--priority", "50"]),
    );
    said(
        &root,
        &with(&[
            "effects",
            "draft",
            "Open(moves=(('report', Move(bound=AtLeast(level=1.0), likelihood=1.0)),))",
        ]),
    );
    let list = said(&root, &["list", "--at", "2026-09-14"]);
    let order: Vec<&str> = list
        .lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().nth(1))
        .collect();
    let price_of = |todo: &str| -> f64 {
        let row = list
            .lines()
            .find(|line| line.split_whitespace().nth(1) == Some(todo))
            .expect("a row");
        row.split_whitespace()
            .next()
            .and_then(|number| number.parse().ok())
            .expect("a number")
    };
    // `draft` moves `report`, so the report is a situation with no price. The
    // prices that remain are in rising order, and the situation and the
    // group come after them.
    let (priced, unpriced) = order.split_at(3);
    assert_eq!(unpriced, ["report", "week"], "{list}");
    assert_eq!(priced.first(), Some(&"draft"), "{list}");
    assert!(price_of("draft") < 1.0, "{list}");
    assert!(
        price_of(priced[0]) <= price_of(priced[1]) && price_of(priced[1]) <= price_of(priced[2]),
        "{list}"
    );
}

#[test]
fn a_group_refuses_a_loop_a_missing_member_and_a_flag_without_all_of() {
    let root = planned();
    said(
        &root,
        &[
            "add",
            "work",
            "--body",
            "work",
            "--all-of",
            "report",
            "--at",
            "2026-09-08T10:00:00",
            "--actor",
            "ada",
        ],
    );
    let refused = |args: &[&str]| {
        let args = [args, &["--actor", "ada"]].concat();
        prodrome(&root, &args)
            .expect_err("the verb refuses")
            .to_string()
    };
    assert!(refused(&["revise", "report", "--all-of", "work"]).contains("on a loop"));
    assert!(refused(&["add", "bad", "--body", "x", "--all-of", "ghost"])
        .contains("holds no todo ghost"));
    assert!(refused(&["revise", "work", "--all-of", "hotel", "--weight", "0"]).contains("weight"));
    assert!(Cli::try_parse_from(["prodrome", "add", "x", "--body", "x", "--weight", "2"]).is_err());
}

#[test]
fn a_group_takes_an_exponent_and_lets_a_member_go() {
    let root = planned();
    const AT: [&str; 4] = ["--actor", "ada", "--at", "2026-09-08T10:00:00"];
    let with = |args: &[&'static str]| [args, &AT[..]].concat();
    let rule = |todo: &str| {
        let shown = said(&root, &["show", todo, "--at", "2026-09-14"]);
        field(&shown, "rule")
    };
    said(
        &root,
        &with(&[
            "add",
            "work",
            "--body",
            "work",
            "--all-of",
            "report,hotel",
            "--exponent",
            "0",
        ]),
    );
    assert_eq!(rule("work"), "most of report, hotel");
    // `revise` keeps the exponent of a group unless it is given another.
    said(
        &root,
        &with(&["revise", "work", "--all-of", "plants", "--weight", "2"]),
    );
    assert_eq!(rule("work"), "most of report, hotel, plants (weight 2)");
    said(
        &root,
        &with(&["revise", "work", "--all-of", "plants", "--exponent", "-2"]),
    );
    assert_eq!(
        rule("work"),
        "the mean of exponent -2 of report, hotel, plants"
    );
    // A member goes out with its place and its numbers kept for the others.
    said(&root, &with(&["revise", "work", "--without", "hotel"]));
    assert_eq!(rule("work"), "the mean of exponent -2 of report, plants");

    let refused = |args: &[&str]| {
        let args = [args, &["--actor", "ada"]].concat();
        prodrome(&root, &args)
            .expect_err("the verb refuses")
            .to_string()
    };
    assert!(refused(&[
        "add",
        "bad",
        "--body",
        "x",
        "--all-of",
        "report",
        "--exponent",
        "1"
    ])
    .contains("--exponent 1"));
    assert!(
        refused(&["revise", "work", "--all-of", "hotel", "--exponent", "-33"])
            .contains("--exponent -33")
    );
    assert!(refused(&["revise", "report", "--without", "hotel"]).contains("not a group"));
    assert!(refused(&["revise", "work", "--without", "hotel"]).contains("--without hotel"));
    assert!(refused(&["revise", "work", "--without", "plants,plants"]).contains("twice"));
    assert!(refused(&["revise", "work", "--without", "report,plants"]).contains("needs a member"));
    for form in [["--priority", "5"], ["--without", "plants"]] {
        let args = [&["revise", "work", "--exponent", "0"][..], &form].concat();
        assert!(refused(&args).contains("give --all-of with it"));
    }
    // The refusals write nothing, so the rule stands.
    assert_eq!(rule("work"), "the mean of exponent -2 of report, plants");
    // `--without` is a form of the price on `revise` alone, and `--exponent`
    // belongs to `--all-of`.
    for args in [
        &["add", "x", "--body", "x", "--without", "a"][..],
        &["revise", "work", "--without", "a", "--priority", "5"],
        &["revise", "work", "--exponent", "0"],
    ] {
        let argv = [&["prodrome"][..], args].concat();
        assert!(Cli::try_parse_from(argv).is_err(), "{args:?}");
    }
}
