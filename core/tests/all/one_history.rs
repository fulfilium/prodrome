//! Law 284 (SPEC §3, "One history or several"): a store whose handle names
//! no genesis holds one history, whatever its copies write, receive and
//! send, and in which order.
//!
//! The replicas are those that a person can have: a store on disk, a store
//! in memory, and an overlay over a second store in memory. Each is empty at
//! the start. A script begins histories in them, writes, and moves objects
//! between them by each way that a replica takes objects in. The pool of
//! beginnings holds two geneses and two legacy roots. The two legacy roots
//! begin one history (SPEC §3), so the pool holds three histories.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::{Finding, Group};
use prodrome::event::{
    canonical_envelope, mk_created, mk_sealed, seal_hash, Envelope, Hash, TodoEvent,
};
use prodrome::genesis::mk_genesis;
use prodrome::literal::ProdromeError;
use prodrome::reference::Todo;
use prodrome::store::{accept, sync, Admission, MemoryStore, Overlay, Replica, Sender, Unit, Why};
use proptest::prelude::*;
use proptest::sample::{select, Index};

use crate::common::{moment, two_writers};
use crate::memory::Scratch;

type Event = TodoEvent<Todo>;
type Memory = MemoryStore<Event>;
type Objects = BTreeMap<Hash, Envelope<Event>>;

/// The histories of the pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum History {
    Shared,
    Other,
    Legacy,
}

/// The objects of the pool that begin a history, each with the history
/// that it begins.
fn beginnings() -> [(History, Envelope<Event>); 4] {
    let genesis =
        |digit: &str| Envelope::Genesis(mk_genesis("list", &digit.repeat(32)).expect("a genesis"));
    let root = |todo: &str| {
        mk_sealed(
            None,
            mk_created(todo, moment(0), "ada", "", "").expect("an event"),
        )
    };
    [
        (History::Shared, genesis("0")),
        (History::Other, genesis("1")),
        (History::Legacy, root("first")),
        (History::Legacy, root("second")),
    ]
}

/// The history that the parentless object `root` begins.
fn begun_by(root: &Hash) -> History {
    beginnings()
        .into_iter()
        .find(|(_, object)| seal_hash(object) == *root)
        .map(|(history, _)| history)
        .expect("a history of the pool")
}

/// The replicas that a script writes into, and the one beneath the overlay,
/// which takes only what the overlay flushes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Disk,
    Memory,
    Overlay,
}

const PLACES: [Place; 3] = [Place::Disk, Place::Memory, Place::Overlay];

#[derive(Debug, Clone)]
enum Step {
    /// A caller puts an object of the pool that begins a history.
    Begin(Place, usize),
    /// An event of the pool is appended.
    Append(Place, Index),
    /// The second place receives all that the first one holds.
    Sync(Place, Place),
    /// The second place receives one object of the first one, with all that
    /// it rests on, as from a letter.
    Accept(Place, Place, Index),
    /// The second place is given one object of the first one alone.
    Put(Place, Place, Index),
    /// The store on disk judges, as one unit, an object of the place with
    /// all that it rests on.
    Admit(Place, Index),
    /// The overlay writes its objects to the store beneath it.
    Flush,
}

fn a_step() -> impl Strategy<Value = Step> {
    let place = || select(&PLACES[..]);
    // The first beginning is drawn as often as the others together, so that
    // two copies often share one.
    let beginning = prop_oneof![Just(0usize), 0..4usize];
    prop_oneof![
        3 => (place(), beginning).prop_map(|(at, which)| Step::Begin(at, which)),
        4 => (place(), any::<Index>()).prop_map(|(at, event)| Step::Append(at, event)),
        3 => (place(), place()).prop_map(|(from, to)| Step::Sync(from, to)),
        2 => (place(), place(), any::<Index>()).prop_map(|(from, to, one)| Step::Accept(from, to, one)),
        2 => (place(), place(), any::<Index>()).prop_map(|(from, to, one)| Step::Put(from, to, one)),
        2 => (place(), any::<Index>()).prop_map(|(from, one)| Step::Admit(from, one)),
        1 => Just(Step::Flush),
    ]
}

fn objects(replica: &dyn Replica<Event>) -> Objects {
    let held = replica.held().expect("the replica reads");
    held.dag.objects().clone().into_iter().collect()
}

/// The histories that `objects` hold.
fn histories(objects: &Objects) -> BTreeSet<History> {
    objects
        .iter()
        .filter(|(_, object)| prodrome::event::parents_of(object).is_empty())
        .map(|(name, _)| begun_by(name))
        .collect()
}

