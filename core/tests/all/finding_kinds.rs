//! The kinds of a finding, and its short form (SPEC §3, "`verify`", law
//! 111); the check of law 1 over a directory (`verify_prints`); and the
//! vectors of `conformance/finding.py`.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use prodrome::dag::{Dag, Finding};
use prodrome::declared::{Declaration, Declared};
use prodrome::event::{canonical_envelope, parse_envelope, Actor, Envelope, Hash};
use prodrome::policy::{Everything, Untrusted};
use prodrome::sign::Secret;
use prodrome::store::{verify_prints, EventStore};
use proptest::prelude::*;

use crate::common::vectors::{each, field, maybe_text, text, text_at, vectors};

/// Every kind that a short form begins with.
const KINDS: [&str; 26] = [
    "below",
    "broken",
    "crossing",
    "cycle",
    "dated",
    "forged",
    "foreign",
    "garbage",
    "incomplete",
    "io",
    "leftover",
    "manifest",
    "not-text",
    "quarantined",
    "redundant",
    "stale-heads",
    "stranger",
    "tampered",
    "uncanonical",
    "unheld",
    "unignored",
    "unlisted",
    "unmet",
    "unparsed",
    "unread-io",
    "unsigned",
];

type Store = EventStore<Declared, Untrusted>;

/// The schema of notes of `conformance/finding.py`: a text, a level that
/// only climbs, and a citation that must name a `Wrote`. Its events are
/// enough to break a store in every way that `verify` reports.
fn notes() -> Declaration {
    Declaration::admit(text_at(&vectors("finding.py"), "schema"))
        .expect("the schema of notes is lawful")
}

/// A fresh directory for one store, whose path holds `marker`.
fn scratch(marker: &str) -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let root = std::env::temp_dir().join(format!(
        "prodrome-kinds-{}-{}-{marker}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(root.join("objects")).expect("creates objects/");
    root
}

/// The files of one store, written as a host writes them.
struct Files<'s> {
    root: &'s Path,
    schema: &'s Declaration,
}

impl Files<'_> {
    /// Writes `bytes` under `name`, which need not be their hash.
    fn put(&self, name: &Hash, bytes: &[u8]) {
        let file = self.root.join("objects").join(format!("{name}.py"));
        fs::write(file, bytes).expect("writes an object file");
    }

    /// Writes `bytes` under their own hash, and answers the hash.
    fn named(&self, bytes: &[u8]) -> Hash {
        let name = Hash::of_bytes(bytes);
        self.put(&name, bytes);
        name
    }

    /// Writes the canonical print of the object that `text` parses to.
    fn object(&self, text: &str) -> Hash {
        self.named(canonical(self.schema, text).as_bytes())
    }
}

fn canonical(schema: &Declaration, text: &str) -> String {
    canonical_envelope(&parse(schema, text))
}

