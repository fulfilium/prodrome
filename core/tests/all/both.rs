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

use prodrome::dag::{Dag, Finding, Unmet};
use prodrome::declared::{Declaration, Declared};
use prodrome::event::{
    canonical_envelope, mk_sealed, mk_woven, parse_event, seal_hash, Envelope, Hash, TodoEvent,
};
use prodrome::fold::sole::Only;
use prodrome::fold::{read, Product};
use prodrome::fpl::{instant_of, Instant};
use prodrome::genesis::mk_genesis;
use prodrome::laws::script::{self, a_script, Who};
use prodrome::literal::codec::Constructor;
use prodrome::literal::{Datetime, ProdromeError};
use prodrome::policy::{Everything, Policy, Proven, Untrusted};
use prodrome::reference::Todo;
use prodrome::registers::{fold, Folded, Node};
use prodrome::schema::both::{Both, Collision, Listed, Union};
use prodrome::schema::headed::{Constructors, Event as HeadedEvent};
use prodrome::schema::side::Side;
use prodrome::schema::Schema;
use prodrome::sign::{KeyAdded, Secret};
use prodrome::store::{sync, EventStore, Held, MemoryStore, Replica, Sender};
use prodrome::todo::TodoVocabulary;
use prodrome::view::{self, Entry};
use proptest::prelude::*;

use crate::common::{self, moment, Draft, WINDOW};
use crate::memory::Scratch;
use crate::schema_laws::failed;

#[path = "../schemas/sides.rs"]
pub mod sides;

use sides::{actor, marked, pair, raised, Height, Mark, Marking, Pair, Peak};

/// The todo schema composed with the mark schema.
type Kept = Both<TodoEvent<Todo>, Mark>;

fn kept() -> Union<TodoVocabulary<Todo>, Constructors<Marking>> {
    Union::new(TodoVocabulary::default(), Constructors::default()).expect("the names are disjoint")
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
    /// A writer signs, with `ada`'s registered key, an event that it holds.
    Sign(usize, prop::sample::Index),
    /// Everything one writer holds, received by the other.
    Sync(usize),
}

fn an_act() -> impl Strategy<Value = Act> {
    prop_oneof![
        4 => (0usize..2, a_draw(), 0i64..WINDOW)
            .prop_map(|(writer, draw, at)| Act::Append(writer, draw, at)),
        1 => (0usize..2, any::<prop::sample::Index>())
            .prop_map(|(writer, object)| Act::Sign(writer, object)),
        1 => (0usize..2).prop_map(Act::Sync),
    ]
}

/// The key of `ada`'s device, and the root's, which registers it.
fn ada_key() -> Secret {
    Secret::new(&"1".repeat(64)).expect("a seed")
}

fn root_key() -> Secret {
    Secret::new(&"9".repeat(64)).expect("a seed")
}

/// The policy that requires signatures over the roster, at `dag`.
fn proven<E: Schema>(dag: &Dag<E>) -> Proven<Untrusted> {
    Proven::new(roster(), [root_key().public()], dag)
}

/// The replicas of a script: two at the composed schema, and two at each
/// schema alone, which take only that schema's appends and signatures.
/// Each holds the genesis, `ada`'s key and the root's signature of it.
struct Replicas {
    both: [MemoryStore<Pair>; 2],
    marks: [MemoryStore<Mark>; 2],
    peaks: [MemoryStore<Peak>; 2],
}

impl Replicas {
    fn new() -> Replicas {
        let replicas = Replicas {
            both: two_replicas(&pair()),
            marks: two_replicas(&Constructors::default()),
            peaks: two_replicas(&Constructors::default()),
        };
        let genesis = seal_hash(&Envelope::<Mark>::Genesis(
            mk_genesis("both", &"0".repeat(32)).expect("a genesis"),
        ));
        let added: Envelope<Mark> = Envelope::KeyAdded(KeyAdded {
            genesis,
            actor: actor("ada"),
            key: ada_key().public(),
        });
        let name = seal_hash(&added);
        let signed: Envelope<Mark> = Envelope::Signed(root_key().sign(&name));
        let prints: BTreeMap<Hash, Vec<u8>> = [
            (name, canonical_envelope(&added).into_bytes()),
            (seal_hash(&signed), canonical_envelope(&signed).into_bytes()),
        ]
        .into();
        for writer in 0..2 {
            replicas.receive(writer, &prints, Placed::Both);
        }
        replicas
    }

