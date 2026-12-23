//! The figures of `docs/design-shape-first.md`: the bytes, the time and the
//! memory that a new copy of a store needs before it can show the last page
//! of the history that was written last, and the list of the open entities.
//! Run BY HAND, in release; nothing under `cargo test` runs it.
//!
//! First generate a store, outside the tree. The command prints one line for
//! each set of bytes that a design sends, with its size and its size after
//! `gzip -6`:
//!
//! ```console
//! $ cargo run --release --example shape_first -p prodrome-core -- gen /tmp/long long 50000
//! ```
//!
//! Then read one set in a new process for each figure, five times, and take
//! the median:
//!
//! ```console
//! $ target/release/examples/shape_first read /tmp/long whole
//! ```
//!
//! `read` receives the objects of the set into a `MemoryStore`, folds them,
//! and computes the rows. It prints the milliseconds of each step, the growth
//! of the resident memory, and a hash of the open rows and of the row of the
//! last history. Two sets that answer a question alike print the same hash,
//! so the runs also check that the designs give the same answers.
//!
//! `pieces` cuts the objects into pieces between histories, in the store's
//! linear order and with the newest history first:
//!
//! ```console
//! $ target/release/examples/shape_first pieces /tmp/long
//! ```
//!
//! The generator draws the same numbers in each run. It makes histories, each
//! one entity of the reference todo schema: one `Created`, then `Authored`
//! with a text (80%), `Tended` (10%) and `SpecRevised` (10%), and a last event
//! `Completed` for 70% of the histories. In a `long` store a history has 2,000
//! objects, or a quarter of the store where that is less. In a `short` store the lengths have an exponential
//! distribution with a mean of about 10. The histories overlap in time over
//! 11 months. The length of a text has a log-normal distribution with a median
//! of 400 characters. Its words come from 4,000 generated words, and the
//! frequency of a word is about the inverse of its rank.

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Write};
use std::num::NonZeroUsize;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use prodrome::change::mk_change;
use prodrome::event::{
    canonical_envelope, mk_completed, mk_created, mk_spec_revised, mk_tended, parents_of,
    seal_hash, Envelope, Hash, TodoEvent,
};
use prodrome::fpl::{self, Library};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::policy::Everything;
use prodrome::reference::{mk_authored, Todo};
use prodrome::schema::Schema;
use prodrome::store::frontier::{Frontiers, Since, KEPT};
use prodrome::store::pieces::{cut, Schedule};
use prodrome::store::{MemoryStore, Replica, Sender};
use prodrome::view;

type Event = TodoEvent<Todo>;

const LONGEST_HISTORY: usize = 2_000;
const MEAN_SHORT: f64 = 10.0;
const YEAR: usize = 29_000_000;
const PAGE: usize = 50;
const MEDIAN_TEXT: f64 = 400.0;
const SPREAD: f64 = 1.3;
const LONGEST_TEXT: usize = 65_536;
const WORDS: usize = 4_000;

/// A generator of 64-bit numbers (xorshift64*), as `link_cost.rs` draws.
struct Draw(u64);

impl Draw {
    fn below(&mut self, bound: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let wide = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 33;
        usize::try_from(wide).expect("a 31-bit number fits a usize") % bound
    }

    /// A number in `(0, 1]`.
    fn unit(&mut self) -> f64 {
        const STEPS: usize = 1 << 30;
        (self.below(STEPS) + 1) as f64 / STEPS as f64
    }

    fn normal(&mut self) -> f64 {
        (-2.0 * self.unit().ln()).sqrt() * (std::f64::consts::TAU * self.unit()).cos()
    }

    fn word(&mut self) -> String {
        (0..2 + self.below(9))
            .map(|_| char::from(b'a' + u8::try_from(self.below(26)).expect("a letter")))
            .collect()
    }

