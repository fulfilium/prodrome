//! How large and how fast the two implementations are, each as a native
//! program and as WebAssembly. Run BY HAND, as the package
//! `prodrome-conformance-wasm` and `conformance/haskell/README.md` describe:
//!
//! ```text
//! nix build .#prodrome-conformance-wasm && ./result/bin/measure
//! ```
//!
//! The package gives the Haskell programs, the two WebAssembly modules and the
//! tools. This test is also the native Rust program: it calls the functions
//! that `prodrome-wasm` exports, and, for the term hashes, that no export
//! gives, the core. Each answer is compared with the native Rust answer before
//! its time is printed.
//!
//! The stores are `cost.rs`'s, cut at a number of events.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use prodrome::fpl::instant_of;
use prodrome::literal::Datetime;
use serde_json::Value;

use crate::cost::{generated, ok};

mod again;

const SIZES: [usize; 3] = [100, 1_000, 10_000];
const RUNS: usize = 5;
/// The bound on one run, in seconds.
const BOUND: u32 = 120;
const AT: &str = "2026-09-27T12:00:00";
const AT_LITERAL: &str = "datetime(2026, 9, 27, 12, 0)";
const WINDOW: [&str; 2] = ["2026-09-01T00:00:00", "2026-10-01T00:00:00"];

#[derive(Clone, Copy, PartialEq)]
enum Program {
    RustNative,
    RustWasm,
    HaskellNative,
    HaskellWasm,
}

const PROGRAMS: [Program; 4] = [
    Program::RustNative,
    Program::RustWasm,
    Program::HaskellNative,
    Program::HaskellWasm,
];

impl Program {
    fn name(self) -> &'static str {
        match self {
            Program::RustNative => "Rust native",
            Program::RustWasm => "Rust wasm",
            Program::HaskellNative => "Haskell native",
            Program::HaskellWasm => "Haskell wasm",
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Question {
    List,
    Hashes,
    Series,
}

const QUESTIONS: [Question; 3] = [Question::List, Question::Hashes, Question::Series];

impl Question {
    fn name(self) -> &'static str {
        match self {
            Question::List => "list",
            Question::Hashes => "hashes",
            Question::Series => "series",
        }
    }

    fn parse(name: &str) -> Question {
        *QUESTIONS
            .iter()
            .find(|question| question.name() == name)
            .expect("a question this test names")
    }
}

/// What one program did with one question.
enum Outcome {
    Answered(Run),
    /// A run passed [`BOUND`].
    Over,
    /// A run ended with an error: its last line.
    Failed(String),
    /// The module has no export that answers.
    NotExported,
}

struct Run {
    /// From the text of the store to the answer, in milliseconds.
    ms: f64,
    /// From the bytes of a WebAssembly module to the answer, in milliseconds.
    first: Option<f64>,
    /// The largest resident set of the process, in KiB.
    peak: u64,
    answer: Vec<String>,
}

// --- the native Rust program -------------------------------------------------

/// The lines that answer `question` over the prints `text`, one on each line.
fn native(question: Question, text: &str, todo: &str) -> (f64, Vec<String>) {
    let start = Instant::now();
    let sent = Value::from(text.lines().collect::<Vec<_>>()).to_string();
    match question {
        Question::List => {
            let replica = ok(crate::Todos::new(&sent));
            let answer = ok(replica.entries(Some(AT.to_owned()), "[]"));
            let ms = millis(start);
            let answer: Value = serde_json::from_str(&answer).expect("JSON");
            let rows = answer["entries"].as_array().expect("rows");
            let lines = rows.iter().map(|row| {
                let todo = row["todo"].as_str().expect("a todo");
                format!("{todo} {}", number(&row["value"]))
            });
            (ms, lines.collect())
        }
        Question::Hashes => {
            let replica = ok(crate::reference::composed(&sent));
            let (_, nodes) = ok(crate::reference::todo_nodes(&replica));
            let policy = ok(prodrome_wasm_exports::wire::parse_untrusted("[]"));
            let at = Datetime::new(2026, 9, 27, 12, 0, 0, 0).expect("an instant");
            let state = prodrome::registers::fold(&nodes);
            let mut lines = Vec::new();
            for member in state.prodromes().values() {
                let functions = ok(prodrome::fold::flatten(member, instant_of(at), &policy));
                for (todo, term) in prodrome::fold::link_specs(&functions, member.keys()) {
                    lines.push(format!("{todo} {}", term.hash().to_hex()));
                }
            }
            (millis(start), lines)
        }
        Question::Series => {
            let replica = ok(crate::Todos::new(&sent));
            let prices = ok(replica.prices(Some(AT.to_owned()), "[]"));
            let prices: Value = serde_json::from_str(&prices).expect("JSON");
            let prices = &prices["prices"];
            let genesis = prices[0]["genesis"].as_str().map(str::to_owned);
            let link = ok(crate::link_node(genesis, todo, &prices.to_string()));
            let answer = ok(crate::series_knots(&link, WINDOW[0], WINDOW[1], "{}"));
            let ms = millis(start);
            let answer: Value = serde_json::from_str(&answer).expect("JSON");
            let knots = answer["knots"].as_array().expect("knots");
            let lines = knots.iter().map(|knot| {
                let instant = knot[0].as_str().expect("an instant");
                let instant = ok(prodrome_wasm_exports::wire::parse_instant("knot", instant));
                let micros = instant.and_utc().timestamp_micros();
                format!("{micros} {}", number(&knot[1]))
            });
            (ms, lines.collect())
        }
    }
}

fn millis(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e3
}

/// A value of an answer, or `none` where a row or a knot has no number.
fn number(value: &Value) -> String {
    value
        .as_f64()
        .map_or_else(|| "none".to_owned(), |value| value.to_string())
}

// --- the runs ----------------------------------------------------------------

/// The package, and a directory for the files of this run.
struct Bench {
    package: PathBuf,
    scratch: PathBuf,
}

impl Bench {
    /// The bench of the package that `PRODROME_MEASURE` names, with a new
    /// scratch directory.
    fn open() -> Bench {
        let package = std::env::var("PRODROME_MEASURE");
        let scratch = std::env::temp_dir().join(format!("prodrome-measure-{}", std::process::id()));
        std::fs::create_dir(&scratch).expect("a new directory");
        Bench {
            package: package
                .expect("the package's directory: run a program of its bin")
                .into(),
            scratch,
        }
    }

