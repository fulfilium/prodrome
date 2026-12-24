//! The question `list` asked of a store, and asked again after one more
//! event. Run BY HAND:
//!
//! ```text
//! nix build .#prodrome-conformance-wasm && ./result/bin/measure-again
//! ```
//!
//! Each program answers from the prints of the store, takes one more print,
//! and answers again with what it kept. The native Rust program is this test.
//! It keeps the parsed objects in a [`Dag`], and [`entries`] folds, links and
//! prices every row at each call, as it does for `core/benches/plan_read.rs`.
//! It parses the first store on several threads, and the Haskell on one.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::time::Instant;

use prodrome::composed::{vocabulary, Composed};
use prodrome::dag::{read_text, Dag};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use prodrome::sides::Sided;
use prodrome::view::{entries, list_order};

use super::{agree, machine, millis, Bench, AT_LITERAL, RUNS};
use crate::cost::{generated, ok};

/// The number of events that a store holds at the first question.
const EVENTS: [usize; 2] = [1_000, 10_000];

/// The milliseconds of the two questions, and the answer to the second.
struct Twice {
    first: f64,
    again: f64,
    answer: Vec<String>,
}

fn rust(prints: &[String]) -> Twice {
    let (next, before) = prints.split_last().expect("a store has a print");
    let schema = ok(vocabulary::<Todo>());
    let start = Instant::now();
    let mut dag = Dag::<Composed<Todo>>::from_texts(&schema, before.iter().map(String::as_str));
    list(&dag);
    let first = millis(start);
    let start = Instant::now();
    let (name, object) = read_text(&schema, next.as_bytes());
    dag.grow(BTreeMap::from([(name, ok(object))]));
    let answer = list(&dag);
    let again = millis(start);
    Twice {
        first,
        again,
        answer,
    }
}

fn list(dag: &Dag<Composed<Todo>>) -> Vec<String> {
    let at = ok(Datetime::new(2026, 9, 27, 12, 0, 0, 0));
    let policy = ok(prodrome_wasm_exports::wire::parse_untrusted("[]"));
    let (nodes, bodies) = Composed::<Todo>::sides(ok(dag.nodes()));
    let mut rows = ok(entries(&nodes, &bodies, at, &policy));
    rows.sort_by(list_order);
    let line = |row: &prodrome::view::Entry<_>| {
        let value = row.value().ok().flatten();
        let value = value.map_or_else(|| "none".to_owned(), |value| value.to_string());
        format!("{} {value}", row.key)
    };
    rows.iter().map(line).collect()
}

/// A Haskell program, which writes the answer to its standard output and the
/// two times to its standard error.
fn haskell(command: &mut Command, store: &Path) -> Twice {
    let output = command.arg(store).arg(AT_LITERAL).output();
    let output = output.expect("a program of the package");
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{command:?}: {errors}");
    let (first, again) = errors.trim().split_once(' ').expect("two times");
    Twice {
        first: first.parse().expect("a time"),
        again: again.parse().expect("a time"),
        answer: String::from_utf8_lossy(&output.stdout)
            .lines()
            .map(str::to_owned)
            .collect(),
    }
}

/// The least of each time over [`RUNS`] runs.
fn best(run: impl Fn() -> Twice) -> Twice {
    (1..RUNS).fold(run(), |best, _| {
        let run = run();
        Twice {
            first: best.first.min(run.first),
            again: best.again.min(run.again),
            answer: run.answer,
        }
    })
}

#[test]
#[ignore = "a measurement, run by hand from the package"]
fn the_list_asked_again() {
    let bench = Bench::open();
    machine(&bench);
    println!("\n| events | program | first reading, ms | after one more event, ms |");
    println!("|--:|---|--:|--:|");
    for events in EVENTS {
        // The generator counts the genesis as a print and not as an event.
        let prints = generated(usize::MAX, events + 1).prints;
        let store = bench.scratch.join(format!("store-{events}"));
        std::fs::write(&store, prints.join("\n")).expect("a scratch file");
        let reference = best(|| rust(&prints));
        let native = best(|| {
            haskell(
                &mut Command::new(bench.file("haskell/prodrome-again")),
                &store,
            )
        });
        let wasm = best(|| {
            let mut node = Command::new("node");
            node.arg("--no-warnings").arg(bench.file("again.mjs"));
            node.arg(bench.file("haskell/again.js"));
            haskell(node.arg(bench.file("haskell/again.wasm")), &store)
        });
        for run in [&native, &wasm] {
            assert!(agree(&reference.answer, &run.answer), "the answers differ");
        }
        for (program, run) in [
            ("Haskell native", native),
            ("Haskell wasm", wasm),
            ("Rust native", reference),
        ] {
            println!(
                "| {events} | {program} | {:.1} | {:.1} |",
                run.first, run.again
            );
        }
    }
}
