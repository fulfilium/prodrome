//! A checked reference, `Reference(to=…)`, and `verify`'s report of every
//! reference that a store does not meet (SPEC §3, §6, law 107), law-tested
//! over scripts of writes and receipts by two replicas.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::{Finding, Unmet};
use prodrome::declared::{Declaration, Declared, Law};
use prodrome::event::{canonical_envelope, parse_event, seal_hash, Envelope, Hash};
use prodrome::fpl::print_term;
use prodrome::genesis::mk_genesis;
use prodrome::policy::Everything;
use prodrome::store::{sync, MemoryStore, Replica, Sender};
use prodrome::term::Term;
use proptest::prelude::*;

use crate::common::calls::a_written_term;

/// Probes that are measured, and notes that cite measurements: `sources`
/// must name `Measured` events, and `seen` may name any object, also of
/// another store. The term `claim` of a citation is drawn (law 125): its
/// references name todos that no store of the script holds, and neither an
/// append nor `verify` reads it.
const CITATIONS: &str = "Schema(key='probe', events=(\
Event(name='Cited', fields=(Field(name='probe', type=Text()), Field(name='at', type=Instant()), \
Field(name='actor', type=Text()), Field(name='sources', type=List(item=Reference(to='Measured'))), \
Field(name='seen', type=Reference()), Field(name='claim', type=Term()))), \
Event(name='Measured', fields=(Field(name='probe', type=Text()), Field(name='at', type=Instant()), \
Field(name='actor', type=Text()), Field(name='level', type=Integer())))), registers=())";

fn citations() -> Declaration {
    Declaration::admit(CITATIONS).expect("the schema of citations is lawful")
}

/// A claim that refers to a todo of another store.
fn claim() -> Term {
    prodrome::fpl::parse_term("RefIn(store='elsewhere', entity='ring-625')").expect("a term")
}

/// The time of the step `step`.
fn at(step: usize) -> String {
    format!("datetime(2026, 10, 1, {}, {}, 0)", step / 60, step % 60)
}

fn measured(schema: &Declaration, actor: &str, step: usize, level: u8) -> Declared {
    parse_event::<Declared>(
        schema,
        &format!(
            "Measured(probe='p{}', at={}, actor='{actor}', level={level})",
            level % 3,
            at(step)
        ),
    )
    .expect("a measurement parses")
}

fn cited(
    schema: &Declaration,
    actor: &str,
    step: usize,
    (source, seen): (&Hash, &Hash),
    claim: &Term,
) -> Declared {
    parse_event::<Declared>(
        schema,
        &format!(
            "Cited(probe='p0', at={}, actor='{actor}', sources=('{source}',), seen='{seen}', \
             claim={})",
            at(step),
            print_term(claim)
        ),
    )
    .expect("a citation parses")
}

/// The genesis of both replicas.
fn genesis() -> Envelope<Declared> {
    Envelope::Genesis(mk_genesis("citations", &"cd".repeat(16)).expect("a genesis"))
}

/// Two replicas in memory that hold one genesis.
fn begun(schema: &Declaration) -> [MemoryStore<Declared>; 2] {
    let genesis = genesis();
    let print = canonical_envelope(&genesis).into_bytes();
    let replicas = [
        MemoryStore::at(schema.clone()),
        MemoryStore::at(schema.clone()),
    ];
    for replica in &replicas {
        replica
            .receive(
                [seal_hash(&genesis)].into(),
                &|_| Some(print.clone()),
                Sender::Stranger,
            )
            .expect("begins");
    }
    replicas
}

/// A name that no object has.
fn nowhere() -> Hash {
    Hash::new("0".repeat(63) + "1").expect("a name")
}

/// Notes whose fields may name any object, also of another store.
const NOTES: &str = "Schema(key='note', events=(\
Event(name='Noted', fields=(Field(name='note', type=Text()), Field(name='at', type=Instant()), \
Field(name='actor', type=Text()), Field(name='seen', type=Reference()), \
Field(name='all', type=List(item=Reference())))),), registers=())";

/// What a name is, as the script knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Genesis,
    Measured,
    Cited,
    /// A name that no object of the script has.
    Nowhere,
}

