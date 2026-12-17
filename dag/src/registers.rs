//! Each object's place and ancestry in the DAG, and each entity's stream of
//! writes, under any [`Schema`] (SPEC §6.6).
//!
//! The fold is a monoid action: `fold(nodes) == extend(EMPTY, nodes)` and
//! `extend(extend(s, xs), ys) == extend(s, xs ++ ys)`, so a consumer can keep
//! the state for a tip and apply only the newer objects.
//!
//! The fold also keeps, for each entity, what an append to it reads
//! (`registers/basis.rs`), and updates it as it places each write.
//!
//! Ancestry is a [`BitSet`] over positions. A legacy object is placed among
//! every legacy object, which costs O(n²) bits for the store. A change's deps
//! never leave its entity, so a change is placed within its `(genesis, key)`,
//! which costs O(Σ kᵢ²) bits.

mod basis;

pub(crate) use basis::inflationary;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

pub use prodrome_data::stamp::Stamp;

use basis::Basis;
use prodrome_data::bitset::BitSet;
use prodrome_data::event::{Envelope, Hash};
use prodrome_data::fold::{Frontier, Product, Register as _};
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::both::{Both, Listed};
use prodrome_data::schema::side::Side;
use prodrome_data::schema::Schema;
use prodrome_data::stamp::{Place, Scope};

/// The state the fold carries, compared by value.
#[derive(Debug, Clone, PartialEq)]
pub struct Folded<E: Schema> {
    index: BTreeMap<Hash, Place<E::Key>>,
    /// The legacy scope's objects in order, each with its entity if it has
    /// an event: a legacy position is an index here.
    legacy: Vec<(Hash, Option<E::Key>)>,
    attestations: BTreeSet<Hash>,
    prodromes: BTreeMap<Genesis, Prodrome<E>>,
    /// What an append to each entity of each prodrome reads, beside the
    /// entity's stream in `prodromes`.
    bases: BTreeMap<Genesis, BTreeMap<E::Key, Basis<E::Register>>>,
    local: bool,
}

/// The refusal of [`Folded::insert`]: the place of the object in the
/// linearisation depends on objects outside its scope, so only a fold of
/// everything can place it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Elsewhere;

/// Which prodrome: a genesis object's name, or `None` for the legacy one.
pub type Genesis = Option<Hash>;

/// One prodrome's entities, each with its stream of writes in causal order.
pub type Prodrome<E> = BTreeMap<<E as Schema>::Key, Vec<Stamp<E>>>;

/// What the fold reads of a stored object: its name, its parents, its event
/// and the prodrome that it is in.
///
/// Only [`crate::dag::Dag::nodes`] makes a node, because the prodrome of an
/// object depends on the set of objects that it is in. A `Change` that names
/// a legacy root is in the legacy prodrome, and nothing in the change's
/// bytes tells whether its genesis is a root or a `Genesis`. A node built
/// from one envelope would split the todo of that change in two.
///
/// ```compile_fail
/// use prodrome_dag::registers::Node;
/// use prodrome_data::event::Hash;
///
/// fn misplace<E>(name: Hash, parents: Vec<Hash>) -> Node<E> {
///     // A node's place is its DAG's to give.
///     Node { name, parents, event: None, genesis: None }
/// }
/// ```
///
/// ```compile_fail
/// use prodrome_dag::registers::Node;
/// use prodrome_data::event::{Envelope, Hash};
///
/// fn misplace<E: Clone>(name: Hash, object: &Envelope<E>) -> Node<E> {
///     // Only a DAG places a node, because one envelope cannot say its
///     // prodrome.
///     Node::placed(name, object, None)
/// }
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Node<E> {
    name: Hash,
    parents: Vec<Hash>,
    event: Option<Arc<E>>,
    genesis: Genesis,
}

