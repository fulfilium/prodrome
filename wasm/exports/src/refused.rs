//! A REPLICA DOES NOT BELIEVE WHAT THE REMOTE REFUSED (SPEC law 201): a
//! replica keeps every object it wrote, and the page marks each object that
//! the remote refused with the remote's words. Every reading reads the held
//! objects, less the refused objects and the objects that rest on them.
//!
//! The held objects are histories of the core tests' proposal schema, drawn
//! by the core's own generators. A refusal falls on any object of a history,
//! so it falls on objects with children, which the replica holds and has not
//! sent yet, as well as on tips.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Dag;
use prodrome::declared::Declared;
use prodrome::event::{canonical_envelope, Envelope, Hash};
use proptest::prelude::*;
use serde_json::{json, Value};

use crate::declared::schema::a_proposal;
use crate::unread::draw::a_draw;
use crate::unread::{names, objects, readings, written};
use crate::{cases, Replica};

/// The rows of `objects` as a page sends them: a refused object carries the
/// words of its refusal.
fn replica(
    objects: &[&(Hash, Envelope<Declared>)],
    refused: &BTreeMap<Hash, String>,
) -> Replica<Declared> {
    let rows: Vec<Value> = objects
        .iter()
        .map(|(name, object)| {
            let mut row = json!({ "hash": name.to_hex(), "text": canonical_envelope(object) });
            if let Some(words) = refused.get(name) {
                row["refused"] = json!(words);
            }
            row
        })
        .collect();
    Replica::at(
        written().clone(),
        &Value::Array(rows).to_string(),
        crate::Sender::Stranger,
    )
    .expect("the shape is right")
}

proptest! {
    #![proptest_config(cases::cases(64))]

    /// Law 201: a replica that holds a set of objects, and the remote's
    /// refusal of some of them, reads as a replica that holds the objects
    /// less the refused ones and everything that rests on them. Each
    /// reading says what it left out: each refused object once, with the
    /// remote's words, and beside it the objects that rest on it.
    #[test]
    fn a_replica_reads_what_it_holds_less_what_the_remote_refused(
        draw in a_draw(a_proposal()),
        picks in prop::collection::vec((any::<prop::sample::Index>(), "[a-z ,.]{1,24}"), 0..4),
    ) {
        let objects = objects(&draw);
        let refused: BTreeMap<Hash, String> = picks
            .iter()
            .map(|(pick, words)| (pick.get(&objects).0, words.clone()))
            .collect();
        let whole: Dag<Declared> = objects.iter().cloned().collect();
        let doubted = whole.above(refused.keys().copied());
        let believed: Vec<_> = objects.iter().filter(|(name, _)| !doubted.contains(name)).collect();
        let all: Vec<_> = objects.iter().collect();
        let held = readings(&replica(&all, &refused));
        let expected = readings(&replica(&believed, &BTreeMap::new()));

        for ((read, _), (alone, nothing)) in held.iter().zip(&expected) {
            prop_assert_eq!(nothing, &json!([]), "the believed objects leave nothing out");
            prop_assert_eq!(read, alone, "a refused object changes no reading but by leaving out");
        }

        let said = &held[0].1;
        let mut named = BTreeMap::new();
        let mut resting = BTreeSet::new();
        for out in said.as_array().expect("a list") {
            let name = Hash::new(out["name"].as_str().expect("a name")).expect("a name");
            named.insert(name, out["why"].as_str().expect("why").to_owned());
            resting.extend(names(&out["resting"]));
        }
        let words: BTreeMap<Hash, String> = refused
            .iter()
            .map(|(name, words)| (*name, format!("was refused by the remote: {words}")))
            .collect();
        prop_assert_eq!(&named, &words, "each refused object, once, with its words");
        prop_assert!(resting.is_disjoint(&refused.keys().copied().collect()));
        let left_out: BTreeSet<Hash> = resting.into_iter().chain(refused.keys().copied()).collect();
        prop_assert_eq!(left_out, doubted, "and everything that rests on one");
        for (_, out) in &held {
            prop_assert_eq!(out, said, "every reading says the same");
        }
    }
}
