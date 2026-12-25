//! Law 35 (design §6.1, §7): replicas, on disk and in memory, and sync, the
//! join of two.
//!
//! Two writers' histories over one genesis, each on its own replica, drawn
//! by the generator every law reads. Sync between any two of them, whatever
//! each is held in, is idempotent and order-free, completes when it was cut
//! short, and leaves the receiver reading exactly what a fresh store reads
//! of the union of both replicas' files. A store in memory, appended to as a
//! store on disk is and receiving what it receives, writes the same objects
//! byte for byte. An overlay over a store reads as the union of its own
//! objects and the store's, appends as a store holding that union appends,
//! writes nothing to the store until it is flushed, and its flush leaves the
//! store reading that union. Accepting chosen objects of an overlay is the
//! same join restricted to them: the store reads as it did plus exactly
//! those, and a sync is that join with everything chosen. An object that a
//! caller puts into any of them is an object that the replica received.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use prodrome::event::{
    canonical_envelope, parents_of, seal_hash, Actor, Envelope, Hash, TodoEvent,
};
use prodrome::laws;
use prodrome::reference::Todo;
use prodrome::registers::Folded;
use prodrome::sign::{KeyAdded, Secret};
use prodrome::store::Sender;
use prodrome::store::{accept, sync, Held, MemoryStore, Overlay, Replica};
use proptest::prelude::*;

use crate::memory::{replicas, Scratch};
use crate::store_laws::copy_prints;
use common::two_writers;

use crate::schema_laws::failed;

type Event = TodoEvent<Todo>;
type Memory = MemoryStore<Event>;

/// What a replica reads: its objects, their fold and its tips.
#[derive(Debug, PartialEq)]
struct Reading {
    objects: BTreeSet<Hash>,
    folded: Folded<Event>,
    tips: BTreeSet<Hash>,
}

fn reading(replica: &(impl Replica<Event> + ?Sized)) -> Reading {
    let Held { dag, folded, tips } = replica.held().expect("reads");
    Reading {
        objects: dag.objects().keys().cloned().collect(),
        folded: (*folded).clone(),
        tips,
    }
}

/// A store in memory holding what `from` holds.
fn in_memory(from: &impl Replica<Event>) -> Memory {
    let memory = Memory::default();
    sync(from, &memory, Sender::Stranger).expect("syncs");
    memory
}

proptest! {
    #![proptest_config(crate::common::cases::cases(24))]

    /// Law 35 — SYNC IS THE JOIN, whatever each replica is held in, by the
    /// law kit (`prodrome::laws::synced`). From disk to disk, disk to
    /// memory, memory to disk and memory to memory: an interrupted sync
    /// takes nothing, a down-set and then the whole leave the receiver
    /// reading as the union of both replicas, a second sync takes nothing,
    /// and in either order, two replicas synced into a third read the same.
    #[test]
    fn sync_is_the_join(
        logs in two_writers(),
        cut in 0usize..12,
        partial in any::<usize>(),
    ) {
        let scratch = Scratch::new("join");
        let (here, there) = replicas(&scratch, &logs);
        let (memory_here, memory_there) = (in_memory(&here), in_memory(&there));
        prop_assert_eq!(&reading(&memory_here), &reading(&here));
        let fresh = std::cell::Cell::new(0);
        let disk = || {
            fresh.set(fresh.get() + 1);
            scratch.store(&format!("to-{}", fresh.get()))
        };
        laws::synced(&here, &there, disk, cut, partial).map_err(failed)?;
        laws::synced(&here, &memory_there, disk, cut, partial).map_err(failed)?;
        laws::synced(&memory_here, &there, Memory::default, cut, partial).map_err(failed)?;
        laws::synced(&memory_here, &memory_there, Memory::default, cut, partial).map_err(failed)?;
    }
}

/// One thing that happens to both stores.
#[derive(Debug, Clone)]
enum Step {
    /// An event of the pool appended to each.
    Append(prop::sample::Index),
    /// What one of the other writer's objects rests on, received by each.
    Arrive(prop::sample::Index),
}

fn a_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => any::<prop::sample::Index>().prop_map(Step::Append),
        1 => any::<prop::sample::Index>().prop_map(Step::Arrive),
    ]
}

