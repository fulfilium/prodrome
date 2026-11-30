//! SPEC §4 and §7.5 over `conformance/define.py`: stores of todos with
//! definitions, written by appends of one or two writers, and the rows that
//! they read (laws 2 and 118), and a print that is no `Defined` because its
//! name reads as a hash. Written by hand from the laws, and frozen like
//! every other vector.

use std::collections::BTreeMap;

use prodrome::composed::{self, Composed};
use prodrome::definitions::Definitions;
use prodrome::event::{canonical, canonical_envelope, parse_event, seal_hash, Actor, Envelope};
use prodrome::fold::sole::Only;
use prodrome::fold::{read, Product};
use prodrome::genesis::mk_genesis;
use prodrome::policy::{Everything, Untrusted};
use prodrome::reference::Todo;
use prodrome::registers::{fold, Node};
use prodrome::sides::Sided;
use prodrome::store::{sync, MemoryStore, Replica, Sender};
use prodrome::view;

use crate::common;
use crate::common::vectors::{
    each, field, integer, items, maybe_text, moment_at, strings, text, text_at, vectors,
};

type Kept = Composed<Todo>;

/// Two replicas of one store with definitions, which hold one genesis.
fn replicas() -> [MemoryStore<Kept>; 2] {
    let genesis: Envelope<Kept> =
        Envelope::Genesis(mk_genesis("define", &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let print = canonical_envelope(&genesis).into_bytes();
    let one = || {
        let memory = MemoryStore::at(composed::vocabulary().expect("the schemas compose"));
        memory
            .receive(
                [name.clone()].into(),
                &|held| (*held == name).then(|| print.clone()),
                Sender::Stranger,
            )
            .expect("receives its genesis");
        memory
    };
    [one(), one()]
}

/// The hash of the body of each write that `stamps` names, in order.
fn hashes(stamps: Vec<&prodrome::registers::Stamp<Definitions>>) -> Vec<String> {
    let mut hashes: Vec<String> = stamps
        .iter()
        .map(|stamp| stamp.event.body().body().hash().as_str().to_owned())
        .collect();
    hashes.sort();
    hashes
}

#[test]
fn every_store_with_definitions_reads_its_rows_and_its_names() {
    let data = vectors("define.py");
    let policy = Untrusted::of(
        strings(&data, "untrusted")
            .into_iter()
            .map(|name| Actor::new(name).expect("an actor")),
    );
    let vocabulary = composed::vocabulary::<Todo>().expect("the schemas compose");
    let cases = each(&data, "cases");
    assert_eq!(cases.len(), 6, "the vector file lost cases");
    let (mut rows, mut names) = (0usize, 0usize);
    for case in cases {
        let why = text_at(case, "why");
        let replicas = replicas();
        for wrote in each(case, "events") {
            let print = text_at(wrote, "event");
            let event = parse_event::<Kept>(&vocabulary, print)
                .unwrap_or_else(|e| panic!("{why}: {print}: {e}"));
            assert_eq!(canonical(&event), print, "{why}: print ∘ parse");
            let writer = usize::try_from(integer(field(wrote, "writer"))).expect("a writer");
            replicas[writer]
                .append(event)
                .unwrap_or_else(|e| panic!("{why}: {print}: {e}"));
        }
        for from in 0..2 {
            sync(&replicas[from], &replicas[1 - from], Sender::Stranger).expect("syncs");
        }
        let nodes = replicas[0]
            .held()
            .expect("reads")
            .dag
            .nodes()
            .expect("a history");
        let (todos, bodies) = Kept::sides(nodes.clone());
        for priced in each(case, "reads") {
            let at = moment_at(priced, "at");
            let entries = view::entries(&todos, &bodies, at, &policy).expect("folds");
            let key = text_at(priced, "todo");
            let row = entries
                .iter()
                .find(|row| row.key.as_str() == key)
                .unwrap_or_else(|| panic!("{why}: no row {key}"));
            match (row.value(), maybe_text(field(priced, "finding"))) {
                (Ok(value), None) => {
                    common::reading(key, value, field(priced, "value"))
                        .unwrap_or_else(|e| panic!("{why}: {e}"));
                }
                (Err(unlinked), Some(finding)) => {
                    assert!(unlinked.nodes.nodes.is_empty(), "{why}: {key}");
                    let calls: Vec<String> = unlinked
                        .nodes
                        .calls
                        .iter()
                        .map(ToString::to_string)
                        .collect();
                    assert_eq!(calls, [finding], "{why}: {key}");
                }
                (value, finding) => panic!("{why}: {key} reads {value:?}, not {finding:?}"),
            }
            rows += 1;
        }
        let folded = fold(&Node::right(nodes));
        let streams: BTreeMap<String, _> = folded
            .prodromes()
            .values()
            .flat_map(|prodrome| prodrome.iter())
            .map(|(name, stream)| (name.as_str().to_owned(), stream))
            .collect();
        let named = each(case, "names");
        assert_eq!(streams.len(), named.len(), "{why}: every name");
        for name in named {
            let stream = streams[text_at(name, "name")];
            let listed = |key: &str| -> Vec<String> {
                items(field(name, key))
                    .iter()
                    .map(|hash| text(hash).to_owned())
                    .collect()
            };
            assert_eq!(
                hashes(read(stream, None, &policy).reading(Only)),
                listed("confirmed"),
                "{why}: {}",
                text_at(name, "name")
            );
            assert_eq!(
                hashes(read(stream, None, &Everything).reading(Only)),
                listed("claimed"),
                "{why}: {}",
                text_at(name, "name")
            );
            names += 1;
        }
    }
    assert_eq!((rows, names), (12, 11));
    let unread = each(&data, "unread");
    assert_eq!(unread.len(), 1, "the vector file lost a print");
    for print in unread {
        let why = text_at(print, "why");
        let refusal = parse_event::<Kept>(&vocabulary, text_at(print, "event"))
            .expect_err(why)
            .to_string();
        assert!(
            refusal.contains("must not read as a hash"),
            "{why}: {refusal}"
        );
    }
}
