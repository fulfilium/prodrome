//! What a todo waits on, and which todos wait on it: the references in
//! force of each todo at the reading's instant, across the stores of the
//! reading (`docs/design-cli-references.md`, section 4).
//!
//! The references in force of a todo at `t` are the nodes that the walk of
//! its function at `t` steps to first ([`fpl::steps`]): the references of
//! the piece in force at `t`, and every reference beneath a constructor that
//! moves time. A completed or cancelled todo reads `Flat(1.0)`, so it waits
//! on nothing. A reference that a revise replaced is in an earlier piece,
//! and it is not in force.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::event::Hash;
use prodrome::fold;
use prodrome::fpl::{self, instant_of, Instant, Member, Node, Prodrome, Stores};
use prodrome::policy::Untrusted;
use prodrome::registers;
use prodrome::term::{Term, TermF};
use prodrome::view::Price;

use crate::others::short;
use crate::price::Stated;
use crate::{Error, Reading, Row};

/// The set of stores of a reading, and the candidate specs of each todo of
/// the store of `--store`, at the reading's instant.
pub struct Waits<'r> {
    at: Instant,
    /// The set that every price of the reading reads.
    stores: &'r Stores,
    /// The set, with an empty function for each todo that a qualified
    /// reference of the set names and that the set does not hold, so that
    /// [`fpl::steps`] gives a step for that reference too.
    named: Stores,
    /// The geneses of every store of the reading.
    held: BTreeSet<Hash>,
    specs: BTreeMap<Node, Vec<Term>>,
}

/// One reference in force of a row: the node that it names, and the number
/// of the row's candidate specs that hold it where the row's spec is in
/// conflict and only some of them hold it.
pub struct Wait {
    pub on: Node,
    pub in_conflict: Option<Share>,
}

/// `held` of the `of` candidate specs of a register in conflict hold the
/// reference.
pub struct Share {
    pub held: usize,
    pub of: usize,
}

/// What a node that a reference names reads in the reading.
pub enum Source<'w> {
    /// A todo that the set holds, with its function and its price.
    Held(Price),
    /// A todo of a store that the reading does not hold: its genesis.
    NotRead(&'w Hash),
    /// A todo that the store of its prodrome does not hold, which the
    /// reading holds.
    NoTodo,
}

/// The node of a row: its prodrome and its key.
pub fn node_of(row: &Row) -> Node {
    Node::new(home_of(row), row.key.as_str())
}

/// The prodrome of a row.
pub fn home_of(row: &Row) -> Prodrome {
    fold::prodrome_of(row.genesis.as_ref())
}

/// A node as a todo of `home` names it: by its key in `home`, and as
/// `GENESIS…/KEY`, with the first 8 characters of the genesis, in another
/// store.
pub fn name(node: &Node, home: &Prodrome) -> String {
    match &node.prodrome {
        Prodrome::Genesis(genesis) if node.prodrome != *home => {
            format!("{}/{}", short(genesis), node.key)
        }
        Prodrome::Genesis(_) | Prodrome::Legacy => node.shown_from(home),
    }
}

/// The qualified references of `term`, each as its store and its key.
fn qualified(term: &Term) -> Vec<(String, String)> {
    term.cata(|layer| match layer {
        TermF::Ref {
            store: Some(store),
            entity,
        } => vec![(store, entity)],
        layer @ (TermF::Ref { store: None, .. } | TermF::Kernel(_) | TermF::Call { .. }) => {
            layer.children().into_iter().flatten().cloned().collect()
        }
    })
}

