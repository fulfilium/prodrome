//! SPEC §7.2, "A snapshot", and law 104 over `conformance/snapshot.py`: the
//! snapshot of a todo of one store, its print and its readings, and the row
//! of another store that it prices, after later writes, with the first
//! store absent. Written by hand from the worked case of
//! `docs/design-kernel-definitions.md`, section 6, and frozen like every
//! other vector.

use prodrome::composed::{self, Composed};
use prodrome::event::{canonical, mk_spec_revised, parse_event, seal_hash, Envelope, Hash};
use prodrome::fold;
use prodrome::fpl::{self, instant_of, Closed, Env, Links, Node, Prodrome};
use prodrome::genesis::mk_genesis;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::registers;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::sides::Sided;
use prodrome::store::{MemoryStore, Replica, Sender};
use prodrome::view;

use crate::common;
use crate::common::vectors::{each, field, integer, moment_at, text_at, vectors};

type Kept = Composed<Todo>;

/// A store of `label`, which holds its genesis: the genesis's name, and the
/// store.
fn store(label: &str) -> (Hash, MemoryStore<Kept>) {
    let genesis: Envelope<Kept> =
        Envelope::Genesis(mk_genesis(label, &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let print = prodrome::event::canonical_envelope(&genesis).into_bytes();
    let memory = MemoryStore::at(composed::vocabulary().expect("the schemas compose"));
    memory
        .receive(
            [name.clone()].into(),
            &|held| (*held == name).then(|| print.clone()),
            Sender::Stranger,
        )
        .expect("receives its genesis");
    (name, memory)
}

fn sides(
    store: &MemoryStore<Kept>,
) -> (
    Vec<registers::Node<prodrome::event::TodoEvent<Todo>>>,
    fpl::Library,
) {
    Kept::sides(store.held().expect("reads").dag.nodes().expect("a history"))
}

#[test]
fn every_snapshot_reads_its_value_and_does_not_follow() {
    let data = vectors("snapshot.py");
    let vocabulary = composed::vocabulary::<Todo>().expect("the schemas compose");
    let policy = Untrusted::none();
    let cases = each(&data, "cases");
    assert_eq!(cases.len(), 1, "the vector file lost cases");
    let mut read = 0usize;
    for case in cases {
        let why = text_at(case, "why");
        let (claims, one) = store("claims");
        let (_, items) = store("items");
        let stores = [&one, &items];
        let append = |wrote: &prodrome::literal::Value| {
            let print = text_at(wrote, "event");
            let event = parse_event::<Kept>(&vocabulary, print)
                .unwrap_or_else(|e| panic!("{why}: {print}: {e}"));
            assert_eq!(canonical(&event), print, "{why}: print ∘ parse");
            let writer = usize::try_from(integer(field(wrote, "writer"))).expect("a writer");
            stores[writer]
                .append(event)
                .unwrap_or_else(|e| panic!("{why}: {print}: {e}"));
        };
        each(case, "events").iter().for_each(append);

        // The snapshot, read at `at` through both stores.
        let at = moment_at(case, "at");
        let (theirs, their_bodies) = sides(&one);
        let others = fold::stores(
            &registers::fold(&theirs),
            &their_bodies,
            instant_of(at),
            &policy,
        )
        .expect("functions");
        let (mine, bodies) = sides(&items);
        let set = view::stores_with(&mine, &bodies, at, &policy, &others).expect("functions");
        let source = Node::new(Prodrome::Genesis(claims), text_at(case, "source"));
        let taken =
            fpl::snapshot(&mut Links::new(&set), &source).unwrap_or_else(|why| panic!("{why:?}"));
        assert!(taken.lacks().is_empty(), "{why}: every store is read");
        let term = taken.into_term();
        assert_eq!(fpl::print_term(&term), text_at(case, "term"), "{why}");
        let closed = Closed::of(&term).expect("no reference and no call");
        assert_eq!(
            closed.cata(|layer: prodrome::term::KernelF<usize>| 1 + layer
                .children()
                .into_iter()
                .sum::<usize>()),
            32,
            "{why}: the expansion of claim(0.7, 0.4) has 32 nodes"
        );
        for sample in each(case, "samples") {
            let now = instant_of(moment_at(sample, "now"));
            common::reading(
                why,
                fpl::fulfillment(&closed, now, &Env::new()),
                field(sample, "value"),
            )
            .unwrap_or_else(|e| panic!("{why}: {e}"));
        }

        // Written in `items`, then the later writes.
        items
            .append(Both::of(Side::Left(
                mk_spec_revised(text_at(case, "written"), at, "ada", term, "").expect("an event"),
            )))
            .expect("appends");
        each(case, "later").iter().for_each(append);
        let (mine, bodies) = sides(&items);
        for priced in each(case, "reads") {
            let at = moment_at(priced, "at");
            let rows = view::entries(&mine, &bodies, at, &policy).expect("folds");
            let key = text_at(priced, "todo");
            let row = rows
                .iter()
                .find(|row| row.key.as_str() == key)
                .unwrap_or_else(|| panic!("{why}: no row {key}"));
            let value = row.value().unwrap_or_else(|_| panic!("{why}: {key} links"));
            common::reading(key, value, field(priced, "value"))
                .unwrap_or_else(|e| panic!("{why}: {e}"));
            read += 1;
        }
    }
    assert_eq!(read, 3);
}
