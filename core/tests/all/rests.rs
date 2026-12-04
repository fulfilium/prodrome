//! Law 139 (SPEC §9): the frontier that `Rests` keeps for each entity, as
//! objects are held and forgotten, is the frontier computed from the objects
//! held.
//!
//! The specification is the definition: this file computes the frontier of
//! an entity from the set of held objects alone, with no index. A world is
//! a pool of objects, each with an entity and the names that it rests on.
//! A name can be a name outside the pool, the name of the object itself, or
//! a name that makes a cycle, because `Rests` takes any names. A script
//! holds and forgets the objects of the pool in any order, and after each
//! step every frontier, the tips, the names awaited and the objects above a
//! set of names are compared with the specification.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::{Frontier, Rests};
use prodrome::event::Hash;
use proptest::prelude::*;

/// The objects of the pool, and the names outside it that an object can
/// rest on.
const POOL: usize = 8;
const OUTSIDE: usize = 4;
const ENTITIES: u8 = 3;

/// The entity and the names (as indices) of each object of the pool.
type World = Vec<(u8, BTreeSet<usize>)>;

#[derive(Debug, Clone)]
enum Step {
    Hold(usize),
    Forget(usize),
}

fn name(at: usize) -> Hash {
    Hash::of_bytes(&[u8::try_from(at).expect("a small pool")])
}

fn a_world() -> impl Strategy<Value = World> {
    prop::collection::vec(
        (
            0..ENTITIES,
            prop::collection::btree_set(0..POOL + OUTSIDE, 0..4),
        ),
        POOL,
    )
}

fn a_script() -> impl Strategy<Value = Vec<Step>> {
    prop::collection::vec(
        prop_oneof![
            (0..POOL).prop_map(Step::Hold),
            (0..POOL).prop_map(Step::Forget),
        ],
        0..80,
    )
}

/// The frontier of `entity`, from the objects `held` alone.
fn specified(world: &World, held: &BTreeSet<usize>, entity: u8) -> Frontier {
    let mine: Vec<usize> = held
        .iter()
        .copied()
        .filter(|&object| world[object].0 == entity)
        .collect();
    let lacks: BTreeSet<Hash> = mine
        .iter()
        .flat_map(|&object| &world[object].1)
        .filter(|&&parent| !held.contains(&parent))
        .map(|&parent| name(parent))
        .collect();
    if lacks.is_empty() {
        Frontier::Heads(
            mine.into_iter()
                .filter(|object| !held.iter().any(|&over| world[over].1.contains(object)))
                .map(name)
                .collect(),
        )
    } else {
        Frontier::Lacks(lacks)
    }
}

/// The held objects that rest on a name of `seeds`, directly or through
/// other held objects, found by repeating the one step until it adds none.
fn above_of(world: &World, held: &BTreeSet<usize>, seeds: &BTreeSet<usize>) -> BTreeSet<usize> {
    let mut found = BTreeSet::new();
    loop {
        let more: BTreeSet<usize> = held
            .iter()
            .copied()
            .filter(|&object| {
                world[object]
                    .1
                    .iter()
                    .any(|parent| seeds.contains(parent) || found.contains(parent))
            })
            .collect();
        if more == found {
            return found;
        }
        found = more;
    }
}

fn agrees(
    rests: &Rests<u8>,
    world: &World,
    held: &BTreeSet<usize>,
    seeds: &BTreeSet<usize>,
) -> Result<(), TestCaseError> {
    for entity in 0..ENTITIES {
        prop_assert_eq!(
            rests.frontier(&entity),
            specified(world, held, entity),
            "the frontier of entity {}",
            entity
        );
    }
    let tips: BTreeSet<Hash> = held
        .iter()
        .filter(|object| !held.iter().any(|&over| world[over].1.contains(object)))
        .map(|&object| name(object))
        .collect();
    prop_assert_eq!(rests.tips(), tips);
    for at in 0..POOL + OUTSIDE {
        let awaited = !held.contains(&at) && held.iter().any(|&over| world[over].1.contains(&at));
        prop_assert_eq!(rests.awaited(&name(at)), awaited, "awaited {}", at);
    }
    let seed_names: Vec<Hash> = seeds.iter().map(|&at| name(at)).collect();
    prop_assert_eq!(
        rests.above(&seed_names),
        above_of(world, held, seeds)
            .into_iter()
            .map(name)
            .collect::<BTreeSet<_>>()
    );
    Ok(())
}

proptest! {
    #![proptest_config(common::cases::cases(256))]

    /// Law 139: after each hold or forget of a script, the kept frontier of
    /// each entity, the tips, the awaited names and the objects above a set
    /// of names are those computed from the objects held. The law is over
    /// sequences, so it runs at 20,000 cases before a change to `Rests`.
    #[test]
    fn the_kept_frontier_is_the_frontier_of_what_is_held(
        world in a_world(),
        script in a_script(),
        seeds in prop::collection::btree_set(0..POOL + OUTSIDE, 0..3),
    ) {
        let mut rests: Rests<u8> = Rests::new();
        let mut held: BTreeSet<usize> = BTreeSet::new();
        agrees(&rests, &world, &held, &seeds)?;
        for step in script {
            match step {
                Step::Hold(object) => {
                    let (entity, parents) = &world[object];
                    rests.hold(*entity, name(object), parents.iter().map(|&at| name(at)));
                    held.insert(object);
                }
                Step::Forget(object) => {
                    rests.forget(&name(object));
                    held.remove(&object);
                }
            }
            agrees(&rests, &world, &held, &seeds)?;
        }
    }

    /// Law 139: the index after holds is the same value in every order of
    /// the holds, as far as a reader sees it: two orders of the same
    /// objects give the same frontier of each entity.
    #[test]
    fn the_order_of_the_holds_does_not_show(
        world in a_world(),
        order in Just((0..POOL).collect::<Vec<_>>()).prop_shuffle(),
    ) {
        let hold = |order: &[usize]| {
            let mut rests: Rests<u8> = Rests::new();
            for &object in order {
                let (entity, parents) = &world[object];
                rests.hold(*entity, name(object), parents.iter().map(|&at| name(at)));
            }
            rests
        };
        let (shuffled, sorted) = (hold(&order), hold(&(0..POOL).collect::<Vec<_>>()));
        let frontiers = |rests: &Rests<u8>| -> BTreeMap<u8, Frontier> {
            (0..ENTITIES).map(|entity| (entity, rests.frontier(&entity))).collect()
        };
        prop_assert_eq!(frontiers(&shuffled), frontiers(&sorted));
        prop_assert_eq!(shuffled.tips(), sorted.tips());
    }
}

/// An entity whose object rests on a name that is not held has no heads, and
/// has them once the name is held.
#[test]
fn a_missing_name_turns_the_heads_into_what_the_entity_lacks() {
    let (genesis, change) = (name(0), name(1));
    let mut rests: Rests<&str> = Rests::new();
    rests.hold("ada", change.clone(), [genesis.clone()]);
    assert_eq!(
        rests.frontier(&"ada"),
        Frontier::Lacks([genesis.clone()].into())
    );
    rests.hold("ada", genesis, []);
    assert_eq!(rests.frontier(&"ada"), Frontier::Heads([change].into()));
    assert_eq!(rests.frontier(&"bob"), Frontier::Heads(BTreeSet::new()));
}
