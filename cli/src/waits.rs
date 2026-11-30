//! What a todo waits on, and which todos wait on it: the references in
//! force of each todo at the reading's instant, across the stores of the
//! reading (`docs/design-cli-references.md`, section 4).
//!
//! The references in force of a todo at `t` are the nodes that the walk of
//! its function at `t` steps to first ([`fpl::steps`]): the references of
//! the piece in force at `t`, and every reference beneath a constructor that
//! moves time. A completed or cancelled todo reads `Flat(1.0)`, so it waits
//! on nothing. A reference that a revise replaced is in an earlier piece,
//! and it is not in force. A qualified reference that the set of stores does
//! not hold is a reference in force too, and the library names it
//! ([`fpl::Lack`]): the command line reads the library's walk, and it walks
//! no term of its own.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::event::{Hash, TodoEvent};
use prodrome::fold;
use prodrome::fpl::{self, instant_of, First, Instant, Lack, Node, Prodrome, Stores};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::registers;
use prodrome::term::Term;
use prodrome::view::Price;
use prodrome::words::Words;

use crate::others::short;
use crate::price::Stated;
use crate::{Reading, Row};

/// The set of stores of a reading, and the writes of the candidate specs of
/// each todo of the store of `--store`, at the reading's instant.
pub struct Waits<'r> {
    at: Instant,
    /// The set that every price of the reading reads.
    stores: &'r Stores,
    /// The links of the nodes of the set, which every price and every walk
    /// of the waits reads, so that each is built once.
    links: fpl::Links<'r>,
    /// The geneses of every store of the reading. A store that holds only
    /// its `Genesis` is no member of the set, and it is read.
    held: BTreeSet<Hash>,
    specs: BTreeMap<Node, Vec<Priced>>,
}

/// One write that the reading of a todo's spec register names, under the
/// policy at the instant of the reading: its spec, its actor, its instant
/// and its note. A content record carries no note of its own, so its note
/// is empty.
#[derive(Debug, Clone, PartialEq)]
pub struct Priced {
    pub spec: Term,
    pub actor: String,
    pub at: Datetime,
    pub note: String,
}

impl Priced {
    /// The write of the spec of `event`, where it writes one.
    fn of(event: &TodoEvent<Todo>) -> Option<Priced> {
        let (spec, note) = match event {
            TodoEvent::SpecRevised(revised) => (revised.spec.clone(), revised.note.clone()),
            TodoEvent::Authored(record) => (record.payload.spec.clone()?, String::new()),
            TodoEvent::Created(_)
            | TodoEvent::Completed(_)
            | TodoEvent::Cancelled(_)
            | TodoEvent::Reopened(_)
            | TodoEvent::Tended(_) => return None,
        };
        Some(Priced {
            spec,
            actor: event.actor().as_str().to_owned(),
            at: event.at(),
            note,
        })
    }
}

/// What a reference in force names: a todo that the set holds a step to,
/// or a qualified reference that the set does not hold ([`fpl::steps`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum On {
    Todo(Node),
    Lacked(Lack),
}

/// One reference in force of a row: what it names, and the number of the
/// row's candidate specs that hold it where the row's spec is in conflict
/// and only some of them hold it.
pub struct Wait {
    pub on: On,
    pub in_conflict: Option<Share>,
}