impl<E> Node<E> {
    /// `envelope` under `name`, in the prodrome `genesis`, which the DAG
    /// holding it decides.
    pub(crate) fn placed(name: Hash, envelope: &Envelope<E>, genesis: Genesis) -> Node<E> {
        Node {
            parents: prodrome_data::event::parents_of(envelope),
            event: envelope.shared_event().cloned(),
            name,
            genesis,
        }
    }
}

impl<E> Node<E> {
    #[must_use]
    pub fn name(&self) -> &Hash {
        &self.name
    }

    #[must_use]
    pub fn parents(&self) -> &[Hash] {
        &self.parents
    }

    #[must_use]
    pub fn event(&self) -> Option<&E> {
        self.event.as_deref()
    }

    /// The prodrome the object is in: `None` for the legacy one.
    #[must_use]
    pub fn genesis(&self) -> &Genesis {
        &self.genesis
    }

    /// The event, shared with the DAG that gave the node.
    #[must_use]
    pub fn into_event(self) -> Option<Arc<E>> {
        self.event
    }
}

/// The nodes of one side of a composed schema (SPEC §4, "A composed
/// schema"): a reader of one schema folds the nodes of its side, at the types
/// of that schema.
impl<A, B> Node<Both<A, B>>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    /// The nodes of `A` among `nodes`, which must come parents first, as
    /// [`crate::dag::Dag::nodes`] gives them.
    ///
    /// In a prodrome that a `Genesis` begins, an event of `B` is no object of
    /// `A`, and neither is an object with no event that rests on one, such as
    /// a signature of it or a snapshot above it: a store of `A` alone would
    /// not hold them in its history. An event of `A` is always a node of `A`,
    /// also where its deps name an object of `B`: the fold reads such a dep
    /// as it reads a dep on an object of another entity, a foreign dep, which
    /// places nothing. So every write of `A` that a composed append rests on
    /// is a write that the side reads. In the legacy prodrome, an event of
    /// `B` is a node with no event, which keeps its place in the prodrome's
    /// order, so that a write of `A` above it still descends from the writes
    /// of `A` below it.
    #[must_use]
    pub fn left(nodes: Vec<Self>) -> Vec<Node<A>> {
        Self::side(nodes, Side::left)
    }

    /// The nodes of `B` among `nodes`, as [`Node::left`] gives those of `A`.
    #[must_use]
    pub fn right(nodes: Vec<Self>) -> Vec<Node<B>> {
        Self::side(nodes, Side::right)
    }

    fn side<S>(nodes: Vec<Self>, pick: fn(Side<A, B>) -> Option<S>) -> Vec<Node<S>> {
        let mut dropped: BTreeSet<Hash> = BTreeSet::new();
        let mut side = Vec::with_capacity(nodes.len());
        for node in nodes {
            // `Some(None)`: the node holds an event of the other side.
            let event = node
                .event
                .map(|event| pick(Arc::unwrap_or_clone(event).into_side()).map(Arc::new));
            let keeps = match (&event, &node.genesis) {
                // An event of the other side in a prodrome that a `Genesis` begins.
                (Some(None), Some(_)) => false,
                // An event of this side, or any object of the legacy prodrome.
                (Some(Some(_)), _) | (Some(None) | None, None) => true,
                // An object with no event, unless it attests a dropped object.
                (None, Some(_)) => !node.parents.iter().any(|parent| dropped.contains(parent)),
            };
            if keeps {
                side.push(Node {
                    name: node.name,
                    parents: node.parents,
                    event: event.flatten(),
                    genesis: node.genesis,
                });
            } else {
                dropped.insert(node.name);
            }
        }
        side
    }
}

impl<E: Schema> Folded<E> {
    pub fn empty() -> Folded<E> {
        Folded {
            index: BTreeMap::new(),
            legacy: Vec::new(),
            attestations: BTreeSet::new(),
            prodromes: BTreeMap::new(),
            bases: BTreeMap::new(),
            local: true,
        }
    }

