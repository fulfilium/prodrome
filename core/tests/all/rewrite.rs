//! SPEC §3's rewrite of a store in place, and laws 221 to 228, over the
//! letter schema (`../schemas/letter.rs`), whose bodies hold parts sealed
//! under named keys, so that a store of letters holds husks.
//!
//! Each case is a history of letters, signed by two keys of one actor, with
//! snapshots, and with some of its changes husked. The rewrite holds the
//! first key and not the second. The generated plans leave out changes and
//! snapshots, and write changes again. The key objects are never left out,
//! so every change that the actor wrote stays proven by the key that the
//! rewrite holds, and a rewritten store has the findings of the plan and no
//! other.

use crate::common;
use crate::husk::{a_draft, a_history, events, letter::Letter, Draft};
use crate::store_laws::{begin, directory, Scratch, StoreOfRecord};

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::MetadataExt;

use prodrome::event::{canonical_envelope, event_id, seal_hash, Actor, Envelope, Hash};
use prodrome::rewrite::{dry_run, rewrite, Act, Moved, Outcome, Plan, Signers};
use prodrome::sign::{KeyAdded, PublicKey, Secret};
use prodrome::store::{sync, EventStore, Replica, Sender};
use proptest::prelude::*;

use crate::husk::letter::{Part, Says};

type Store = EventStore<Letter>;

/// The key that the rewrite holds, and the key that it does not.
fn secrets() -> [Secret; 2] {
    ["01", "02"].map(|byte| Secret::new(&byte.repeat(32)).expect("a seed"))
}

/// The signers of a rewrite: the first key only.
fn signers() -> Signers {
    secrets().into_iter().take(1).collect()
}

/// A drawn history: its letters, a branch that a second store writes over
/// them, the letters that the first store writes beside the branch, the
/// letters written after the two join, which of its
/// changes are husked, which are also signed by the key that the rewrite
/// does not hold, and how many snapshots are written and signed.
#[derive(Debug, Clone)]
struct Drawn {
    drafts: Vec<Draft>,
    branch: Vec<Draft>,
    side: Vec<Draft>,
    tail: Vec<Draft>,
    husked: Vec<bool>,
    unheld: Vec<bool>,
    snapshots: u8,
}

fn a_drawn() -> impl Strategy<Value = Drawn> {
    (
        a_history(),
        prop::collection::vec(a_draft(), 0..5),
        prop::collection::vec(a_draft(), 0..5),
        prop::collection::vec(a_draft(), 0..5),
        prop::collection::vec(any::<bool>(), 16),
        prop::collection::vec(any::<bool>(), 16),
        0..3_u8,
    )
        .prop_map(
            |(drafts, branch, side, tail, husked, unheld, snapshots)| Drawn {
                drafts,
                branch,
                side,
                tail,
                husked,
                unheld,
                snapshots,
            },
        )
}

/// The objects of `objects`, each by its name, received by `store` as one
/// batch from its keeper.
fn received(store: &Store, objects: &[Envelope<Letter>]) {
    let prints: BTreeMap<Hash, Vec<u8>> = objects
        .iter()
        .map(|object| (seal_hash(object), canonical_envelope(object).into_bytes()))
        .collect();
    store
        .receive(
            prints.keys().copied().collect(),
            &|name| prints.get(name).cloned(),
            Sender::Keeper,
        )
        .expect("receives");
}

