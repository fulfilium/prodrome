//! A composed schema (SPEC §4, "A composed schema"; laws 108 to 110):
//! `Both<A, B>`, whose events are the events of `A` or of `B`, over one DAG.
//!
//! The tests compose two small schemas of their own, `Mark` (one register
//! that may go back) and `Peak` (one inflationary register), and the todo
//! schema with `Mark`. Two writers append events of both sides, interleaved,
//! and sync in any order. Each side of the composed store reads as a store of
//! its schema alone reads the same events, and no event of one side is in a
//! reading of the other.

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use prodrome::dag::{Dag, Finding};
use prodrome::event::{canonical_envelope, seal_hash, Actor, Envelope, Hash, TodoEvent};
use prodrome::fold::sole::{One, Only, Sole, Whole};
use prodrome::fold::{read, Climb, Inflationary, Order, Product, RegisterType};
use prodrome::fpl::{instant_of, Instant};
use prodrome::genesis::mk_genesis;
use prodrome::laws::script::{self, a_script, Who};
use prodrome::literal::codec::{no_arm, Constructor, Fields, Literal};
use prodrome::literal::{Datetime, ProdromeError, Value};
use prodrome::policy::{Everything, Policy, Untrusted};
use prodrome::reference::Todo;
use prodrome::registers::{fold, Folded, Node};
use prodrome::schema::both::{Both, Collision, Listed, Union};
use prodrome::schema::headed::{Body, Constructors, Event as HeadedEvent};
use prodrome::schema::side::Side;
use prodrome::schema::Schema;
use prodrome::store::{sync, EventStore, Held, MemoryStore, Replica, Sender};
use prodrome::todo::TodoVocabulary;
use prodrome::view::{self, Entry};
use proptest::prelude::*;

use crate::common::{self, moment, Draft, WINDOW};
use crate::memory::Scratch;
use crate::schema_laws::failed;

// --- the two small schemas ---------------------------------------------------

const MARKED: Constructor = ("Marked", &["item", "at", "actor", "mark"]);
const GLANCED: Constructor = ("Glanced", &["item", "at", "actor"]);

/// What an event of the MARK schema says of its item: a new mark, which
/// writes the item's one register, or a glance, which writes none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Marking {
    Marked(String),
    Glanced,
}

/// The MARK schema: `Marked(item, at, actor, mark)` and `Glanced(item, at,
/// actor)`. Its register may go back, so two concurrent marks conflict.
pub type Mark = HeadedEvent<Marking>;

impl Body for Marking {
    type Key = String;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<Mark>>;
    type Refusal = Infallible;

    const NAME: &'static str = "Marking";

    const EVENTS: &'static [Constructor] = &[MARKED, GLANCED];

    fn writes(&self) -> impl Iterator<Item = Only> {
        match self {
            Marking::Marked(_) => Some(Only),
            Marking::Glanced => None,
        }
        .into_iter()
    }

    fn fields(&self) -> (Constructor, Vec<Value>) {
        match self {
            Marking::Marked(mark) => (MARKED, vec![mark.to_value()]),
            Marking::Glanced => (GLANCED, Vec::new()),
        }
    }

    fn parse(fields: &Fields<'_>) -> Result<Mark, ProdromeError> {
        let marking = match fields.name() {
            "Marked" => Marking::Marked(fields.get("mark")?),
            "Glanced" => Marking::Glanced,
            other => return Err(no_arm(Self::NAME, other)),
        };
        Ok(HeadedEvent::of(
            fields.get("item")?,
            fields.get("at")?,
            fields.get("actor")?,
            marking,
        ))
    }
}

const RAISED: Constructor = ("Raised", &["peak", "at", "actor", "height"]);

/// The height of a peak, which only rises.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Height(u64);

impl Order for Height {
    fn le(&self, other: &Self) -> bool {
        self.0 <= other.0
    }
}

impl Inflationary for Height {}

