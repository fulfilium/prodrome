//! What the viewer's questions cost on generated stores of todos that hold
//! no `Defined`: `Todos.entries`, `Todos.prices`, `link_nodes` of the set
//! that `prices` answers, and the free `entries` and `fold`, which read the
//! objects again at each call. Run BY HAND, in release:
//!
//! ```text
//! cargo test --release -p prodrome-wasm --lib cost -- --ignored --nocapture
//! ```
//!
//! Each store is a genesis and, for each todo, a `Created`, a `SpecRevised`
//! and, for one todo in three, a `Completed`, each a change on the one
//! before it. A fixed linear congruential generator draws each price: a
//! `Piecewise` of 1 to 3 pieces, each a `Flat` or a `Decay`, and one piece
//! in three after the first todo a `Conj` of 1 to 3 references to earlier
//! todos. Each number is the median of `ROUNDS`, on a replica built once.

use std::time::{Duration, Instant};

use prodrome::change::mk_change;
use prodrome::event::{
    canonical_envelope, mk_completed, mk_created, mk_spec_revised, seal_hash, Envelope, TodoEvent,
};
use prodrome::fpl::{self, instant_of, print_term};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::term::Term;
use serde_json::Value;

type Object = Envelope<TodoEvent<prodrome::reference::Todo>>;

const ROUNDS: usize = 15;

fn day(n: usize) -> Datetime {
    let day = u32::try_from(1 + n % 28).expect("a day of the month");
    Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
}

/// A fixed linear congruential generator.
struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % n
    }
}

fn price(todo: usize, lcg: &mut Lcg) -> Term {
    let piece = |lcg: &mut Lcg, first: bool| -> Term {
        if !first && todo > 0 && lcg.below(3) == 0 {
            let refs = (0..=lcg.below(3))
                .map(|_| fpl::mk_ref(format!("todo-{}", lcg.below(todo as u64))).expect("an id"))
                .collect();
            fpl::mk_conj(refs, -1.0).expect("a conjunction")
        } else if lcg.below(2) == 0 {
            fpl::mk_flat(lcg.below(100) as f64 / 100.0).expect("in [0, 1]")
        } else {
            let end = instant_of(day(todo + 5));
            fpl::mk_decay(0.55, 0.05, end, fpl::delta_from_hours(72.0), None).expect("a decay")
        }
    };
    let head = piece(lcg, true);
    let count = lcg.below(3);
    let pieces = (0..count)
        .map(|k| {
            let hour = u32::try_from(13 + k).expect("an hour");
            let day = u32::try_from(1 + todo % 28).expect("a day");
            let at = Datetime::new(2026, 9, day, hour, 0, 0, 0).expect("an instant");
            (instant_of(at), piece(lcg, false))
        })
        .collect();
    fpl::mk_piecewise(head, pieces).expect("a schedule")
}

/// The prints of a store of `todos` todos, a JSON list.
fn objects(todos: usize) -> String {
    Value::from(generated(todos, usize::MAX).prints).to_string()
}

/// A generated store.
pub(crate) struct Generated {
    /// The print of each object: the genesis, then one change for each event.
    pub(crate) prints: Vec<String>,
    /// The last todo whose price holds a reference, if one does.
    pub(crate) referring: Option<String>,
}

/// The store of the first `todos` todos, cut after `events` events.
pub(crate) fn generated(todos: usize, events: usize) -> Generated {
    let genesis: Object = Envelope::Genesis(mk_genesis("cost", &"0".repeat(32)).expect("ok"));
    let root = seal_hash(&genesis);
    let mut prints = vec![canonical_envelope(&genesis)];
    let mut referring = None;
    let mut lcg = Lcg(7);
    for todo in 0..todos {
        if prints.len() > events {
            break;
        }
        let id = format!("todo-{todo}");
        let price = price(todo, &mut lcg);
        let refers = print_term(&price).contains("Ref(");
        let mut written = vec![
            mk_created(&id, day(todo), "ada", "a todo", "").expect("an event"),
            mk_spec_revised(&id, day(todo + 1), "ada", price, "").expect("ok"),
        ];
        if todo % 3 == 0 {
            written.push(mk_completed(&id, day(todo + 2), "ada", "").expect("an event"));
        }
        let mut deps = Vec::new();
        for (place, event) in written.into_iter().enumerate() {
            if prints.len() > events {
                break;
            }
            let change: Object = Envelope::Change(mk_change(root, deps, event).expect("ok"));
            let name = seal_hash(&change);
            prints.push(canonical_envelope(&change));
            deps = vec![name];
            if refers && place == 1 {
                referring = Some(id.clone());
            }
        }
    }
    Generated { prints, referring }
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

pub(crate) fn ok<T, E>(answer: Result<T, E>) -> T {
    answer.unwrap_or_else(|_| panic!("the export refused"))
}

#[test]
#[ignore = "a measurement, run by hand in release"]
fn the_viewer_s_questions_of_a_generated_store() {
    println!("todos  open      entries   prices    link_nodes free entries  free fold");
    for todos in [200, 2_000] {
        let sent = objects(todos);
        let at = Some("2026-09-27T12:00:00".to_owned());
        let mut times: [Vec<Duration>; 6] = Default::default();
        for _ in 0..ROUNDS {
            let start = Instant::now();
            let replica = ok(crate::Todos::new(&sent));
            times[0].push(start.elapsed());
            let start = Instant::now();
            let entries = ok(replica.entries(at.clone(), "[]"));
            times[1].push(start.elapsed());
            let start = Instant::now();
            let prices = ok(replica.prices(at.clone(), "[]"));
            times[2].push(start.elapsed());
            let prices: Value = serde_json::from_str(&prices).expect("JSON");
            let genesis = prices["prices"][0]["genesis"].as_str().map(str::to_owned);
            let stores = prices["prices"].to_string();
            let start = Instant::now();
            let links = ok(crate::link_nodes(genesis, &stores));
            times[3].push(start.elapsed());
            assert!(entries.len() > todos && links.len() > todos);
            let start = Instant::now();
            let free = ok(crate::entries(&sent, at.clone(), "[]"));
            times[4].push(start.elapsed());
            let start = Instant::now();
            let folded = ok(crate::fold(&sent, at.clone(), "[]"));
            times[5].push(start.elapsed());
            assert!(free.len() > todos && folded.len() > todos);
        }
        let [open, entries, prices, links, free, folded] = times.map(median);
        println!(
            "{todos:<6} {open:>9.2?} {entries:>9.2?} {prices:>9.2?} {links:>9.2?} {free:>12.2?} {folded:>10.2?}"
        );
    }
}