proptest! {
    #![proptest_config(crate::common::cases::cases(24))]

    /// A STORE IN MEMORY WRITES WHAT A STORE ON DISK WRITES. Over any
    /// history of appends (twins and conflicts among them) and of another
    /// writer's objects arriving, each append answers the same name or the
    /// same refusal in both, the object under that name is the same bytes,
    /// and both read the same.
    #[test]
    fn a_store_in_memory_appends_what_a_disk_store_appends(
        logs in two_writers(),
        steps in prop::collection::vec(a_step(), 1..40),
    ) {
        let (shared, mine, _) = &logs;
        let pool: Vec<Event> = shared.iter().chain(mine).cloned().collect();
        prop_assume!(!pool.is_empty());
        let scratch = Scratch::new("appends");
        let (disk, there) = replicas(&scratch, &logs);
        let memory = in_memory(&disk);
        let theirs: Vec<Hash> = reading(&there).objects.into_iter().collect();
        for step in &steps {
            match step {
                Step::Append(pick) => {
                    let event = pick.get(&pool).clone();
                    let on_disk = disk.append(event.clone()).map_err(|e| e.to_string());
                    let in_memory = memory.append(event).map_err(|e| e.to_string());
                    prop_assert_eq!(&in_memory, &on_disk);
                    if let Ok(name) = on_disk {
                        prop_assert_eq!(memory.print(&name), Replica::print(&disk, &name));
                    }
                }
                Step::Arrive(pick) => {
                    let seed: BTreeSet<Hash> = [*pick.get(&theirs)].into();
                    let print = |name: &Hash| there.print(name);
                    let to_disk = disk.receive(seed.clone(), &print, Sender::Stranger).expect("receives");
                    let to_memory = memory.receive(seed, &print, Sender::Stranger).expect("receives");
                    prop_assert_eq!(to_memory, to_disk);
                }
            }
            prop_assert_eq!(reading(&memory), reading(&disk), "after {:?}", step);
        }
    }
}

/// One thing that happens to an overlay, or under it.
#[derive(Debug, Clone)]
enum Layered {
    /// An event of the pool appended to the overlay.
    Append(prop::sample::Index),
    /// What one of the other writer's objects rests on, received by the
    /// overlay.
    Arrive(prop::sample::Index),
    /// The same, received by the store under it, as another writer would.
    Beneath(prop::sample::Index),
}

fn a_layered_step() -> impl Strategy<Value = Layered> {
    prop_oneof![
        3 => any::<prop::sample::Index>().prop_map(Layered::Append),
        1 => any::<prop::sample::Index>().prop_map(Layered::Arrive),
        1 => any::<prop::sample::Index>().prop_map(Layered::Beneath),
    ]
}

/// Whether `to`, receiving everything that `from` holds, changes its DAG in
/// place: the `Arc` of the DAG that it holds after the receipt points where
/// the one before pointed. Each `Arc` read for the check is dropped before
/// the receipt, so the receipt itself holds the only other one.
fn changes_in_place(from: &impl Replica<Event>, to: &impl Replica<Event>) -> bool {
    let before = Arc::as_ptr(&to.held().expect("reads").dag);
    sync(from, to, Sender::Stranger).expect("syncs");
    let after = Arc::as_ptr(&to.held().expect("reads").dag);
    std::ptr::eq(before, after)
}