/// `held` of the `of` candidate specs of a register in conflict hold the
/// reference.
pub struct Share {
    pub held: usize,
    pub of: usize,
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

/// A store that a `RefIn` names, as a reader prints it: a genesis by its
/// first 8 characters, and a declared name as it is.
pub fn store_name(store: &str) -> String {
    Hash::new(store).map_or_else(|_| store.to_owned(), |genesis| short(&genesis))
}

/// What a todo of `home` names, as a reader prints it.
pub fn named(on: &On, home: &Prodrome) -> String {
    match on {
        On::Todo(node) | On::Lacked(Lack::Entity(node)) => name(node, home),
        On::Lacked(Lack::Store { store, entity }) => format!("{}/{entity}", store_name(store)),
    }
}

/// The order of the references of a todo of `home`, as `Least`'s members
/// are sorted: the todos of `home` first, then by store and by key.
fn order(on: &On, home: &Prodrome) -> (bool, String, String) {
    let of_node = |node: &Node| {
        let store = match &node.prodrome {
            Prodrome::Genesis(genesis) => genesis.as_str().to_owned(),
            Prodrome::Legacy => String::new(),
        };
        (node.prodrome != *home, store, node.key.clone())
    };
    match on {
        On::Todo(node) | On::Lacked(Lack::Entity(node)) => of_node(node),
        On::Lacked(Lack::Store { store, entity }) => (true, store.clone(), entity.clone()),
    }
}

impl<'r> Waits<'r> {
    /// The waits of `reading`, read under `policy`, the policy of the
    /// reading.
    pub fn of(reading: &'r Reading, policy: &Untrusted) -> Waits<'r> {
        let at = instant_of(reading.rows.at());
        let state = registers::fold(reading.rows.nodes());
        let mut specs = BTreeMap::new();
        for (genesis, prodrome) in state.prodromes() {
            let home = fold::prodrome_of(genesis.as_ref());
            for (todo, stream) in prodrome {
                let written: Vec<Priced> = fold::read(stream, Some(at), policy)
                    .spec_writes()
                    .into_iter()
                    .filter_map(|stamp| Priced::of(&stamp.event))
                    .collect();
                if !written.is_empty() {
                    specs.insert(Node::new(home.clone(), todo.as_str()), written);
                }
            }
        }
        Waits {
            at,
            stores: reading.rows.stores(),
            links: fpl::Links::new(reading.rows.stores()),
            held: reading.held(),
            specs,
        }
    }

    /// The words of the row's spec, where its spec register holds one
    /// candidate and words write that candidate again under `words`, the
    /// names and the bodies of the row's prodrome. A completed todo keeps
    /// its spec, which a `reopen` restores, so it has words too.
    pub fn stated(&self, row: &Row, words: &Words<'_>) -> Option<Stated> {
        match self.specs.get(&node_of(row))?.as_slice() {
            [one] => Stated::of_term(&one.spec, words),
            _ => None,
        }
    }

    /// The writes that the reading of the row's spec register names, one
    /// or each candidate of a conflict ([`Priced`]).
    pub fn priced(&self, row: &Row) -> &[Priced] {
        self.specs.get(&node_of(row)).map_or(&[][..], Vec::as_slice)
    }

    /// The references in force of the row, each once: the todos of the
    /// row's own prodrome first, then by store and by key, as `Least`'s
    /// members are sorted.
    pub fn on(&self, row: &Row) -> Vec<Wait> {
        let home = home_of(row);
        let candidates = self.priced(row);
        self.reads(row.spec(), &home)
            .into_iter()
            .map(|on| {
                let held = candidates
                    .iter()
                    .filter(|candidate| self.reads(&candidate.spec, &home).contains(&on))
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

    /// The price of `node` in the reading, where the set holds it.
    pub fn price(&mut self, node: &Node) -> Option<Price> {
        let (function, env) = self.stores.function(node)?;
        Some(Price::read(
            function.clone(),
            self.links.link(node),
            node,
            self.stores,
            self.at,
            env,
        ))
    }

    /// Whether the reading holds the store that `store` names, as a
    /// genesis. A store that holds only its `Genesis` is held, and no
    /// member of the set.
    pub fn holds(&self, store: &str) -> bool {
        Hash::new(store).is_ok_and(|genesis| self.held.contains(&genesis))
    }

    /// The first qualified reference that the walk of `node` at the
    /// reading's instant meets, to a store that the reading does not hold
    /// ([`fpl::lacks`]).
    pub fn not_read(&mut self, node: &Node) -> Option<Lack> {
        self.links
            .lacks(node, self.at)
            .into_iter()
            .find(|lack| match lack {
                Lack::Store { store, .. } => !self.holds(store),
                Lack::Entity(_) => false,
            })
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
                    .filter(move |(_, function)| {
                        self.reads(function, prodrome)
                            .contains(&On::Todo(node.clone()))
                    })
                    .map(move |(key, _)| Node::new(prodrome.clone(), key))
            })
            .collect();
        by.sort_by_key(|other| (other.prodrome != home, other.clone()));
        by
    }

    /// What the references in force of `term`, a term of a function of
    /// `home`, name at the reading's instant, each once, in the order of
    /// [`order`].
    fn reads(&self, term: &Term, home: &Prodrome) -> Vec<On> {
        let mut ons: Vec<On> = fpl::steps(self.stores, term, home, self.at)
            .into_iter()
            .map(|first| match first {
                First::Step(step) => On::Todo(step.to),
                First::Lack(lack) => On::Lacked(lack),
            })
            .collect();
        ons.sort_by_key(|on| order(on, home));
        ons.dedup();
        ons
    }
}