    fn text(&mut self, words: &[String]) -> String {
        let length = (MEDIAN_TEXT * (SPREAD * self.normal()).exp()) as usize;
        let length = length.clamp(1, LONGEST_TEXT);
        let mut text = String::new();
        while text.len() < length {
            let rank = (words.len() as f64).powf(self.unit()) as usize;
            text.push_str(&words[rank.min(words.len()) - 1]);
            text.push(' ');
        }
        text.truncate(length);
        text
    }
}

/// The instant `second` seconds into 2026, with 28 days to a month.
fn instant(second: usize) -> Datetime {
    let second = u32::try_from(second).expect("a second of the year");
    let day = second / 86_400;
    let rest = second % 86_400;
    Datetime::new(
        2026,
        1 + day / 28,
        1 + day % 28,
        rest / 3600,
        rest % 3600 / 60,
        rest % 60,
        0,
    )
    .expect("a real instant")
}

/// One generated event, with its text beside it.
struct Written {
    history: usize,
    at: Datetime,
    what: What,
}

enum What {
    Created,
    Authored { text: String },
    Tended,
    SpecRevised { value: f64 },
    Completed,
}

impl Written {
    /// The event, with `detail` in the place of its text.
    fn event(&self, detail: impl Fn(&str) -> String) -> Event {
        let (at, todo) = (self.at, format!("history-{}", self.history));
        let title = format!("The generated history {}", self.history);
        match &self.what {
            What::Created => mk_created(&todo, at, "ada", &title, ""),
            What::Authored { text } => mk_authored(
                &todo,
                at,
                "ada",
                "todo",
                at,
                &title,
                None,
                vec![],
                "",
                "",
                &detail(text),
                None,
                vec![],
                vec![],
                "",
            ),
            What::Tended => mk_tended(&todo, at, "ada", ""),
            What::SpecRevised { value } => {
                let spec = fpl::mk_flat(*value).expect("a fulfillment");
                mk_spec_revised(&todo, at, "ada", spec, "")
            }
            What::Completed => mk_completed(&todo, at, "ada", ""),
        }
        .expect("a valid event")
    }

    fn text(&self) -> Option<&str> {
        match &self.what {
            What::Authored { text } => Some(text),
            What::Created | What::Tended | What::SpecRevised { .. } | What::Completed => None,
        }
    }
}

/// The lengths of the histories of a store with `objects` changes.
fn lengths(kind: &str, objects: usize, draw: &mut Draw) -> Vec<usize> {
    let mut left = objects;
    let mut lengths = Vec::new();
    while left > 0 {
        let length = match kind {
            "long" => LONGEST_HISTORY.min(objects / 4),
            "short" => 1 + (-(MEAN_SHORT - 0.5) * draw.unit().ln()) as usize,
            other => panic!("no kind of store {other}"),
        };
        lengths.push(length.min(left));
        left -= length.min(left);
    }
    lengths
}

/// The events of the store in the order of their instants, and the histories
/// that stay open.
fn written(kind: &str, objects: usize) -> (Vec<Written>, BTreeSet<usize>) {
    let mut draw = Draw(0x9e37_79b9_7f4a_7c15);
    let words: Vec<String> = (0..WORDS).map(|_| draw.word()).collect();
    let mut events = Vec::with_capacity(objects);
    let mut open = BTreeSet::new();
    for (history, length) in lengths(kind, objects, &mut draw).into_iter().enumerate() {
        let start = draw.below(YEAR - 2 * LONGEST_HISTORY);
        let gap = 1 + draw.below((YEAR - start) / length - 1);
        let completed = length > 1 && draw.below(10) < 7;
        if !completed {
            open.insert(history);
        }
        for n in 0..length {
            let what = match (n, draw.below(10)) {
                (0, _) => What::Created,
                (n, _) if completed && n + 1 == length => What::Completed,
                (_, 0) => What::Tended,
                (_, 1) => What::SpecRevised {
                    value: draw.below(1000) as f64 / 1000.0,
                },
                (_, _) => What::Authored {
                    text: draw.text(&words),
                },
            };
            events.push(Written {
                history,
                at: instant(start + n * gap),
                what,
            });
        }
    }
    events.sort_by_key(|event| (event.at, event.history));
    (events, open)
}

