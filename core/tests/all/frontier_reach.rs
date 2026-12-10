//! Law 64 (SPEC §9): an answer reads a frontier's reach as positions in the
//! store's linear order, and that reading is the walk over names. Laws 155
//! and 156 read the same answer for a pull that names the replica's tips.
//!
//! The walk over names is the specification, and this file keeps it for
//! itself: the closure of a set of names (`Dag::closure`), and the members
//! of a set that no member names as a parent. A store of record answers one
//! puller over the generated two-writer histories. The puller takes pieces
//! in the store's order with `record`, or posts any names it likes with
//! `record_with`, which covers pieces in another linear extension and posts
//! between pieces. The store can grow between two pieces. Every answer and
//! every record is compared with the specification.

use crate::common;

use std::collections::BTreeSet;

use prodrome::dag::Dag;
use prodrome::event::{canonical_envelope, parents_of, seal_hash, Envelope, Hash, TodoEvent};
use prodrome::genesis::mk_genesis;
use prodrome::reference::Todo;
use prodrome::store::frontier::{Frontiers, Reached, Since, Token, KEPT};
use prodrome::store::Sender;
use prodrome::store::{MemoryStore, Replica};
use proptest::prelude::*;

use common::two_writers;

type Event = TodoEvent<Todo>;

const STORE: &str = "notes";

/// A store that begins from one genesis.
fn begun() -> MemoryStore<Event> {
    let genesis: Envelope<Event> =
        Envelope::Genesis(mk_genesis(STORE, &"0".repeat(32)).expect("32 hex digits are a nonce"));
    let (name, print) = (
        seal_hash(&genesis),
        canonical_envelope(&genesis).into_bytes(),
    );
    let store = MemoryStore::default();
    store
        .receive(
            [name].into(),
            &|asked| (*asked == name).then(|| print.clone()),
            Sender::Stranger,
        )
        .expect("a genesis is an object");
    store
}

fn dag(store: &MemoryStore<Event>) -> Dag<Event> {
    (*store.held().expect("memory reads").dag).clone()
}

/// The specification of the tips of `held`: the members that no member
/// names as a parent.
fn tips(dag: &Dag<Event>, held: &BTreeSet<Hash>) -> BTreeSet<Hash> {
    let named: BTreeSet<Hash> = held
        .iter()
        .filter_map(|name| dag.get(name))
        .flat_map(parents_of)
        .collect();
    held.difference(&named).cloned().collect()
}

/// The objects that `reached` reaches in `dag`: every object for
/// `Reached::Everything`, and none can be unknown for a pull that holds tips.
fn reached_names(dag: &Dag<Event>, reached: &Reached) -> Result<BTreeSet<Hash>, TestCaseError> {
    match reached {
        Reached::Everything => Ok(dag.objects().keys().cloned().collect()),
        Reached::Known(reach) => Ok(reach.iter().cloned().collect()),
        Reached::Unknown => Err(TestCaseError::fail(
            "the pull is not a token that is unknown",
        )),
    }
}

/// A store of the generated history, and `picks` as names of its objects,
/// each pick the place in the linear order that the pick says.
fn picked(
    (shared, mine, theirs): (Vec<Event>, Vec<Event>, Vec<Event>),
    picks: &[prop::sample::Index],
) -> (MemoryStore<Event>, BTreeSet<Hash>) {
    let store = begun();
    for event in shared.into_iter().chain(mine).chain(theirs) {
        // A write that the store refuses, for example a revision of a todo
        // it lacks, writes nothing, and the law holds over what it holds.
        let _refused = store.append(event);
    }
    let dag = dag(&store);
    let order = dag.linearise().expect("a store is closed under parents");
    let names = picks.iter().map(|pick| *pick.get(order)).collect();
    (store, names)
}

/// One step of a pull: an answer and its record, or a growth of the store.
#[derive(Debug, Clone)]
enum Step {
    Answer(Record),
    /// The store appends the next event of the other writer.
    Grow,
}

/// How the puller records an answer.
#[derive(Debug, Clone)]
enum Record {
    /// The next `size` objects that the answer lacks, with `record`.
    Piece { size: usize },
    /// The lacking objects at the drawn places, and a name the store does
    /// not hold, with `record_with`.
    Post { picks: Vec<usize> },
}

fn a_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        prop_oneof![0usize..6, Just(usize::MAX)]
            .prop_map(|size| Step::Answer(Record::Piece { size })),
        prop::collection::vec(0usize..64, 0..6)
            .prop_map(|picks| Step::Answer(Record::Post { picks })),
        Just(Step::Grow),
    ]
}