/// `object` of `held`, with all that it rests on.
fn with_its_past(held: &Objects, object: Hash) -> Objects {
    let mut past = Objects::new();
    let mut pending = vec![object];
    while let Some(name) = pending.pop() {
        if let Some(object) = held.get(&name) {
            pending.extend(prodrome::event::parents_of(object));
            past.insert(name, object.clone());
        }
    }
    past
}

/// One object of `held`, where there is one.
fn one_of(held: &Objects, pick: &Index) -> Option<Hash> {
    let names: Vec<Hash> = held.keys().copied().collect();
    (!names.is_empty()).then(|| *pick.get(&names))
}

/// What a receipt of `arriving` by a replica that held `before` must do:
/// take the union where it holds one history, and take nothing where it
/// holds two.
fn received<T: std::fmt::Debug>(
    before: &Objects,
    arriving: &Objects,
    after: &Objects,
    answer: &Result<T, ProdromeError>,
) -> Result<(), TestCaseError> {
    let mut union = before.clone();
    union.extend(arriving.clone());
    if histories(&union).len() > 1 {
        let refused = answer.as_ref().map_err(ToString::to_string);
        let named = matches!(&refused, Err(text) if text.contains("second history"));
        prop_assert!(named, "refused as a second history: {refused:?}");
        prop_assert_eq!(after, before, "nothing is taken");
    } else {
        prop_assert!(answer.is_ok(), "one history joins: {answer:?}");
        prop_assert_eq!(after, &union, "the join (law 35)");
    }
    Ok(())
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 284: for any script over a store on disk, a store in memory and an
    /// overlay, none of which names a genesis, each holds at most one
    /// history after each step. A receipt whose objects belong to the
    /// history held, or that arrives in an empty replica, takes the union. A
    /// receipt that begins a second history is refused, and the replica
    /// does not change. An append into an empty replica is refused, and the
    /// refusal tells a copy to receive first. A store that names a genesis
    /// takes the union of all of them.
    #[test]
    fn law_284_a_store_of_one_history_takes_no_second_one(
        (shared, mine, theirs) in two_writers(),
        steps in prop::collection::vec(a_step(), 1..24),
    ) {
        let events: Vec<Event> = [shared, mine, theirs].concat();
        let scratch = Scratch::new("one-history");
        let disk = scratch.store("disk");
        let memory = Memory::default();
        let beneath = Memory::default();
        let overlay = Overlay::new(&beneath);
        let at = |place: Place| -> &dyn Replica<Event> {
            match place {
                Place::Disk => &disk,
                Place::Memory => &memory,
                Place::Overlay => &overlay,
            }
        };
        for step in &steps {
            match step {
                Step::Begin(to, which) => {
                    let (_, object) = beginnings()[*which].clone();
                    let arriving = Objects::from([(seal_hash(&object), object.clone())]);
                    let before = objects(at(*to));
                    let answer = at(*to).put(object);
                    received(&before, &arriving, &objects(at(*to)), &answer)?;
                }
                Step::Append(to, event) => {
                    let before = objects(at(*to));
                    let Some(event) = (!events.is_empty()).then(|| event.get(&events)) else {
                        continue;
                    };
                    let answer = at(*to).append(event.clone());
                    if before.is_empty() {
                        let text = answer.expect_err("no history to write into").to_string();
                        prop_assert!(text.contains("receive that store's objects first"), "{}", text);
                        prop_assert!(objects(at(*to)).is_empty());
                    } else {
                        prop_assert!(answer.is_ok(), "{answer:?}");
                    }
                }
                Step::Sync(from, to) => {
                    let (arriving, before) = (objects(at(*from)), objects(at(*to)));
                    let answer = sync(at(*from), at(*to), Sender::Stranger);
                    received(&before, &arriving, &objects(at(*to)), &answer)?;
                }
                Step::Accept(from, to, one) => {
                    let (held, before) = (objects(at(*from)), objects(at(*to)));
                    let Some(one) = one_of(&held, one) else { continue };
                    let answer = accept(at(*from), at(*to), [one].into(), Sender::Stranger);
                    received(&before, &with_its_past(&held, one), &objects(at(*to)), &answer)?;
                }
                Step::Put(from, to, one) => {
                    let (held, before) = (objects(at(*from)), objects(at(*to)));
                    let Some(one) = one_of(&held, one) else { continue };
                    let answer = at(*to).put(held[&one].clone());
                    let rests = prodrome::event::parents_of(&held[&one])
                        .iter()
                        .all(|parent| before.contains_key(parent));
                    if rests {
                        let arriving = Objects::from([(one, held[&one].clone())]);
                        received(&before, &arriving, &objects(at(*to)), &answer)?;
                    } else {
                        prop_assert_eq!(answer.is_ok(), before.contains_key(&one));
                        prop_assert_eq!(&objects(at(*to)), &before);
                    }
                }
                Step::Admit(from, one) => {
                    let (held, before) = (objects(at(*from)), objects(&disk));
                    let Some(one) = one_of(&held, one) else { continue };
                    let arriving = with_its_past(&held, one);
                    let unit = Group::new(arriving.keys().copied().collect())
                        .map_or(Unit::One(one), Unit::Group);
                    let prints = arriving
                        .iter()
                        .map(|(name, object)| (*name, canonical_envelope(object)))
                        .collect();
                    let answer = disk.admit(&prints, unit, Sender::Stranger).expect("judged");
                    let mut union = before.clone();
                    union.extend(arriving);
                    if histories(&union).len() > 1 {
                        let Admission::Refused(refused) = answer else {
                            return Err(TestCaseError::fail("a second history is admitted"));
                        };
                        let Why::SecondHistory { held, arriving } = refused.why else {
                            return Err(TestCaseError::fail(format!("{:?}", refused.why)));
                        };
                        prop_assert_ne!(begun_by(&held), begun_by(&arriving));
                        prop_assert_eq!(&objects(&disk), &before);
                    } else {
                        // A stranger's event dated before one that it rests
                        // on is refused for its date, and for nothing else.
                        let after = match &answer {
                            Admission::Taken(_) => &union,
                            Admission::Refused(refused) => {
                                let dated = matches!(
                                    &refused.why,
                                    Why::Found { finding, .. }
                                        if matches!(**finding, Finding::Dated { .. })
                                );
                                prop_assert!(dated, "{:?}", refused.why);
                                &before
                            }
                        };
                        prop_assert_eq!(&objects(&disk), after);
                    }
                }
                Step::Flush => {
                    let whole = objects(&overlay);
                    overlay.flush().expect("the overlay's history is its base's");
                    prop_assert_eq!(&objects(&beneath), &whole);
                }
            }
            for place in PLACES {
                let held = histories(&objects(at(place)));
                prop_assert!(held.len() <= 1, "{place:?} holds {held:?} after {step:?}");
            }
        }
        // The union of several histories is taken where the store names one.
        let named = seal_hash(&beginnings()[0].1);
        let several = Memory::default().in_genesis(named);
        let mut union = Objects::new();
        for place in PLACES {
            sync(at(place), &several, Sender::Stranger).expect("a named store takes each history");
            union.extend(objects(at(place)));
        }
        prop_assert_eq!(objects(&several), union);
    }
}