/// The events as chains of `Change` objects on one genesis, in the order of
/// `events`: the name and the print of the genesis, then those of each event.
fn chains(events: &[Written], detail: impl Fn(&str) -> String) -> Vec<(Hash, String)> {
    let genesis: Envelope<Event> =
        Envelope::Genesis(mk_genesis("generated", &"0".repeat(32)).expect("a genesis"));
    let root = seal_hash(&genesis);
    let mut heads: BTreeMap<usize, Hash> = BTreeMap::new();
    let mut objects = vec![(root, canonical_envelope(&genesis))];
    for event in events {
        let deps = heads.get(&event.history).copied().into_iter().collect();
        let change = mk_change(root, deps, event.event(&detail)).expect("a change");
        let object: Envelope<Event> = Envelope::Change(change);
        let name = seal_hash(&object);
        heads.insert(event.history, name);
        objects.push((name, canonical_envelope(&object)));
    }
    objects
}

/// Writes `lines` to `dir/name` and prints their bytes, plain and with gzip.
fn send<'a>(dir: &Path, name: &str, lines: impl Iterator<Item = &'a str>) {
    let path = dir.join(format!("{name}.wire"));
    let mut file = std::io::BufWriter::new(File::create(&path).expect("creates the file"));
    let (mut count, mut bytes) = (0_usize, 0_usize);
    for line in lines {
        writeln!(file, "{line}").expect("writes the line");
        count += 1;
        bytes += line.len() + 1;
    }
    file.flush().expect("writes the file");
    let zipped = Command::new("gzip")
        .args(["-6", "-c"])
        .stdin(File::open(&path).expect("opens the file"))
        .stderr(Stdio::inherit())
        .output()
        .expect("runs gzip")
        .stdout
        .len();
    println!("{name:<12} {count:>7} lines {bytes:>10} bytes {zipped:>10} with gzip");
}

/// Writes the objects that `read` receives: a name and a print on each line.
fn list<'a>(dir: &Path, name: &str, objects: impl Iterator<Item = &'a (Hash, String)>) {
    let file = File::create(dir.join(format!("{name}.list"))).expect("creates the file");
    let mut file = std::io::BufWriter::new(file);
    for (hash, print) in objects {
        assert!(!print.contains('\n'), "a print is one line");
        writeln!(file, "{hash} {print}").expect("writes the object");
    }
    file.flush().expect("writes the file");
}