/// A new store of letters with the history of `drawn`. Every change by the
/// actor is signed by the first key, and some by the second, both of which
/// the store registers for the actor.
fn built(scratch: &Scratch, drawn: &Drawn) -> Store {
    let store = directory::<Letter>(scratch, &Default::default());
    let genesis = begin(&store, "letters");
    let [held, unheld] = secrets();
    let all: Vec<Draft> = [&drawn.drafts, &drawn.branch, &drawn.side, &drawn.tail]
        .into_iter()
        .flatten()
        .cloned()
        .collect();
    let mut later = events(&all).into_iter();
    let mut names = store
        .append_all(later.by_ref().take(drawn.drafts.len()))
        .expect("appends");
    let beside = directory::<Letter>(scratch, &Default::default());
    begin(&beside, "letters");
    sync(&store, &beside, Sender::Stranger).expect("syncs");
    let branch = beside
        .append_all(later.by_ref().take(drawn.branch.len()))
        .expect("appends");
    names.extend(
        store
            .append_all(later.by_ref().take(drawn.side.len()))
            .expect("appends"),
    );
    sync(&beside, &store, Sender::Stranger).expect("syncs");
    names.extend(branch);
    names.extend(store.append_all(later).expect("appends"));
    let actor = Actor::new("ada").expect("an actor");
    let mut objects: Vec<Envelope<Letter>> = [&held, &unheld]
        .into_iter()
        .map(|secret| {
            Envelope::KeyAdded(KeyAdded {
                genesis,
                actor: actor.clone(),
                key: secret.public(),
            })
        })
        .collect();
    for (name, also) in names.iter().zip(drawn.unheld.iter().cycle()) {
        objects.push(Envelope::Signed(held.sign(name)));
        if *also {
            objects.push(Envelope::Signed(unheld.sign(name)));
        }
    }
    received(&store, &objects);
    for _ in 0..drawn.snapshots {
        let snapshot = store.snapshot().expect("snapshots");
        received(&store, &[Envelope::Signed(held.sign(&snapshot))]);
    }
    let chosen: BTreeSet<Hash> = names
        .iter()
        .zip(drawn.husked.iter().cycle())
        .filter(|(_, husked)| **husked)
        .map(|(name, _)| *name)
        .collect();
    store.husk(chosen).expect("husks");
    assert!(store.verify().is_empty(), "the history verifies");
    store
}

/// What a store holds, read before and after a rewrite.
struct Held {
    /// Each object's file bytes.
    prints: BTreeMap<Hash, Vec<u8>>,
    /// Each object's name, and what it rests on, all the way down.
    ancestors: BTreeMap<Hash, BTreeSet<Hash>>,
    /// Each object's event, and the id of the event.
    events: BTreeMap<Hash, (Letter, Hash)>,
    /// The objects held as husks.
    husks: BTreeSet<Hash>,
    /// The keys that signed each object.
    signers: BTreeMap<Hash, BTreeSet<PublicKey>>,
}

fn held(store: &Store) -> Held {
    let dag = store.dag().expect("reads");
    let mut signers: BTreeMap<Hash, BTreeSet<PublicKey>> = BTreeMap::new();
    for object in dag.objects().values() {
        if let Envelope::Signed(signed) = object {
            signers
                .entry(signed.object)
                .or_default()
                .insert(signed.key.clone());
        }
    }
    Held {
        prints: store.prints(),
        ancestors: dag
            .objects()
            .keys()
            .map(|name| (*name, store.ancestors(name).expect("ancestors")))
            .collect(),
        events: dag
            .objects()
            .iter()
            .filter_map(|(name, object)| {
                let event = object.event()?;
                Some((*name, (event.clone(), event_id(event))))
            })
            .collect(),
        husks: dag.husks().clone(),
        signers,
    }
}

/// The clear text of each event gets a mark. A sealed part and a dropped one
/// are as they were, so the map is the same for a whole and for its husk.
fn marked(event: &Letter) -> Letter {
    let says = match &event.says {
        Says::Wrote(parts) => Says::Wrote(
            parts
                .iter()
                .map(|part| match part {
                    Part::Clear(text) => Part::Clear(format!("{text}!")),
                    Part::Boxed { .. } | Part::Dropped { .. } => part.clone(),
                })
                .collect(),
        ),
        Says::Titled(title) => Says::Titled(format!("{title}!")),
    };
    Letter {
        says,
        ..event.clone()
    }
}

/// What a draw of acts is for: a bit for each object of the store, in name
/// order.
fn acts() -> impl Strategy<Value = Vec<u8>> {
    prop::collection::vec(0..4_u8, 24)
}

/// The plan that `drawn` makes: each change or snapshot is left out on a
/// draw of 1, each change is written again on a draw of 2 or 3, and every
/// other object is kept. The genesis and the key objects are never named, so
/// that the actor's changes stay proven.
fn planned(store: &Store, drawn: &[u8]) -> Plan {
    let dag = store.dag().expect("reads");
    dag.objects()
        .iter()
        .zip(drawn.iter().cycle())
        .filter_map(|((name, object), draw)| match (object, draw) {
            (Envelope::Change(_) | Envelope::Snapshot(_), 1) => Some((*name, Act::Leave)),
            (Envelope::Change(_), 2 | 3) => Some((*name, Act::Again)),
            _ => None,
        })
        .collect()
}