/// `init` begins a history, and a handle that names a genesis writes into
/// one that exists. So `init` through that handle is refused, and the
/// refusal tells the copy to receive the genesis.
#[test]
fn init_is_refused_where_the_handle_names_a_genesis() {
    let scratch = Scratch::new("named-init");
    let named = seal_hash(&beginnings()[0].1);
    let copy = scratch.store("copy").in_genesis(named);
    let refused = copy
        .init("list")
        .expect_err("a new genesis is not the named one");
    assert!(
        refused.to_string().contains("receive that genesis first"),
        "{refused}"
    );
    assert!(objects(&copy).is_empty());

    copy.put(beginnings()[0].1.clone())
        .expect("the named genesis arrives");
    copy.append(mk_created("alpha", moment(1), "ada", "", "").expect("an event"))
        .expect("the copy writes");
}

/// A store can hold two histories, because another program joined its files.
/// It still receives an object that begins no other history, and it refuses a
/// third history.
#[test]
fn a_store_that_holds_two_histories_receives_what_begins_none() {
    let scratch = Scratch::new("two-held");
    let [(_, shared), (_, other), (_, legacy), _] = beginnings();
    let named = seal_hash(&shared);
    let both = scratch.store("both").in_genesis(named);
    both.put(shared).expect("one history");
    both.put(other).expect("another history");
    let from = Memory::default().in_genesis(named);
    sync(&both, &from, Sender::Stranger).expect("syncs");
    let written = from
        .append(mk_created("alpha", moment(1), "ada", "", "").expect("an event"))
        .expect("writes");

    let unnamed = scratch.store("both");
    accept(&from, &unnamed, [written].into(), Sender::Stranger).expect("no history begins");
    let refused = unnamed.put(legacy).expect_err("a third history");
    assert!(refused.to_string().contains("second history"), "{refused}");
}