fn parse(schema: &Declaration, text: &str) -> Envelope<Declared> {
    parse_envelope::<Declared>(schema, text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// The strings that a store of one draw holds, and that no short form may
/// print: every text field, every name of a note, every actor, every
/// number, every instant and the path of the store.
#[derive(Debug, Clone)]
struct Markers {
    word: String,
    level: u64,
    minute: u32,
}

impl Markers {
    /// The marker `tag`: the draw's word, which holds no hex digit, so that
    /// no name of an object can hold it.
    fn of(&self, tag: &str) -> String {
        format!("{}{tag}", self.word)
    }

    fn at(&self, hour: u32) -> String {
        format!("datetime(2026, 10, 1, {hour}, {}, 0)", self.minute)
    }

    /// Every marker: the word, which every text marker holds, the numbers,
    /// and the instants as `verify` prints them.
    fn all(&self) -> Vec<String> {
        let mut all = vec![self.word.clone()];
        all.extend([self.level, self.level + 7].map(|level| level.to_string()));
        all.extend((1..10).map(|hour| format!("2026-10-01T{hour:02}:{:02}:00", self.minute)));
        all
    }
}

fn markers() -> impl Strategy<Value = Markers> {
    (
        "[g-z]{8}",
        1_000_000_000_000_u64..9_000_000_000_000,
        0_u32..60,
    )
        .prop_map(|(word, level, minute)| Markers {
            word,
            level,
            minute,
        })
}

/// Stores broken in every way that a finding reports, each field of each
/// event a marker of `m`, and the path of each store too: every finding of
/// `verify` and of `verify_prints` over them, and of `Dag::verify` over a
/// cycle.
fn broken(m: &Markers) -> Vec<Finding> {
    let schema = notes();
    let root = scratch(&m.of("x"));
    let files = Files {
        root: &root,
        schema: &schema,
    };
    let (note, ada, bob, carol) = (m.of("note"), m.of("ada"), m.of("bob"), m.of("carol"));
    let text = m.of("text");
    let genesis = files.object(&format!(
        "Genesis(label='{}', nonce='{}')",
        m.of("label"),
        "ab".repeat(16)
    ));
    let change = |genesis: &Hash, deps: &[&Hash], event: String| {
        let mut deps: Vec<String> = deps.iter().map(|dep| format!("'{dep}'")).collect();
        deps.sort();
        let deps = match deps.as_slice() {
            [one] => format!("({one},)"),
            _ => format!("({})", deps.join(", ")),
        };
        files.object(&format!(
            "Change(genesis='{genesis}', deps={deps}, event={event})"
        ))
    };
    let wrote = |note: &str, hour, actor: &str| {
        format!(
            "Wrote(note='{note}', at={}, actor='{actor}', text='{text}')",
            m.at(hour)
        )
    };
    let rated = |level| {
        format!(
            "Rated(note='{note}', at={}, actor='{ada}', level={level})",
            m.at(3)
        )
    };
    let first = change(&genesis, &[], wrote(&note, 2, &ada));
    let high = change(&genesis, &[&first], rated(m.level + 7));
    // Below: a level beneath the level that it rests on.
    change(&genesis, &[&high], rated(m.level));
    // Unmet, twice: a citation of an absent object, and of a `Rated`.
    let absent = Hash::of_bytes(m.of("absent").as_bytes());
    let cite = |deps: &[&Hash], source: &Hash| {
        let event = format!(
            "Cited(note='{}', at={}, actor='{ada}', source='{source}')",
            m.of("cited"),
            m.at(4)
        );
        change(&genesis, deps, event)
    };
    let cited = cite(&[], &absent);
    cite(&[&cited], &high);
    // Foreign: a dep that is a write to another note.
    change(&genesis, &[&first], wrote(&m.of("other"), 5, &ada));
    // Redundant: a dep that the other dep rests on.
    change(&genesis, &[&first, &high], wrote(&note, 5, &ada));
    // Crossing: a dep of another genesis.
    let second = files.object(&format!(
        "Genesis(label='{}', nonce='{}')",
        m.of("second"),
        "cd".repeat(16)
    ));
    change(&second, &[&first], wrote(&note, 6, &ada));
    // Stranger: a genesis that is no genesis.
    change(&first, &[], wrote(&m.of("stranger"), 6, &ada));
    // Broken: a dep that the store lacks.
    change(&genesis, &[&absent], wrote(&m.of("broken"), 7, &ada));
    // Incomplete: a snapshot of a tip that the store lacks.
    let lacked = Hash::of_bytes(m.of("lacked").as_bytes());
    files.object(&format!(
        "Snapshot(genesis='{genesis}', tips=('{lacked}',), previous='')"
    ));
    // Unsigned: a writer with a key, and no signature.
    let key = Secret::new(&"11".repeat(32)).expect("a seed").public();
    files.object(&format!(
        "KeyAdded(genesis='{genesis}', actor='{carol}', key='{}')",
        key.as_str()
    ));
    change(&genesis, &[], wrote(&m.of("signed"), 8, &carol));
    // Forged: a signature that does not verify.
    files.object(&format!(
        "Signed(object='{first}', key='{}', signature='{}')",
        key.as_str(),
        "00".repeat(64)
    ));
    // The files that are no objects.
    files.put(
        &Hash::of_bytes(m.of("was").as_bytes()),
        wrote(&note, 9, &ada).as_bytes(),
    );
    files.named(&[&[0xff_u8][..], m.of("binary").as_bytes()].concat());
    files.named(
        format!(
            "Change(genesis='{genesis}', deps=(), event=Rated(note='{note}', at={}, \
             actor='{ada}', level='{}'))",
            m.at(9),
            m.of("level")
        )
        .as_bytes(),
    );
    files.named(format!("Wrote(text='{text}'").as_bytes());
    let directory = Hash::of_bytes(m.of("directory").as_bytes());
    fs::create_dir_all(root.join("objects").join(format!("{directory}.py")))
        .expect("makes a directory where an object file goes");
    // Uncanonical: a genesis with a comment, read at the schema as a genesis.
    files.named(
        format!(
            "{}  # {}",
            canonical(
                &schema,
                &format!(
                    "Genesis(label='{}', nonce='{}')",
                    m.of("third"),
                    "ef".repeat(16)
                )
            ),
            m.of("comment")
        )
        .as_bytes(),
    );
    // The files of the root.
    fs::write(root.join("objects").join("stray.tmp"), m.of("stray")).expect("writes");
    fs::write(root.join("HEAD"), m.of("head")).expect("writes");
    fs::create_dir_all(root.join("refs")).expect("makes refs/");
    fs::create_dir_all(root.join("quarantine")).expect("makes quarantine/");
    let aside = Hash::of_bytes(m.of("aside").as_bytes());
    fs::write(
        root.join("quarantine").join(format!("{aside}.py")),
        m.of("aside"),
    )
    .expect("writes");
    fs::write(root.join(".heads"), "Heads(count=0, tips=())").expect("writes");
    // Unheld, and unlisted for each object that `objects/` holds: a
    // manifest that lists one name, which the store lacks.
    fs::write(root.join("index.json"), format!("[\"{absent}\"]\n")).expect("writes");

    let store = Store::at(&root, Untrusted::none(), schema.clone());
    let mut found = store.verify();
    found.extend(verify_prints(&root));
    fs::remove_dir_all(&root).expect("removes the store");

    // Dated: an untrusted writer dated before what it rests on. `verify`
    // reads the dates only where no parent is missing, so in a store of its
    // own.
    let root = scratch(&m.of("x"));
    let files = Files {
        root: &root,
        schema: &schema,
    };
    let genesis = files.object(&format!(
        "Genesis(label='{}', nonce='{}')",
        m.of("label"),
        "ab".repeat(16)
    ));
    let first = files.object(&format!(
        "Change(genesis='{genesis}', deps=(), event={})",
        wrote(&note, 2, &ada)
    ));
    files.object(&format!(
        "Change(genesis='{genesis}', deps=('{first}',), event={})",
        wrote(&note, 1, &bob)
    ));
    let policy = Untrusted::of([Actor::new(bob.clone()).expect("an actor")]);
    // Manifest: an `index.json` that is no array of object names.
    fs::write(root.join("index.json"), m.of("manifest")).expect("writes");
    found.extend(Store::at(&root, policy, schema.clone()).verify());
    fs::remove_dir_all(&root).expect("removes the store");

    // A store whose objects/ is a file: the store's own input fails.
    let root = scratch(&m.of("x"));
    fs::remove_dir_all(root.join("objects")).expect("removes objects/");
    fs::write(root.join("objects"), m.of("file")).expect("writes");
    found.extend(Store::at(&root, Untrusted::none(), schema.clone()).verify());
    found.extend(verify_prints(&root));
    fs::remove_dir_all(&root).expect("removes the store");

    // A cycle, which no store on disk can hold: two objects under names
    // that are not their hashes, each resting on the other.
    let (one, two) = (
        Hash::of_bytes(m.of("one").as_bytes()),
        Hash::of_bytes(m.of("two").as_bytes()),
    );
    let looped = |dep: &Hash, hour| {
        parse(
            &schema,
            &format!(
                "Change(genesis='{genesis}', deps=('{dep}',), event={})",
                wrote(&note, hour, &ada)
            ),
        )
    };
    let dag: Dag<Declared> = [
        (
            genesis.clone(),
            parse(
                &schema,
                &format!(
                    "Genesis(label='{}', nonce='{}')",
                    m.of("label"),
                    "ab".repeat(16)
                ),
            ),
        ),
        (one.clone(), looped(&two, 1)),
        (two.clone(), looped(&one, 2)),
    ]
    .into_iter()
    .collect();
    found.extend(dag.verify(&Everything));
    found
}

/// Is `name` a name that a short form may print: an object's name, a file
/// that `quarantine/` holds under an object's name, or one of `files`?
fn a_name(name: &str, files: &BTreeSet<&str>) -> bool {
    let hash = |name: &str| Hash::new(name.to_owned()).is_ok();
    let aside = name
        .strip_prefix("quarantine/")
        .and_then(|file| file.strip_suffix(".py"))
        .is_some_and(hash);
    hash(name) || aside || files.contains(name)
}

proptest! {
    #![proptest_config(crate::common::cases::cases(32))]

    /// Law 111: the short form of every finding holds its kind and names
    /// alone. A store whose every text field, name of a note, actor, number
    /// and instant is a marker that appears nowhere else is broken in each
    /// way that a finding reports. No short form holds a marker, each one
    /// is a kind followed by names of objects and files, and the findings
    /// cover every kind.
    #[test]
    fn the_short_form_holds_no_content(m in markers()) {
        let found = broken(&m);
        let files: BTreeSet<&str> = ["objects/stray.tmp", "HEAD", "refs/", ".heads", "index.json"].into();
        let mut kinds = BTreeSet::new();
        for finding in &found {
            let short = finding.short().to_string();
            for marker in m.all() {
                prop_assert!(!short.contains(&marker), "{short} holds {marker}");
            }
            let mut words = short.split(' ');
            let kind = words.next().unwrap_or_default();
            prop_assert!(KINDS.contains(&kind), "{short}: the kind {kind}");
            for name in words {
                prop_assert!(a_name(name, &files), "{short}: the name {name}");
            }
            kinds.insert(kind.to_owned());
        }
        let every: BTreeSet<String> = KINDS.iter().map(|kind| (*kind).to_owned()).collect();
        prop_assert_eq!(kinds, every, "every kind, in {:#?}", found);
        // The detail is there: the sentences quote the markers.
        let said: String = found.iter().map(ToString::to_string).collect();
        for tag in ["level", "carol", "x"] {
            prop_assert!(said.contains(&m.of(tag)), "a sentence quotes {}", m.of(tag));
        }
    }
}

/// A store at the schema of notes reads a print that hashes to its name and
/// that is not canonical as the object that it parses to, and `verify`
/// finds nothing. `verify_prints` reports it (law 1).
#[test]
fn a_print_that_is_not_canonical_is_read_and_breaks_law_1() {
    let schema = notes();
    let root = scratch("canonical");
    let files = Files {
        root: &root,
        schema: &schema,
    };
    let print = canonical(
        &schema,
        &format!("Genesis(label='a', nonce='{}')", "ab".repeat(16)),
    );
    let whole = files.named(print.as_bytes());
    let spaced = files.named(format!("{print} ").as_bytes());
    let store = Store::at(&root, Untrusted::none(), schema);
    let held: BTreeSet<Hash> = store
        .dag()
        .expect("reads")
        .objects()
        .keys()
        .cloned()
        .collect();
    let verified = store.verify();
    let lawful = verify_prints(&root);
    fs::remove_dir_all(&root).expect("removes the store");
    assert_eq!(held, BTreeSet::from([whole, spaced.clone()]));
    assert_eq!(verified, Vec::new());
    assert_eq!(lawful, vec![Finding::Uncanonical(spaced)]);
}

/// `verify_prints` and a store's read share one read of a print, so the
/// two find the same unread files, in the same words, at every schema: the
/// open vocabulary refuses only what the grammar refuses.
#[test]
fn a_store_and_the_check_of_law_1_read_a_print_alike() {
    let schema = notes();
    let root = scratch("alike");
    let files = Files {
        root: &root,
        schema: &schema,
    };
    files.put(&Hash::of_bytes(b"a"), b"b");
    files.named(b"\xff\xfe");
    files.named(b"Wrote(text='a'");
    let store = Store::at(&root, Untrusted::none(), schema);
    let unread = |findings: Vec<Finding>| -> Vec<String> {
        findings
            .iter()
            .filter(|finding| matches!(finding, Finding::Unread { .. }))
            .map(ToString::to_string)
            .collect()
    };
    let verified = unread(store.verify());
    let lawful = unread(verify_prints(&root));
    fs::remove_dir_all(&root).expect("removes the store");
    assert_eq!(verified.len(), 3);
    assert_eq!(verified, lawful);
}

// --- conformance/finding.py --------------------------------------------------

/// The files of one case, written into a fresh store.
fn write_case(root: &Path, case: &prodrome::literal::Value) {
    for file in each(case, "files") {
        let path = root.join(text_at(file, "path"));
        let call = file.as_call().expect("a file");
        match call.name.as_str() {
            "File" => fs::write(&path, text_at(file, "text")).expect("writes"),
            "Bytes" => fs::write(&path, hex(text_at(file, "hex"))).expect("writes"),
            "Directory" => fs::create_dir_all(&path).expect("makes a directory"),
            other => panic!("no file of the kind {other}"),
        }
    }
}

fn hex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).expect("hex"))
        .collect()
}

