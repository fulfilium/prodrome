//! Law 114: an append prints each object once. The twin check of a run of
//! appends answers what the plain definition of a twin answers, for every
//! order of arrival, and the run makes a number of prints that grows
//! linearly with its length (SPEC §3, "Appending writes a `Change`").
//!
//! The judge is that definition, written out: print the event, and answer
//! the first object in the linearisation whose event prints the same. It
//! prints every held object for every event, so it is slow, and it has no
//! index of its own to get wrong. The store answers through the index of
//! `store/src/store/twins.rs`.

use crate::common;
use crate::memory::Scratch;
use crate::store_laws::StoreOfRecord;

use std::collections::BTreeSet;

use prodrome::event::{canonical, Actor, Hash};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::store::{EventStore, Sender};
use proptest::prelude::*;

#[path = "../schemas/inbox.rs"]
mod inbox;

use inbox::{prints_made, Id, Inbox, Says};

type Store = EventStore<Inbox, Untrusted>;

/// How many events of one case's history a store holds, at most.
const HISTORY: usize = 8;

/// How many events a run holds, at most. The run is longer than the
/// number of texts, so that its events are twins of each other.
const RUN: usize = 48;

/// An event about one of two proposals at one of two instants, with one of
/// 24 texts: events that print the same are common, and so are events that
/// share a proposal and an instant and print differently.
fn an_event() -> impl Strategy<Value = Inbox> {
    (0..2_u32, 0..2_u32, 0..24_u32).prop_map(|(proposal, instant, text)| Inbox {
        proposal: Id(format!("p{proposal}")),
        at: Datetime::new(2026, 9, 1, 12, 0, 0, instant).expect("an instant"),
        actor: Actor::new("ada").expect("an actor"),
        says: Says::Proposed(format!("text {text}")),
    })
}

fn a_history() -> impl Strategy<Value = Vec<Inbox>> {
    prop::collection::vec(an_event(), 0..HISTORY)
}

/// The first object held, in the linearisation, whose event prints as
/// `event` does, or none: what an append of `event` answers instead of
/// writing.
fn judged(store: &Store, event: &Inbox) -> Option<Hash> {
    let print = canonical(event);
    store
        .dag()
        .and_then(|dag| dag.nodes())
        .expect("reads")
        .into_iter()
        .find(|node| node.event().is_some_and(|held| canonical(held) == print))
        .map(|node| node.name().clone())
}

/// Two replicas of one store that each wrote a history, and that each hold
/// what the other wrote: the same event written over different deps is two
/// objects, which are twins. The scratch holds both.
fn diverged(
    scratch: &Scratch,
    (shared, mine, theirs): &(Vec<Inbox>, Vec<Inbox>, Vec<Inbox>),
) -> Store {
    let here = Store::new(scratch.0.join("here"), Untrusted::none());
    here.init("twins").expect("begins");
    here.append_all(shared.clone()).expect("appends");
    let there = Store::new(scratch.0.join("there"), Untrusted::none());
    for tip in here.tips().expect("the tips derive") {
        there.adopt(&here, &tip, Sender::Stranger).expect("adopts");
    }
    here.append_all(mine.clone()).expect("appends");
    there.append_all(theirs.clone()).expect("appends");
    for tip in there.tips().expect("the tips derive") {
        here.adopt(&there, &tip, Sender::Stranger).expect("adopts");
    }
    here
}

proptest! {
    #![proptest_config(common::cases::cases(64))]

    /// Law 114. For any two replicas that wrote histories and joined, and
    /// any run of appends over them in any order, `append_all` answers the
    /// names that the judge gives: the first twin that the judge finds, or
    /// else the name that the append of the event alone gives. It places
    /// the objects that the judged appends place. It prints each object
    /// once: at most three times for each event of the run (the sealed
    /// object, the check of the event, and the check of it once it is held),
    /// and once for each object held before the run.
    #[test]
    fn an_append_prints_each_object_once(
        history in (a_history(), a_history(), a_history()),
        run in prop::collection::vec(an_event(), 0..RUN),
    ) {
        let scratch = Scratch::new("twin-run");
        let run_store = diverged(&scratch, &history);
        let scratch_judge = Scratch::new("twin-judge");
        let judge = Store::new(scratch_judge.0.join("judge"), Untrusted::none());
        judge.seed(&run_store.prints());
        let held = run_store.prints().len();

        let before = prints_made();
        let names = run_store.append_all(run.clone()).expect("appends");
        let made = prints_made() - before;
        prop_assert!(
            made <= 3 * run.len() + held,
            "{made} prints for {} events over {held} objects",
            run.len()
        );

        let mut known: BTreeSet<Hash> = judge.prints().keys().cloned().collect();
        let mut expected = Vec::new();
        for event in run {
            let name = match judged(&judge, &event) {
                Some(twin) => twin,
                None => {
                    let name = judge.append(event).expect("appends");
                    prop_assert!(known.insert(name.clone()), "a twin was missed: {name:?}");
                    name
                }
            };
            expected.push(name);
        }
        prop_assert_eq!(names, expected);
        prop_assert_eq!(run_store.prints(), judge.prints());
    }
}