proptest! {
    #![proptest_config(common::cases::cases(64))]

    /// Law 64: for any token whose tips the store holds, the answer's
    /// reach is the closure of those tips, it lacks the rest of the
    /// store's linear order, and each `record` and `record_with` records
    /// the tips and the count of what it reaches joined to what was sent,
    /// all as the walk over names says.
    #[test]
    fn a_reach_in_positions_is_the_reach_in_names(
        (shared, mine, theirs) in two_writers(),
        steps in prop::collection::vec(a_step(), 1..16),
    ) {
        let store = begun();
        for event in shared.into_iter().chain(mine) {
            store.append(event).expect("the history appends");
        }
        let mut theirs = theirs.into_iter();
        let frontiers = Frontiers::remembered(KEPT);
        let mut since = Since::Nothing;
        let mut named: BTreeSet<Hash> = BTreeSet::new();
        for step in steps {
            let record = match step {
                Step::Grow => {
                    if let Some(event) = theirs.next() {
                        store.append(event).expect("the history appends");
                    }
                    continue;
                }
                Step::Answer(record) => record,
            };
            let dag = dag(&store);
            let held: BTreeSet<Hash> = dag.closure(named.iter().cloned());
            let lacking = frontiers.answer(STORE, &since, &dag).expect("memory reads");
            let order = dag.linearise().expect("a store is closed under parents");
            let expected: Vec<&Hash> = order.iter().filter(|name| !held.contains(*name)).collect();
            let listed: Vec<&Hash> = lacking.lacking().iter().map(|(name, _)| *name).collect();
            prop_assert_eq!(&listed, &expected, "it lacks the rest of the order");
            match lacking.reached() {
                Reached::Known(reach) => {
                    prop_assert_eq!(reach.len(), held.len());
                    prop_assert!(held.iter().all(|name| reach.contains(name)));
                    prop_assert_eq!(&reach.iter().cloned().collect::<BTreeSet<Hash>>(), &held);
                    prop_assert!(order.iter().filter(|name| !held.contains(*name)).all(|name| !reach.contains(name)));
                }
                Reached::Everything => {
                    prop_assert_eq!(held.len(), dag.objects().len(), "everything is every object");
                }
                Reached::Unknown => {
                    return Err(TestCaseError::fail("a kept token whose tips are held is known"));
                }
            }
            let (now, recorded) = match record {
                Record::Piece { size } => {
                    let mut now = held.clone();
                    now.extend(expected.iter().take(size).map(|name| *(*name)));
                    (now, lacking.record(size).expect("memory keeps"))
                }
                Record::Post { picks } => {
                    let mut taken: Vec<Hash> = picks
                        .iter()
                        .filter_map(|&pick| expected.get(pick % expected.len().max(1)).map(|name| *(*name)))
                        .collect();
                    taken.push(Hash::new("f".repeat(64)).expect("64 hex digits are a name"));
                    let mut now = held.clone();
                    now.extend(dag.closure(taken.iter().filter(|name| dag.get(name).is_some()).cloned()));
                    (now, lacking.record_with(taken).expect("memory keeps"))
                }
            };
            named = tips(&dag, &now);
            prop_assert_eq!(&recorded.token, &Token::of(&named), "the record's tips");
            prop_assert_eq!(recorded.count, now.len(), "the record's count");
            since = Since::Frontier(recorded.token);
        }
    }
}

/// A name that no store holds.
fn foreign() -> Hash {
    Hash::new("f".repeat(64)).expect("64 hex digits are a name")
}

proptest! {
    #![proptest_config(common::cases::cases(64))]

    /// Law 155: for a known token, the answer to its tips is the answer to
    /// the token. The token is the one that a `record_with` of any names
    /// recorded, so its tips are the tips of a down-set. Both answers reach
    /// the same objects, and lack the same objects in the same order.
    #[test]
    fn law_155_the_answer_to_tips_is_the_answer_to_their_token(
        history in two_writers(),
        picks in prop::collection::vec(any::<prop::sample::Index>(), 0..8),
    ) {
        let (store, taken) = picked(history, &picks);
        let dag = dag(&store);
        let frontiers = Frontiers::remembered(KEPT);
        let recorded = frontiers
            .answer(STORE, &Since::Nothing, &dag)
            .expect("memory reads")
            .record_with(taken.clone())
            .expect("memory keeps");
        let named = tips(&dag, &dag.closure(taken));
        prop_assert_eq!(&recorded.token, &Token::of(&named));
        let by_token = frontiers
            .answer(STORE, &Since::Frontier(recorded.token), &dag)
            .expect("memory reads");
        let by_tips = frontiers
            .answer(STORE, &Since::Tips(named), &dag)
            .expect("memory reads");
        prop_assert_eq!(
            reached_names(&dag, &by_tips.reached())?,
            reached_names(&dag, &by_token.reached())?
        );
        let names = |lacking: &[(&Hash, &Envelope<Event>)]| -> Vec<Hash> {
            lacking.iter().map(|(name, _)| *(*name)).collect()
        };
        prop_assert_eq!(names(by_tips.lacking()), names(by_token.lacking()));
    }

    /// Law 156: for any names of the store's objects, and names that the
    /// store does not hold, the answer to the pull that names them as tips
    /// reaches the closure of the names that the store holds, and lacks the
    /// other objects in the store's linear order. A name that the store
    /// does not hold changes nothing.
    #[test]
    fn law_156_a_pull_by_tips_lacks_what_is_outside_their_closure(
        history in two_writers(),
        picks in prop::collection::vec(any::<prop::sample::Index>(), 0..8),
        strangers in 0..3usize,
    ) {
        let (store, held) = picked(history, &picks);
        let dag = dag(&store);
        let mut named = held.clone();
        named.extend((0..strangers).map(|_| foreign()));
        let frontiers = Frontiers::remembered(KEPT);
        let lacking = frontiers
            .answer(STORE, &Since::Tips(named), &dag)
            .expect("memory reads");
        let closure = dag.closure(held);
        prop_assert_eq!(reached_names(&dag, &lacking.reached())?, closure.clone());
        let order = dag.linearise().expect("a store is closed under parents");
        let outside: Vec<&Hash> = order.iter().filter(|name| !closure.contains(*name)).collect();
        let listed: Vec<&Hash> = lacking.lacking().iter().map(|(name, _)| *name).collect();
        prop_assert_eq!(listed, outside);
    }
}
