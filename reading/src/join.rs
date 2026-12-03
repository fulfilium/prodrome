//! The one list of several stores (SPEC §6.8): what a page reads when it
//! shows the items of several stores together.
//!
//! A host loads each store from an ADDRESS, a place that serves the store's
//! objects, such as a URL. The host checks the objects of each address on
//! their own, and gives this module what the check kept: a DAG that holds
//! its largest down-set (law 40). Then:
//!
//! 1. [`group`] puts the addresses that share a prodrome into one store,
//!    and splits each store into its prodromes. A prodrome is named by its
//!    genesis, and a legacy chain by its least root (SPEC §3).
//! 2. [`list`] reads every prodrome that the list shows, together, with
//!    [`view::read_with`]. Each row is the entry of one entity of one
//!    prodrome, so the items of two stores never merge, whatever their keys.
//!    The rows are in the list order of SPEC §6.7, and each row names its
//!    prodrome. Each wait of a row is a row of the list, a key that a
//!    prodrome of the list does not hold, or a store that the list does not
//!    hold ([`Wait`]).
//!
//! Neither step depends on the order of the addresses, except that a store
//! lists its addresses in the order given (law 133).

use std::collections::{BTreeMap, BTreeSet};

use prodrome_dag::dag::Dag;
use prodrome_dag::policy::Policy;
use prodrome_dag::registers::Genesis;
use prodrome_data::event::Hash;
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_data::schema::Schema;
use prodrome_fpl::fpl::{self, Lack, Node, Prodrome, Stores};

use crate::fold;
use crate::schema::{Bind, History, Row};
use crate::sides::Sided;
use crate::view::{self, Entry};
use crate::waits::{self, On};

/// Which store the person who wrote an address expects to find there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pin {
    /// Any store.
    Any,
    /// The store that holds this genesis: for a legacy chain, its least root.
    Genesis(Hash),
}

/// One address of a list: what the host's check of its objects kept, and
/// the store that the address is expected to hold.
#[derive(Debug, Clone)]
pub struct Address<E> {
    pub dag: Dag<E>,
    pub pin: Pin,
}

/// Where an address goes in the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Placed {
    /// Into the store of this index in [`Grouped::stores`].
    In(usize),
    /// Nowhere: the address does not hold `wanted`, the genesis of its pin.
    /// `held` is the genesis of each prodrome that it holds.
    Unpinned { wanted: Hash, held: BTreeSet<Hash> },
}

/// One store of the list: the indices of the addresses that hold it, in
/// ascending order. Two addresses are in one store when they hold a
/// prodrome in common, directly or through other addresses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    /// The first address, which names the store.
    pub first: usize,
    /// The other addresses.
    pub others: Vec<usize>,
}

impl Store {
    /// Every address of the store, in ascending order.
    pub fn addresses(&self) -> impl Iterator<Item = usize> + '_ {
        std::iter::once(self.first).chain(self.others.iter().copied())
    }
}

/// Whether the list shows the rows of a prodrome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Listing {
    Listed,
    /// The prodrome is a legacy chain, and another store of the list holds
    /// another legacy chain. A reader reads every legacy object as one
    /// prodrome, so the list cannot keep the items of two legacy chains
    /// apart, and it shows neither.
    BesideLegacy,
}

/// One prodrome of a store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The index of the store in [`Grouped::stores`].
    pub store: usize,
    /// The genesis of the prodrome: for a legacy chain, its least root.
    pub genesis: Hash,
    pub prodrome: Prodrome,
    /// The objects on which the prodrome's heads rest, its heads included.
    pub objects: BTreeSet<Hash>,
    pub listing: Listing,
}

/// The addresses, grouped: [`group`]'s answer.
#[derive(Debug, Clone)]
pub struct Grouped<E> {
    /// One for each address, in the order of the addresses given.
    pub placed: Vec<Placed>,
    /// In the order of each store's first address.
    pub stores: Vec<Store>,
    /// Each store's prodromes, in the order of the stores, and in the order
    /// of their geneses within a store.
    pub parts: Vec<Part>,
    /// Every object of every listed part, held once.
    pub union: Dag<E>,
}

