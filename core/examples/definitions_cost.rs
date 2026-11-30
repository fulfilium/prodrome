//! What a reader of todos pays for definitions: generated stores of 2,000
//! todos, read at the todo schema alone and at `Composed<Todo>`. Run BY
//! HAND, in release (`cargo run --release --example definitions_cost -p
//! prodrome-core`); nothing under `cargo test` runs it.
//!
//! Two generators draw the todos. `record` is the generator of
//! `both_cost.rs`: each todo has a record with a spec, a repricing, and for
//! one todo in three a completion. `pieces` draws each todo's price with a
//! fixed linear congruential generator: a `Piecewise` of 1 to 3 pieces, each
//! a `Flat` or a `Decay`, and one piece in three after the first todo a
//! `Conj` of 1 to 3 references to earlier todos.
//!
//! Each generator gives three stores: with no `Defined`; with 10 `Defined`
//! events (the three bodies of the design note's section 6 and seven
//! others) and no call; and with the 10 `Defined` events and every tenth
//! todo priced by a call of `claim`. Five numbers for each store, each the
//! median of `ROUNDS`:
//!
//! - OPEN: every print parsed into a DAG (`Dag::from_prints`);
//! - NODES: the DAG's nodes, and at the composed schema the todo side's
//!   nodes and the bodies (`Sided::sides`);
//! - FOLD: `registers::fold` of the todo nodes;
//! - STORES: `fold::stores` of the fold, at one instant;
//! - ENTRIES: `view::entries` of the todo nodes, at one instant.

use std::time::{Duration, Instant};

use prodrome::change::mk_change;
use prodrome::composed::{self, Composed};
use prodrome::dag::Dag;
use prodrome::definitions::mk_defined;
use prodrome::event::{
    canonical_envelope, mk_completed, mk_spec_revised, seal_hash, Actor, Envelope, Hash, TodoEvent,
};
use prodrome::fpl::{self, instant_of, mk_flat, parse_body, parse_term};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo};
use prodrome::registers::fold;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::sides::Sided;
use prodrome::store::Sender;
use prodrome::term::Term;
use prodrome::todo::TodoVocabulary;
use prodrome::view;

type Event = TodoEvent<Todo>;
type Kept = Composed<Todo>;

const TODOS: usize = 2_000;
const ROUNDS: usize = 15;

const NOT: &str =
    "Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))";
const H_NOT: &str = "1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67";
const H_OR: &str = "607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e";
const H_CLAIM: &str = "8d007a77d9c152e23ff64eb28971d739d56618c5e251b4de8fe90265401d7e2a";

fn day(n: usize) -> Datetime {
    let day = u32::try_from(1 + n % 28).expect("a day of the month");
    Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
}

/// The instant `k + 1` hours after noon of the day of `todo`.
fn hour(todo: usize, k: u64) -> Datetime {
    let day = u32::try_from(1 + todo % 28).expect("a day of the month");
    let hour = u32::try_from(13 + k).expect("an hour");
    Datetime::new(2026, 9, day, hour, 0, 0, 0).expect("a real instant")
}