    fn file(&self, path: &str) -> PathBuf {
        self.package.join(path)
    }

    fn command(&self, program: Program, question: Question, store: &Path, todo: &str) -> Command {
        let mut command = Command::new("timeout");
        command
            .arg(BOUND.to_string())
            .args(["time", "-f", "%M", "-o"]);
        command.arg(self.scratch.join("peak"));
        match program {
            Program::RustNative => {
                command.arg(std::env::current_exe().expect("this test"));
                command.args(["-q", "--ignored", "--exact", "measure::the_measurement"]);
                command
                    .env("PRODROME_ASK", question.name())
                    .env("PRODROME_STORE", store)
                    .env("PRODROME_TODO", todo)
                    .env("PRODROME_OUT", self.scratch.join("out"));
            }
            Program::RustWasm => {
                command.args(["node", "--no-warnings"]);
                command.arg(self.file("calls.mjs")).arg("rust");
                command.arg(self.file("rust/web/prodrome.js")).arg("-");
                command.arg(question.name()).arg(store).args([AT, todo]);
            }
            Program::HaskellNative => {
                command.arg(self.file("haskell/prodrome-questions"));
                command.arg(question.name()).arg(store).arg(AT_LITERAL);
                // The program takes a todo for a series alone.
                command.args((question == Question::Series).then_some(todo));
            }
            Program::HaskellWasm => {
                command.args(["node", "--no-warnings"]);
                command.arg(self.file("calls.mjs")).arg("haskell");
                command.arg(self.file("haskell/questions.js"));
                command.arg(self.file("haskell/questions.wasm"));
                command.arg(question.name()).arg(store);
                command.args([AT_LITERAL, todo]);
            }
        }
        command
    }

    fn once(&self, program: Program, question: Question, store: &Path, todo: &str) -> Outcome {
        let output = self
            .command(program, question, store, todo)
            .output()
            .expect("timeout runs");
        if output.status.code() == Some(124) {
            return Outcome::Over;
        }
        let errors = String::from_utf8_lossy(&output.stderr);
        if !output.status.success() {
            // The line that names the error, or else the last one.
            let mut said = errors.lines().filter(|line| !line.trim().is_empty());
            let why = said
                .clone()
                .find(|line| line.to_lowercase().contains("error"))
                .or_else(|| said.next_back());
            return Outcome::Failed(why.unwrap_or("no message").to_owned());
        }
        let read = |name: &str| std::fs::read_to_string(self.scratch.join(name)).expect("written");
        let (times, answer) = match program {
            Program::RustNative => {
                let out = read("out");
                let (times, answer) = out.split_once('\n').expect("a time, then the answer");
                (times.to_owned(), answer.to_owned())
            }
            Program::RustWasm | Program::HaskellNative | Program::HaskellWasm => (
                errors.trim().to_owned(),
                String::from_utf8_lossy(&output.stdout).into_owned(),
            ),
        };
        let mut times = times.split_whitespace().map(|t| t.parse().expect("a time"));
        Outcome::Answered(Run {
            ms: times.next().expect("a time"),
            first: times.next(),
            peak: read("peak").trim().parse().expect("KiB"),
            answer: answer.lines().map(str::to_owned).collect(),
        })
    }