/// The addresses, grouped into stores and split into prodromes.
///
/// An address with a pin of a genesis that it does not hold is in no store.
/// Each other address joins every store with which it shares a prodrome,
/// and those stores become one. A store holds the union of its addresses'
/// objects, so where two copies of a store differ, the store holds every
/// object that either copy holds.
pub fn group<E: Schema>(addresses: Vec<Address<E>>) -> Grouped<E> {
    let mut placed: Vec<(usize, Placed)> = Vec::with_capacity(addresses.len());
    // Each component: the geneses that it holds, its store, its objects.
    let mut components: Vec<(BTreeSet<Hash>, Store, Dag<E>)> = Vec::new();
    for (at, Address { dag, pin }) in addresses.into_iter().enumerate() {
        let held = dag.geneses();
        if let Pin::Genesis(wanted) = pin {
            if !held.contains(&wanted) {
                placed.push((at, Placed::Unpinned { wanted, held }));
                continue;
            }
        }
        let (joined, apart): (Vec<_>, Vec<_>) = components
            .into_iter()
            .partition(|(geneses, _, _)| !geneses.is_disjoint(&held));
        // Every component met so far holds only earlier addresses, so the
        // first address of the joined store is the least first address of
        // the stores that it joins, and `at` where it joins none.
        let first = joined
            .iter()
            .map(|(_, store, _)| store.first)
            .min()
            .unwrap_or(at);
        let mut geneses = held;
        let mut all = vec![at];
        let mut objects = dag;
        for (held, store, dag) in joined {
            geneses.extend(held);
            all.extend(store.addresses());
            objects.extend(dag.objects().clone());
        }
        all.sort_unstable();
        all.retain(|address| *address != first);
        let component = (geneses, Store { first, others: all }, objects);
        components = apart;
        components.push(component);
    }
    components.sort_by_key(|(_, store, _)| store.first);
    for (at, (_, store, _)) in components.iter().enumerate() {
        placed.extend(store.addresses().map(|address| (address, Placed::In(at))));
    }
    placed.sort_by_key(|(at, _)| *at);
    // Each store's prodromes: the genesis of each, and its registers' key,
    // `None` for a legacy chain.
    let prodromes: Vec<(usize, Hash, Genesis)> = components
        .iter()
        .enumerate()
        .flat_map(|(store, (_, _, dag))| {
            dag.geneses().into_iter().map(move |genesis| {
                let key = dag.key(&genesis);
                (store, genesis, key)
            })
        })
        .collect();
    let legacies = prodromes.iter().filter(|(_, _, key)| key.is_none()).count();
    let parts: Vec<Part> = prodromes
        .into_iter()
        .map(|(store, genesis, key)| {
            let dag = &components[store].2;
            Part {
                store,
                genesis,
                prodrome: fold::prodrome_of(key.as_ref()),
                objects: dag.closure(dag.tips_in(&key)),
                listing: match key {
                    None if legacies > 1 => Listing::BesideLegacy,
                    Some(_) | None => Listing::Listed,
                },
            }
        })
        .collect();
    let listed: BTreeSet<&Hash> = parts
        .iter()
        .filter(|part| part.listing == Listing::Listed)
        .flat_map(|part| &part.objects)
        .collect();
    let union = components
        .iter()
        .flat_map(|(_, _, dag)| dag.objects())
        .filter(|(name, _)| listed.contains(name))
        .map(|(name, object)| (name.clone(), object.clone()))
        .collect();
    Grouped {
        placed: placed.into_iter().map(|(_, place)| place).collect(),
        stores: components.into_iter().map(|(_, store, _)| store).collect(),
        parts,
        union,
    }
}

/// What a reference in force of a row of the list names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wait {
    /// A row of the list, by its index in [`Listed::lines`]: the wait
    /// resolves.
    Loaded { row: usize },
    /// A key that a listed part, by its index in [`Grouped::parts`], does
    /// not hold.
    Unheld { part: usize, key: String },
    /// A store that the list does not hold: the reference reads `∅`
    /// (law 41). `store` is the qualifier as the term holds it.
    Elsewhere { store: String, entity: String },
}

/// One row of the list.
#[derive(Debug, Clone, PartialEq)]
pub struct Line<E: Row> {
    /// The index of the row's prodrome in [`Grouped::parts`].
    pub part: usize,
    pub entry: Entry<E>,
    /// The references in force of the row's function at the instant of the
    /// list, each once, in the order of [`waits::on`].
    pub waits: Vec<Wait>,
    /// The indices in [`Listed::lines`] of the rows whose waits name this
    /// row as [`Wait::Loaded`], in ascending order.
    pub by: Vec<usize>,
}

impl<E: Row + Bind> Line<E> {
    /// The node of the row: its prodrome and its key.
    #[must_use]
    pub fn node(&self) -> Node {
        Node::new(
            fold::prodrome_of(self.entry.genesis.as_ref()),
            self.entry.key.as_ref(),
        )
    }
}