/// The `Unmet` findings of `verify` at `replica`.
fn unmet(replica: &MemoryStore<Declared>) -> BTreeSet<(Hash, String, Hash, Unmet)> {
    replica
        .held()
        .expect("holds")
        .dag
        .verify(&Everything)
        .into_iter()
        .filter_map(|finding| {
            if let Finding::Unmet {
                object,
                field,
                named,
                why,
            } = finding
            {
                Some((object, field, named, why))
            } else {
                None
            }
        })
        .collect()
}

/// A step of a script: the replica `.0` writes a measurement, or a
/// citation whose source and seen object are the names that two numbers
/// pick, with a drawn term as its claim, or receives what the other replica
/// holds.
#[derive(Debug, Clone)]
enum Step {
    Measure(usize, u8),
    Cite(usize, usize, usize, Term),
    Receive(usize),
}

fn a_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        2 => (0usize..2, any::<u8>()).prop_map(|(at, level)| Step::Measure(at, level)),
        3 => (0usize..2, any::<usize>(), any::<usize>(), a_written_term())
            .prop_map(|(at, source, seen, claim)| Step::Cite(at, source, seen, claim)),
        1 => (0usize..2).prop_map(Step::Receive),
    ]
}

/// What `verify` at `replica` must report: for each citation it holds, each
/// source that it does not hold, and each source that it holds as no
/// `Measured`. A `seen` is never reported, whatever it names.
fn expected(
    replica: &MemoryStore<Declared>,
    kinds: &BTreeMap<Hash, Kind>,
    citations: &BTreeMap<Hash, (Hash, Hash)>,
) -> BTreeSet<(Hash, String, Hash, Unmet)> {
    let held = replica.held().expect("holds").dag;
    let mut out = BTreeSet::new();
    for (citation, (source, _seen)) in citations {
        if held.get(citation).is_none() {
            continue;
        }
        let why = if held.get(source).is_none() {
            Unmet::Unheld
        } else if kinds[source] != Kind::Measured {
            Unmet::Mistyped {
                to: "Measured".to_owned(),
            }
        } else {
            continue;
        };
        out.insert((citation.clone(), "sources".to_owned(), source.clone(), why));
    }
    out
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 107: over every script of writes and receipts by two replicas,
    /// an append refuses a citation whose source the replica holds as no
    /// `Measured` event, and takes every other citation, also one whose
    /// source it does not hold. `verify` at each replica reports exactly
    /// each source that it does not hold, and each source that it holds as
    /// no `Measured` (a receipt takes such a citation, written where the
    /// source was not held). It reports no `seen`, a `Reference()`, whether
    /// it names a held object, an object that is not held, or one of any
    /// kind. Once the replicas have synced, they report no source that one
    /// of them wrote.
    #[test]
    fn verify_reports_each_reference_that_a_store_does_not_meet(
        script in prop::collection::vec(a_step(), 0..20),
    ) {
        let schema = citations();
        let replicas = begun(&schema);
        let nowhere = nowhere();
        let mut kinds: BTreeMap<Hash, Kind> = BTreeMap::new();
        kinds.insert(seal_hash(&genesis()), Kind::Genesis);
        kinds.insert(nowhere.clone(), Kind::Nowhere);
        let mut names: Vec<Hash> = kinds.keys().cloned().collect();
        let mut citations: BTreeMap<Hash, (Hash, Hash)> = BTreeMap::new();
        for (step, act) in script.into_iter().enumerate() {
            let actor = |at: usize| ["ada", "bo"][at];
            match act {
                Step::Measure(at, level) => {
                    let name = replicas[at]
                        .append(measured(&schema, actor(at), step, level))
                        .expect("a measurement names nothing");
                    if kinds.insert(name.clone(), Kind::Measured).is_none() {
                        names.push(name);
                    }
                }
                Step::Cite(at, source, seen, claim) => {
                    let (source, seen) = (
                        names[source % names.len()].clone(),
                        names[seen % names.len()].clone(),
                    );
                    let held = replicas[at].held().expect("holds").dag;
                    let refused = held.get(&source).is_some() && kinds[&source] != Kind::Measured;
                    let written = replicas[at]
                        .append(cited(&schema, actor(at), step, (&source, &seen), &claim));
                    prop_assert_eq!(written.is_err(), refused, "{:?}", written);
                    if let Ok(name) = written {
                        if kinds.insert(name.clone(), Kind::Cited).is_none() {
                            names.push(name.clone());
                        }
                        citations.insert(name, (source, seen));
                    }
                }
                Step::Receive(at) => {
                    sync(&replicas[1 - at], &replicas[at], Sender::Stranger).expect("syncs");
                }
            }
            for replica in &replicas {
                prop_assert_eq!(unmet(replica), expected(replica, &kinds, &citations));
            }
        }
        sync(&replicas[0], &replicas[1], Sender::Stranger).expect("syncs");
        sync(&replicas[1], &replicas[0], Sender::Stranger).expect("syncs");
        for replica in &replicas {
            let found = unmet(replica);
            prop_assert_eq!(&found, &expected(replica, &kinds, &citations));
            prop_assert!(
                found.iter().all(|(_, _, named, why)| *why != Unmet::Unheld || *named == nowhere),
                "{:?}",
                found
            );
        }
    }
}