fn generate(dir: &Path, kind: &str, objects: usize) {
    fs::create_dir_all(dir).expect("makes the directory");
    let (events, open) = written(kind, objects);
    let last = events.last().expect("an event").history;
    fs::write(dir.join("last"), format!("history-{last}")).expect("writes the name");

    let texts: Vec<&str> = events.iter().filter_map(Written::text).collect();
    let mut sizes: Vec<usize> = texts.iter().map(|text| text.len()).collect();
    sizes.sort_unstable();
    let histories: BTreeSet<usize> = events.iter().map(|event| event.history).collect();
    let in_last = events.iter().filter(|event| event.history == last).count();
    println!(
        "{kind} {objects}: {} histories, {} open, {in_last} objects in the last; {} texts, \
         {} bytes, mean {}, median {}, 99% below {}",
        histories.len(),
        open.len(),
        sizes.len(),
        sizes.iter().sum::<usize>(),
        sizes.iter().sum::<usize>() / sizes.len(),
        sizes[sizes.len() / 2],
        sizes[sizes.len() * 99 / 100],
    );

    let whole = chains(&events, str::to_owned);
    // The shape with a new constructor: the hash and the length of the text.
    let hashed = chains(&events, |text| {
        format!("text:{}:{}", Hash::of_bytes(text.as_bytes()), text.len())
    });
    // The shape of a husk: the whole's print with the length in the place of
    // the text, after the name, which the shape does not hash to. The parents
    // are those of the wholes, and only their count of bytes matters here.
    let husks: Vec<String> = chains(&events, |text| format!("text:{}", text.len()))
        .into_iter()
        .map(|(name, print)| format!("{name} {print}"))
        .collect();

    // The histories that hold the newest texts of the whole store.
    let newest: BTreeSet<usize> = events
        .iter()
        .rev()
        .filter(|event| event.text().is_some())
        .take(PAGE)
        .map(|event| event.history)
        .collect();
    let page: Vec<&str> = events
        .iter()
        .rev()
        .filter(|event| event.history == last)
        .filter_map(Written::text)
        .take(PAGE)
        .collect();
    // The positions of the objects of some histories, with the genesis.
    let of = |wanted: &dyn Fn(usize) -> bool| -> Vec<usize> {
        let changes = events
            .iter()
            .enumerate()
            .filter(|(_, event)| wanted(event.history))
            .map(|(n, _)| n + 1);
        std::iter::once(0).chain(changes).collect()
    };
    let page_of = of(&|history| history == last);
    let recent_of = of(&|history| newest.contains(&history));
    let open_of = of(&|history| open.contains(&history));

    let all: Vec<usize> = (0..whole.len()).collect();
    for (name, from, of) in [
        ("whole", &whole, &all),
        ("whole-page", &whole, &page_of),
        ("whole-recent", &whole, &recent_of),
        ("whole-open", &whole, &open_of),
        ("hash", &hashed, &all),
        ("hash-page", &hashed, &page_of),
        ("hash-open", &hashed, &open_of),
    ] {
        list(dir, name, of.iter().map(|n| &from[*n]));
        let texts: &[&str] = if name == "hash-page" { &page } else { &[] };
        let sent = of.iter().map(|n| from[*n].1.as_str());
        send(dir, name, sent.chain(texts.iter().copied()));
    }
    send(dir, "husk", husks.iter().map(String::as_str));
    let sent = page_of.iter().map(|n| husks[*n].as_str());
    send(dir, "husk-page", sent.chain(page.iter().copied()));
}

type Object<'a> = (&'a Hash, &'a Envelope<Event>);

fn size(bytes: usize) -> NonZeroUsize {
    NonZeroUsize::new(bytes).expect("a size above zero")
}

fn bytes((_, envelope): &Object<'_>) -> usize {
    canonical_envelope(*envelope).len()
}

/// The history of an object. The genesis has none.
fn history<'a>((_, envelope): &Object<'a>) -> Option<&'a str> {
    envelope.event().map(|event| event.key().as_str())
}

/// Prints how `objects` divide into pieces, and what a new copy receives
/// before it holds the whole history `last`.
fn divide(order: &str, objects: &[Object<'_>], last: &str) {
    let schedule =
        Schedule::new(size(64 << 10), size(2), size(1 << 20)).expect("a ceiling above the first");
    let pieces = cut(objects, &schedule, bytes, history);
    let before = pieces
        .iter()
        .rposition(|piece| piece.iter().any(|object| history(object) == Some(last)))
        .expect("the history is sent");
    let sent: usize = pieces[..=before].iter().copied().flatten().map(bytes).sum();
    println!(
        "{order}: {} pieces; the last page is whole after {} of them, {sent} bytes",
        pieces.len(),
        before + 1
    );
}

/// Cuts the set `whole` between histories (SPEC law 127), in the store's
/// linear order and with the history that was written last first.
fn pieces(dir: &Path) {
    let last = fs::read_to_string(dir.join("last")).expect("reads the name");
    let store = received(prints_of(dir, "whole"));
    let held = store.held().expect("reads the store");
    let frontiers = Frontiers::remembered(KEPT);
    let lacking = frontiers
        .answer("generated", &Since::Nothing, &held.dag)
        .expect("the DAG has a linear order");
    let linear = lacking.lacking();
    divide("the linear order", linear, &last);

    let mut newest: BTreeMap<Option<&str>, Option<Datetime>> = BTreeMap::new();
    for object in linear {
        let at = object.1.event().map(Schema::at);
        let newest = newest.entry(history(object)).or_default();
        *newest = at.max(*newest);
    }
    // The genesis has no history, so it comes before every history. The sort
    // is stable, so each history keeps its linear order.
    let mut recent = linear.to_vec();
    recent.sort_by_key(|object| {
        let history = history(object);
        (history.is_some(), Reverse(newest[&history]), history)
    });
    let mut sent = BTreeSet::new();
    for (name, envelope) in &recent {
        assert!(
            parents_of(envelope)
                .iter()
                .all(|parent| sent.contains(parent)),
            "each prefix of the order is closed under parents"
        );
        sent.insert(**name);
    }
    divide("the newest history first", &recent, &last);
}

/// The resident memory of this process, in kilobytes.
fn resident() -> usize {
    fs::read_to_string("/proc/self/status")
        .expect("reads the status")
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))
        .and_then(|rest| rest.split_whitespace().next()?.parse().ok())
        .expect("a VmRSS line")
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