/// The objects that `seeds` name and every object that rests on one.
fn up_closure(store: &Store, seeds: &BTreeSet<Hash>) -> BTreeSet<Hash> {
    let held = held(store);
    held.ancestors
        .iter()
        .filter(|(name, below)| seeds.contains(*name) || below.iter().any(|b| seeds.contains(b)))
        .map(|(name, _)| *name)
        .collect()
}

/// The name that `old` has after the rewrite, where it stays in the store.
fn survivor(moved: &Moved, old: &Hash) -> Option<Hash> {
    match moved.get(old).expect("every held object has an outcome") {
        Outcome::Stays => Some(*old),
        Outcome::Renamed(new) => Some(*new),
        Outcome::Left => None,
    }
}

/// Each object's file as the file system sees it: a file that a rewrite
/// wrote is another inode or has another time.
fn stamped(store: &Store) -> BTreeMap<String, (u64, u64, i64, i64)> {
    fs::read_dir(store.root().join("objects"))
        .expect("lists")
        .map(|entry| {
            let entry = entry.expect("an entry");
            let meta = entry.metadata().expect("stats");
            (
                entry.file_name().to_string_lossy().into_owned(),
                (meta.ino(), meta.len(), meta.mtime(), meta.mtime_nsec()),
            )
        })
        .collect()
}

