//! A replica is a value: a clone holds the same set, and a write to one
//! holder changes nothing that another reads or answers.

use prodrome::event::{canonical, canonical_envelope, seal_hash, Envelope};
use prodrome::genesis::mk_genesis;
use proptest::prelude::*;
use serde_json::{json, Value};

use crate::husk::letter::{Letter, LetterVocabulary, Part};
use crate::husk::wrote;
use crate::{cases, Opening, Refusal, Replica};

/// One write: the genesis it names, of the two held, or none, and what it
/// writes.
type Write = (Option<usize>, Wrote);

#[derive(Debug, Clone, Copy)]
enum Wrote {
    /// An event of this minute.
    Event(u32),
    Snapshot,
}

fn geneses() -> [Envelope<Letter>; 2] {
    ["0", "1"].map(|digit| {
        Envelope::Genesis(mk_genesis("letters", &digit.repeat(32)).expect("a genesis"))
    })
}

/// A replica of the two geneses that has made `writes`.
fn alone(writes: &[Write]) -> Replica<Letter> {
    let objects: Vec<Value> = geneses()
        .iter()
        .map(|genesis| json!(canonical_envelope(genesis)))
        .collect();
    let objects = Value::Array(objects).to_string();
    let opening = Opening::stranger(&objects).expect("the shape");
    let mut replica = Replica::at(LetterVocabulary, opening);
    for one in writes {
        // The holder under test made a refused write too, so this replica
        // makes it, and drops the answer.
        let _answer = write(&mut replica, *one);
    }
    replica
}

/// What `replica` answers to one write.
fn write(replica: &mut Replica<Letter>, (genesis, what): Write) -> Result<String, Refusal> {
    let genesis = genesis.map(|at| seal_hash(&geneses()[at]).to_hex());
    match what {
        Wrote::Event(minute) => {
            let event = wrote(minute, Part::Clear(format!("m{minute}")));
            crate::append(replica, &canonical(&event), genesis)
        }
        Wrote::Snapshot => crate::snapshot(replica, genesis),
    }
}

fn readings(replica: &Replica<Letter>) -> (String, String) {
    (
        crate::verify(replica).expect("verifies"),
        crate::tips(replica).expect("reads"),
    )
}

proptest! {
    #![proptest_config(cases::cases(64))]

    /// Law 255: after any interleaving of clones and writes, each holder
    /// reads, and answers each write, as a replica made alone with that
    /// holder's writes. A write names one of two geneses or none, so the
    /// genesis that a holder's writes named is part of what it answers. The
    /// minutes are few, so that twins are written too.
    #[test]
    fn a_clone_is_the_replica_it_was_and_shares_no_write(
        steps in prop::collection::vec(
            (
                any::<prop::sample::Index>(),
                prop::option::of((
                    prop::option::of(0..2usize),
                    prop_oneof![
                        3 => (0..6u32).prop_map(Wrote::Event),
                        1 => Just(Wrote::Snapshot),
                    ],
                )),
            ),
            1..10,
        ),
    ) {
        let mut holders = vec![(alone(&[]), Vec::new())];
        for (pick, step) in steps {
            let at = pick.index(holders.len());
            match step {
                None => {
                    let (replica, writes) = &holders[at];
                    let held = (replica.clone(), writes.clone());
                    holders.push(held);
                }
                Some(one) => {
                    let (replica, writes) = &mut holders[at];
                    let expected = write(&mut alone(writes), one);
                    prop_assert_eq!(write(replica, one), expected);
                    writes.push(one);
                }
            }
            for (replica, writes) in &holders {
                prop_assert_eq!(readings(replica), readings(&alone(writes)));
            }
        }
    }
}

/// A page of two histories signs an object of either, and names no genesis
/// with it. A later write that names none is refused, because the page holds
/// two geneses, and a write that names one is taken.
#[test]
fn a_page_of_two_histories_signs_and_then_names_the_genesis_it_writes_into() {
    let mut replica = alone(&[]);
    let secret = "1".repeat(64);
    for genesis in geneses() {
        let name = seal_hash(&genesis).to_hex();
        crate::sign(&mut replica, &secret, &name).expect("signs");
    }
    let refused = write(&mut replica, (None, Wrote::Event(1))).expect_err("two geneses");
    assert!(
        format!("{refused:?}").contains("holds 2 geneses"),
        "{refused:?}"
    );
    write(&mut replica, (Some(1), Wrote::Event(1))).expect("the named genesis takes it");
}
