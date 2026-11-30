//! `--snapshot-of` and `--term`, end to end against stores on disk (SPEC
//! §7.2, "A snapshot", and law 104): the worked case of
//! `docs/design-kernel-definitions.md`, section 6, the round trip of the
//! words, and each refusal, with its text and its exit status.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use clap::Parser;
use prodrome::event::mk_spec_revised;
use prodrome::fpl::parse_term;
use prodrome::policy::Untrusted;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome_cli::command::Cli;
use prodrome_cli::exit::Exit;
use prodrome_cli::{run, Error, Outcome};

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// A directory that no earlier run used.
fn a_dir(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "prodrome-snapshot-{}-{}-{name}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

fn prodrome(root: &Path, args: &[&str]) -> Result<Outcome, Error> {
    let mut argv: Vec<String> = vec!["prodrome".to_owned()];
    argv.extend(args.iter().map(|arg| (*arg).to_owned()));
    argv.extend(["--store".to_owned(), root.display().to_string()]);
    run(&Cli::try_parse_from(argv).expect("the arguments parse"))
}

fn said(root: &Path, args: &[&str]) -> String {
    prodrome(root, args)
        .unwrap_or_else(|why| panic!("{args:?}: {why}"))
        .text
}

/// The text and the exit status of a refusal.
fn refused(root: &Path, args: &[&str]) -> (String, u8) {
    let run = prodrome(root, args);
    let code = Exit::of(&run).code();
    (run.expect_err("a refusal").to_string(), code)
}

fn a_store(name: &str) -> PathBuf {
    let root = a_dir(name);
    said(&root, &["init", &root.display().to_string()]);
    root
}

const NOT: &str =
    "Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))";
const OR: &str = "Call(definition='not', args=(Conj(terms=(Call(definition='not', args=(Arg(index=0, sort='term'),)), Call(definition='not', args=(Arg(index=1, sort='term'),))), p=0.0),))";
const CLAIM: &str = "Call(definition='or', args=(Flat(value=Arg(index=0, sort='unit')), Call(definition='not', args=(Flat(value=Arg(index=1, sort='unit')),))))";

/// The expanded term of `claim(0.7, 0.4)`: the snapshot of `claim-9` on 5
/// January, which `conformance/snapshot.py` holds too.
const TAKEN: &str = "Gate(gate=Conj(terms=(Gate(gate=Flat(value=0.7), body=Offset(delta=-1.0, term=Flat(value=0.7))), Gate(gate=Gate(gate=Flat(value=0.4), body=Offset(delta=-1.0, term=Flat(value=0.4))), body=Offset(delta=-1.0, term=Gate(gate=Flat(value=0.4), body=Offset(delta=-1.0, term=Flat(value=0.4)))))), p=0.0), body=Offset(delta=-1.0, term=Conj(terms=(Gate(gate=Flat(value=0.7), body=Offset(delta=-1.0, term=Flat(value=0.7))), Gate(gate=Gate(gate=Flat(value=0.4), body=Offset(delta=-1.0, term=Flat(value=0.4))), body=Offset(delta=-1.0, term=Gate(gate=Flat(value=0.4), body=Offset(delta=-1.0, term=Flat(value=0.4)))))), p=0.0)))";

/// The store `claims` of the worked case: the three definitions, and
/// `claim-9` priced `claim(0.7, 0.4)` on 4 January.
fn claims() -> PathBuf {
    let root = a_store("claims");
    let at = "2027-01-04T09:00:00";
    said(
        &root,
        &[
            "define",
            "not",
            NOT,
            "--start-definitions",
            "--actor",
            "ada",
            "--at",
            at,
        ],
    );
    said(&root, &["define", "or", OR, "--actor", "ada", "--at", at]);
    said(
        &root,
        &["define", "claim", CLAIM, "--actor", "ada", "--at", at],
    );
    said(
        &root,
        &[
            "add", "claim-9", "--body", "a claim", "--call", "claim", "--arg", "0.7", "--arg",
            "0.4", "--actor", "ada", "--at", at,
        ],
    );
    root
}

fn json(root: &Path, args: &[&str]) -> serde_json::Value {
    serde_json::from_str(&said(root, args)).expect("JSON")
}

/// The line `name` of `show`, without its name.
fn line<'t>(shown: &'t str, name: &str) -> &'t str {
    shown
        .lines()
        .find_map(|line| {
            line.strip_prefix(name)
                .filter(|rest| rest.starts_with(' '))
                .map(str::trim_start)
        })
        .unwrap_or_else(|| panic!("no line {name}: {shown}"))
}