/// The objects of a set that `gen` wrote.
fn prints_of(dir: &Path, set: &str) -> BTreeMap<Hash, Vec<u8>> {
    let file = File::open(dir.join(format!("{set}.list"))).expect("opens the set");
    let mut prints = BTreeMap::new();
    for line in BufReader::new(file).lines() {
        let line = line.expect("a line");
        let (name, print) = line.split_once(' ').expect("a name and a print");
        prints.insert(
            Hash::new(name).expect("a name"),
            print.as_bytes().to_owned(),
        );
    }
    prints
}

/// A new store that takes `prints`. Each print moves out of the map as the
/// store takes it, so that the process does not hold two copies.
fn received(prints: BTreeMap<Hash, Vec<u8>>) -> MemoryStore<Event> {
    let seeds: BTreeSet<Hash> = prints.keys().copied().collect();
    let prints = RefCell::new(prints);
    let store = MemoryStore::<Event>::default();
    store
        .receive(
            seeds,
            &|name| prints.borrow_mut().remove(name),
            Sender::Stranger,
        )
        .expect("receives the objects");
    store
}

fn read(dir: &Path, set: &str) {
    let last = fs::read_to_string(dir.join("last")).expect("reads the name");
    let before = resident();
    let prints = prints_of(dir, set);
    let objects = prints.len();

    let start = Instant::now();
    let store = received(prints);
    let taken = start.elapsed();
    let held = store.held().expect("reads the store");
    let nodes = held.dag.nodes().expect("lists the nodes");
    let now = Datetime::new(2027, 1, 1, 0, 0, 0, 0).expect("a real instant");
    let rows = view::entries(&nodes, &Library::new(), now, &Everything).expect("folds");
    let read = start.elapsed();
    let memory = resident() - before;

    assert_eq!(held.dag.nodes().expect("lists the nodes").len(), objects);
    let line = |row: &view::Entry<Event>| {
        let value = row.value().ok().flatten();
        format!("{} {} {value:?}\n", row.key.as_str(), row.state())
    };
    let open: BTreeSet<String> = rows.iter().filter(|row| row.is_open()).map(line).collect();
    let last: String = rows
        .iter()
        .filter(|row| row.key.as_str() == last)
        .map(line)
        .collect();
    let mark = |text: String| Hash::of_bytes(text.as_bytes()).to_string()[..8].to_owned();
    println!(
        "{set} objects {objects} receive_ms {:.1} total_ms {:.1} rss_kb {memory} open {} {} \
         last {}",
        millis(taken),
        millis(read),
        open.len(),
        mark(open.into_iter().collect()),
        mark(last),
    );
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match args.as_slice() {
        ["gen", dir, kind, objects] => {
            let objects = objects.parse().expect("a number of objects");
            generate(Path::new(dir), kind, objects);
        }
        ["read", dir, set] => read(Path::new(dir), set),
        ["pieces", dir] => pieces(Path::new(dir)),
        _ => panic!("gen <dir> <long|short> <objects>, read <dir> <set>, or pieces <dir>"),
    }
}