/// The ten bodies: `not`, `or` and `claim`, and seven units that differ in
/// a constant.
fn bodies() -> Vec<(String, String)> {
    let mut bodies = vec![
        ("not".to_owned(), NOT.to_owned()),
        (
            "or".to_owned(),
            format!(
                "Call(definition='{H_NOT}', args=(Conj(terms=(Call(definition='{H_NOT}', args=(Arg(index=0, sort='term'),)), Call(definition='{H_NOT}', args=(Arg(index=1, sort='term'),))), p=0.0),))"
            ),
        ),
        (
            "claim".to_owned(),
            format!(
                "Call(definition='{H_OR}', args=(Flat(value=Arg(index=0, sort='unit')), Call(definition='{H_NOT}', args=(Flat(value=Arg(index=1, sort='unit')),))))"
            ),
        ),
    ];
    for k in 0..7 {
        bodies.push((
            format!("unit{k}"),
            format!("Offset(delta=0.0{k}, term=Flat(value=Arg(index=0, sort='unit')))"),
        ));
    }
    bodies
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

/// The generator of the price of each todo.
#[derive(Clone, Copy)]
enum Generator {
    Record,
    Pieces,
}

/// Whether a store holds definitions, and calls of them.
#[derive(Clone, Copy)]
enum Defines {
    Nothing,
    Bodies,
    Calls,
}

fn price(generator: Generator, todo: usize, lcg: &mut Lcg) -> Term {
    match generator {
        Generator::Record => mk_flat(0.1 + 0.8 * (todo % 10) as f64 / 10.0).expect("in [0, 1]"),
        Generator::Pieces => {
            let piece = |lcg: &mut Lcg, first: bool| -> Term {
                if !first && todo > 0 && lcg.below(3) == 0 {
                    let refs: Vec<Term> = (0..=lcg.below(3))
                        .map(|_| {
                            fpl::mk_ref(format!("todo-{}", lcg.below(todo as u64)))
                                .expect("a todo id")
                        })
                        .collect();
                    fpl::mk_conj(refs, -1.0).expect("a conjunction")
                } else if lcg.below(2) == 0 {
                    mk_flat(lcg.below(100) as f64 / 100.0).expect("in [0, 1]")
                } else {
                    fpl::mk_decay(
                        0.55,
                        0.05,
                        instant_of(day(todo + 5)),
                        fpl::delta_from_hours(72.0),
                        None,
                    )
                    .expect("a decay")
                }
            };
            let head = piece(lcg, true);
            let pieces = (0..lcg.below(3))
                .map(|k| (instant_of(hour(todo, k)), piece(lcg, false)))
                .collect();
            fpl::mk_piecewise(head, pieces).expect("a schedule")
        }
    }
}

/// Each todo's events, in the order its writer wrote them.
fn events(generator: Generator, defines: Defines, todo: usize, lcg: &mut Lcg) -> Vec<Event> {
    let id = format!("todo-{todo}");
    let spec = match defines {
        Defines::Calls if todo % 10 == 0 => parse_term(&format!(
            "Call(definition='{H_CLAIM}', args=(0.{}, 0.4))",
            todo % 9 + 1
        ))
        .expect("a call"),
        Defines::Nothing | Defines::Bodies | Defines::Calls => price(generator, todo, lcg),
    };
    let mut events = vec![
        mk_authored(
            &id,
            day(todo),
            "ada",
            "todo",
            day(todo),
            "a generated todo",
            Some(spec.clone()),
            vec![],
            "",
            "",
            "",
            None,
            vec![],
            vec![],
            "",
        )
        .expect("valid"),
        mk_spec_revised(&id, day(todo + 1), "ada", spec, "").expect("valid"),
    ];
    if todo % 3 == 0 {
        events.push(mk_completed(&id, day(todo + 2), "ada", "").expect("valid"));
    }
    events
}

/// Every print of the store: a genesis, the `Defined` events where the
/// store holds them, and each todo's changes in a chain.
fn prints(generator: Generator, defines: Defines) -> Vec<(Hash, Vec<u8>)> {
    let genesis: Envelope<Kept> =
        Envelope::Genesis(mk_genesis("cost", &"0".repeat(32)).expect("a genesis"));
    let root = seal_hash(&genesis);
    let mut prints = vec![(root.clone(), canonical_envelope(&genesis).into_bytes())];
    let mut push = |event: Kept, deps: Vec<Hash>| {
        let change = Envelope::Change(mk_change(root.clone(), deps, event).expect("a change"));
        let name = seal_hash(&change);
        prints.push((name.clone(), canonical_envelope(&change).into_bytes()));
        name
    };
    match defines {
        Defines::Nothing => {}
        Defines::Bodies | Defines::Calls => {
            for (name, body) in bodies() {
                let event = mk_defined(
                    prodrome::word::Word::new("name", name).expect("a name"),
                    day(0),
                    Actor::new("ada").expect("an actor"),
                    parse_body(&body).expect("a body"),
                    "",
                );
                push(Both::of(Side::Right(event)), Vec::new());
            }
        }
    }
    let mut lcg = Lcg(7);
    for todo in 0..TODOS {
        let mut deps = Vec::new();
        for event in events(generator, defines, todo, &mut lcg) {
            deps = vec![push(Both::of(Side::Left(event)), deps)];
        }
    }
    prints
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

/// The medians of the five steps, at the schema `E`.
fn measure<E: Sided<Side = Event>>(
    vocabulary: &E::Vocabulary,
    prints: &[(Hash, Vec<u8>)],
) -> [Duration; 5] {
    let policy = Untrusted::none();
    let at = day(27);
    let mut times: [Vec<Duration>; 5] = Default::default();
    for _ in 0..ROUNDS {
        let start = Instant::now();
        let dag: Dag<E> = Dag::from_prints(
            vocabulary,
            prints
                .iter()
                .map(|(name, bytes)| (name.clone(), Ok(bytes.clone()))),
            Sender::Stranger,
        );
        times[0].push(start.elapsed());
        let start = Instant::now();
        let (nodes, bodies) = E::sides(dag.nodes().expect("a history"));
        times[1].push(start.elapsed());
        let start = Instant::now();
        let folded = fold(&nodes);
        times[2].push(start.elapsed());
        assert_eq!(folded.entities().count(), TODOS);
        let start = Instant::now();
        let stores =
            prodrome::fold::stores(&folded, &bodies, instant_of(at), &policy).expect("folds");
        times[3].push(start.elapsed());
        assert_eq!(stores.members().count(), 1);
        let start = Instant::now();
        let entries = view::entries(&nodes, &bodies, at, &policy).expect("folds");
        times[4].push(start.elapsed());
        assert_eq!(entries.len(), TODOS);
        assert!(entries.iter().all(|entry| entry.unlinked().is_none()));
    }
    times.map(median)
}

/// The todo prints of a store that holds no `Defined`, read at the todo
/// schema alone.
fn alone(prints: &[(Hash, Vec<u8>)]) -> [Duration; 5] {
    measure::<Event>(&TodoVocabulary::default(), prints)
}

fn main() {
    let vocabulary = composed::vocabulary::<Todo>().expect("the schemas compose");
    println!("store                         schema       open      nodes     fold      stores    entries");
    for (generator, label) in [(Generator::Record, "record"), (Generator::Pieces, "pieces")] {
        for (defines, what) in [
            (Defines::Nothing, "no Defined"),
            (Defines::Bodies, "10 Defined, no call"),
            (Defines::Calls, "10 Defined, calls"),
        ] {
            let prints = prints(generator, defines);
            let mut rows = vec![("composed", measure::<Kept>(&vocabulary, &prints))];
            if let Defines::Nothing = defines {
                rows.insert(0, ("todo alone", alone(&prints)));
            }
            for (schema, times) in rows {
                let [open, nodes, folded, stores, entries] = times;
                println!(
                    "{label:<7} {what:<21} {schema:<10} {open:>9.2?} {nodes:>9.2?} {folded:>9.2?} {stores:>9.2?} {entries:>9.2?}"
                );
            }
        }
    }
}