/// THE WORKED CASE (law 104). On 5 January, `items` prices `item-3` as
/// `claim-9` stands, and `item-4` as `claim-9` at every instant. On 1
/// February, `claim-9`'s evidence changes. `item-3` still reads
/// `0.6535898384862245`, with and without `claims` read beside it; `item-4`
/// follows, and reads `0.717157287525381` with `claims`, and `∅` without.
/// The stored term is the 32-node expansion, with no call, so `items` needs
/// no `Defined`. `show` prints the term, the words `--term` that write it
/// again, and the line `priced by`, from the note of the write.
#[test]
fn the_worked_case_does_not_follow() {
    let claims = claims();
    let items = a_store("items");
    let source = format!("{}/claim-9", claims.display());
    let at = "2027-01-05T09:00:00";
    said(
        &items,
        &[
            "add",
            "item-3",
            "--body",
            "an item",
            "--snapshot-of",
            &source,
            "--actor",
            "ada",
            "--at",
            at,
        ],
    );
    said(
        &items,
        &[
            "add", "item-4", "--body", "an item", "--as", &source, "--actor", "ada", "--at", at,
        ],
    );
    said(
        &claims,
        &[
            "revise",
            "claim-9",
            "--call",
            "claim",
            "--arg",
            "0.8",
            "--arg",
            "0.4",
            "--actor",
            "ada",
            "--at",
            "2027-02-01T09:00:00",
        ],
    );
    let later = "2027-03-01T09:00:00";
    let with = claims.display().to_string();
    let row = |answer: &serde_json::Value, todo: &str| {
        answer["entries"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|row| row["todo"] == todo)
            .cloned()
            .expect("the row")
    };
    let read = json(&items, &["list", "--json", "--at", later, "--with", &with]);
    let alone = json(&items, &["list", "--json", "--at", later]);
    assert_eq!(row(&read, "item-3")["value"], 0.6535898384862245);
    assert_eq!(row(&alone, "item-3")["value"], 0.6535898384862245);
    assert_eq!(row(&read, "item-3")["spec"], TAKEN);
    assert_eq!(row(&read, "item-4")["value"], 0.717157287525381);
    assert_eq!(row(&alone, "item-4")["value"], "absent");
    assert_eq!(said(&items, &["verify"]), "ok: 5 objects, 2 heads");

    let shown = said(&items, &["show", "item-3", "--at", later]);
    let genesis = claims_genesis(&claims);
    assert_eq!(line(&shown, "price"), "0.654");
    assert_eq!(line(&shown, "spec"), TAKEN);
    assert_eq!(line(&shown, "stated"), format!("--term '{TAKEN}'"));
    assert_eq!(
        line(&shown, "priced by"),
        format!("ada at {at}: snapshot of {genesis}/claim-9 as read at {at}")
    );
    assert!(!shown.contains("waits on"), "{shown}");
    let listed = said(&items, &["list", "--at", later]);
    assert!(
        listed.lines().any(|line| line == "0.654  item-3  an item"),
        "{listed}"
    );
}

fn claims_genesis(root: &Path) -> String {
    let dag = prodrome_cli::open(root, Untrusted::none())
        .expect("opens")
        .dag()
        .expect("reads");
    let (geneses, _) = prodrome_cli::others::geneses(&dag);
    geneses
        .into_iter()
        .next()
        .expect("a genesis")
        .as_str()
        .to_owned()
}

/// THE ROUND TRIP OF THE WORDS. The stated words of a snapshot, given to
/// `add`, write the same stored term, byte for byte: the `spec` of `show
/// --json` of the two todos is one print, and the print of the two
/// `SpecRevised` events differs only in their todo, their instant and their
/// note.
#[test]
fn the_stated_words_of_a_snapshot_write_it_again() {
    let claims = claims();
    let items = a_store("items");
    let source = format!("{}/claim-9", claims.display());
    said(
        &items,
        &[
            "add",
            "item-3",
            "--body",
            "an item",
            "--snapshot-of",
            &source,
            "--actor",
            "ada",
            "--at",
            "2027-01-05T09:00:00",
        ],
    );
    let shown = said(&items, &["show", "item-3", "--at", "2027-01-06"]);
    let stated = line(&shown, "stated");
    let text = stated
        .strip_prefix("--term '")
        .and_then(|rest| rest.strip_suffix('\''))
        .expect("the words --term");
    // The print holds no quote, so the shell's words are the print.
    said(
        &items,
        &[
            "add",
            "item-5",
            "--body",
            "again",
            "--term",
            text,
            "--actor",
            "ada",
            "--at",
            "2027-01-06T09:00:00",
        ],
    );
    let spec = |todo: &str| {
        json(&items, &["show", todo, "--json", "--at", "2027-01-07"])["entries"][0]["spec"].clone()
    };
    assert_eq!(spec("item-3"), spec("item-5"));
    assert_eq!(spec("item-3"), TAKEN);
    let again = said(&items, &["show", "item-5", "--at", "2027-01-07"]);
    assert_eq!(line(&again, "stated"), stated);
    assert_eq!(line(&again, "priced by"), "ada at 2027-01-06T09:00:00");
}