    pub fn holds(&self, name: &Hash) -> bool {
        self.index.contains_key(name) || self.attestations.contains(name)
    }

    /// For this library's own code; no promise.
    /// Replaces the event of the stamp of `name` with the husk `event`. A name
    /// with no stamp, or with a stamp of another key or instant, is passed over.
    #[doc(hidden)]
    pub fn rewrite(&mut self, name: &Hash, event: &E) {
        for (genesis, prodrome) in &mut self.prodromes {
            let Some(stream) = prodrome.get_mut(event.key()) else {
                continue;
            };
            if let Some(stamp) = stream
                .iter_mut()
                .find(|stamp| stamp.name == *name && stamp.event.at() == event.at())
            {
                stamp.rewrite(Arc::new(event.clone()));
                if let Some(basis) = self
                    .bases
                    .get_mut(genesis)
                    .and_then(|entities| entities.get_mut(event.key()))
                {
                    basis.rewritten(stream);
                }
                return;
            }
        }
    }

    /// Whether every object folded rests only on objects of its own scope and
    /// on its genesis.
    ///
    /// Where it does, each scope's order is decided within the scope, and
    /// [`Folded::insert`] can place an object without the rest. Every store that appends wrote is local: a change's deps never
    /// leave its entity, and a legacy object's parents are legacy.
    pub fn local(&self) -> bool {
        self.local
    }

    /// Whether `earlier` is among the ancestors of `later` in one index.
    /// `false` for a name that this state has never placed.
    pub fn descends(&self, later: &Hash, earlier: &Hash) -> bool {
        match (self.index.get(later), self.index.get(earlier)) {
            (Some(later), Some(earlier)) => {
                later.scope == earlier.scope && later.ancestry.contains(earlier.position)
            }
            _ => false,
        }
    }

    pub fn prodromes(&self) -> &BTreeMap<Genesis, Prodrome<E>> {
        &self.prodromes
    }

    /// The stream of the entity `key` in the prodrome `genesis`, empty where
    /// no write names the entity.
    pub fn stream(&self, genesis: &Genesis, key: &E::Key) -> &[Stamp<E>] {
        self.prodromes
            .get(genesis)
            .and_then(|entities| entities.get(key))
            .map_or(&[], Vec::as_slice)
    }

    /// What an append to the entity `key` in the prodrome `genesis` reads.
    fn basis(&self, genesis: &Genesis, key: &E::Key) -> Option<&Basis<E::Register>> {
        self.bases
            .get(genesis)
            .and_then(|entities| entities.get(key))
    }

    /// For this library's own code; no promise. The heads of the entity `key`
    /// in the prodrome `genesis`, as the fold keeps them: the deps of an
    /// append, which law 123 holds to [`heads`] of the entity's stream.
    #[doc(hidden)]
    pub fn kept_heads(&self, genesis: &Genesis, key: &E::Key) -> Vec<Hash> {
        let stream = self.stream(genesis, key);
        self.basis(genesis, key)
            .map_or_else(Vec::new, |basis| basis.heads(stream))
    }