proptest! {
    #![proptest_config(crate::common::cases::cases(24))]

    /// A RECEIPT CHANGES THE DAG IN PLACE. A store in memory, and an
    /// overlay over one, that receive everything another replica holds keep
    /// the one copy of their DAG: the receipt does not copy the DAG that the
    /// replica holds, so it costs what it takes and not what is held. An
    /// overlay shares the DAG of the store under it until its first change,
    /// which copies it, so the overlay takes one object before the receipt
    /// that the test holds.
    #[test]
    fn a_receipt_changes_the_dag_in_place(logs in two_writers()) {
        let scratch = Scratch::new("in-place");
        let (disk, there) = replicas(&scratch, &logs);
        let memory = in_memory(&disk);
        prop_assert!(changes_in_place(&there, &memory), "a store in memory copied its DAG");
        let base = in_memory(&disk);
        let overlay = Overlay::new(&base);
        let held = overlay.held().expect("reads").dag;
        let theirs = there.held().expect("reads").dag;
        let lacked: Vec<Hash> = theirs
            .linearise()
            .expect("orders")
            .iter()
            .filter(|name| held.get(name).is_none())
            .cloned()
            .collect();
        drop(held);
        prop_assume!(lacked.len() >= 2);
        accept(&there, &overlay, [lacked[0]].into(), Sender::Stranger).expect("accepts");
        prop_assert!(changes_in_place(&there, &overlay), "an overlay copied its DAG");
    }

    /// AN OVERLAY READS AS ITS UNION, AND ITS FLUSH LEAVES THE STORE READING
    /// IT. Beside the overlay a store on disk is given everything the overlay
    /// and the store under it are given: after every step the overlay reads
    /// as it does and appends byte for byte as it does, while the store under
    /// the overlay reads as one given only what reached it beneath. The flush
    /// leaves that store reading the union, and a second flush takes nothing.
    #[test]
    fn an_overlay_reads_as_its_union_until_it_is_flushed(
        logs in two_writers(),
        steps in prop::collection::vec(a_layered_step(), 1..30),
    ) {
        let (shared, mine, _) = &logs;
        let pool: Vec<Event> = shared.iter().chain(mine).cloned().collect();
        prop_assume!(!pool.is_empty());
        let scratch = Scratch::new("overlay");
        let (disk, there) = replicas(&scratch, &logs);
        let union = scratch.store("union");
        let beneath = scratch.store("beneath");
        for copy in [&union, &beneath] {
            copy_prints(&disk, copy);
        }
        let overlay = Overlay::new(&disk);
        prop_assert_eq!(reading(&overlay), reading(&disk));
        let theirs: Vec<Hash> = reading(&there).objects.into_iter().collect();
        let print = |name: &Hash| there.print(name);
        for step in &steps {
            match step {
                Layered::Append(pick) => {
                    let event = pick.get(&pool).clone();
                    let written = overlay.append(event.clone()).map_err(|e| e.to_string());
                    let expected = union.append(event).map_err(|e| e.to_string());
                    prop_assert_eq!(&written, &expected);
                    if let Ok(name) = written {
                        prop_assert_eq!(overlay.print(&name), Replica::print(&union, &name));
                    }
                }
                Layered::Arrive(pick) => {
                    let seed: BTreeSet<Hash> = [*pick.get(&theirs)].into();
                    overlay.receive(seed.clone(), &print, Sender::Stranger).expect("receives");
                    union.receive(seed, &print, Sender::Stranger).expect("receives");
                }
                Layered::Beneath(pick) => {
                    let seed: BTreeSet<Hash> = [*pick.get(&theirs)].into();
                    for store in [&disk, &union, &beneath] {
                        store.receive(seed.clone(), &print, Sender::Stranger).expect("receives");
                    }
                }
            }
            prop_assert_eq!(reading(&overlay), reading(&union), "after {:?}", step);
            prop_assert_eq!(reading(&disk), reading(&beneath), "after {:?}", step);
        }
        overlay.flush().expect("flushes");
        prop_assert_eq!(reading(&disk), reading(&union));
        prop_assert_eq!(reading(&overlay), reading(&union));
        prop_assert_eq!(overlay.flush().expect("flushes"), Vec::<Hash>::new());
        prop_assert_eq!(reading(&scratch.store("here")), reading(&union), "and cold");
    }
}

proptest! {
    #![proptest_config(crate::common::cases::cases(24))]

    /// A RESTRICTED JOIN READS AS THE PARENT PLUS EXACTLY THE CHOSEN
    /// OBJECTS (design §6.3, law 39). An overlay holds a batch of its own
    /// over a store in memory; a down-set of the batch over the store is
    /// chosen, and accepting it leaves the store reading as one given its
    /// objects and exactly the chosen ones, answered parents first, while
    /// the overlay still reads its union. Choosing a name outside the
    /// down-set takes what it rests on too, and the flush takes the rest.
    /// `sync` is `accept` with every tip chosen.
    #[test]
    fn accepting_chosen_objects_reads_as_the_parent_plus_them(
        logs in two_writers(),
        picks in prop::collection::vec(any::<prop::sample::Index>(), 0..4),
    ) {
        let (_, _, theirs) = &logs;
        let scratch = Scratch::new("accept");
        let (disk, _) = replicas(&scratch, &logs);
        let base = in_memory(&disk);
        let overlay = Overlay::new(&base);
        for event in theirs {
            let _ = overlay.append(event.clone());
        }
        let parent = reading(&base).objects;
        let union = reading(&overlay);
        let own: Vec<Hash> = union.objects.difference(&parent).cloned().collect();
        prop_assume!(!own.is_empty());
        let picked: BTreeSet<Hash> = picks.iter().map(|pick| *pick.get(&own)).collect();
        let dag = overlay.held().expect("reads").dag;
        let chosen: BTreeSet<Hash> = dag.closure(picked.clone()).difference(&parent).cloned().collect();

        let taken = overlay.accept(chosen.clone()).expect("accepts");
        prop_assert_eq!(taken.iter().cloned().collect::<BTreeSet<Hash>>(), chosen.clone());
        for (n, name) in taken.iter().enumerate() {
            let above = dag.closure([*name]);
            prop_assert!(
                taken[n + 1..].iter().all(|later| !above.contains(later)),
                "parents first"
            );
        }
        let expected = in_memory(&disk);
        accept(&overlay, &expected, picked, Sender::Stranger).expect("accepts the picks and what they rest on");
        prop_assert_eq!(reading(&base), reading(&expected));
        prop_assert_eq!(
            reading(&base).objects,
            parent.union(&chosen).cloned().collect::<BTreeSet<Hash>>()
        );
        prop_assert_eq!(reading(&overlay), union);

        let rest = overlay.flush().expect("flushes");
        prop_assert_eq!(
            rest.into_iter().collect::<BTreeSet<Hash>>(),
            own.iter().filter(|name| !chosen.contains(*name)).cloned().collect::<BTreeSet<Hash>>()
        );
        let whole = in_memory(&disk);
        accept(&overlay, &whole, overlay.tips().expect("derives"), Sender::Stranger).expect("accepts");
        prop_assert_eq!(reading(&base), reading(&whole));
    }
}