/// A todo of `items` whose function holds a call of a body that the store
/// does not hold, written by a program and not by the command line, which
/// refuses such a call.
fn orphan(items: &Path) {
    let store = prodrome_cli::open(items, Untrusted::none()).expect("opens");
    let call = parse_term(&format!(
        "Call(definition='{}', args=(0.5,))",
        "ab".repeat(32)
    ))
    .expect("a call");
    store
        .append(Both::of(Side::Left(
            mk_spec_revised(
                "orphan",
                prodrome::fpl::datetime_of(prodrome::fpl::parse_iso("2027-01-02").expect("a day"))
                    .expect("a day"),
                "ada",
                call,
                "",
            )
            .expect("an event"),
        )))
        .expect("appends");
}

/// EACH REFUSAL, ON DISK. Each writes nothing, and its exit status is 2.
#[test]
fn each_refusal_says_what_to_type_instead() {
    let claims = claims();
    let items = a_store("items");
    let i = |args: &[&str]| said(&items, args);
    for (todo, price) in [("a", "50"), ("b", "40"), ("z", "30")] {
        i(&[
            "add",
            todo,
            "--body",
            todo,
            "--priority",
            price,
            "--actor",
            "ada",
            "--at",
            "2027-01-01",
        ]);
    }
    // A loop from 10 January on: `b` reads `a` from the 8th, and `a` reads
    // `b` from the 10th, which the check of the revise on the 8th cannot see.
    i(&[
        "revise",
        "a",
        "--as",
        "b",
        "--actor",
        "ada",
        "--at",
        "2027-01-10",
    ]);
    i(&[
        "revise",
        "b",
        "--as",
        "a",
        "--actor",
        "ada",
        "--at",
        "2027-01-08",
    ]);
    i(&[
        "add",
        "orphan",
        "--body",
        "o",
        "--actor",
        "ada",
        "--at",
        "2027-01-01",
    ]);
    orphan(&items);
    let late = "Shift(delta=timedelta(days=-1), term=Piecewise(head=Flat(value=0.3), pieces=(Piece(at=datetime(9999, 12, 31, 12, 0, 0), term=Flat(value=0.7)),)))";
    said(
        &claims,
        &[
            "add",
            "late",
            "--body",
            "late",
            "--term",
            late,
            "--actor",
            "ada",
            "--at",
            "2027-01-05",
        ],
    );
    let late_in = format!("{}/late", claims.display());
    i(&[
        "add",
        "follows",
        "--body",
        "f",
        "--as",
        &late_in,
        "--actor",
        "ada",
        "--at",
        "2027-01-05",
    ]);
    let genesis = claims_genesis(&claims);
    let with = claims.display().to_string();
    let before = std::fs::read_dir(items.join("objects"))
        .expect("objects")
        .count();

    let snap = |of: &str, more: &[&str]| -> (String, u8) {
        let mut args = vec![
            "add",
            "c",
            "--body",
            "c",
            "--snapshot-of",
            of,
            "--actor",
            "ada",
            "--at",
            "2027-01-20",
        ];
        args.extend(more);
        refused(&items, &args)
    };
    assert_eq!(
        snap("ghost", &[]),
        ("--snapshot-of ghost: the store holds no todo ghost; give --snapshot-of a todo that `prodrome list` shows".to_owned(), 2)
    );
    assert_eq!(
        snap("a", &[]),
        ("--snapshot-of a: nothing was written: a is on a loop from 2027-01-10T00:00:00 on, and a snapshot holds a value at every instant; to read a at every instant as it changes, give --as a".to_owned(), 2)
    );
    assert_eq!(
        snap("orphan", &[]),
        (format!("--snapshot-of orphan: nothing was written: orphan does not link at every instant: definition not held: {}, and a snapshot holds a value at every instant; to read orphan at every instant as it changes, give --as orphan", "ab".repeat(32)), 2)
    );
    assert_eq!(
        snap("follows", &[]),
        ("--snapshot-of follows: nothing was written: at 2027-01-20T00:00:00 follows reads the todo late of the store ".to_owned()
            + &genesis[..8]
            + "…, which the command did not read, and the snapshot would hold absent there; give the directory of that store with --with DIR; to read follows at every instant as it changes, give --as follows", 2)
    );
    assert_eq!(
        snap("follows", &["--with", &with]),
        ("--snapshot-of follows: nothing was written: the snapshot of follows holds a field that the grammar cannot print: Piecewise instant must be a year in 1..=9999, got +10000-01-01T12:00:00; to read follows at every instant as it changes, give --as follows".to_owned(), 2)
    );
    let by_genesis = format!("{genesis}/claim-9");
    assert_eq!(
        snap(&by_genesis, &[]),
        (format!("--snapshot-of {by_genesis}: a snapshot reads the price of claim-9 now, and the command opens no store by its genesis; give the directory of the store: --snapshot-of DIR/claim-9"), 2)
    );
    let nowhere = a_dir("nowhere");
    let in_nowhere = format!("{}/x", nowhere.display());
    assert_eq!(
        snap(&in_nowhere, &[]),
        (format!("--snapshot-of {in_nowhere}: {} is not a store, because it holds no objects/ directory; give the directory of a store, as --store takes it", nowhere.display()), 2)
    );
    let here = format!("{}/a", items.display());
    assert_eq!(
        snap(&here, &[]),
        (
            format!("--snapshot-of {here}: this is the store you write to; write --snapshot-of a"),
            2
        )
    );
    assert_eq!(
        refused(&items, &["add", "c", "--body", "c", "--term", "Ref(todo='a')", "--actor", "ada"]),
        ("--term Ref(todo='a'): the term holds a reference or a call; to read another todo at every instant, give --as or --call, and to take its price as it stands now, give --snapshot-of".to_owned(), 2)
    );
    assert_eq!(
        std::fs::read_dir(items.join("objects"))
            .expect("objects")
            .count(),
        before,
        "no refusal wrote an object"
    );
    // A snapshot of the same todo on the 5th, before the loop, is taken.
    i(&[
        "add",
        "d",
        "--body",
        "d",
        "--snapshot-of",
        "a",
        "--actor",
        "ada",
        "--at",
        "2027-01-05",
    ]);
}

