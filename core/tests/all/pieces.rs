//! Law 127 (SPEC §9): a pull in pieces is cut only between groups, and its
//! pieces follow the schedule.
//!
//! The tests generate a DAG of todo events, where each object rests on
//! none, one or two earlier objects. A store of record answers a pull from
//! nothing, or from the frontier of a piece that sent a drawn number of
//! objects. The tests cut the answer's lacking objects by a generated
//! grouping and a generated schedule, and check each clause of the law.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;

use prodrome::dag::Dag;
use prodrome::event::{
    canonical_envelope, mk_sealed, mk_woven, parents_of, seal_hash, Envelope, Hash,
};
use prodrome::schema::Schema;
use prodrome::store::frontier::{Frontiers, Reached, Since, KEPT};
use prodrome::store::pieces::{cut, CeilingBelowFirst, Schedule};
use proptest::prelude::*;
use proptest::sample::Index;

use common::{a_schedule, realise, Event};

pub const STORE: &str = "notes";

/// What the replica holds before the pull.
#[derive(Debug, Clone)]
pub enum From {
    /// Nothing.
    Nothing,
    /// The frontier of an earlier piece that sent a drawn number of the
    /// objects.
    Piece(Index),
}

pub fn a_start() -> impl Strategy<Value = From> {
    prop_oneof![Just(From::Nothing), any::<Index>().prop_map(From::Piece)]
}

/// How the tests give each object its group.
#[derive(Debug, Clone)]
enum Grouping {
    /// The entity of the object's event.
    Entity,
    /// The first hex digit of the object's name, modulo the number, so the
    /// groups come between each other's objects in the order.
    Names(u32),
    /// The place of the object in the lacking list, divided by the number,
    /// so each group is a run of objects next to each other.
    Runs(usize),
    /// Each object is its own group.
    Each,
    /// All the objects are one group.
    One,
}

fn a_grouping() -> impl Strategy<Value = Grouping> {
    prop_oneof![
        Just(Grouping::Entity),
        (1u32..6).prop_map(Grouping::Names),
        (1usize..8).prop_map(Grouping::Runs),
        Just(Grouping::Each),
        Just(Grouping::One),
    ]
}

/// A first size, a growth and a ceiling, as numbers that a schedule takes.
pub fn a_schedule_of_sizes() -> impl Strategy<Value = (usize, usize, usize)> {
    (1usize..3_000, 1usize..5, 1usize..20)
        .prop_map(|(first, growth, times)| (first, growth, first * times))
}

pub fn schedule(first: usize, growth: usize, ceiling: usize) -> Schedule {
    let size = |n: usize| NonZeroUsize::new(n).expect("the generator draws sizes from 1");
    Schedule::new(size(first), size(growth), size(ceiling))
        .expect("the generator draws a ceiling at least the first size")
}

/// The objects of a generated DAG: the events in order, each sealed over
/// none, one or two of the objects before it.
pub fn a_dag() -> impl Strategy<Value = Vec<(Hash, Envelope<Event>)>> {
    a_schedule(0..48)
        .prop_map(|drafts| realise(&drafts, 0))
        .prop_flat_map(|events| {
            let picks =
                prop::collection::vec(prop::collection::vec(any::<Index>(), 0..3), events.len());
            (Just(events), picks)
        })
        .prop_map(|(events, picks)| {
            let mut objects: Vec<(Hash, Envelope<Event>)> = Vec::new();
            for (event, picks) in events.into_iter().zip(picks) {
                let parents: BTreeSet<Hash> = picks
                    .iter()
                    .filter(|_| !objects.is_empty())
                    .map(|pick| objects[pick.index(objects.len())].0)
                    .collect();
                let mut parents: Vec<Hash> = parents.into_iter().collect();
                let object = match parents.len() {
                    0 => mk_sealed(None, event),
                    1 => mk_sealed(parents.pop(), event),
                    _ => mk_woven(parents, Some(event)).expect("distinct parents"),
                };
                objects.push((seal_hash(&object), object));
            }
            objects
        })
}

/// The pieces' sizes as the law states them, apart from the library's.
fn sizes(first: usize, growth: usize, ceiling: usize) -> impl Iterator<Item = usize> {
    std::iter::successors(Some(first), move |size| {
        Some(size.saturating_mul(growth).min(ceiling))
    })
}

/// What a pull that starts at `start` names to the store of `dag`.
pub fn since(frontiers: &Frontiers, dag: &Dag<Event>, start: &From) -> Since {
    match start {
        From::Nothing => Since::Nothing,
        From::Piece(sent) => {
            let all = frontiers
                .answer(STORE, &Since::Nothing, dag)
                .expect("a DAG of earlier parents has an order");
            let count = sent.index(all.lacking().len() + 1);
            Since::Frontier(all.record(count).expect("memory keeps").token)
        }
    }
}

