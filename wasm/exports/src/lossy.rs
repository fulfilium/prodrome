//! A REPLICA'S WRITE NEVER PRINTS AN ADMITTED OBJECT AGAIN (SPEC law 209).
//! A replica admits each object by the hash of the bytes that it was sent.
//! Its first write receives its history into a store from those same bytes.
//!
//! The tests read a store at a schema whose reader is lossy: the reader
//! reads the field `mood` of each note and keeps none of it, so its printer
//! prints `mood='plain'` for every note. A note that another program wrote
//! with another mood does not print again to its name at this schema. The
//! replica admits it all the same, because its bytes hash to its name, and
//! a write over it must not depend on a print of it.

use std::convert::Infallible;

use prodrome::dag::Dag;
use prodrome::event::{canonical, canonical_envelope, seal_hash, Actor, Envelope, Hash};
use prodrome::exchange::Peer;
use prodrome::fold::sole::{One, Only, Whole};
use prodrome::genesis::mk_genesis;
use prodrome::literal::codec::{Constructor, Fields, Literal};
use prodrome::literal::{Datetime, ProdromeError, Value};
use prodrome::schema::headed::{Body, Event};
use prodrome::store::{MemoryStore, Replica as _, Sender};
use proptest::prelude::*;
use serde_json::{json, Value as Json};

use crate::{cases, Opening, Replica};

/// `Noted(note, at, actor, mood)`, the one constructor of both schemas.
const NOTED: Constructor = ("Noted", &["note", "at", "actor", "mood"]);

/// The body that the writer of the store reads and prints: the mood.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Mood(String);

/// The body that the lossy reader reads: it reads the mood and keeps
/// nothing of it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Plain;

/// The schema that writes the store.
type Kept = Event<Mood>;

/// The schema that the replica reads the store at.
type Lossy = Event<Plain>;

impl Body for Mood {
    type Key = String;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<Kept>>;
    type Refusal = Infallible;

    const NAME: &'static str = "Mood";

    const EVENTS: &'static [Constructor] = &[NOTED];

    fn writes(&self) -> impl Iterator<Item = Only> {
        std::iter::once(Only)
    }

    fn fields(&self) -> (Constructor, Vec<Value>) {
        (NOTED, vec![self.0.to_value()])
    }

    fn parse(fields: &mut Fields) -> Result<Kept, ProdromeError> {
        Ok(Event::of(
            fields.get("note")?,
            fields.get("at")?,
            fields.get("actor")?,
            Mood(fields.get("mood")?),
        ))
    }
}

impl Body for Plain {
    type Key = String;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<Lossy>>;
    type Refusal = Infallible;

    const NAME: &'static str = "Plain";

    const EVENTS: &'static [Constructor] = &[NOTED];

    fn writes(&self) -> impl Iterator<Item = Only> {
        std::iter::once(Only)
    }

    fn fields(&self) -> (Constructor, Vec<Value>) {
        (NOTED, vec!["plain".to_owned().to_value()])
    }

    /// Reads the mood, so that a note without one does not parse, and
    /// keeps none of it.
    fn parse(fields: &mut Fields) -> Result<Lossy, ProdromeError> {
        let _mood: String = fields.get("mood")?;
        Ok(Event::of(
            fields.get("note")?,
            fields.get("at")?,
            fields.get("actor")?,
            Plain,
        ))
    }
}

/// The instant `minute` minutes after nine on a fixed day.
fn at(minute: u32) -> Datetime {
    Datetime::new(2026, 10, 1, 9, minute, 0, 0).expect("an instant")
}

fn ada() -> Actor {
    Actor::new("ada").expect("an actor")
}