/// The rows of the list, and the set of stores that their prices read.
#[derive(Debug, Clone, PartialEq)]
pub struct Listed<E: Row> {
    pub set: Stores,
    pub lines: Vec<Line<E>>,
}

/// Every entity of every listed prodrome of `grouped`, at `t` under
/// `policy`, in the list order of SPEC §6.7.
///
/// The rows are the entries of [`view::read_with`] over the union of the
/// listed prodromes, so each row's price reads every listed prodrome, and a
/// qualified reference to a listed prodrome reads its entity (law 41). An
/// entity of a prodrome that the list does not show has no row.
///
/// # Errors
///
/// Returns an error where the union does not order ([`Dag::nodes`]), or
/// where [`fold::flatten`] cannot build a function.
pub fn list<E>(
    grouped: &Grouped<E>,
    t: Datetime,
    policy: &impl Policy<E::Side>,
) -> Result<Listed<E::Side>, ProdromeError>
where
    E: Sided<Side: Row + History + Bind>,
{
    let (nodes, bodies) = E::sides(grouped.union.nodes()?);
    let view::Read { set, mut entries } =
        view::read_with(&nodes, &bodies, t, policy, &Stores::new())?;
    entries.sort_by(view::list_order);
    let parts: BTreeMap<&Prodrome, usize> = grouped
        .parts
        .iter()
        .enumerate()
        .filter(|(_, part)| part.listing == Listing::Listed)
        .map(|(at, part)| (&part.prodrome, at))
        .collect();
    let rows: Vec<(usize, Entry<E::Side>)> = entries
        .into_iter()
        .filter_map(|entry| {
            let home = fold::prodrome_of(entry.genesis.as_ref());
            parts.get(&home).map(|part| (*part, entry))
        })
        .collect();
    let held: BTreeMap<Node, usize> = rows
        .iter()
        .enumerate()
        .map(|(row, (_, entry))| {
            let node = Node::new(
                fold::prodrome_of(entry.genesis.as_ref()),
                entry.key.as_ref(),
            );
            (node, row)
        })
        .collect();
    let at = fpl::instant_of(t);
    let mut lines: Vec<Line<E::Side>> = rows
        .into_iter()
        .map(|(part, entry)| {
            let home = fold::prodrome_of(entry.genesis.as_ref());
            let waits = waits::on(&set, entry.spec(), &home, at)
                .into_iter()
                .map(|on| wait(on, &held, &parts))
                .collect();
            Line {
                part,
                entry,
                waits,
                by: Vec::new(),
            }
        })
        .collect();
    let mut by: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (waiting, line) in lines.iter().enumerate() {
        for wait in &line.waits {
            if let Wait::Loaded { row } = wait {
                by.entry(*row).or_default().push(waiting);
            }
        }
    }
    for (row, line) in lines.iter_mut().enumerate() {
        line.by = by.remove(&row).unwrap_or_default();
    }
    Ok(Listed { set, lines })
}

/// What a reference in force names in the list: a row, a key that a listed
/// part does not hold, or a store that the list does not hold. A node of the
/// set of the list is a node of a listed part: the union holds the objects
/// of the listed parts, and the walk steps only to a node of a prodrome that
/// a reference names by genesis, or of the row's own. A prodrome that holds
/// only its `Genesis` is no member of the set, and the walk names it as a
/// store that the set lacks; it is listed, so its keys are unheld.
fn wait(on: On, held: &BTreeMap<Node, usize>, parts: &BTreeMap<&Prodrome, usize>) -> Wait {
    let unheld = |node: Node| match parts.get(&node.prodrome) {
        Some(part) => Wait::Unheld {
            part: *part,
            key: node.key,
        },
        None => Wait::Elsewhere {
            store: shown(&node.prodrome),
            entity: node.key,
        },
    };
    match on {
        On::Todo(node) | On::Lacked(Lack::Entity(node)) => match held.get(&node) {
            Some(row) => Wait::Loaded { row: *row },
            None => unheld(node),
        },
        On::Lacked(Lack::Store { store, entity }) => match Hash::new(store.clone()) {
            Ok(genesis) => unheld(Node::new(Prodrome::Genesis(genesis), entity)),
            Err(_) => Wait::Elsewhere { store, entity },
        },
    }
}

/// A prodrome as a qualifier names it: a genesis by its name, and the
/// legacy chain, which no qualifier can name, as the empty text.
fn shown(prodrome: &Prodrome) -> String {
    match prodrome {
        Prodrome::Genesis(genesis) => genesis.as_str().to_owned(),
        Prodrome::Legacy => String::new(),
    }
}