/// A citation by hand. `Reference()` keeps its text and its name, and a
/// `Reference(to=…)` that names no event of the schema is refused. A store
/// takes a citation of a measurement that it does not hold, and `verify`
/// reports it until the measurement arrives; the store refuses a citation
/// of an object that it holds and that is no measurement. The `seen` of the
/// citation names an object that no store holds, and the store verifies
/// clean once the measurement has arrived.
#[test]
fn a_citation_names_a_measurement() {
    let schema = citations();
    assert_eq!(schema.text(), CITATIONS);
    let refusal =
        Declaration::admit(&CITATIONS.replace("to='Measured'", "to='Missing'")).unwrap_err();
    assert_eq!(refusal.law, Law::Typed);
    assert!(refusal.detail.contains("Cited, Measured"), "{refusal}");

    let [here, there] = begun(&schema);
    let genesis = seal_hash(&genesis());
    // A measurement that only `there` holds.
    let elsewhere = there
        .append(measured(&schema, "bo", 1, 7))
        .expect("written");
    let citation = here
        .append(cited(&schema, "ada", 2, (&elsewhere, &nowhere()), &claim()))
        .expect("a name that the store does not hold is taken");
    let found = here.held().expect("holds").dag.verify(&Everything);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(matches!(
        &found[0],
        Finding::Unmet { object, field, why: Unmet::Unheld, .. }
            if *object == citation && field == "sources"
    ));
    assert!(
        found[0].to_string().contains("does not hold"),
        "{}",
        found[0]
    );

    // The genesis is held, and it is no measurement.
    let refused = here
        .append(cited(&schema, "ada", 3, (&genesis, &genesis), &claim()))
        .unwrap_err();
    assert!(
        refused
            .to_string()
            .contains("write the name of a Measured event"),
        "{refused}"
    );

    sync(&there, &here, Sender::Stranger).expect("syncs");
    assert_eq!(here.held().expect("holds").dag.verify(&Everything), vec![]);
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 107: a store whose schema declares only `Reference()` fields
    /// reports no `Unmet`, and `verify` finds nothing, whatever its fields
    /// name: the genesis, a held note, a note that only the other replica
    /// holds, or a name that no object has; over every script of writes
    /// and receipts by two replicas.
    #[test]
    fn a_plain_reference_is_never_a_finding(
        script in prop::collection::vec(
            prop::option::weighted(0.8, (0usize..2, any::<usize>(), any::<usize>())),
            0..16,
        ),
    ) {
        let schema = Declaration::admit(NOTES).expect("the schema of notes is lawful");
        let replicas = begun(&schema);
        let mut names = vec![seal_hash(&genesis()), nowhere()];
        for (step, act) in script.into_iter().enumerate() {
            match act {
                Some((at, seen, all)) => {
                    let (seen, all) = (&names[seen % names.len()], &names[all % names.len()]);
                    let event = parse_event::<Declared>(
                        &schema,
                        &format!(
                            "Noted(note='n{}', at={}, actor='ada', seen='{seen}', all=('{all}', '{}'))",
                            step % 3,
                            self::at(step),
                            nowhere()
                        ),
                    )
                    .expect("a note parses");
                    let name = replicas[at].append(event).expect("a plain reference is taken");
                    names.push(name);
                }
                None => {
                    sync(&replicas[0], &replicas[1], Sender::Stranger).expect("syncs");
                }
            }
            for replica in &replicas {
                let found = replica.held().expect("holds").dag.verify(&Everything);
                prop_assert!(found.is_empty(), "{:?}", found);
            }
        }
    }
}