/// Which object of the pool a caller puts next.
#[derive(Debug, Clone)]
enum Pick {
    /// One whose parents the replica holds and that it lacks, where one is
    /// left.
    Ready(prop::sample::Index),
    /// Any one: the replica may hold it, or lack a parent of it.
    Any(prop::sample::Index),
}

fn a_pick() -> impl Strategy<Value = Pick> {
    prop_oneof![
        2 => any::<prop::sample::Index>().prop_map(Pick::Ready),
        1 => any::<prop::sample::Index>().prop_map(Pick::Any),
    ]
}

/// What `there` holds, with a key for `ada`, and a signature of each of these
/// objects.
fn the_pool(there: &impl Replica<Event>) -> BTreeMap<Hash, Envelope<Event>> {
    let dag = there.held().expect("reads").dag;
    let genesis = *dag.geneses().first().expect("the replica began");
    let secret = Secret::new(&"1".repeat(64)).expect("a seed");
    let key: Envelope<Event> = Envelope::KeyAdded(KeyAdded {
        genesis,
        actor: Actor::new("ada").expect("an actor"),
        key: secret.public(),
    });
    let whole = dag.objects().values().cloned().chain([key]);
    whole
        .flat_map(|object| {
            let signed = Envelope::Signed(secret.sign(&seal_hash(&object)));
            [object, signed]
        })
        .map(|object| (seal_hash(&object), object))
        .collect()
}

proptest! {
    #![proptest_config(crate::common::cases::cases(24))]

    /// Law 283: an object put is an object received. Four replicas start with
    /// the same objects of a pool: a store on disk, a store in memory, an
    /// overlay over a third store, and a store that only receives. A caller
    /// puts objects of the pool into the first three, in any order and with
    /// repeats. The fourth receives, from a map of the pool's prints, each
    /// object whose parents it holds. After every step each of the three
    /// answers the object's name where it held the parents and refuses where
    /// it lacked one, and holds and reads what the fourth does: so an object
    /// put twice, and an object refused, change nothing.
    #[test]
    fn law_283_an_object_put_is_an_object_received(
        logs in two_writers(),
        started in 0usize..8,
        picks in prop::collection::vec(a_pick(), 1..40),
    ) {
        let scratch = Scratch::new("put");
        let (_, there) = replicas(&scratch, &logs);
        let pool = the_pool(&there);
        let print_of = |name: &Hash| pool.get(name).map(|object| canonical_envelope(object).into_bytes());
        let disk = scratch.store("put");
        let memory = Memory::default();
        let beneath = Memory::default();
        let received = Memory::default();
        let start: BTreeSet<Hash> = there
            .held()
            .expect("reads")
            .dag
            .linearise()
            .expect("an order")
            .iter()
            .take(started)
            .copied()
            .collect();
        let starts: [&dyn Replica<Event>; 4] = [&disk, &memory, &beneath, &received];
        for replica in starts {
            replica.receive(start.clone(), &print_of, Sender::Stranger).expect("starts");
        }
        let overlay = Overlay::new(&beneath);
        let puts: [(&str, &dyn Replica<Event>); 3] =
            [("on disk", &disk), ("in memory", &memory), ("in an overlay", &overlay)];
        for pick in &picks {
            let held = reading(&received).objects;
            let rests = |object: &Envelope<Event>| parents_of(object).iter().all(|parent| held.contains(parent));
            let ready: Vec<&Hash> = pool
                .iter()
                .filter(|(name, object)| !held.contains(*name) && rests(object))
                .map(|(name, _)| name)
                .collect();
            let all: Vec<&Hash> = pool.keys().collect();
            let name = match pick {
                Pick::Ready(_) if ready.is_empty() => continue,
                Pick::Ready(index) => *index.get(&ready),
                Pick::Any(index) => *index.get(&all),
            };
            let object = &pool[name];
            let expected = rests(object).then_some(*name);
            if expected.is_some() {
                received.receive([*name].into(), &print_of, Sender::Stranger).expect("receives");
            }
            let reads = reading(&received);
            for (place, replica) in puts {
                prop_assert_eq!(replica.put(object.clone()).ok(), expected, "{}", place);
                prop_assert_eq!(&reading(replica), &reads, "{}, after {}", place, name);
                prop_assert_eq!(replica.print(name), received.print(name), "{}", place);
            }
        }
        prop_assert_eq!(reading(&beneath).objects, start, "the store under the overlay");
    }
}