/// The PEAK schema: `Raised(peak, at, actor, height)`. Its one register is
/// inflationary, so an append refuses a height below the reading.
pub type Peak = HeadedEvent<Height>;

/// The register type of a peak's height.
pub struct Rises;

impl RegisterType<Peak> for Rises {
    type Value<'e> = Height;

    fn value(event: &Peak) -> Option<Height> {
        Some(*event.body())
    }
}

impl Sole for Rises {
    type Schema = Peak;
    type Held<'a> = Climb<'a, Peak>;
}

impl Body for Height {
    type Key = String;
    type Register = Only;
    type Registers<'a> = One<'a, Rises>;
    type Refusal = Infallible;

    const NAME: &'static str = "Height";

    const EVENTS: &'static [Constructor] = &[RAISED];

    fn writes(&self) -> impl Iterator<Item = Only> {
        std::iter::once(Only)
    }

    fn fields(&self) -> (Constructor, Vec<Value>) {
        (RAISED, vec![self.0.to_value()])
    }

    fn parse(fields: &Fields<'_>) -> Result<Peak, ProdromeError> {
        Ok(HeadedEvent::of(
            fields.get("peak")?,
            fields.get("at")?,
            fields.get("actor")?,
            Height(fields.get("height")?),
        ))
    }
}

/// The two small schemas, composed.
type Pair = Both<Mark, Peak>;

/// The todo schema composed with the mark schema.
type Kept = Both<TodoEvent<Todo>, Mark>;

fn pair() -> Union<Constructors<Marking>, Constructors<Height>> {
    Union::new(Constructors::default(), Constructors::default()).expect("the names are disjoint")
}

fn kept() -> Union<TodoVocabulary<Todo>, Constructors<Marking>> {
    Union::new(TodoVocabulary::default(), Constructors::default()).expect("the names are disjoint")
}

fn actor(name: &str) -> Actor {
    Actor::new(name).expect("a valid actor")
}

fn marked(item: &str, at: Datetime, by: &str, mark: &str) -> Mark {
    HeadedEvent::of(
        item.to_owned(),
        at,
        actor(by),
        Marking::Marked(mark.to_owned()),
    )
}

fn raised(peak: &str, at: Datetime, by: &str, height: u64) -> Peak {
    HeadedEvent::of(peak.to_owned(), at, actor(by), Height(height))
}

/// The roster of the reference policy: `triage` writes claims.
fn roster() -> Untrusted {
    Untrusted::of([actor("triage")])
}