impl<'r> Waits<'r> {
    /// The waits of `reading`, read under `policy`, the policy of the
    /// reading.
    ///
    /// # Errors
    ///
    /// Where a function of a todo cannot be built ([`fold::specs`]).
    pub fn of(reading: &'r Reading, policy: &Untrusted) -> Result<Waits<'r>, Error> {
        let at = instant_of(reading.rows.at());
        let stores = reading.rows.stores();
        let state = registers::fold(reading.rows.nodes());
        let mut specs = BTreeMap::new();
        for (genesis, prodrome) in state.prodromes() {
            let home = fold::prodrome_of(genesis.as_ref());
            for (todo, candidates) in fold::specs(prodrome, at, policy) {
                specs.insert(Node::new(home.clone(), todo.as_str()), candidates);
            }
        }
        // Each todo that a qualified reference names, and that the set does
        // not hold, as a todo with no function.
        let mut missing: BTreeMap<Prodrome, Member> = BTreeMap::new();
        for (_, member) in stores.members() {
            for (store, key) in member.specs.values().flat_map(qualified) {
                let Ok(genesis) = Hash::new(store) else {
                    continue;
                };
                let prodrome = Prodrome::Genesis(genesis);
                let held = stores.member(&prodrome);
                if held.is_some_and(|member| member.specs.contains_key(&key)) {
                    continue;
                }
                missing
                    .entry(prodrome)
                    .or_insert_with(|| held.cloned().unwrap_or_default())
                    .specs
                    .insert(key, fpl::mk_absent());
            }
        }
        let named = missing
            .into_iter()
            .fold(stores.clone(), |set, (prodrome, member)| {
                set.with(prodrome, member)
            });
        Ok(Waits {
            at,
            stores,
            named,
            held: reading.held(),
            specs,
        })
    }

    /// The words of the row's spec, where its spec register holds one
    /// candidate and words write that candidate again. A completed todo
    /// keeps its spec, which a `reopen` restores, so it has words too.
    pub fn stated(&self, row: &Row) -> Option<Stated> {
        match self.specs.get(&node_of(row))?.as_slice() {
            [one] => Stated::of_term(one),
            _ => None,
        }
    }

    /// The references in force of the row, each node once: the nodes of the
    /// row's own prodrome first, then by node, as `Least`'s members are
    /// sorted.
    pub fn on(&self, row: &Row) -> Vec<Wait> {
        let home = home_of(row);
        let nodes = self.reads(row.spec(), &home);
        let candidates = self.specs.get(&node_of(row)).map_or(&[][..], Vec::as_slice);
        nodes
            .into_iter()
            .map(|on| {
                let held = candidates
                    .iter()
                    .filter(|candidate| self.reads(candidate, &home).contains(&on))
                    .count();
                let in_conflict =
                    (candidates.len() > 1 && held < candidates.len()).then_some(Share {
                        held,
                        of: candidates.len(),
                    });
                Wait { on, in_conflict }
            })
            .collect()
    }

    /// What `node` reads in the reading.
    pub fn source<'n>(&self, node: &'n Node) -> Source<'n> {
        if let Some(genesis) = self.not_held(node) {
            return Source::NotRead(genesis);
        }
        match self.stores.function(node) {
            Some((function, env)) => Source::Held(Price::read(
                function.clone(),
                fpl::link(node, self.stores),
                node,
                self.stores,
                self.at,
                env,
            )),
            None => Source::NoTodo,
        }
    }

    /// The genesis of the store of `node`, where the reading does not hold
    /// that store.
    fn not_held<'n>(&self, node: &'n Node) -> Option<&'n Hash> {
        match &node.prodrome {
            Prodrome::Genesis(genesis) => (!self.held.contains(genesis)).then_some(genesis),
            Prodrome::Legacy => None,
        }
    }

    /// The first todo of a store that the reading does not hold, that a
    /// walk from the references in force of `term`, a term of a function of
    /// `home`, reaches. The walk goes depth first, in the order of
    /// [`Waits::on`], through the references in force of each todo that the
    /// reading holds.
    pub fn not_read(&self, term: &Term, home: &Prodrome) -> Option<Node> {
        self.first_not_read(term, home, &mut BTreeSet::new())
    }

    fn first_not_read(
        &self,
        term: &Term,
        home: &Prodrome,
        seen: &mut BTreeSet<Node>,
    ) -> Option<Node> {
        for node in self.reads(term, home) {
            if self.not_held(&node).is_some() {
                return Some(node);
            }
            if !seen.insert(node.clone()) {
                continue;
            }
            // A todo that its store does not hold reads nothing further.
            if let Some((function, _)) = self.stores.function(&node) {
                if let Some(found) = self.first_not_read(function, &node.prodrome, seen) {
                    return Some(found);
                }
            }
        }
        None
    }

    /// The todos of every store of the reading whose references in force
    /// name the node of `row`: those of the row's own prodrome first, then
    /// by node.
    pub fn by(&self, row: &Row) -> Vec<Node> {
        let node = &node_of(row);
        let home = home_of(row);
        let mut by: Vec<Node> = self
            .stores
            .members()
            .flat_map(|(prodrome, member)| {
                member
                    .specs
                    .iter()
                    .filter(move |(_, function)| self.reads(function, prodrome).contains(node))
                    .map(move |(key, _)| Node::new(prodrome.clone(), key))
            })
            .collect();
        by.sort_by_key(|other| (other.prodrome != home, other.clone()));
        by
    }

    /// The nodes that `term`, a term of a function of `home`, reads at the
    /// reading's instant, each once: the nodes of `home` first, then by
    /// node. A qualified reference to a todo that the set does not hold is
    /// one of them.
    fn reads(&self, term: &Term, home: &Prodrome) -> Vec<Node> {
        let mut nodes: Vec<Node> = fpl::steps(&self.named, term, home, self.at)
            .into_iter()
            .map(|step| step.to)
            .collect();
        nodes.sort_by_key(|node| (node.prodrome != *home, node.clone()));
        nodes.dedup();
        nodes
    }
}
