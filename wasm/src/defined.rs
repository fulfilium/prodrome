//! A store with definitions and calls, `core/tests/fixtures/todos-defined`:
//! every export's answer, byte for byte (`snapshots/defined.txt`), and each
//! row as the command line reads the same directory.
//!
//! The fixture holds the bodies `not`, `or`, `claim` and `d1` to `d4` by
//! `ada`, a body `half` by the untrusted actor `triage`, a second body of
//! `or` by `ben` that `ada` did not see, and seven todos: a call that links
//! (`claimed`), a call of a body that the store does not hold (`orphan`), a
//! call that does not fit its body (`misfit`), a call that costs more than
//! the limit (`huge`), a todo priced as `orphan` (`follows`), a call of
//! `half` (`halved`), and a flat price (`plain`). The command line's answers
//! to `list --json` over it are recorded beside it, and
//! `cli/tests/verbs.rs::a_store_with_definitions_lists_as_recorded` checks
//! that the command line gives them.
//!
//! The fixture `core/tests/fixtures/todos-snapshot` holds todos priced by
//! snapshots (SPEC §7.2, "A snapshot"), and the module reads its rows as the
//! command line reads them too (law 104).

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use prodrome::fpl::{parse_iso, Standing};
use prodrome_wasm_exports::wire::{parse_env, parse_linked};
use serde_json::{json, Value};

const SNAPSHOT: &str = include_str!("../snapshots/defined.txt");
const AT: &str = "2026-09-10T12:00:00";
/// The two policies of the recorded answers: no roster, and the roster
/// `triage`, each with the file of the command line's answer.
const POLICIES: [(&str, &str); 2] = [
    ("[]", "todos-defined.list.json"),
    (r#"["triage"]"#, "todos-defined.untrusted.json"),
];

fn ok<T, E>(answer: Result<T, E>) -> T {
    answer.unwrap_or_else(|_| panic!("the export refused"))
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/fixtures")
}

/// A fixture of the command line: its directory, the instant of its
/// recorded answers, and the policies of the recorded answers, each with the
/// file of the command line's answer.
struct Fixture {
    dir: &'static str,
    at: &'static str,
    policies: &'static [(&'static str, &'static str)],
}

/// The fixture of this file.
const DEFINED: Fixture = Fixture {
    dir: "todos-defined",
    at: AT,
    policies: &POLICIES,
};

/// The fixture `core/tests/fixtures/todos-snapshot`, which the command line
/// wrote (`cli/tests/snapshot.rs`): a todo priced by a snapshot of a call in
/// another store (`item-3`), a todo priced as that call at every instant
/// (`item-4`), a todo priced by a snapshot of a todo of the store that was
/// revised after it (`frozen`, of `base`), and a todo priced by `--term`
/// (`written`). The module holds this store alone, as the command line
/// reads it without `--with`.
const SNAPSHOTS: Fixture = Fixture {
    dir: "todos-snapshot",
    at: "2027-01-10T09:00:00",
    policies: &[("[]", "todos-snapshot.list.json")],
};

/// The fixture's objects as `[{hash, text}]`, by name.
fn objects_of(fixture: &Fixture) -> String {
    let mut sent: Vec<(String, String)> =
        std::fs::read_dir(fixtures().join(fixture.dir).join("objects"))
            .expect("the fixture")
            .map(|file| {
                let path = file.expect("a file").path();
                let name = path
                    .file_stem()
                    .expect("a name")
                    .to_string_lossy()
                    .into_owned();
                (name, std::fs::read_to_string(&path).expect("a print"))
            })
            .collect();
    sent.sort();
    Value::Array(
        sent.into_iter()
            .map(|(hash, text)| json!({"hash": hash, "text": text}))
            .collect(),
    )
    .to_string()
}

/// The command line's answer to `list --json` that the file `name` records.
fn recorded(name: &str) -> Value {
    let text = std::fs::read_to_string(fixtures().join(name)).expect("a recorded answer");
    serde_json::from_str(&text).expect("JSON")
}

/// The objects of the fixture of this file.
fn objects() -> String {
    objects_of(&DEFINED)
}

fn parse(text: String) -> Value {
    serde_json::from_str(&text).expect("JSON")
}

/// What `fulfillment` reads of the link `linked` at `at` under `env`: a
/// value, `∅` on a loop, or `None` where it throws, because the link does
/// not link there.
fn reads(linked: &Value, env: &str, at: &str) -> Option<Option<f64>> {
    let linked = ok(parse_linked("term", &linked.to_string()));
    let env = ok(parse_env(env));
    match linked.fulfillment(ok(parse_iso(at)), &env) {
        Standing::Term(value) => Some(value),
        Standing::OnLoop => Some(None),
        Standing::Unknown(_) => None,
    }
}

fn answers() -> String {
    let sent = objects();
    let todos = ok(crate::Todos::new(&sent));
    let at = Some(AT.to_owned());
    let mut out = String::new();
    let mut put = |call: String, answer: String| writeln!(out, "{call}\n{answer}").expect("writes");
    put("verify_objects".into(), ok(crate::verify_objects(&sent)));
    put("Todos.tips".into(), ok(todos.tips()));
    for (untrusted, _) in POLICIES {
        put(
            format!("Todos.readings {untrusted}"),
            ok(todos.readings(at.clone(), untrusted)),
        );
        put(
            format!("entries {untrusted}"),
            ok(crate::entries(&sent, at.clone(), untrusted)),
        );
        put(
            format!("Todos.entries {untrusted}"),
            ok(todos.entries(at.clone(), untrusted)),
        );
    }
    put("fold".into(), ok(crate::fold(&sent, at.clone(), "[]")));
    put(
        "registers".into(),
        ok(crate::registers(&sent, at.clone(), "[]")),
    );
    let prices = ok(todos.prices(at.clone(), "[]"));
    put("Todos.prices".into(), prices.clone());
    let percent = r#"{"levels": 100, "rounding": "nearest"}"#;
    put(
        "Todos.next_changes".into(),
        ok(todos.next_changes(at.clone(), "[]", percent)),
    );
    let member = parse(prices)["prices"][0].clone();
    let stores = json!([member]).to_string();
    let genesis = member["genesis"].as_str().map(str::to_owned);
    let env = member["env"].to_string();
    let links = parse(ok(crate::link_nodes(genesis, &stores)));
    put("link_nodes".into(), links.to_string());
    for (todo, linked) in links.as_object().expect("by todo") {
        let value = reads(linked, &env, AT)
            .map_or_else(|| "does not link".to_owned(), |value| format!("{value:?}"));
        put(format!("fulfillment {todo}"), value);
        put(
            format!("explain {todo}"),
            ok(crate::explain(&linked.to_string(), AT, &env)),
        );
    }
    out
}

/// Every export's answer over the store with definitions, as pinned.
#[test]
fn every_export_answers_the_snapshot_of_a_store_with_definitions() {
    let answers = answers();
    if std::env::var_os("PRODROME_BLESS").is_some() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/snapshots/defined.txt");
        std::fs::write(path, &answers).expect("writes the snapshot");
        return;
    }
    for (line, (mine, pinned)) in answers.lines().zip(SNAPSHOT.lines()).enumerate() {
        assert_eq!(mine, pinned, "snapshot line {}", line + 1);
    }
    assert_eq!(answers, SNAPSHOT);
}