/// Two replicas at `vocabulary` that hold one genesis and nothing else. A
/// replica of each schema holds the same genesis, so their objects share
/// names.
fn two_replicas<E: Schema>(vocabulary: &E::Vocabulary) -> [MemoryStore<E>; 2] {
    let genesis: Envelope<E> =
        Envelope::Genesis(mk_genesis("both", &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let print = canonical_envelope(&genesis).into_bytes();
    let begun = || {
        let memory = MemoryStore::at(vocabulary.clone());
        memory
            .receive(
                [name.clone()].into(),
                &|held| (*held == name).then(|| print.clone()),
                Sender::Stranger,
            )
            .expect("receives its genesis");
        memory
    };
    [begun(), begun()]
}

fn held<E: Schema>(replica: &MemoryStore<E>) -> Held<E> {
    replica.held().expect("reads")
}

fn nodes<E: Schema>(replica: &MemoryStore<E>) -> Vec<Node<E>> {
    held(replica).dag.nodes().expect("a history")
}

// --- law 108 -----------------------------------------------------------------

/// What a writer appends: an event of one side, drawn without its instant.
#[derive(Debug, Clone)]
enum Draw {
    Mark(&'static str, &'static str, Option<&'static str>),
    Peak(&'static str, &'static str, u64),
}

impl Draw {
    fn event(&self, at: Datetime) -> Side<Mark, Peak> {
        match self {
            Draw::Mark(item, by, Some(mark)) => Side::Left(marked(item, at, by, mark)),
            Draw::Mark(item, by, None) => Side::Left(HeadedEvent::of(
                (*item).to_owned(),
                at,
                actor(by),
                Marking::Glanced,
            )),
            Draw::Peak(peak, by, height) => Side::Right(raised(peak, at, by, *height)),
        }
    }
}

/// One key name for both sides, so that the key `k1` of one side is never
/// the key `k1` of the other.
const KEYS: [&str; 2] = ["k1", "k2"];
const WRITERS: [&str; 2] = ["ada", "triage"];

fn a_draw() -> impl Strategy<Value = Draw> {
    prop_oneof![
        (
            prop::sample::select(KEYS.to_vec()),
            prop::sample::select(WRITERS.to_vec()),
            prop::option::weighted(0.8, prop::sample::select(vec!["red", "blue", "green"])),
        )
            .prop_map(|(item, by, mark)| Draw::Mark(item, by, mark)),
        (
            prop::sample::select(KEYS.to_vec()),
            prop::sample::select(WRITERS.to_vec()),
            0u64..6,
        )
            .prop_map(|(peak, by, height)| Draw::Peak(peak, by, height)),
    ]
}

/// One thing that happens to the two writers.
#[derive(Debug, Clone)]
enum Act {
    /// A writer appends a draw, dated in the window.
    Append(usize, Draw, i64),
    /// Everything one writer holds, received by the other.
    Sync(usize),
}

fn an_act() -> impl Strategy<Value = Act> {
    prop_oneof![
        4 => (0usize..2, a_draw(), 0i64..WINDOW)
            .prop_map(|(writer, draw, at)| Act::Append(writer, draw, at)),
        1 => (0usize..2).prop_map(Act::Sync),
    ]
}

/// The replicas of a script: two at the composed schema, and two at each
/// schema alone, which take only that schema's appends.
struct Replicas {
    both: [MemoryStore<Pair>; 2],
    marks: [MemoryStore<Mark>; 2],
    peaks: [MemoryStore<Peak>; 2],
}

impl Replicas {
    fn new() -> Replicas {
        Replicas {
            both: two_replicas(&pair()),
            marks: two_replicas(&Constructors::default()),
            peaks: two_replicas(&Constructors::default()),
        }
    }

    fn sync(&self, from: usize) -> Result<(), TestCaseError> {
        let to = 1 - from;
        sync(&self.both[from], &self.both[to], Sender::Stranger).map_err(fails)?;
        sync(&self.marks[from], &self.marks[to], Sender::Stranger).map_err(fails)?;
        sync(&self.peaks[from], &self.peaks[to], Sender::Stranger).map_err(fails)?;
        Ok(())
    }
}

fn fails(error: ProdromeError) -> TestCaseError {
    TestCaseError::fail(error.to_string())
}

/// The names of the writes of one side's appends.
#[derive(Default)]
struct Written {
    marks: BTreeSet<Hash>,
    peaks: BTreeSet<Hash>,
}

/// Each side of the composed replica `both` folds as `alone`, a replica of
/// that side's schema, and holds no write of the other side.
fn folds_as_alone<S: Schema>(
    side: Vec<Node<S>>,
    alone: &MemoryStore<S>,
    mine: &BTreeSet<Hash>,
    theirs: &BTreeSet<Hash>,
) -> Result<Folded<S>, TestCaseError> {
    let folded = fold(&side);
    prop_assert_eq!(&folded, &fold(&nodes(alone)));
    for (_, stream) in folded.entities() {
        for stamp in stream {
            prop_assert!(
                mine.contains(&stamp.name),
                "{} is a write of this side",
                stamp.name
            );
            prop_assert!(!theirs.contains(&stamp.name));
        }
    }
    Ok(folded)
}

/// The composed product of each entity of a side reads each register as the
/// product of the side's schema reads it, at every instant and under every
/// policy: the readings, the frontiers and the conflicts, and over every
/// write, the inflationary registers.
fn reads_as_alone<S, P>(
    composed: &Folded<Pair>,
    alone: &Folded<S>,
    key: fn(S::Key) -> Side<String, String>,
    register: fn(Only) -> Side<Only, Only>,
    instants: &[Option<Instant>],
    policy: &P,
) -> Result<(), TestCaseError>
where
    S: Schema<Register = Only>,
    P: Policy<S> + Policy<Pair>,
{
    for (name, stream) in alone.entities() {
        let both = composed
            .entities()
            .find(|(held, _)| **held == key(name.clone()))
            .map_or(&[][..], |(_, stream)| stream);
        for at in instants {
            let theirs = read(stream, *at, policy);
            let ours = read(both, *at, policy);
            let names = |stamps: Vec<&prodrome::registers::Stamp<S>>| -> Vec<Hash> {
                stamps.into_iter().map(|stamp| stamp.name.clone()).collect()
            };
            let ours_names: Vec<Hash> = ours
                .reading(register(Only))
                .into_iter()
                .map(|stamp| stamp.name.clone())
                .collect();
            prop_assert_eq!(ours_names, names(theirs.reading(Only)));
            prop_assert_eq!(
                ours.frontier(register(Only)).names(),
                theirs.frontier(Only).names()
            );
            prop_assert_eq!(
                ours.conflicts().into_values().collect::<Vec<_>>(),
                theirs.conflicts().into_values().collect::<Vec<_>>()
            );
        }
        // An empty product does not know its side, so the inflationary
        // registers are compared where every write is joined.
        prop_assert_eq!(
            read(both, None, &Everything).climbing(),
            read(stream, None, &Everything)
                .climbing()
                .into_iter()
                .map(register)
                .collect::<Vec<_>>()
        );
    }
    Ok(())
}

/// Law 108 over `acts`, checked after every act and once more after the
/// writers have synced both ways.
fn each_side_reads_alone(acts: &[Act]) -> Result<(), TestCaseError> {
    let replicas = Replicas::new();
    let mut written = Written::default();
    let mut instants: BTreeSet<Option<Instant>> = BTreeSet::from([None]);
    for (index, act) in acts.iter().enumerate() {
        match act {
            Act::Append(writer, draw, at) => {
                // The act's index in the low bits makes each instant its own.
                let at = moment(at - at % 64 + i64::try_from(index % 64).expect("small"));
                instants.insert(Some(instant_of(at)));
                let event = draw.event(at);
                let ours = replicas.both[*writer].append(Both::of(event.clone()));
                let theirs = match event {
                    Side::Left(mark) => replicas.marks[*writer].append(mark),
                    Side::Right(peak) => replicas.peaks[*writer].append(peak),
                };
                prop_assert_eq!(ours.is_ok(), theirs.is_ok(), "{:?} and {:?}", ours, theirs);
                if let (Ok(name), Ok(alone)) = (ours, theirs) {
                    prop_assert_eq!(&name, &alone, "an event has one name in both stores");
                    match draw {
                        Draw::Mark(..) => written.marks.insert(name),
                        Draw::Peak(..) => written.peaks.insert(name),
                    };
                }
            }
            Act::Sync(from) => replicas.sync(*from)?,
        }
        for writer in 0..2 {
            let composed = nodes(&replicas.both[writer]);
            folds_as_alone(
                composed.iter().cloned().filter_map(Node::left).collect(),
                &replicas.marks[writer],
                &written.marks,
                &written.peaks,
            )?;
            folds_as_alone(
                composed.into_iter().filter_map(Node::right).collect(),
                &replicas.peaks[writer],
                &written.peaks,
                &written.marks,
            )?;
        }
    }
    replicas.sync(0)?;
    replicas.sync(1)?;
    let instants: Vec<Option<Instant>> = instants.into_iter().collect();
    for writer in 0..2 {
        let composed = fold(&nodes(&replicas.both[writer]));
        let marks = fold(&nodes(&replicas.marks[writer]));
        let peaks = fold(&nodes(&replicas.peaks[writer]));
        for policy in [Untrusted::none(), roster()] {
            reads_as_alone(
                &composed,
                &marks,
                Side::Left,
                Side::Left,
                &instants,
                &policy,
            )?;
            reads_as_alone(
                &composed,
                &peaks,
                Side::Right,
                Side::Right,
                &instants,
                &policy,
            )?;
        }
        prop_assert_eq!(held(&replicas.both[writer]).dag.verify(&Everything), vec![]);
    }
    Ok(())
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 108 — A SIDE READS AS ITS SCHEMA ALONE. Two writers append
    /// events of both sides of `Both<Mark, Peak>`, interleaved, and sync in
    /// any order; beside them, two writers at `Mark` alone and two at `Peak`
    /// alone append the same events of their schema and sync alike. After
    /// every act, each append was taken at the composed replica exactly when
    /// the replica of its schema took it, under one name, and the fold of
    /// each side's nodes is the fold of that schema's replica, with no write
    /// of the other side. Once the writers have synced, the composed product
    /// of each entity reads each register as the schema's product reads it,
    /// at every instant and under every policy, and `verify` finds nothing.
    #[test]
    fn each_side_of_a_composed_store_reads_as_its_schema_alone(
        acts in prop::collection::vec(an_act(), 1..40),
    ) {
        each_side_reads_alone(&acts)?;
    }

    /// Law 68 over `Both<Mark, Peak>`: every invariant of a script holds
    /// after every step, with writes below the reading of the inflationary
    /// side among the faults.
    #[test]
    fn every_step_of_a_composed_script_keeps_every_invariant(
        script in a_script(a_pair_write, 40),
    ) {
        script::run(&pair(), &script).map_err(failed)?;
    }
}

/// An event of either side, by `who`, for the script of law 68.
fn a_pair_write(who: Who) -> impl Strategy<Value = Pair> {
    (a_draw(), 0i64..WINDOW).prop_map(move |(draw, at)| {
        let event = match draw.event(moment(at)) {
            Side::Left(mark) => Side::Left(HeadedEvent::of(
                mark.key().clone(),
                mark.at(),
                who.actor(),
                mark.body().clone(),
            )),
            Side::Right(peak) => Side::Right(HeadedEvent::of(
                peak.key().clone(),
                peak.at(),
                who.actor(),
                *peak.body(),
            )),
        };
        Both::of(event)
    })
}

/// Laws 31 and 37 on one side: two writers who mark one item without seeing
/// each other leave its register with two candidates, a conflict of the
/// mark side alone. The peak of the same key name reads one write.
#[test]
fn two_writers_who_mark_one_item_unseen_conflict_on_its_side() {
    let [mine, theirs] = two_replicas::<Pair>(&pair());
    let base = mine
        .append(Both::of(Side::Right(raised("k1", moment(0), "ada", 1))))
        .expect("appends");
    sync(&mine, &theirs, Sender::Stranger).expect("syncs");
    let a = mine
        .append(Both::of(Side::Left(marked("k1", moment(10), "ada", "red"))))
        .expect("appends");
    let b = theirs
        .append(Both::of(Side::Left(marked(
            "k1",
            moment(20),
            "ada",
            "blue",
        ))))
        .expect("appends");
    sync(&theirs, &mine, Sender::Stranger).expect("syncs");

    let folded = fold(&nodes(&mine));
    let stream = |key: Side<String, String>| -> &[prodrome::registers::Stamp<Pair>] {
        folded
            .entities()
            .find(|(held, _)| **held == key)
            .map_or(&[][..], |(_, stream)| stream)
    };
    let mut both = vec![a, b];
    both.sort();
    let item = read(stream(Side::Left("k1".to_owned())), None, &Everything);
    assert_eq!(item.conflicts(), [(Side::Left(Only), both.clone())].into());
    let peak = read(stream(Side::Right("k1".to_owned())), None, &Everything);
    assert!(peak.conflicts().is_empty());
    assert_eq!(peak.frontier(Side::Right(Only)).names(), [base]);

    // The mark side, read at its own schema, holds the same conflict.
    let marks = fold(
        &nodes(&mine)
            .into_iter()
            .filter_map(Node::left)
            .collect::<Vec<_>>(),
    );
    let (_, stream) = marks.entities().next().expect("one item");
    assert_eq!(
        read(stream, None, &Everything).conflicts(),
        [(Only, both)].into()
    );
}

/// Policy and trust are per event: under the roster, a mark and a peak by
/// `triage` are claims, so neither binds, and the same events by `ada` bind.
#[test]
fn an_untrusted_writer_claims_on_either_side() {
    let [store, _] = two_replicas::<Pair>(&pair());
    store
        .append(Both::of(Side::Left(marked(
            "k1",
            moment(0),
            "triage",
            "red",
        ))))
        .expect("appends");
    store
        .append(Both::of(Side::Right(raised("k1", moment(0), "triage", 3))))
        .expect("appends");
    let folded = fold(&nodes(&store));
    for (key, stream) in folded.entities() {
        let register = match key {
            Side::Left(_) => Side::Left(Only),
            Side::Right(_) => Side::Right(Only),
        };
        assert!(read(stream, None, &roster()).reading(register).is_empty());
        assert_eq!(read(stream, None, &Everything).reading(register).len(), 1);
    }
}

/// Law 70 through the composed product: the append refuses a peak below
/// its reading, as a store of peaks does, and takes any mark. Of a received
/// history whose peak falls, `verify` finds the fall, also where the first
/// object by name is a mark, whose register is not inflationary.
#[test]
fn a_composed_store_holds_its_inflationary_side_to_its_reading() {
    let [store, _] = two_replicas::<Pair>(&pair());
    store
        .append(Both::of(Side::Right(raised("k1", moment(0), "ada", 3))))
        .expect("appends");
    assert!(store
        .append(Both::of(Side::Right(raised("k1", moment(10), "ada", 1))))
        .is_err());
    store
        .append(Both::of(Side::Left(marked("k1", moment(10), "ada", "red"))))
        .expect("appends");

    // Marks enough that one of them is first by name, beside a fall.
    let mut events: Vec<(Pair, u64)> = (0..8)
        .map(|n| {
            (
                Both::of(Side::Left(marked("k1", moment(n), "ada", &n.to_string()))),
                0,
            )
        })
        .collect();
    events.push((Both::of(Side::Right(raised("k2", moment(0), "ada", 3))), 0));
    events.push((
        Both::of(Side::Right(raised("k2", moment(10), "ada", 1))),
        u64::MAX,
    ));
    let objects = prodrome::laws::history(&events).expect("a history");
    let fall = objects.last().expect("the fall").0.clone();
    let dag: Dag<Pair> = objects.into_iter().collect();
    let first = dag
        .objects()
        .iter()
        .find(|(_, object)| object.event().is_some())
        .and_then(|(_, object)| object.event())
        .expect("an event");
    assert!(
        matches!(first.side(), Side::Left(_)),
        "the first event is a mark"
    );
    assert!(matches!(
        dag.verify(&Everything).as_slice(),
        [Finding::Below { write, .. }] if *write == fall
    ));
}

// --- law 109 -----------------------------------------------------------------

/// A vocabulary of the test's own, listed by hand: the events and the
/// nested constructors of a schema that a host declares.
#[derive(Debug, Clone)]
struct Listing {
    events: &'static [Constructor],
    nested: &'static [Constructor],
}

impl prodrome::literal::Vocabulary for Listing {
    fn signature(&self, name: &str) -> Option<prodrome::literal::Signature<'_>> {
        prodrome::literal::Table(self.events)
            .find(name)
            .or_else(|| prodrome::literal::Table(self.nested).find(name))
    }
}

impl Listed for Listing {
    fn events(&self) -> Vec<&str> {
        self.events.iter().map(|(name, _)| *name).collect()
    }

    fn nested(&self) -> Vec<&str> {
        self.nested.iter().map(|(name, _)| *name).collect()
    }
}

/// Law 109 — A COMPOSED VOCABULARY IS DISJOINT. `Union::new` refuses two
/// vocabularies where one names an event with a name that the other admits,
/// and where both nest a constructor with different fields. It admits two
/// vocabularies that nest a constructor with the same fields, as the todo
/// schema and a schema of definitions both nest the terms of SPEC §7. A
/// name that a core name hides in one vocabulary is read as the core's.
#[test]
fn a_union_refuses_a_shared_name() {
    const COMPLETED: Constructor = ("Completed", &["item", "at", "actor"]);
    const FLAT: Constructor = ("Flat", &["value"]);
    const FLAT_OTHER: Constructor = ("Flat", &["level"]);
    const HELD: Constructor = ("Held", &["item", "at", "actor", "term"]);
    let todo = TodoVocabulary::<Todo>::default;
    let listing = |events, nested| Listing { events, nested };

    assert_eq!(
        Union::new(todo(), listing(&[COMPLETED], &[])).map(|_| ()),
        Err(Collision::Event("Completed".to_owned()))
    );
    assert_eq!(
        Union::new(listing(&[COMPLETED], &[]), todo()).map(|_| ()),
        Err(Collision::Event("Completed".to_owned()))
    );
    // An event named as the other side's nested term.
    assert_eq!(
        Union::new(todo(), listing(&[FLAT], &[])).map(|_| ()),
        Err(Collision::Event("Flat".to_owned()))
    );
    assert_eq!(
        Union::new(todo(), listing(&[HELD], &[FLAT_OTHER])).map(|_| ()),
        Err(Collision::Fields("Flat".to_owned()))
    );
    assert!(Union::new(todo(), listing(&[HELD], &[FLAT])).is_ok());
    assert!(Union::new(pair(), Constructors::<Marking>::default()).is_err());
    assert!(Union::new(kept(), Constructors::<Height>::default()).is_ok());
}

/// Law 109: an event's print holds no side. An object of either side has
/// the name that it has in a store of its schema alone, and it parses back
/// at the union to the same event, on its side.
#[test]
fn a_print_holds_no_side() {
    let vocabulary = pair();
    let mark = marked("k1", moment(0), "ada", "red");
    let peak = raised("k1", moment(0), "ada", 2);
    for (event, alone) in [
        (
            Both::of(Side::Left(mark.clone())),
            prodrome::event::canonical(&mark),
        ),
        (
            Both::of(Side::Right(peak.clone())),
            prodrome::event::canonical(&peak),
        ),
    ] {
        let print = prodrome::event::canonical(&event);
        assert_eq!(print, alone);
        assert_eq!(
            prodrome::event::parse_event::<Pair>(&vocabulary, &print),
            Ok(event)
        );
    }
    let unknown = "Moved(item='k1', at=datetime(2026, 9, 1, 0, 0, 0), actor='ada')";
    assert!(prodrome::event::parse_event::<Pair>(&vocabulary, unknown).is_err());
}

// --- law 110 -----------------------------------------------------------------

/// A todo log, and a mark after each event whose draw says so.
fn a_kept_log() -> impl Strategy<Value = (Vec<TodoEvent<Todo>>, Vec<bool>)> {
    common::a_log().prop_flat_map(|log| {
        let marks = prop::collection::vec(any::<bool>(), log.len());
        (Just(log), marks)
    })
}

/// The todo side's entries of the composed replica, and its environment.
fn todo_side(replica: &MemoryStore<Kept>) -> Vec<Node<TodoEvent<Todo>>> {
    nodes(replica).into_iter().filter_map(Node::left).collect()
}

proptest! {
    #![proptest_config(crate::common::cases::cases(64))]

    /// Law 110 — A READER OF ONE SIDE READS AS BEFORE. A todo log appended
    /// to a store of todos, and to a store of `Both<todo, Mark>` with marks
    /// between its events, gives the same objects for the todos. The todo
    /// side's nodes give `view::entries` the entries of the store of todos,
    /// at the types of the todo schema, and `fold::env` (what `Bind` gives
    /// FPL) the same environment, at every instant of the log.
    #[test]
    fn a_reader_of_todos_reads_the_todo_side_of_a_composed_store(
        (log, marks) in a_kept_log(),
    ) {
        let [todos, _] = two_replicas::<TodoEvent<Todo>>(&TodoVocabulary::default());
        let [composed, _] = two_replicas::<Kept>(&kept());
        for (event, mark) in log.iter().zip(&marks) {
            let ours = composed.append(Both::of(Side::Left(event.clone())));
            let theirs = todos.append(event.clone());
            prop_assert_eq!(ours.ok(), theirs.ok());
            if *mark {
                let mark = marked(event.todo().as_ref(), event.at(), "ada", "seen");
                composed.append(Both::of(Side::Right(mark))).map_err(fails)?;
            }
        }
        let side = todo_side(&composed);
        let alone = nodes(&todos);
        for at in log.iter().map(Schema::at).chain([common::far()]) {
            let ours: Vec<Entry<TodoEvent<Todo>>> =
                view::entries(&side, at, &roster()).map_err(fails)?;
            let theirs = view::entries(&alone, at, &roster()).map_err(fails)?;
            prop_assert_eq!(ours, theirs);
            let now = instant_of(at);
            for (ours, theirs) in fold(&side).prodromes().values().zip(fold(&alone).prodromes().values()) {
                prop_assert_eq!(
                    prodrome::fold::env(ours, now, &roster()),
                    prodrome::fold::env(theirs, now, &roster())
                );
            }
        }
    }
}

/// Law 110: a directory of a store of todos, opened at `Both<todo, Mark>`,
/// reads every object, verifies as before, and its todo side lists the
/// entries of the store of todos. A mark appended to it is a new object,
/// and every todo object keeps its bytes.
#[test]
fn a_store_of_todos_opened_at_a_composed_schema_reads_as_before() {
    let scratch = Scratch::new("both");
    let todos: EventStore<TodoEvent<Todo>, Untrusted> = scratch.store("todos");
    todos.init("both").expect("begins");
    let drafts = [
        Draft {
            todo: "alpha",
            actor: "ada",
            roll: 0,
            spec: None,
            items: 0,
            text: 0,
        },
        Draft {
            todo: "alpha",
            actor: "triage",
            roll: 4,
            spec: None,
            items: 0,
            text: 0,
        },
    ];
    for (n, draft) in drafts.iter().enumerate() {
        todos
            .append(draft.at(moment(i64::try_from(n).expect("small") * 60)))
            .expect("appends");
    }
    let composed: EventStore<Kept, Untrusted> =
        EventStore::at(todos.root().to_path_buf(), roster(), kept());
    let before: BTreeMap<Hash, String> = todos
        .dag()
        .expect("reads")
        .objects()
        .iter()
        .map(|(name, object)| (name.clone(), canonical_envelope(object)))
        .collect();
    let held: BTreeMap<Hash, String> = composed
        .dag()
        .expect("reads")
        .objects()
        .iter()
        .map(|(name, object)| (name.clone(), canonical_envelope(object)))
        .collect();
    assert_eq!(held, before, "every object reads, and prints its own bytes");
    assert_eq!(composed.verify(), todos.verify());

    let at = common::far();
    let side: Vec<Node<TodoEvent<Todo>>> = composed
        .dag()
        .expect("reads")
        .nodes()
        .expect("a history")
        .into_iter()
        .filter_map(Node::left)
        .collect();
    let alone = todos.dag().expect("reads").nodes().expect("a history");
    assert_eq!(
        view::entries(&side, at, &roster()).expect("folds"),
        view::entries(&alone, at, &roster()).expect("folds")
    );

    let mark = composed
        .append(Both::of(Side::Right(marked(
            "alpha",
            moment(120),
            "ada",
            "red",
        ))))
        .expect("appends");
    assert!(!before.contains_key(&mark));
    assert_eq!(composed.verify(), vec![]);
}