/// The vectors of `conformance/finding.py`: for each tiny store, broken in
/// one way, the findings of `verify` at the schema of the file, or of
/// `verify_prints`, are exactly the expected ones, each by its short form
/// (law 111) and, where it does not depend on the machine, by its sentence.
#[test]
fn the_finding_vectors_read_as_frozen() {
    let data = vectors("finding.py");
    let schema = notes();
    let untrusted: Vec<Actor> = each(&data, "untrusted")
        .iter()
        .map(|actor| Actor::new(text(actor)).expect("an actor"))
        .collect();
    let cases = each(&data, "cases");
    let mut kinds = BTreeSet::new();
    for case in cases {
        let why = text_at(case, "why");
        let root = scratch("vector");
        fs::remove_dir_all(root.join("objects")).expect("removes objects/");
        write_case(&root, case);
        let found = match text_at(case, "check") {
            "verify" => Store::at(&root, Untrusted::of(untrusted.clone()), schema.clone()).verify(),
            "prints" => verify_prints(&root),
            other => panic!("no check {other}"),
        };
        fs::remove_dir_all(&root).expect("removes the store");
        let expected = each(case, "findings");
        let shorts: Vec<String> = found.iter().map(|f| f.short().to_string()).collect();
        let wanted: Vec<&str> = expected.iter().map(|f| text_at(f, "short")).collect();
        assert_eq!(shorts, wanted, "{why}");
        for (finding, expected) in found.iter().zip(expected) {
            if let Some(says) = maybe_text(field(expected, "says")) {
                assert_eq!(finding.to_string(), says, "{why}");
            }
        }
        kinds.insert(text_at(case, "kind").to_owned());
        assert!(
            shorts
                .iter()
                .any(|short| short.split(' ').next() == Some(text_at(case, "kind"))),
            "{why}: a finding of its kind"
        );
    }
    let every: BTreeSet<String> = KINDS
        .iter()
        .filter(|kind| **kind != "cycle")
        .map(|kind| (*kind).to_owned())
        .collect();
    assert_eq!(kinds, every, "a case for each kind but a cycle");
}