/// Law 97 across two readers: the module and the command line hold the
/// objects of one directory, and read every row alike, under each policy.
/// The free `entries` answers what `prodrome list --json` answers, whole.
/// `Todos.entries` gives each row the same value, the same reason where it
/// does not link, the same loop, function and stream, the same words of its
/// calls (`shown`, `calls`, `unexpanded` and `waits`), in the same order, and the
/// same names of the bodies (`definitions`).
/// And the link that `link_nodes` gives each row, over the set that
/// `Todos.prices` answers, reads the row's value at the instant, or does not
/// link where the row does not.
#[test]
fn the_module_reads_each_row_as_the_command_line() {
    reads_each_row_as_the_command_line(&DEFINED);
}

/// Law 104 across two readers: over the store of `todos-snapshot`, held
/// alone, the module reads each row as the command line reads it, row by
/// row, as [`the_module_reads_each_row_as_the_command_line`] checks. A row
/// priced by a snapshot of a todo of another store reads its value, where
/// the row priced as that todo reads `∅`, because neither reader holds the
/// other store.
#[test]
fn the_module_reads_each_snapshot_as_the_command_line() {
    reads_each_row_as_the_command_line(&SNAPSHOTS);
    let todos = ok(crate::Todos::new(&objects_of(&SNAPSHOTS)));
    let mine = parse(ok(todos.entries(Some(SNAPSHOTS.at.to_owned()), "[]")));
    let value = |todo: &str| {
        mine["entries"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|row| row["todo"] == todo)
            .map(|row| row["value"].clone())
            .expect("the row")
    };
    assert_eq!(value("item-3"), json!(0.6535898384862245));
    assert_eq!(value("item-4"), json!("absent"));
    assert_eq!(value("frozen"), json!(0.4));
    assert_eq!(value("base"), json!(0.2));
}

/// The rows of `fixture`, read by the module, against the command line's
/// recorded answers.
fn reads_each_row_as_the_command_line(fixture: &Fixture) {
    let sent = objects_of(fixture);
    let todos = ok(crate::Todos::new(&sent));
    let at = Some(fixture.at.to_owned());
    for (untrusted, file) in fixture.policies.iter().copied() {
        let theirs = recorded(file);
        assert_eq!(
            parse(ok(crate::entries(&sent, at.clone(), untrusted))),
            theirs,
            "{untrusted}"
        );
        let rows = theirs["entries"].as_array().expect("rows");
        let mine = parse(ok(todos.entries(at.clone(), untrusted)));
        assert_eq!(mine["definitions"], theirs["definitions"], "{untrusted}");
        let mine = mine["entries"].as_array().expect("rows");
        let order: Vec<&Value> = mine.iter().map(|row| &row["todo"]).collect();
        let pinned: Vec<&Value> = theirs["order"].as_array().expect("order").iter().collect();
        assert_eq!(order, pinned, "{untrusted}");
        let prices = parse(ok(todos.prices(at.clone(), untrusted)));
        let member = &prices["prices"][0];
        let stores = json!([member]).to_string();
        let genesis = member["genesis"].as_str().map(str::to_owned);
        let env = member["env"].to_string();
        let links = parse(ok(crate::link_nodes(genesis, &stores)));
        for row in mine {
            let todo = row["todo"].as_str().expect("a todo");
            let theirs = rows
                .iter()
                .find(|entry| entry["todo"] == row["todo"])
                .expect("the same todo");
            for key in [
                "value",
                "unlinked",
                "loop",
                "unconfirmed",
                "spec",
                "stream",
                "shown",
                "calls",
                "unexpanded",
                "waits",
            ] {
                assert_eq!(row[key], theirs[key], "{todo} {key} {untrusted}");
            }
            let read = reads(&links[todo], &env, fixture.at);
            let value = match &theirs["value"] {
                Value::Number(value) => Some(value.as_f64()),
                Value::String(_) => Some(None),
                _ => None,
            };
            assert_eq!(read, value, "{todo} through link_nodes {untrusted}");
        }
    }
}
