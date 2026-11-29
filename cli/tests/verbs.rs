//! The verbs, driven end to end against a store on disk.
//!
//! Through `Cli::try_parse_from` and never through a spawned process: the
//! command line's grammar is part of what is being tested, and the answer is a
//! value the library returned rather than bytes scraped off a pipe.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use prodrome::event::{canonical_envelope, mk_created, mk_sealed, mk_spec_revised, seal_hash};
use prodrome::fpl::{mk_flat, mk_ref};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::mk_authored;
use prodrome::store::Sender;
use prodrome_cli::command::Cli;
use prodrome_cli::{run, Outcome, Store};

use clap::Parser;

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
            "bassel",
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
            "bassel",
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
            "bassel",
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
            "bassel",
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
            "bassel",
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
            "bassel",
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
    assert!(prodrome(&root, &["revise", "publish", "--actor", "bassel"]).is_err());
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
            "bassel",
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
    assert!(prodrome(&root, &["done", "nope", "--actor", "bassel"]).is_err());
    assert!(prodrome(&root, &["show", "nope"]).is_err());
    assert!(prodrome(
        &root,
        &["add", "publish", "--body", "again", "--actor", "bassel"]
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
        &[
            "list",
            "--at",
            "2026-09-10T12:00:00",
            "--untrusted",
            "bassel",
        ],
    );
    assert!(text.contains("untrusted: bassel"), "{text}");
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
    let victim = root.join("objects").join(format!("{}.py", tip.as_str()));
    std::fs::write(&victim, "Sealed(prev=None, event=None)").expect("damages");

    let done = ["done", "publish", "--actor", "bassel"];
    let refusal = prodrome(&root, &done).expect_err("no honest tips");
    assert!(refusal.to_string().contains("prodrome fsck"), "{refusal}");

    let outcome = prodrome(&root, &["fsck"]).expect("fsck answers");
    assert!(!outcome.ok, "the report names what it set aside");
    assert_eq!(outcome.text.lines().count(), 1, "{}", outcome.text);
    assert!(
        outcome
            .text
            .starts_with(&format!("quarantine/{}.py", tip.as_str())),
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
            "bassel",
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
        mk_created("publish", at(9), "bassel", "publish the crate", "").expect("an event"),
    );
    let elder = seal_hash(&root_object);
    let branches = ["a-first-branch", "a-second-branch"].map(|todo| {
        mk_sealed(
            Some(elder.clone()),
            mk_created(todo, at(11), "bassel", "written elsewhere", "").expect("an event"),
        )
    });
    for object in [&root_object].into_iter().chain(&branches) {
        let name = seal_hash(object);
        store
            .adopt_objects(
                &[(name.clone(), canonical_envelope(object))].into(),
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
    assert!(healthy.left_out.is_empty(), "{:?}", healthy.left_out);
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
        assert_eq!(outcome.left_out.len(), 1, "{:?}", outcome.left_out);
        let line = &outcome.left_out[0];
        assert!(line.contains(&name), "{line}");
        assert!(line.contains("does not hash to its filename"), "{line}");
        assert!(line.contains("0 objects resting on it"), "{line}");
    }
    let refusal = prodrome(&root, &["done", "publish", "--actor", "bassel"])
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
            "bassel",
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
        .find_map(|line| line.strip_prefix(&format!("{name:<11}")))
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

/// A row has the thirteen keys that the wasm module prints, whatever the todo.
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
            "claimed",
            "conflicts",
            "content",
            "loop",
            "spec",
            "state",
            "stream",
            "todo",
            "unconfirmed",
            "unlinked",
            "value",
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
        ["at", "created", "entries", "order", "records"]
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
    let text = said(&root, &["list", "--at", at, "--untrusted", "bassel"]);
    let trusting = json(&root, &["show", "ship-the-cli", "--at", at]);
    let answer = json(
        &root,
        &["show", "ship-the-cli", "--at", at, "--untrusted", "bassel"],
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
            matches!(refusal, prodrome_cli::Error::Unverified(_)),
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
    use prodrome::reference::Todo;
    use prodrome::store::Sender;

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
    let store = Store::new(&root, Untrusted::none());
    let genesis: Envelope<prodrome::event::TodoEvent<Todo>> =
        Envelope::Genesis(mk_genesis("other", &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let created = mk_created(
        "ship",
        Datetime::new(2026, 9, 2, 9, 0, 0, 0).expect("an instant"),
        "ada",
        "ship v2",
        "",
    )
    .expect("an event");
    let change = Envelope::Change(mk_change(name.clone(), vec![], created).expect("a change"));
    for object in [&genesis, &change] {
        let digest = seal_hash(object);
        store
            .adopt_objects(
                &[(digest.clone(), canonical_envelope(object))].into(),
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
