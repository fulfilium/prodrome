//! SPEC laws 134 to 136: the one list of several stores (§6.8).
//!
//! The generator draws one to three stores. Each store is a log of todos
//! whose keys the other stores use too (`common::TODOS`), and revises whose
//! functions read a todo of another store by its genesis. Each store is
//! served by one or two addresses: copies that hold a shared prefix of its
//! log and then diverge. An extra address can hold two stores at once, so
//! that two stores become one through it. Each address has a pin: any
//! store, its own genesis, or a genesis that it does not hold. The laws are
//! over the order of the addresses, so law 135 runs at 20,000 cases before a
//! change to the join.

use std::collections::BTreeSet;
use std::sync::Arc;

use crate::common;

use common::terms::ok;
use common::Event;
use prodrome::dag::Dag;
use prodrome::event::{mk_created, mk_sealed, seal_hash, Actor, Hash};
use prodrome::fpl::{self, Library, Node, Prodrome};
use prodrome::join::{self, Address, Grouped, Line, Listed, Listing, Pin, Placed, Wait};
use prodrome::policy::Untrusted;
use prodrome::view;
use proptest::prelude::*;

use crate::nest_histories::{dag, union};
use crate::sets::{an_across, copies, genesis, member, revise_across, two_copies, Across, Copies};

/// Which store an address expects.
#[derive(Debug, Clone, Copy)]
enum Pinned {
    Any,
    Own,
    Wrong,
}

/// One address as drawn: the store it serves, which of the store's two
/// copies, and its pin. Store `None` is the address that holds the first
/// copies of stores 0 and 1 together.
#[derive(Debug, Clone, Copy)]
struct Drawn {
    store: Option<usize>,
    copy: usize,
    pinned: Pinned,
}

/// The stores, the revises across them, and the addresses, in the order in
/// which a host gives them.
#[derive(Debug, Clone)]
struct World {
    stores: Vec<Copies>,
    across: Vec<Across>,
    addresses: Vec<Drawn>,
}

fn a_pinned() -> impl Strategy<Value = Pinned> {
    prop_oneof![
        4 => Just(Pinned::Any),
        2 => Just(Pinned::Own),
        1 => Just(Pinned::Wrong),
    ]
}

/// The addresses of `stores` stores: each store's first copy, its second
/// copy or not, and the address of two stores where there are two.
fn some_addresses(stores: usize) -> impl Strategy<Value = Vec<Drawn>> {
    (
        prop::collection::vec((any::<bool>(), a_pinned(), a_pinned()), stores..=stores),
        any::<bool>(),
        a_pinned(),
    )
        .prop_map(move |(each, both, pinned)| {
            let mut drawn = Vec::new();
            for (n, (second, first_pin, second_pin)) in each.into_iter().enumerate() {
                drawn.push(Drawn {
                    store: Some(n),
                    copy: 0,
                    pinned: first_pin,
                });
                if second {
                    drawn.push(Drawn {
                        store: Some(n),
                        copy: 1,
                        pinned: second_pin,
                    });
                }
            }
            if both && stores > 1 {
                drawn.push(Drawn {
                    store: None,
                    copy: 0,
                    pinned,
                });
            }
            drawn
        })
}

fn a_world() -> impl Strategy<Value = World> {
    prop::collection::vec(copies(), 1..=3).prop_flat_map(|stores| {
        let n = stores.len();
        (
            Just(stores),
            prop::collection::vec(an_across(n), 0..8),
            some_addresses(n).prop_shuffle(),
        )
            .prop_map(|(stores, across, addresses)| World {
                stores,
                across,
                addresses,
            })
    })
}

/// The world, built: each store's two copies, and its genesis.
struct Built {
    geneses: Vec<String>,
    copies: Vec<[crate::nest_histories::Sub<Event>; 2]>,
}