proptest! {
    #![proptest_config(common::cases::cases(256))]

    /// Law 127: (a) the pieces, joined in order, are the lacking objects,
    /// and no piece is empty; (b) no group has objects on both sides of a
    /// cut; (c) each piece but the last holds at least its scheduled size,
    /// and each piece without its last block holds less than its size;
    /// (d) a replica that applies the pieces in order holds each object's
    /// parents before the object, and at the end holds every object.
    #[test]
    fn a_pull_in_pieces_is_cut_between_groups(
        objects in a_dag(),
        start in a_start(),
        grouping in a_grouping(),
        (first, growth, ceiling) in a_schedule_of_sizes(),
    ) {
        let dag: Dag<Event> = objects.into_iter().collect();
        let frontiers = Frontiers::remembered(KEPT);
        let since = since(&frontiers, &dag, &start);
        let lacking = frontiers.answer(STORE, &since, &dag).expect("a DAG of earlier parents has an order");
        let listed = lacking.lacking();
        let place: BTreeMap<&Hash, usize> = listed.iter().enumerate().map(|(at, (name, _))| (*name, at)).collect();
        let group = |(name, envelope): &(&Hash, &Envelope<Event>)| -> String {
            match grouping {
                Grouping::Entity => envelope.event().map_or_else(String::new, |event| event.key().as_str().to_owned()),
                Grouping::Names(modulus) => {
                    let digit = name.to_hex().chars().next().and_then(|c| c.to_digit(16)).expect("a name is hex");
                    (digit % modulus).to_string()
                }
                Grouping::Runs(length) => (place[*name] / length).to_string(),
                Grouping::Each => name.to_hex(),
                Grouping::One => String::new(),
            }
        };
        let bytes = |(_, envelope): &(&Hash, &Envelope<Event>)| canonical_envelope(*envelope).len();
        let pieces = cut(listed, &schedule(first, growth, ceiling), bytes, group);

        // (a)
        let joined: Vec<&Hash> = pieces.iter().flat_map(|piece| piece.iter().map(|(name, _)| *name)).collect();
        let names: Vec<&Hash> = listed.iter().map(|(name, _)| *name).collect();
        prop_assert_eq!(joined, names, "the pieces joined are the lacking list");
        prop_assert!(pieces.iter().all(|piece| !piece.is_empty()), "no piece is empty");

        // (b): a place splits no group when every group lies on one side.
        let mut span: BTreeMap<String, (usize, usize)> = BTreeMap::new();
        for (at, object) in listed.iter().enumerate() {
            let (low, high) = span.entry(group(object)).or_insert((at, at));
            *low = (*low).min(at);
            *high = (*high).max(at);
        }
        let splits_none = |at: usize| span.values().all(|&(low, high)| high < at || low >= at);
        let starts: Vec<usize> = pieces.iter().scan(0, |start, piece| {
            let this = *start;
            *start += piece.len();
            Some(this)
        }).collect();
        for &start in starts.iter().skip(1) {
            prop_assert!(splits_none(start), "a cut at {} splits a group", start);
        }

        // (c)
        let weights: Vec<usize> = listed.iter().map(bytes).collect();
        let last = pieces.len().saturating_sub(1);
        for (k, ((piece, &start), size)) in pieces.iter().zip(&starts).zip(sizes(first, growth, ceiling)).enumerate() {
            let end = start + piece.len();
            let held: usize = weights[start..end].iter().sum();
            if k < last {
                prop_assert!(held >= size, "piece {} holds {} bytes, under its size {}", k, held, size);
            }
            let last_block = (start + 1..end).rev().find(|&at| splits_none(at)).unwrap_or(start);
            let before: usize = weights[start..last_block].iter().sum();
            prop_assert!(before < size, "piece {} holds {} bytes before its last block, at least its size {}", k, before, size);
        }

        // (d)
        let mut held: BTreeSet<Hash> = match lacking.reached() {
            Reached::Known(reach) => reach.iter().cloned().collect(),
            Reached::Everything => dag.objects().keys().cloned().collect(),
            Reached::Unknown => BTreeSet::new(),
        };
        for piece in &pieces {
            for (name, envelope) in *piece {
                for parent in parents_of(envelope) {
                    prop_assert!(held.contains(&parent), "an object comes before its parent");
                }
                held.insert(*(*name));
            }
        }
        prop_assert_eq!(held.len(), dag.objects().len(), "the replica holds every object");
    }
}

/// Law 127: a schedule refuses a ceiling below its first size, and its
/// sizes grow by the growth up to the ceiling.
#[test]
fn a_schedule_grows_to_its_ceiling() {
    let size = |n: usize| NonZeroUsize::new(n).expect("a positive size");
    assert_eq!(
        Schedule::new(size(8), size(2), size(4)),
        Err(CeilingBelowFirst {
            first: size(8),
            ceiling: size(4)
        })
    );
    let schedule = schedule(3, 2, 20);
    let grown: Vec<usize> =
        std::iter::successors(Some(schedule.first()), |&at| Some(schedule.after(at)))
            .take(6)
            .map(NonZeroUsize::get)
            .collect();
    assert_eq!(grown, [3, 6, 12, 20, 20, 20]);
}