    /// `prints`, received by the writer's composed replica and by the
    /// replicas of the schemas that `placed` names.
    fn receive(&self, writer: usize, prints: &BTreeMap<Hash, Vec<u8>>, placed: Placed) {
        let seeds: BTreeSet<Hash> = prints.keys().cloned().collect();
        let print_of = |name: &Hash| prints.get(name).cloned();
        let take = |replica: &dyn Fn() -> Result<Vec<Hash>, ProdromeError>| {
            replica().expect("receives");
        };
        take(&|| self.both[writer].receive(seeds.clone(), &print_of, Sender::Stranger));
        if matches!(placed, Placed::Both | Placed::Left) {
            take(&|| self.marks[writer].receive(seeds.clone(), &print_of, Sender::Stranger));
        }
        if matches!(placed, Placed::Both | Placed::Right) {
            take(&|| self.peaks[writer].receive(seeds.clone(), &print_of, Sender::Stranger));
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

/// The replicas of the schemas alone that an object belongs in.
#[derive(Debug, Clone, Copy)]
enum Placed {
    Both,
    Left,
    Right,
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

/// The composed stream of the entity `key`.
fn stream_of<'f>(
    composed: &'f Folded<Pair>,
    key: &Side<String, String>,
) -> &'f [prodrome::registers::Stamp<Pair>] {
    composed
        .entities()
        .find(|(held, _)| *held == key)
        .map_or(&[][..], |(_, stream)| stream)
}

fn names<E: Schema>(stamps: Vec<&prodrome::registers::Stamp<E>>) -> Vec<Hash> {
    stamps.into_iter().map(|stamp| stamp.name.clone()).collect()
}

/// The composed product of each entity of a side reads each register as the
/// product of the side's schema reads it, at each of `instants` and under
/// `ours` and `theirs`, one policy at the composed DAG and at the side's:
/// its registers, its inflationary registers, and each register's reading,
/// frontier and conflicts.
fn reads_as_alone<S>(
    composed: &Folded<Pair>,
    alone: &Folded<S>,
    key: fn(S::Key) -> Side<String, String>,
    instants: &[Option<Instant>],
    ours: &impl Policy<Pair>,
    theirs: &impl Policy<S>,
) -> Result<(), TestCaseError>
where
    S: Schema<Register = Only, Key = String>,
{
    let register = |only: Only| -> Side<Only, Only> {
        match key(String::new()) {
            Side::Left(_) => Side::Left(only),
            Side::Right(_) => Side::Right(only),
        }
    };
    for (name, stream) in alone.entities() {
        let both = stream_of(composed, &key(name.clone()));
        for at in instants {
            let alone = read(stream, *at, theirs);
            let composed = read(both, *at, ours);
            prop_assert_eq!(
                composed.registers(),
                alone
                    .registers()
                    .into_iter()
                    .map(register)
                    .collect::<Vec<_>>()
            );
            prop_assert_eq!(
                composed.climbing(),
                alone
                    .climbing()
                    .into_iter()
                    .map(register)
                    .collect::<Vec<_>>()
            );
            prop_assert_eq!(
                names(composed.reading(register(Only))),
                names(alone.reading(Only))
            );
            prop_assert_eq!(
                composed.frontier(register(Only)).names(),
                alone.frontier(Only).names()
            );
            prop_assert_eq!(
                composed.conflicts().into_values().collect::<Vec<_>>(),
                alone.conflicts().into_values().collect::<Vec<_>>()
            );
        }
    }
    Ok(())
}

/// The composed products of each entity of a side agree with the side's
/// products where a write joins one register alone ([`Product::join_to`]),
/// and two composed products are equal exactly when the side's products
/// over the same writes are equal: a product joined in reverse order, and
/// the product of each prefix of the stream.
fn joins_as_alone<S>(
    composed: &Folded<Pair>,
    alone: &Folded<S>,
    key: fn(S::Key) -> Side<String, String>,
) -> Result<(), TestCaseError>
where
    S: Schema<Register = Only, Key = String>,
{
    for (name, stream) in alone.entities() {
        let both = stream_of(composed, &key(name.clone()));
        let mut ours = <Pair as Schema>::Registers::of_stream(both);
        let mut theirs = S::Registers::of_stream(stream);
        for (mine, alone) in both.iter().zip(stream) {
            for register in mine.event.writes() {
                ours.join_to(register, mine);
            }
            for register in alone.event.writes() {
                theirs.join_to(register, alone);
            }
        }
        let side = |only: Only| -> Side<Only, Only> {
            match key(String::new()) {
                Side::Left(_) => Side::Left(only),
                Side::Right(_) => Side::Right(only),
            }
        };
        prop_assert_eq!(names(ours.reading(side(Only))), names(theirs.reading(Only)));
        prop_assert_eq!(
            ours.frontier(side(Only)).names(),
            theirs.frontier(Only).names()
        );

        let whole = read(both, None, &Everything);
        let mut reversed = <Pair as Schema>::Registers::of_stream(both);
        for stamp in both.iter().rev() {
            reversed.join(stamp);
        }
        prop_assert!(
            whole == reversed,
            "the order of the joins changes no product"
        );
        let alone_whole = read(stream, None, &Everything);
        for cut in 0..=both.len() {
            let ours = read(&both[..cut], None, &Everything);
            let theirs = read(&stream[..cut], None, &Everything);
            prop_assert_eq!(ours == whole, theirs == alone_whole);
        }
    }
    Ok(())
}

/// The findings of `verify`, as sorted text, so that the findings of two
/// stores of different schemas compare.
fn findings<E: Schema>(replica: &MemoryStore<E>) -> BTreeSet<String> {
    held(replica)
        .dag
        .verify(&Everything)
        .iter()
        .map(|finding| format!("{finding:?}"))
        .collect()
}

/// Law 108 over `acts`. After every act: the fold of each side's nodes, and
/// the readings at no instant and at the act's instant. Once the writers
/// have synced both ways: the readings at every instant of the script, the
/// joins of one register, the equality of products, and `verify`.
fn each_side_reads_alone(acts: &[Act]) -> Result<(), TestCaseError> {
    let replicas = Replicas::new();
    let mut written = Written::default();
    let mut instants: BTreeSet<Option<Instant>> = BTreeSet::from([None]);
    for (index, act) in acts.iter().enumerate() {
        let mut now = vec![None];
        match act {
            Act::Append(writer, draw, at) => {
                // The act's index in the low bits makes each instant its own.
                let at = moment(at - at % 64 + i64::try_from(index % 64).expect("small"));
                instants.insert(Some(instant_of(at)));
                now.push(Some(instant_of(at)));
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
            Act::Sign(writer, object) => {
                let dag = held(&replicas.both[*writer]).dag;
                let events: Vec<(&Hash, Placed)> = dag
                    .objects()
                    .iter()
                    .filter_map(|(name, object)| {
                        object.event().map(|event| match event.side() {
                            Side::Left(_) => (name, Placed::Left),
                            Side::Right(_) => (name, Placed::Right),
                        })
                    })
                    .collect();
                if !events.is_empty() {
                    let (name, placed) = *object.get(&events);
                    let signed: Envelope<Pair> = Envelope::Signed(ada_key().sign(name));
                    let prints =
                        [(seal_hash(&signed), canonical_envelope(&signed).into_bytes())].into();
                    replicas.receive(*writer, &prints, placed);
                }
            }
            Act::Sync(from) => replicas.sync(*from)?,
        }
        for writer in 0..2 {
            let composed = nodes(&replicas.both[writer]);
            let marks = folds_as_alone(
                Node::left(composed.clone()),
                &replicas.marks[writer],
                &written.marks,
                &written.peaks,
            )?;
            let peaks = folds_as_alone(
                Node::right(composed.clone()),
                &replicas.peaks[writer],
                &written.peaks,
                &written.marks,
            )?;
            let composed = fold(&composed);
            reads_as_alone(&composed, &marks, Side::Left, &now, &roster(), &roster())?;
            reads_as_alone(&composed, &peaks, Side::Right, &now, &roster(), &roster())?;
        }
    }
    replicas.sync(0)?;
    replicas.sync(1)?;
    let instants: Vec<Option<Instant>> = instants.into_iter().collect();
    for writer in 0..2 {
        let both = held(&replicas.both[writer]).dag;
        let composed = fold(&both.nodes().map_err(fails)?);
        let marks_dag = held(&replicas.marks[writer]).dag;
        let peaks_dag = held(&replicas.peaks[writer]).dag;
        let marks = fold(&marks_dag.nodes().map_err(fails)?);
        let peaks = fold(&peaks_dag.nodes().map_err(fails)?);
        for (ours, theirs) in [(Untrusted::none(), Untrusted::none()), (roster(), roster())] {
            reads_as_alone(&composed, &marks, Side::Left, &instants, &ours, &theirs)?;
            reads_as_alone(&composed, &peaks, Side::Right, &instants, &ours, &theirs)?;
        }
        let ours = proven(&both);
        reads_as_alone(
            &composed,
            &marks,
            Side::Left,
            &instants,
            &ours,
            &proven(&marks_dag),
        )?;
        reads_as_alone(
            &composed,
            &peaks,
            Side::Right,
            &instants,
            &ours,
            &proven(&peaks_dag),
        )?;
        joins_as_alone(&composed, &marks, Side::Left)?;
        joins_as_alone(&composed, &peaks, Side::Right)?;
        let mut alone = findings(&replicas.marks[writer]);
        alone.extend(findings(&replicas.peaks[writer]));
        prop_assert_eq!(findings(&replicas.both[writer]), alone);
    }
    Ok(())
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 108 — A SIDE READS AS ITS SCHEMA ALONE. Two writers append
    /// events of both sides of `Both<Mark, Peak>`, interleaved, sign events
    /// of either side with a registered key, and sync in any order; beside
    /// them, two writers at `Mark` alone and two at `Peak` alone append and
    /// sign the same events of their schema and sync alike. After every act,
    /// each append was taken at the composed replica exactly when the
    /// replica of its schema took it, under one name; the fold of each side's
    /// nodes is the fold of that schema's replica, with no write and no
    /// signature of the other side; and the composed product of each entity
    /// reads as the schema's product. Once the writers have synced, the
    /// composed product reads each register as the schema's product reads
    /// it, at every instant, under every policy and under the policy that
    /// requires signatures, also where a write joins one register alone; two
    /// composed products are equal exactly when the schema's are; and
    /// `verify` finds at the composed replica what it finds at the two
    /// replicas of the schemas alone.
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

/// One step of a legacy writer, which seals each event on the tip of one of
/// two branches, and weaves the branches together.
#[derive(Debug, Clone)]
enum Legacy {
    Seal(usize, Draw, i64),
    Merge,
}

fn a_legacy_step() -> impl Strategy<Value = Legacy> {
    prop_oneof![
        5 => (0usize..2, a_draw(), 0i64..WINDOW)
            .prop_map(|(branch, draw, at)| Legacy::Seal(branch, draw, at)),
        1 => Just(Legacy::Merge),
    ]
}

/// The fold of `nodes`, made by [`Folded::insert`] in another parents-first
/// order than theirs: of the nodes whose parents are placed, the one with the
/// greatest name first.
fn inserted(nodes: &[Node<Pair>]) -> Result<Folded<Pair>, String> {
    let mut folded = Folded::empty();
    let mut rest: Vec<&Node<Pair>> = nodes.iter().collect();
    while !rest.is_empty() {
        let ready = rest
            .iter()
            .enumerate()
            .filter(|(_, node)| {
                node.parents()
                    .iter()
                    .all(|parent| !rest.iter().any(|other| other.name() == parent))
            })
            .max_by(|(_, one), (_, other)| one.name().cmp(other.name()))
            .map(|(at, _)| at)
            .ok_or("no node of the rest has its parents placed")?;
        folded
            .insert(rest.remove(ready))
            .map_err(|_| "a legacy node rests on another scope".to_owned())?;
    }
    Ok(folded)
}

/// The objects of a legacy chain of `steps`: no `Genesis`, every event
/// `Sealed` on its branch's tip, and a merge a `Woven` with no event.
fn legacy_chain(steps: &[Legacy]) -> Vec<(Hash, Envelope<Pair>)> {
    let mut objects = Vec::new();
    let mut tips: [Option<Hash>; 2] = [None, None];
    let put = |object: Envelope<Pair>, objects: &mut Vec<(Hash, Envelope<Pair>)>| {
        let name = seal_hash(&object);
        objects.push((name.clone(), object));
        name
    };
    for (index, step) in steps.iter().enumerate() {
        match step {
            Legacy::Seal(branch, draw, at) => {
                let at = moment(at - at % 64 + i64::try_from(index % 64).expect("small"));
                let sealed = mk_sealed(tips[*branch].clone(), Both::of(draw.event(at)));
                tips[*branch] = Some(put(sealed, &mut objects));
            }
            Legacy::Merge => {
                if let [Some(one), Some(other)] = &tips {
                    if one != other {
                        let woven = mk_woven(vec![one.clone(), other.clone()], None)
                            .expect("two distinct parents");
                        let name = put(woven, &mut objects);
                        tips = [Some(name.clone()), Some(name)];
                    }
                }
            }
        }
    }
    objects
}

/// Law 37 over the side's fold of a legacy DAG, stated without the fold:
/// the frontier of each entity's register is its writes to the register
/// that no other write of the entity to it descends from, where a write
/// descends from each object below it in the whole DAG, the other side's
/// objects included. The composed product reads the frontier alike.
fn legacy_side_reads_its_writes<S>(
    dag: &Dag<Pair>,
    composed: &Folded<Pair>,
    side: &Folded<S>,
    key: fn(S::Key) -> Side<String, String>,
    held: usize,
) -> Result<(), TestCaseError>
where
    S: Schema<Register = Only, Key = String>,
{
    let register = |only: Only| -> Side<Only, Only> {
        match key(String::new()) {
            Side::Left(_) => Side::Left(only),
            Side::Right(_) => Side::Right(only),
        }
    };
    let placed: usize = side.entities().map(|(_, stream)| stream.len()).sum();
    prop_assert_eq!(
        placed,
        held,
        "every event of the side is in its entity's stream"
    );
    for (name, stream) in side.entities() {
        let writes: Vec<&Hash> = stream
            .iter()
            .filter(|stamp| stamp.event.writes().next().is_some())
            .map(|stamp| &stamp.name)
            .collect();
        let mut kept: Vec<Hash> = writes
            .iter()
            .filter(|write| {
                !writes.iter().any(|later| {
                    later != *write && dag.closure([(**later).clone()]).contains(**write)
                })
            })
            .map(|write| (*write).clone())
            .collect();
        kept.sort();
        let alone = read(stream, None, &Everything);
        prop_assert_eq!(alone.frontier(Only).names(), kept.clone());
        let ours = read(stream_of(composed, &key(name.clone())), None, &Everything);
        prop_assert_eq!(ours.frontier(register(Only)).names(), kept);
        prop_assert_eq!(
            names(ours.reading(register(Only))),
            names(alone.reading(Only))
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 108 in the legacy prodrome, which no `Genesis` begins: a chain of
    /// `Sealed` events of both sides, interleaved on two branches, and
    /// `Woven` merges. Each side's nodes hold the other side's objects as
    /// nodes with no event, so every event of the side is in its entity's
    /// stream, each register's frontier is its writes that no other write to
    /// it descends from through the whole DAG (law 37), and the composed
    /// product reads each register alike. The fold, made in the chain's
    /// order and by insertion in another, keeps what an append reads (law
    /// 123).
    #[test]
    fn each_side_of_a_legacy_chain_reads_its_writes_through_the_other_side(
        steps in prop::collection::vec(a_legacy_step(), 1..40),
    ) {
        let objects = legacy_chain(&steps);
        let count = |left: bool| {
            objects
                .iter()
                .filter_map(|(_, object)| object.event())
                .filter(|event| matches!(event.side(), Side::Left(_)) == left)
                .count()
        };
        let (marks, peaks) = (count(true), count(false));
        let dag: Dag<Pair> = objects.into_iter().collect();
        let nodes = dag.nodes().map_err(fails)?;
        prop_assert_eq!(Node::left(nodes.clone()).len(), nodes.len());
        let composed = fold(&nodes);
        // Law 123 in the legacy scope: the fold keeps what an append reads,
        // also where a write lands before later writes and moves their
        // positions.
        let inserted = inserted(&nodes).map_err(TestCaseError::fail)?;
        prop_assert_eq!(&inserted, &composed);
        for folded in [&composed, &inserted] {
            prodrome::laws::basis::fresh(folded).map_err(failed)?;
        }
        legacy_side_reads_its_writes(&dag, &composed, &fold(&Node::left(nodes.clone())), Side::Left, marks)?;
        legacy_side_reads_its_writes(&dag, &composed, &fold(&Node::right(nodes)), Side::Right, peaks)?;
    }
}

/// An event of either side, by `who`, for the script of law 68.
pub(crate) fn a_pair_write(who: Who) -> impl Strategy<Value = Pair> {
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
    let marks = fold(&Node::left(nodes(&mine)));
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

/// Probes that are measured, and notes that cite measurements: `sources`
/// must name `Measured` events (the schema of `declared_reference.rs`).
const CITATIONS: &str = "Schema(key='probe', events=(\
Event(name='Cited', fields=(Field(name='probe', type=Text()), Field(name='at', type=Instant()), \
Field(name='actor', type=Text()), Field(name='sources', type=List(item=Reference(to='Measured'))), \
Field(name='seen', type=Reference()))), \
Event(name='Measured', fields=(Field(name='probe', type=Text()), Field(name='at', type=Instant()), \
Field(name='actor', type=Text()), Field(name='level', type=Integer())))), registers=())";

/// Law 108's one exception: a reference to an object of the other side. A
/// citation whose `sources` names a peak is refused at `Both<Declared,
/// Peak>`, because the composed store holds the peak and it is no
/// `Measured` event. A store of the declared schema alone does not hold the
/// peak, so it takes the citation, and `verify` reports the reference as
/// one that the store does not hold.
#[test]
fn a_reference_to_the_other_side_is_refused_where_the_side_alone_takes_it() {
    let schema = Declaration::admit(CITATIONS).expect("the schema of citations is lawful");
    let union = Union::new(schema.clone(), Constructors::<Height>::default())
        .expect("the names are disjoint");
    let [composed, _] = two_replicas::<Both<Declared, Peak>>(&union);
    let [alone, _] = two_replicas::<Declared>(&schema);
    let peak = composed
        .append(Both::of(Side::Right(raised("p0", moment(0), "ada", 1))))
        .expect("appends");
    let cited = parse_event::<Declared>(
        &schema,
        &format!(
            "Cited(probe='p0', at=datetime(2026, 10, 1, 0, 1, 0), actor='ada', \
             sources=('{peak}',), seen='{peak}')"
        ),
    )
    .expect("a citation parses");
    let refused = composed
        .append(Both::of(Side::Left(cited.clone())))
        .expect_err("the composed store holds the peak, which is no Measured event");
    assert!(refused.to_string().contains("Measured"), "{refused}");
    let taken = alone
        .append(cited)
        .expect("the store alone does not hold the peak");
    assert!(matches!(
        held(&alone).dag.verify(&Everything).as_slice(),
        [Finding::Unmet { object, why: Unmet::Unheld, .. }] if *object == taken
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

/// A todo log, and for each event the writer who appends it and whether a
/// mark follows it.
fn a_kept_log() -> impl Strategy<Value = (Vec<TodoEvent<Todo>>, Vec<(usize, bool)>)> {
    common::a_log().prop_flat_map(|log| {
        let draws = prop::collection::vec((0usize..2, any::<bool>()), log.len());
        (Just(log), draws)
    })
}

/// The entries of `side` and of `alone` at `at`, and the environment of
/// `Bind` of each prodrome, by its genesis, are the same.
fn reads_todos_alike(
    side: &[Node<TodoEvent<Todo>>],
    alone: &[Node<TodoEvent<Todo>>],
    at: Datetime,
) -> Result<(), TestCaseError> {
    let ours: Vec<Entry<TodoEvent<Todo>>> =
        view::entries(side, &prodrome::fpl::Library::new(), at, &roster()).map_err(fails)?;
    let theirs =
        view::entries(alone, &prodrome::fpl::Library::new(), at, &roster()).map_err(fails)?;
    prop_assert_eq!(ours, theirs);
    let now = instant_of(at);
    let env = |nodes: &[Node<TodoEvent<Todo>>]| {
        fold(nodes)
            .prodromes()
            .iter()
            .map(|(genesis, prodrome)| {
                (
                    genesis.clone(),
                    prodrome::fold::env(prodrome, now, &roster()),
                )
            })
            .collect::<BTreeMap<_, _>>()
    };
    prop_assert_eq!(env(side), env(alone));
    Ok(())
}

proptest! {
    #![proptest_config(crate::common::cases::cases(64))]

    /// Law 110 — A READER OF ONE SIDE READS AS BEFORE. Two writers append a
    /// todo log to two replicas of a store of todos, and to two replicas of
    /// `Both<todo, Mark>` with marks between its events, and sync halfway
    /// and at the end. Each append of a todo gives the same object in both
    /// stores. At each replica, the todo side's nodes give `view::entries`
    /// the entries of the store of todos, at the types of the todo schema,
    /// and `fold::env` (what `Bind` gives FPL) the same environment of each
    /// prodrome, at every instant of the log.
    #[test]
    fn a_reader_of_todos_reads_the_todo_side_of_a_composed_store(
        (log, draws) in a_kept_log(),
    ) {
        let todos = two_replicas::<TodoEvent<Todo>>(&TodoVocabulary::default());
        let composed = two_replicas::<Kept>(&kept());
        let sync_all = || -> Result<(), TestCaseError> {
            for from in 0..2 {
                sync(&todos[from], &todos[1 - from], Sender::Stranger).map_err(fails)?;
                sync(&composed[from], &composed[1 - from], Sender::Stranger).map_err(fails)?;
            }
            Ok(())
        };
        for (index, (event, (writer, mark))) in log.iter().zip(&draws).enumerate() {
            let ours = composed[*writer].append(Both::of(Side::Left(event.clone())));
            let theirs = todos[*writer].append(event.clone());
            prop_assert_eq!(ours.ok(), theirs.ok());
            if *mark {
                let mark = marked(event.todo().as_ref(), event.at(), "ada", "seen");
                composed[*writer].append(Both::of(Side::Right(mark))).map_err(fails)?;
            }
            if index == log.len() / 2 {
                sync_all()?;
            }
        }
        sync_all()?;
        for writer in 0..2 {
            let side = Node::left(nodes(&composed[writer]));
            let alone = nodes(&todos[writer]);
            for at in log.iter().map(Schema::at).chain([common::far()]) {
                reads_todos_alike(&side, &alone, at)?;
            }
        }
    }
}

/// How a directory of todos was written: by changes over a genesis, or as
/// the legacy chain that every store before changes is.
#[derive(Debug, Clone, Copy)]
enum Layout {
    Changes,
    Legacy,
}

/// Law 110: a directory of a store of todos with no husk, opened at
/// `Both<todo, Mark>`, reads every object with its own bytes, verifies as
/// before, and its todo side lists the entries of the store of todos, for a
/// store of changes and for a legacy store. A mark written to it is a new
/// object.
#[test]
fn a_store_of_todos_opened_at_a_composed_schema_reads_as_before() {
    for layout in [Layout::Changes, Layout::Legacy] {
        opened_at_a_composed_schema(layout);
    }
}

fn opened_at_a_composed_schema(layout: Layout) {
    let scratch = Scratch::new("both");
    let todos: EventStore<TodoEvent<Todo>, Untrusted> = scratch.store("todos");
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
    let events = drafts
        .iter()
        .enumerate()
        .map(|(n, draft)| draft.at(moment(i64::try_from(n).expect("small") * 60)));
    match layout {
        Layout::Changes => {
            todos.init("both").expect("begins");
            for event in events {
                todos.append(event).expect("appends");
            }
        }
        Layout::Legacy => {
            for event in events {
                common::seal(&todos, event);
            }
        }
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

    let side: Vec<Node<TodoEvent<Todo>>> =
        Node::left(composed.dag().expect("reads").nodes().expect("a history"));
    let alone = todos.dag().expect("reads").nodes().expect("a history");
    reads_todos_alike(&side, &alone, common::far()).expect("reads alike");

    let mark = Both::of(Side::Right(marked("alpha", moment(120), "ada", "red")));
    let mark = match layout {
        Layout::Changes => composed.append(mark).expect("appends"),
        Layout::Legacy => common::seal(&composed, mark),
    };
    assert!(!before.contains_key(&mark));
    assert_eq!(composed.verify(), vec![]);
}