proptest! {
    #![proptest_config(common::cases::cases(32))]

    /// Law 221: the empty plan writes nothing. No file of `objects/` is
    /// written again, no object is renamed, and the store verifies.
    #[test]
    fn the_empty_plan_writes_nothing(drawn in a_drawn()) {
        let scratch = Scratch::new();
        let store = built(&scratch, &drawn);
        let before = stamped(&store);
        let moved = rewrite(&store, &Plan::default(), marked, &signers()).expect("rewrites");
        prop_assert!(moved.iter().all(|(_, outcome)| *outcome == Outcome::Stays));
        prop_assert_eq!(stamped(&store), before);
        prop_assert!(store.verify().is_empty());
    }

    /// Law 222: leaving out an up-closed set renames nothing, and the store
    /// verifies after. The objects that stay keep their bytes, and the set
    /// is no longer in the store.
    #[test]
    fn leaving_out_an_up_closed_set_renames_nothing(
        drawn in a_drawn(),
        seeds in prop::collection::vec(any::<bool>(), 24),
    ) {
        let scratch = Scratch::new();
        let store = built(&scratch, &drawn);
        let before = held(&store);
        let chosen: BTreeSet<Hash> = store
            .dag()
            .expect("reads")
            .objects()
            .iter()
            .filter(|(_, object)| matches!(object, Envelope::Change(_) | Envelope::Snapshot(_)))
            .zip(seeds.iter().cycle())
            .filter(|(_, seed)| **seed)
            .map(|((name, _), _)| *name)
            .collect();
        let set = up_closure(&store, &chosen);
        let plan: Plan = set.iter().map(|name| (*name, Act::Leave)).collect();
        let moved = rewrite(&store, &plan, marked, &signers()).expect("rewrites");
        for (name, outcome) in moved.iter() {
            prop_assert_eq!(
                *outcome,
                if set.contains(name) { Outcome::Left } else { Outcome::Stays }
            );
        }
        let after = store.prints();
        let stays: BTreeMap<Hash, Vec<u8>> = before
            .prints
            .into_iter()
            .filter(|(name, _)| !set.contains(name))
            .collect();
        prop_assert_eq!(after, stays);
        prop_assert_eq!(store.verify(), vec![]);
    }

    /// Law 223: the order between two surviving objects is the order between
    /// their originals. Where one rested on the other, its new name rests on
    /// the other's new name, and where it did not, it does not.
    #[test]
    fn the_order_of_survivors_is_the_order_of_their_originals(
        drawn in a_drawn(),
        acts in acts(),
    ) {
        let scratch = Scratch::new();
        let store = built(&scratch, &drawn);
        let before = held(&store);
        let moved = rewrite(&store, &planned(&store, &acts), marked, &signers())
            .expect("rewrites");
        let after = held(&store);
        for (a, rests_a) in &before.ancestors {
            for b in before.ancestors.keys() {
                if let (Some(new_a), Some(new_b)) = (survivor(&moved, a), survivor(&moved, b)) {
                    prop_assert_eq!(
                        rests_a.contains(b),
                        after.ancestors[&new_a].contains(&new_b)
                    );
                }
            }
        }
    }

    /// Law 224: an object that is written again only because what it rests
    /// on changed its name keeps its `event_id`: its event is unchanged.
    #[test]
    fn a_renamed_dependent_keeps_its_event_id(drawn in a_drawn(), acts in acts()) {
        let scratch = Scratch::new();
        let store = built(&scratch, &drawn);
        let before = held(&store);
        let plan = planned(&store, &acts);
        let moved = rewrite(&store, &plan, marked, &signers()).expect("rewrites");
        let after = held(&store);
        for (old, outcome) in moved.iter() {
            if let (Outcome::Renamed(new), None, Some((_, id))) =
                (outcome, plan.act(old), before.events.get(old))
            {
                prop_assert_eq!(&after.events[new].1, id);
            }
        }
    }

    /// Law 225: after any rewrite the store verifies with no finding.
    #[test]
    fn a_rewritten_store_verifies(drawn in a_drawn(), acts in acts()) {
        let scratch = Scratch::new();
        let store = built(&scratch, &drawn);
        rewrite(&store, &planned(&store, &acts), marked, &signers()).expect("rewrites");
        prop_assert_eq!(store.verify(), vec![]);
    }

    /// Law 226: a dry run answers what the rewrite answers, and writes
    /// nothing.
    #[test]
    fn a_dry_run_answers_as_the_rewrite_does(drawn in a_drawn(), acts in acts()) {
        let scratch = Scratch::new();
        let store = built(&scratch, &drawn);
        let plan = planned(&store, &acts);
        let before = stamped(&store);
        let dry = dry_run(&store, &plan, marked, &signers()).expect("computes");
        prop_assert_eq!(stamped(&store), before);
        let done = rewrite(&store, &plan, marked, &signers()).expect("rewrites");
        prop_assert_eq!(dry, done);
    }

    /// Law 227: a rewritten object that a key held by the rewrite signed is
    /// signed again by that key, and a rewritten object loses each signature
    /// of a key that the rewrite does not hold. An object that stays keeps
    /// its signatures.
    #[test]
    fn a_rewrite_signs_again_with_the_keys_it_holds(drawn in a_drawn(), acts in acts()) {
        let scratch = Scratch::new();
        let store = built(&scratch, &drawn);
        let before = held(&store);
        let moved = rewrite(&store, &planned(&store, &acts), marked, &signers())
            .expect("rewrites");
        let after = held(&store);
        let [held_key, _] = secrets();
        let none = BTreeSet::new();
        for (old, outcome) in moved.iter() {
            let keys = before.signers.get(old).unwrap_or(&none);
            match outcome {
                Outcome::Stays => {
                    prop_assert_eq!(after.signers.get(old).unwrap_or(&none), keys);
                }
                Outcome::Renamed(new) => {
                    let kept: BTreeSet<PublicKey> = keys
                        .iter()
                        .filter(|key| **key == held_key.public())
                        .cloned()
                        .collect();
                    prop_assert_eq!(after.signers.get(new).unwrap_or(&none), &kept);
                }
                Outcome::Left => {}
            }
        }
    }

    /// Law 228: a husk that a rewrite writes again is a husk, and the whole
    /// that it stands for is never in the store: the file under its new name
    /// is the husk's print and does not hash to the name.
    #[test]
    fn a_husk_written_again_is_a_husk(drawn in a_drawn(), acts in acts()) {
        let scratch = Scratch::new();
        let store = built(&scratch, &drawn);
        let before = held(&store);
        let moved = rewrite(&store, &planned(&store, &acts), marked, &signers())
            .expect("rewrites");
        let after = held(&store);
        for old in &before.husks {
            if let Some(new) = survivor(&moved, old) {
                prop_assert!(after.husks.contains(&new));
                prop_assert_ne!(Hash::of_bytes(&after.prints[&new]), new);
            }
        }
        prop_assert_eq!(
            after.husks.len(),
            after.prints.keys().filter(|name| Hash::of_bytes(&after.prints[*name]) != **name).count()
        );
    }
}