/// A store at the writer's schema that holds one genesis, and the
/// genesis's name.
fn a_kept_store() -> (MemoryStore<Kept>, Hash) {
    let genesis: Envelope<Kept> =
        Envelope::Genesis(mk_genesis("notes", &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let print = canonical_envelope(&genesis).into_bytes();
    let store = MemoryStore::<Kept>::default();
    store
        .receive([name].into(), &|_| Some(print.clone()), Sender::Stranger)
        .expect("begins");
    (store, name)
}

/// Every print that `store` keeps, as a page sends a stranger's.
fn sent(store: &MemoryStore<Kept>) -> Opening {
    let held = store.held().expect("reads").dag;
    let texts: Vec<Json> = held
        .held()
        .map(|(name, _)| {
            let print = store.kept(name).expect("a store keeps each print");
            json!(String::from_utf8(print).expect("text"))
        })
        .collect();
    Opening::stranger(&Json::Array(texts).to_string()).expect("the shape")
}

fn answer(text: Result<String, String>) -> Json {
    serde_json::from_str(&text.unwrap_or_else(|refusal| panic!("refused: {refusal}")))
        .expect("JSON")
}

/// A replica admits a note whose mood its schema reads as `plain`. An
/// append over it writes a change whose parent is the admitted name, and a
/// signature of the admitted object writes over it too.
#[test]
fn a_write_rests_on_the_name_that_the_replica_admitted() {
    let (store, genesis) = a_kept_store();
    let glad = store
        .append(Event::of(
            "n1".to_owned(),
            at(0),
            ada(),
            Mood("glad".to_owned()),
        ))
        .expect("appends");
    let mut replica = Replica::<Lossy>::at(Default::default(), sent(&store));
    let read = replica.read().expect("reads");
    let admitted = read.dag.get(&glad).expect("the note is admitted");
    assert_ne!(
        seal_hash(admitted),
        glad,
        "the lossy reader prints the note to another name"
    );

    let written = answer(crate::append(
        &mut replica,
        &canonical(&Event::of("n1".to_owned(), at(1), ada(), Plain)),
        Some(genesis.to_hex()),
    ));
    let name = Hash::new(written["hash"].as_str().expect("a name").to_owned()).expect("a name");
    let read = replica.read().expect("reads");
    let Some(Envelope::Change(change)) = read.dag.get(&name) else {
        panic!("the replica holds its write, a change");
    };
    assert_eq!(change.deps, vec![glad]);

    let signed = answer(crate::sign(&mut replica, &"1".repeat(64), &glad.to_hex()));
    assert_eq!(signed["objects"].as_array().map(Vec::len), Some(1));
}

/// Law 272: a holder whose schema's reader is lossy takes a stranger's
/// text, and sends the same bytes to a third holder. The DAG has no print
/// of the object, so the letter takes the print that the holder keeps.
#[test]
fn an_exchange_sends_the_text_that_a_lossy_reader_took() {
    let (store, _) = a_kept_store();
    let note = Event::of("n1".to_owned(), at(0), ada(), Mood("glad".to_owned()));
    let glad = store.append(note).expect("appends");
    let held = store.held().expect("reads").dag;
    let texts = held.held().filter_map(|(name, _)| store.kept(name));
    let dag = Dag::<Lossy>::from_texts(&Default::default(), texts);
    assert!(dag.holds(&glad));
    assert_eq!(dag.print(&glad), None);
    let letter = Peer::new([])
        .tell(&dag, |name| store.kept(name), usize::MAX)
        .expect("each object has its print")
        .expect("no report was heard");
    let sent = Dag::<Kept>::from_texts(&Default::default(), letter.prints);
    assert_eq!(sent.objects(), held.objects());
}

/// The notes of a history: which note each one is about, and its mood.
fn a_history() -> impl Strategy<Value = Vec<(u8, String)>> {
    prop::collection::vec(
        (0..3u8, prop_oneof![Just("plain".to_owned()), "[a-z]{1,6}"]),
        0..12,
    )
}

proptest! {
    #![proptest_config(cases::cases(256))]

    /// Law 209: an append over admitted objects does not depend on whether
    /// each admitted object prints again to its name. A replica sent the
    /// prints of a store, read at a schema whose reader is lossy, appends
    /// the object that a store at that schema appends after it receives the
    /// same prints: the same name, and the print that the store keeps.
    #[test]
    fn a_replica_appends_over_the_prints_it_admitted(
        history in a_history(),
        last in 0..3u8,
    ) {
        let (kept, genesis) = a_kept_store();
        let mut minute = 0;
        for (note, mood) in history {
            kept.append(Event::of(format!("n{note}"), at(minute), ada(), Mood(mood)))
                .expect("appends");
            minute += 1;
        }
        let event = Event::of(format!("n{last}"), at(minute), ada(), Plain);

        let mut replica = Replica::<Lossy>::at(Default::default(), sent(&kept));
        let written = answer(crate::append(&mut replica, &canonical(&event), Some(genesis.to_hex())));

        let store = MemoryStore::<Lossy>::default();
        store
            .receive(kept.tips().expect("tips"), &|name| kept.kept(name), Sender::Stranger)
            .expect("receives the same prints");
        let store = store.in_genesis(genesis);
        let appended = store.append(event).expect("the store appends");
        let print = String::from_utf8(store.kept(&appended).expect("kept")).expect("text");
        prop_assert_eq!(&written["hash"], &json!(appended.to_hex()));
        prop_assert_eq!(&written["objects"], &json!([{ "hash": appended.to_hex(), "text": print }]));
    }
}