fn build(world: &World) -> Built {
    let geneses: Vec<String> = (0..world.stores.len())
        .map(|n| genesis(&member(n, &[])))
        .collect();
    let copies = world
        .stores
        .iter()
        .enumerate()
        .map(|(n, copies)| {
            let (events, sides): (Vec<Event>, Vec<bool>) = world
                .across
                .iter()
                .filter(|across| across.from == n)
                .map(|across| (revise_across(across, &geneses), across.side))
                .unzip();
            two_copies(n, copies, &events, &sides)
        })
        .collect();
    Built { geneses, copies }
}

fn hash(text: &str) -> Hash {
    Hash::new(text).expect("a genesis's name")
}

/// The objects of one drawn address, with its pin.
fn address(built: &Built, drawn: &Drawn) -> Address<Event> {
    let (held, own): (Arc<Dag<Event>>, String) = match drawn.store {
        Some(n) => (
            dag(&built.copies[n][drawn.copy].store),
            built.geneses[n].clone(),
        ),
        None => (
            dag(&union(&[&built.copies[0][0], &built.copies[1][0]])),
            built.geneses[1].clone(),
        ),
    };
    let pin = match drawn.pinned {
        Pinned::Any => Pin::Any,
        Pinned::Own => Pin::Genesis(hash(&own)),
        Pinned::Wrong => Pin::Genesis(hash(&"e".repeat(64))),
    };
    Address {
        dag: (*held).clone(),
        pin,
    }
}

fn addresses(built: &Built, drawn: &[Drawn]) -> Vec<Address<Event>> {
    drawn.iter().map(|drawn| address(built, drawn)).collect()
}

fn a_policy(trusting: bool) -> Untrusted {
    if trusting {
        Untrusted::none()
    } else {
        Untrusted::of([Actor::new("triage").expect("an actor")])
    }
}

/// The instants at which the laws read the list.
fn instants() -> [prodrome::literal::Datetime; 3] {
    [
        common::moment(common::WINDOW / 2),
        common::moment(common::WINDOW),
        common::far(),
    ]
}

/// The list of `grouped` at `t`.
fn listed(
    grouped: &Grouped<Event>,
    t: prodrome::literal::Datetime,
    policy: &Untrusted,
) -> Listed<Event> {
    join::list(grouped, t, policy).expect("a list")
}

/// A wait as an order of the addresses cannot change it: its kind, and the
/// node or the store and the key that it names.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Seen {
    Loaded(Node),
    Unheld(Node),
    Elsewhere(String, String),
}

fn seen(wait: &Wait, list: &Listed<Event>, grouped: &Grouped<Event>) -> Seen {
    match wait {
        Wait::Loaded { row } => Seen::Loaded(list.lines[*row].node()),
        Wait::Unheld { part, key } => Seen::Unheld(Node::new(
            grouped.parts[*part].prodrome.clone(),
            key.clone(),
        )),
        Wait::Elsewhere { store, entity } => Seen::Elsewhere(store.clone(), entity.clone()),
    }
}

/// A row as an order of the addresses cannot change it: its node, its
/// entry, its waits and the rows that wait on it.
fn row(
    line: &Line<Event>,
    list: &Listed<Event>,
    grouped: &Grouped<Event>,
) -> (Node, view::Entry<Event>, Vec<Seen>, Vec<Node>) {
    (
        line.node(),
        line.entry.clone(),
        line.waits
            .iter()
            .map(|wait| seen(wait, list, grouped))
            .collect(),
        line.by.iter().map(|at| list.lines[*at].node()).collect(),
    )
}

/// The objects of every address that `grouped` places in `store`, read as
/// one history.
fn nodes_of(
    drawn: &[Address<Event>],
    grouped: &Grouped<Event>,
    store: usize,
) -> Vec<prodrome::registers::Node<Event>> {
    let held: Dag<Event> = grouped.stores[store]
        .addresses()
        .flat_map(|at| drawn[at].dag.objects().clone())
        .collect();
    held.nodes().expect("a store's copies are down-sets")
}