/// A term that the link gives within the bound, whose print nests deeper
/// than the 128 levels that the parse reads, inside the event: the most
/// urgent of a chain of todos, each the least of the one before and of a
/// number. The command refuses the snapshot, because a reader of the store
/// would leave the object out.
#[test]
fn a_snapshot_whose_event_does_not_parse_is_refused() {
    let items = a_store("chain");
    let i = |args: &[&str]| said(&items, args);
    i(&[
        "add",
        "z",
        "--body",
        "z",
        "--priority",
        "30",
        "--actor",
        "ada",
        "--at",
        "2027-01-01",
    ]);
    i(&[
        "add",
        "c0",
        "--body",
        "c",
        "--priority",
        "50",
        "--actor",
        "ada",
        "--at",
        "2027-01-01",
    ]);
    for n in 1..64 {
        let before = format!("c{}", n - 1);
        let todo = format!("c{n}");
        i(&[
            "add",
            &todo,
            "--body",
            "c",
            "--as",
            &before,
            "--as",
            "z",
            "--actor",
            "ada",
            "--at",
            "2027-01-01",
        ]);
    }
    let (text, code) = refused(
        &items,
        &[
            "add",
            "s",
            "--body",
            "s",
            "--snapshot-of",
            "c63",
            "--actor",
            "ada",
            "--at",
            "2027-01-02",
        ],
    );
    assert_eq!(
        (text.as_str(), code),
        ("--snapshot-of c63: nothing was written: a reader of the store could not parse the event: parse_literal: literal nests too deeply; to read the todo at every instant as it changes, give --as in place of --snapshot-of", 2)
    );
    i(&[
        "add",
        "s",
        "--body",
        "s",
        "--snapshot-of",
        "c40",
        "--actor",
        "ada",
        "--at",
        "2027-01-02",
    ]);
}

/// The store `core/tests/fixtures/todos-snapshot`, which this command line
/// wrote: the command line answers `list --json` as recorded beside it, and
/// `wasm/src/defined.rs` checks that the WebAssembly module reads each row
/// alike (law 104 across two readers). The fixture holds `items` alone: the
/// rows `item-3`, a snapshot of `claim-9` of another store, and `frozen`, a
/// snapshot of `base`, which was revised after it, read their values;
/// `item-4`, priced as `claim-9`, reads `∅`.
#[test]
fn a_store_with_snapshots_lists_as_recorded() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/fixtures");
    let root = a_dir("fixture");
    std::fs::create_dir_all(root.join("objects")).expect("a directory");
    for file in std::fs::read_dir(fixtures.join("todos-snapshot/objects")).expect("the fixture") {
        let file = file.expect("a file").path();
        std::fs::copy(
            &file,
            root.join("objects").join(file.file_name().expect("a name")),
        )
        .expect("copies");
    }
    let recorded = std::fs::read_to_string(fixtures.join("todos-snapshot.list.json"))
        .expect("a recorded answer");
    assert_eq!(
        said(&root, &["list", "--json", "--at", "2027-01-10T09:00:00"]),
        recorded.trim_end()
    );
    assert_eq!(said(&root, &["verify"]), "ok: 12 objects, 5 heads");
}