    /// The best of [`RUNS`] runs: the least of each time, the largest peak.
    fn best(&self, program: Program, question: Question, store: &Path, todo: &str) -> Outcome {
        if program == Program::RustWasm && question == Question::Hashes {
            return Outcome::NotExported;
        }
        let mut best: Option<Run> = None;
        for _ in 0..RUNS {
            match self.once(program, question, store, todo) {
                Outcome::Answered(run) => {
                    best = Some(match best {
                        None => run,
                        Some(best) => Run {
                            ms: best.ms.min(run.ms),
                            first: best.first.zip(run.first).map(|(a, b)| a.min(b)),
                            peak: best.peak.max(run.peak),
                            answer: run.answer,
                        },
                    });
                }
                other => return other,
            }
        }
        Outcome::Answered(best.expect("RUNS is not zero"))
    }
}

/// Whether two answers say the same: the same lines in any order, each value
/// within 1e-9. A line is a todo and its value, a todo and its hash, or an
/// instant in microseconds and its value.
fn agree(a: &[String], b: &[String]) -> bool {
    let rows = |lines: &[String]| {
        let mut rows: Vec<(String, String)> = lines
            .iter()
            .map(|line| {
                let (about, says) = line.split_once(' ').expect("two columns");
                (about.to_owned(), says.to_owned())
            })
            .collect();
        rows.sort_by(|a, b| a.0.cmp(&b.0));
        rows
    };
    let same = |x: &str, y: &str| match (x.parse::<f64>(), y.parse::<f64>()) {
        (Ok(x), Ok(y)) => (x - y).abs() <= 1e-9,
        _ => x == y,
    };
    let (a, b) = (rows(a), rows(b));
    a.len() == b.len()
        && a.iter()
            .zip(&b)
            .all(|(a, b)| a.0 == b.0 && same(&a.1, &b.1))
}

// --- the report --------------------------------------------------------------

/// The standard output of a command.
fn said(command: &mut Command) -> Vec<u8> {
    let output = command.output().expect("a tool of the package");
    assert!(output.status.success(), "{command:?} failed");
    output.stdout
}

fn line_of(command: &mut Command) -> String {
    String::from_utf8_lossy(&said(command)).trim().to_owned()
}

/// Bytes as linked, after `wasm-opt -Os`, and that with gzip and brotli.
fn size_row(name: &str, linked: &Path, optimised: &Path) {
    let bytes = |path: &Path| std::fs::metadata(path).expect("a module").len();
    let gzip = said(Command::new("gzip").args(["-9", "-c"]).arg(optimised)).len();
    let brotli = said(
        Command::new("brotli")
            .args(["-q", "11", "-c"])
            .arg(optimised),
    )
    .len();
    println!(
        "| {name} | {} | {} | {gzip} | {brotli} |",
        bytes(linked),
        bytes(optimised)
    );
}

fn sizes(bench: &Bench) {
    println!("\n| Module (bytes) | linked | `wasm-opt -Os` | gzip -9 | brotli 11 |");
    println!("|---|--:|--:|--:|--:|");
    size_row(
        "Rust, `prodrome-wasm`",
        &bench.file("rust/linked.wasm"),
        &bench.file("rust/web/prodrome_bg.wasm"),
    );
    for (name, module) in [
        ("Haskell, `todos`", "todos"),
        ("Haskell, `todos`, `hashes`, `series`", "questions"),
        ("Haskell, does nothing", "empty"),
    ] {
        let linked = bench.file(&format!("haskell/{module}.wasm"));
        let optimised = bench.scratch.join(format!("{module}.opt.wasm"));
        said(
            Command::new("wasm-opt")
                .args(["-Os", "--all-features", "-o"])
                .arg(&optimised)
                .arg(&linked),
        );
        size_row(name, &linked, &optimised);
    }
}

fn cell(outcome: &Outcome, reference: &Outcome) -> String {
    match outcome {
        Outcome::Over => format!("over {BOUND} s | | "),
        Outcome::Failed(why) => format!("failed: {} | | ", why.replace('|', "/")),
        Outcome::NotExported => "not exported | | ".to_owned(),
        Outcome::Answered(run) => {
            let checked = match reference {
                Outcome::Answered(reference) if !agree(&reference.answer, &run.answer) => {
                    return "answers differ | | ".to_owned()
                }
                Outcome::Answered(_) => "",
                Outcome::Over | Outcome::Failed(_) | Outcome::NotExported => " (not compared)",
            };
            let first = run.first.map(|ms| format!("{ms:.1}")).unwrap_or_default();
            format!(
                "{:.1}{checked} | {first} | {:.0}",
                run.ms,
                run.peak as f64 / 1024.0
            )
        }
    }
}

/// A question that the native Haskell program answered.
struct Answered {
    events: usize,
    question: Question,
    ms: f64,
    todo: String,
}

/// Prints the speeds, and gives the native Haskell run to profile: the slowest
/// question at the largest size that it answered.
fn speeds(bench: &Bench) -> Option<Answered> {
    let mut slowest: Option<Answered> = None;
    println!("\n| events | question | program | answer, ms | from module bytes, ms | peak, MiB |");
    println!("|--:|---|---|--:|--:|--:|");
    for events in SIZES {
        let store = generated(usize::MAX, events);
        let file = bench.scratch.join(format!("store-{events}"));
        std::fs::write(&file, store.prints.join("\n")).expect("a scratch file");
        let todo = store.referring.expect("a price with a reference");
        for question in QUESTIONS {
            let mut reference = None;
            for program in PROGRAMS {
                let outcome = bench.best(program, question, &file, &todo);
                let checked = reference.as_ref().unwrap_or(&outcome);
                println!(
                    "| {events} | {} | {} | {} |",
                    question.name(),
                    program.name(),
                    cell(&outcome, checked)
                );
                if let (Program::HaskellNative, Outcome::Answered(run)) = (program, &outcome) {
                    if slowest
                        .as_ref()
                        .is_none_or(|a| (a.events, a.ms) < (events, run.ms))
                    {
                        slowest = Some(Answered {
                            events,
                            question,
                            ms: run.ms,
                            todo: todo.clone(),
                        });
                    }
                }
                if program == Program::RustNative {
                    reference = Some(outcome);
                }
            }
        }
    }
    slowest
}

/// The first five cost centres of one run of the profiled Haskell program.
fn profile(bench: &Bench, run: &Answered) {
    let stem = bench.scratch.join("profile");
    let mut command = Command::new("timeout");
    command.arg((10 * BOUND).to_string());
    command.arg(bench.file("haskell/prodrome-questions-profiled"));
    command.arg(run.question.name());
    command.arg(bench.scratch.join(format!("store-{}", run.events)));
    command.arg(AT_LITERAL);
    command.args((run.question == Question::Series).then_some(&run.todo));
    command.args(["+RTS", "-p"]);
    command.arg(format!("-po{}", stem.display()));
    said(&mut command);
    let report = std::fs::read_to_string(stem.with_extension("prof")).expect("a profile");
    // The first table has the heading `COST CENTRE`, an empty line, and then
    // the cost centres from the most costly down.
    let table = report
        .lines()
        .skip_while(|line| !line.starts_with("COST CENTRE"));
    println!(
        "\nThe profile of the native Haskell program, `{}` at {} events:\n",
        run.question.name(),
        run.events
    );
    println!("```text");
    for line in table.filter(|line| !line.is_empty()).take(6) {
        println!("{line}");
    }
    println!("```");
}

fn machine(bench: &Bench) {
    let info = |path: &str, key: &str| {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        let found = text.lines().find_map(|line| line.strip_prefix(key));
        found.map_or_else(String::new, |rest| {
            rest.trim_start_matches([' ', '\t', ':']).to_owned()
        })
    };
    let cores = std::thread::available_parallelism().map_or(0, usize::from);
    println!(
        "Machine: {}, {cores} cores, {} of memory.",
        info("/proc/cpuinfo", "model name"),
        info("/proc/meminfo", "MemTotal"),
    );
    let versions = std::fs::read_to_string(bench.file("versions")).expect("the package names them");
    println!(
        "Versions: {}node {}, {}.",
        versions.replace('\n', ", "),
        line_of(Command::new("node").arg("--version")),
        line_of(Command::new("wasm-opt").arg("--version")),
    );
}

#[test]
#[ignore = "a measurement, run by hand from the package"]
fn the_measurement() {
    let var = |name: &str| std::env::var(name).ok();
    if let Some(question) = var("PRODROME_ASK") {
        let store = var("PRODROME_STORE").expect("set with the question");
        let text = std::fs::read_to_string(store).expect("the store");
        let todo = var("PRODROME_TODO").expect("set with the question");
        let (ms, lines) = native(Question::parse(&question), &text, &todo);
        let out = var("PRODROME_OUT").expect("set with the question");
        std::fs::write(out, format!("{ms}\n{}\n", lines.join("\n"))).expect("a scratch file");
        return;
    }
    let bench = Bench::open();
    machine(&bench);
    sizes(&bench);
    if let Some(run) = speeds(&bench) {
        profile(&bench, &run);
    }
}