    /// For this library's own code; no promise. The product whose refusal an
    /// append to the entity `key` in the prodrome `genesis` asks, of the
    /// writes that the fold keeps: law 123 holds its inflationary readings to
    /// the values of the product of every write.
    #[doc(hidden)]
    pub fn kept_product(&self, genesis: &Genesis, key: &E::Key) -> E::Registers<'_> {
        let stream = self.stream(genesis, key);
        self.basis(genesis, key).map_or_else(
            || E::Registers::of_stream(stream),
            |basis| basis.product(stream),
        )
    }

    /// Every prodrome's entities, for a reader keyed by entity alone.
    pub fn entities(&self) -> impl Iterator<Item = (&E::Key, &[Stamp<E>])> {
        self.prodromes
            .values()
            .flatten()
            .map(|(key, stream)| (key, stream.as_slice()))
    }

    /// Folds `node` in after everything folded, as one step of the monoid
    /// action.
    ///
    /// The caller must give the nodes parents first.
    pub(crate) fn push(&mut self, node: &Node<E>) {
        if self.holds(&node.name) {
            return;
        }
        let Some(scope) = scope(node) else {
            self.attestations.insert(node.name);
            return;
        };
        self.local &= self.within(node, &scope);
        let slot = self.size(&scope);
        self.put(node, scope, slot);
    }

    /// Folds `node` in where the linearisation of the union puts it: after
    /// its parents, and before the first later object of its scope whose
    /// name is greater.
    ///
    /// Given parents first, in any order, inserting each gives the `fold` of
    /// them all. An object already folded changes nothing.
    ///
    /// # Errors
    ///
    /// Returns [`Elsewhere`], and changes nothing, where `node` or anything
    /// folded rests on an object of another scope ([`Folded::local`]).
    pub fn insert(&mut self, node: &Node<E>) -> Result<(), Elsewhere> {
        if self.holds(&node.name) {
            return Ok(());
        }
        let Some(scope) = scope(node) else {
            self.attestations.insert(node.name);
            return Ok(());
        };
        if !self.local || !self.within(node, &scope) {
            return Err(Elsewhere);
        }
        let after = node
            .parents
            .iter()
            .filter_map(|parent| self.index.get(parent))
            .map(|parent| parent.position + 1)
            .max()
            .unwrap_or(0);
        let slot = self
            .members(&scope, after)
            .position(|name| *name > node.name)
            .map_or_else(|| self.size(&scope), |later| after + later);
        self.open(&scope, slot);
        self.put(node, scope, slot);
        Ok(())
    }

    /// Does every parent of `node` this state holds lie in `scope`, or is it
    /// the genesis beneath all of it?
    fn within(&self, node: &Node<E>, scope: &Scope<E::Key>) -> bool {
        node.parents
            .iter()
            .all(|parent| match self.index.get(parent) {
                Some(place) => place.scope == *scope,
                None => {
                    !self.attestations.contains(parent)
                        || scope.as_ref().is_some_and(|(genesis, _)| genesis == parent)
                }
            })
    }

    /// The names of `scope`'s objects from position `from`, in order.
    fn members<'s>(
        &'s self,
        scope: &Scope<E::Key>,
        from: usize,
    ) -> Box<dyn Iterator<Item = &'s Hash> + 's> {
        match scope {
            None => Box::new(self.legacy[from..].iter().map(|(name, _)| name)),
            Some((genesis, key)) => Box::new(
                self.prodromes
                    .get(&Some(*genesis))
                    .and_then(|entities| entities.get(key))
                    .map_or(&[][..], |stream| &stream[from..])
                    .iter()
                    .map(|stamp| &stamp.name),
            ),
        }
    }

    /// How many objects `scope` holds.
    fn size(&self, scope: &Scope<E::Key>) -> usize {
        match scope {
            None => self.legacy.len(),
            Some((genesis, key)) => self
                .prodromes
                .get(&Some(*genesis))
                .and_then(|entities| entities.get(key))
                .map_or(0, Vec::len),
        }
    }

    /// Make room at `slot` in `scope`: every place at or after it moves up.
    fn open(&mut self, scope: &Scope<E::Key>, slot: usize) {
        let streams: Vec<&mut Vec<Stamp<E>>> = match scope {
            None => self
                .prodromes
                .get_mut(&None)
                .map_or_else(Vec::new, |entities| entities.values_mut().collect()),
            Some((genesis, key)) => self
                .prodromes
                .get_mut(&Some(*genesis))
                .and_then(|entities| entities.get_mut(key))
                .into_iter()
                .collect(),
        };
        for stream in streams {
            let moved = stream.partition_point(|stamp| stamp.position() < slot);
            for stamp in &mut stream[moved..] {
                stamp.open(slot);
            }
        }
        let moved: Vec<Hash> = self.members(scope, slot).cloned().collect();
        for name in &moved {
            if let Some(place) = self.index.get_mut(name) {
                place.open(slot);
            }
        }
    }

    /// Place `node` at `slot` of `scope`, which is free.
    fn put(&mut self, node: &Node<E>, scope: Scope<E::Key>, slot: usize) {
        let mut ancestry = BitSet::default();
        for parent in node.parents.iter().filter_map(|p| self.index.get(p)) {
            if parent.scope == scope {
                ancestry.insert(parent.position);
                ancestry.union_with(&parent.ancestry);
            }
        }
        let place = Place {
            position: slot,
            ancestry,
            scope,
        };
        if place.scope.is_none() {
            let key = node.event.as_deref().map(|event| event.key().clone());
            self.legacy.insert(slot, (node.name, key));
        }
        self.index.insert(node.name, place.clone());
        if let Some(event) = &node.event {
            let stream = self
                .prodromes
                .entry(node.genesis)
                .or_default()
                .entry(event.key().clone())
                .or_default();
            let at = stream.partition_point(|stamp| stamp.position() < slot);
            stream.insert(at, Stamp::placed(node.name, Arc::clone(event), place));
            self.bases
                .entry(node.genesis)
                .or_default()
                .entry(event.key().clone())
                .or_default()
                .placed(stream, at);
        }
    }
}