proptest! {
    #![proptest_config(crate::common::cases::cases(48))]

    /// Law 134: the list keeps each store's items apart. For generated
    /// stores whose todos share keys, served by copies that diverge, and
    /// for addresses of any pins: no two rows have one node; each row's
    /// part holds the row's prodrome, and the part is listed; and the rows
    /// of each store are the rows that `view::entries_with` gives the
    /// union of that store's addresses, read through the set of the list,
    /// each with the same entry. So a store's todo never merges with a
    /// todo of the same key in another store, and with no reference
    /// across stores each store's rows read as the store alone.
    #[test]
    fn the_list_keeps_each_stores_items_apart(world in a_world(), trusting in any::<bool>()) {
        let built = build(&world);
        let policy = a_policy(trusting);
        let given = addresses(&built, &world.addresses);
        let grouped = join::group(given.clone());
        for t in instants() {
            let list = listed(&grouped, t, &policy);
            let nodes: BTreeSet<Node> = list.lines.iter().map(Line::node).collect();
            prop_assert_eq!(nodes.len(), list.lines.len(), "two rows have one node");
            for line in &list.lines {
                let part = &grouped.parts[line.part];
                prop_assert_eq!(&part.prodrome, &line.node().prodrome);
                prop_assert_eq!(part.listing, Listing::Listed);
            }
            let mut expected = 0;
            for store in 0..grouped.stores.len() {
                let alone = view::entries_with(
                    &nodes_of(&given, &grouped, store),
                    &Library::new(),
                    t,
                    &policy,
                    &list.set,
                )
                .expect("a view");
                expected += alone.len();
                for entry in alone {
                    let line = list
                        .lines
                        .iter()
                        .find(|line| line.entry.genesis == entry.genesis && line.entry.key == entry.key);
                    prop_assert_eq!(line.map(|line| &line.entry), Some(&entry));
                }
            }
            prop_assert_eq!(list.lines.len(), expected);
        }
    }

    /// Law 135: the list does not depend on the order of its addresses. For
    /// every permutation of the addresses, the rows are the same rows in
    /// the same order, each with the same node, entry, waits and rows that
    /// wait on it; each address is placed alike, into the store that holds
    /// the same addresses, or nowhere with the same geneses held; and the
    /// stores split into the same prodromes, each with the same objects and
    /// the same listing.
    #[test]
    fn the_list_does_not_depend_on_the_order_of_its_addresses(
        (world, order) in a_world().prop_flat_map(|world| {
            let order: Vec<usize> = (0..world.addresses.len()).collect();
            (Just(world), Just(order).prop_shuffle())
        }),
        trusting in any::<bool>(),
    ) {
        let built = build(&world);
        let policy = a_policy(trusting);
        let given = addresses(&built, &world.addresses);
        let moved: Vec<Address<Event>> = order.iter().map(|at| given[*at].clone()).collect();
        let (one, two) = (join::group(given), join::group(moved));
        // Address `order[i]` of the first list is address `i` of the second.
        let members = |grouped: &Grouped<Event>, store: usize, back: &dyn Fn(usize) -> usize| {
            grouped.stores[store].addresses().map(back).collect::<BTreeSet<usize>>()
        };
        for (i, first) in order.iter().enumerate() {
            match (&one.placed[*first], &two.placed[i]) {
                (Placed::In(a), Placed::In(b)) => prop_assert_eq!(
                    members(&one, *a, &|at| at),
                    members(&two, *b, &|at| order[at])
                ),
                (a, b) => prop_assert_eq!(a, b),
            }
        }
        let parts = |grouped: &Grouped<Event>| {
            grouped
                .parts
                .iter()
                .map(|part| (part.genesis.clone(), part.objects.clone(), part.listing == Listing::Listed))
                .collect::<BTreeSet<_>>()
        };
        prop_assert_eq!(parts(&one), parts(&two));
        for t in instants() {
            let (a, b) = (listed(&one, t, &policy), listed(&two, t, &policy));
            prop_assert_eq!(
                a.lines.iter().map(|line| row(line, &a, &one)).collect::<Vec<_>>(),
                b.lines.iter().map(|line| row(line, &b, &two)).collect::<Vec<_>>()
            );
        }
    }

    /// Law 136: a wait across stores resolves only when its store is
    /// loaded. For every list `L` of the stores' first copies and every
    /// store `j` that `L` lacks, let `L'` be `L` with `j`. Each row of `L`
    /// has the waits in `L'` that it has in `L`, in the same order, by the
    /// store and the key that each names. A wait on a todo of `j` is
    /// `Elsewhere` in `L`, and in `L'` it is `Loaded` exactly where `j` has a
    /// row of that key, and `Unheld` otherwise; every other wait is the
    /// same. A row whose function is the reference alone reads `∅` in `L`,
    /// and in `L'` reads the price of the row it waits on, where that row is
    /// loaded. In each list, a row's `by` holds exactly the rows whose waits
    /// name it as `Loaded`, in the list's order.
    #[test]
    fn a_wait_across_stores_resolves_only_when_its_store_is_loaded(
        world in a_world(),
        loaded in prop::collection::vec(any::<bool>(), 3..=3),
        trusting in any::<bool>(),
    ) {
        let built = build(&world);
        let policy = a_policy(trusting);
        let n = world.stores.len();
        let first = |stores: &[usize]| {
            join::group(
                stores
                    .iter()
                    .map(|store| address(&built, &Drawn { store: Some(*store), copy: 0, pinned: Pinned::Any }))
                    .collect(),
            )
        };
        let base: Vec<usize> = (0..n).filter(|store| loaded[*store]).collect();
        for j in (0..n).filter(|store| !loaded[*store]) {
            let mut more = base.clone();
            more.push(j);
            let target = Prodrome::Genesis(hash(&built.geneses[j]));
            let (fewer, all) = (first(&base), first(&more));
            for t in instants() {
                let (before, after) = (listed(&fewer, t, &policy), listed(&all, t, &policy));
                let waits = |line: &Line<Event>, list: &Listed<Event>, grouped: &Grouped<Event>| {
                    line.waits.iter().map(|wait| seen(wait, list, grouped)).collect::<Vec<Seen>>()
                };
                for list in [&before, &after] {
                    check_by(list)?;
                }
                for line in &before.lines {
                    let later = after
                        .lines
                        .iter()
                        .find(|other| other.node() == line.node())
                        .expect("a row of L is a row of L'");
                    let (was, now) = (waits(line, &before, &fewer), waits(later, &after, &all));
                    prop_assert_eq!(
                        was.iter().map(named).collect::<Vec<_>>(),
                        now.iter().map(named).collect::<Vec<_>>()
                    );
                    for (wait, again) in was.iter().zip(&now) {
                        let (store, key) = named(wait);
                        if store != built.geneses[j] {
                            prop_assert_eq!(wait, again);
                            continue;
                        }
                        prop_assert!(matches!(wait, Seen::Elsewhere(..)), "{:?} with {} not loaded", wait, j);
                        let node = Node::new(target.clone(), key.clone());
                        let row = after.lines.iter().find(|other| other.node() == node);
                        match row {
                            Some(_) => prop_assert_eq!(again, &Seen::Loaded(node.clone())),
                            None => prop_assert_eq!(again, &Seen::Unheld(node.clone())),
                        }
                        let alone = ok(fpl::mk_ref_in(built.geneses[j].clone(), key));
                        if line.entry.spec() == &alone {
                            prop_assert_eq!(line.entry.value().ok(), Some(None));
                            if let Some(row) = row {
                                prop_assert_eq!(later.entry.value().ok(), row.entry.value().ok());
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The store and the key that a wait names: a genesis by its hex, a
/// qualifier as the term holds it, and the legacy chain as the empty text.
fn named(wait: &Seen) -> (String, String) {
    match wait {
        Seen::Loaded(node) | Seen::Unheld(node) => (
            match &node.prodrome {
                Prodrome::Genesis(genesis) => genesis.as_str().to_owned(),
                Prodrome::Legacy => String::new(),
            },
            node.key.clone(),
        ),
        Seen::Elsewhere(store, entity) => (store.clone(), entity.clone()),
    }
}

/// Each row's `by` holds exactly the rows whose waits name it as `Loaded`,
/// in the list's order, and each `Loaded` wait names a row.
fn check_by(list: &Listed<Event>) -> Result<(), TestCaseError> {
    for (at, line) in list.lines.iter().enumerate() {
        let by: Vec<usize> = list
            .lines
            .iter()
            .enumerate()
            .filter(|(_, other)| other.waits.contains(&Wait::Loaded { row: at }))
            .map(|(waiting, _)| waiting)
            .collect();
        prop_assert_eq!(&line.by, &by);
        for wait in &line.waits {
            if let Wait::Loaded { row } = wait {
                prop_assert!(*row < list.lines.len());
            }
        }
    }
    Ok(())
}

/// A legacy chain of `todos`, each created at its own minute and sealed on
/// the object before it, beginning with `first`.
fn legacy(first: &str, todos: &[&str]) -> Dag<Event> {
    let mut prev: Option<Hash> = None;
    let mut objects = Vec::new();
    for (minute, todo) in std::iter::once(&first).chain(todos).enumerate() {
        let at = common::moment(60 * i64::try_from(minute).expect("few todos"));
        let created: Event = common::ok(mk_created(todo, at, "ada", "a todo", ""));
        let object = mk_sealed(prev.clone(), created);
        let name = seal_hash(&object);
        prev = Some(name.clone());
        objects.push((name, object));
    }
    objects.into_iter().collect()
}

/// §6, item 8: a reader reads every legacy object as one prodrome, so where
/// two stores of a list hold a legacy chain, the list shows neither, and
/// lists none of their rows. One legacy chain at two addresses is one store,
/// and the list shows it beside a store that begins with a genesis.
#[test]
fn the_list_shows_no_legacy_chain_beside_another() {
    let one = legacy("a", &["b"]);
    let two = legacy("c", &["a"]);
    // The first object of `one` alone: a copy of `one` that lacks its last
    // write.
    let prefix = legacy("a", &[]);
    assert!(prefix
        .objects()
        .keys()
        .all(|name| one.objects().contains_key(name)));
    let created: Event = common::ok(mk_created("a", common::moment(60), "ada", "a todo", ""));
    let begun = (*dag(&member(0, &[created]).store)).clone();
    let any = |dag: &Dag<Event>| Address {
        dag: dag.clone(),
        pin: Pin::Any,
    };
    let rows = |grouped: &Grouped<Event>| {
        listed(grouped, common::far(), &a_policy(true))
            .lines
            .iter()
            .map(Line::node)
            .collect::<BTreeSet<Node>>()
    };

    let apart = join::group(vec![any(&one), any(&two), any(&begun)]);
    let legacies: Vec<Listing> = apart
        .parts
        .iter()
        .filter(|part| part.prodrome == Prodrome::Legacy)
        .map(|part| part.listing)
        .collect();
    assert_eq!(legacies, [Listing::BesideLegacy, Listing::BesideLegacy]);
    let theirs = Prodrome::Genesis(hash(&genesis(&member(0, &[]))));
    assert_eq!(rows(&apart), [Node::new(theirs.clone(), "a")].into());

    let together = join::group(vec![any(&prefix), any(&begun), any(&one)]);
    assert_eq!(together.stores.len(), 2);
    assert_eq!(together.stores[0].addresses().collect::<Vec<_>>(), [0, 2]);
    assert!(together
        .parts
        .iter()
        .all(|part| part.listing == Listing::Listed));
    assert_eq!(
        rows(&together),
        [
            Node::new(Prodrome::Legacy, "a"),
            Node::new(Prodrome::Legacy, "b"),
            Node::new(theirs, "a"),
        ]
        .into()
    );
}