/// Where `node` is placed: `None` for an attestation, which has no place.
fn scope<E: Schema>(node: &Node<E>) -> Option<Scope<E::Key>> {
    match (&node.genesis, &node.event) {
        (None, _) => Some(None),
        (Some(genesis), Some(event)) => Some(Some((*genesis, event.key().clone()))),
        (Some(_), None) => None,
    }
}

/// Applies `nodes`, parents first, to `state`.
///
/// The function folds structure for every object. The readers apply standing
/// and time.
pub fn extend<E: Schema>(state: &Folded<E>, nodes: &[Node<E>]) -> Folded<E> {
    let mut next = state.clone();
    for node in nodes {
        next.push(node);
    }
    next
}

pub fn fold<E: Schema>(nodes: &[Node<E>]) -> Folded<E> {
    extend(&Folded::empty(), nodes)
}

/// The nodes `state` has not folded yet, in their given order.
pub fn since<'a, E: Schema>(state: &Folded<E>, nodes: &'a [Node<E>]) -> Vec<&'a Node<E>> {
    nodes
        .iter()
        .filter(|node| !state.holds(&node.name))
        .collect()
}

/// The deps of a change: the heads of its entity.
///
/// The function reads the heads under the policy that binds everything and
/// at no moment, so the deps cover every write to the entity that the writer
/// holds. It reads them, and the readings that the refusal asks, from what
/// the fold keeps for the entity, so its cost grows with the number of heads
/// and of the writes of those readings, and not with the number of writes
/// to the entity (law 123).
///
/// # Errors
///
/// Returns the refusal of the append, before any object exists, where
/// `event` does not stand on the reading that it supersedes
/// ([`Product::grows`]). For the first write to an entity, that reading is
/// the empty product's, so the append asks every write the question that
/// `verify` asks.
pub fn deps_for<E: Schema>(
    state: &Folded<E>,
    genesis: &Genesis,
    event: &E,
) -> Result<Vec<Hash>, ProdromeError> {
    state.kept_product(genesis, event.key()).grows(event)?;
    Ok(state.kept_heads(genesis, event.key()))
}

/// The writes of one entity's stream that no other write of it descends
/// from, by name: the [`Frontier`] of every write.
pub fn heads<E: Schema>(stream: &[Stamp<E>]) -> Vec<Hash> {
    let mut frontier = Frontier::default();
    for stamp in stream {
        frontier.join(stamp);
    }
    frontier.names()
}
