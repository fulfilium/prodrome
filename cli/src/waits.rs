//! What a todo waits on, and which todos wait on it: the references in
//! force of each row at the reading's instant
//! (`docs/design-cli-references.md`, section 4).
//!
//! The references in force of a todo at `t` are the nodes that the walk of
//! its function at `t` steps to first ([`fpl::steps`]): the references of
//! the piece in force at `t`, and every reference beneath a constructor that
//! moves time. A completed or cancelled todo reads `Flat(1.0)`, so it waits
//! on nothing. A reference that a revise replaced is in an earlier piece,
//! and it is not in force.

use std::collections::BTreeMap;

use prodrome::fold;
use prodrome::fpl::{self, instant_of, Instant, Node, Prodrome};
use prodrome::policy::Untrusted;
use prodrome::registers;
use prodrome::term::Term;

use crate::price::Stated;
use crate::{Error, Reading, Row};

/// The set of stores of a reading, and the candidate specs of each todo of
/// it, at the reading's instant.
pub struct Waits {
    at: Instant,
    stores: fpl::Stores,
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

/// The node of a row: its prodrome and its key.
pub fn node_of(row: &Row) -> Node {
    Node::new(home_of(row), row.key.as_str())
}

/// The prodrome of a row.
pub fn home_of(row: &Row) -> Prodrome {
    fold::prodrome_of(row.genesis.as_ref())
}

impl Waits {
    /// The waits of `reading`, read under `policy`, the policy of the
    /// reading.
    ///
    /// # Errors
    ///
    /// Where a function of a todo cannot be built ([`fold::stores`]).
    pub fn of(reading: &Reading, policy: &Untrusted) -> Result<Waits, Error> {
        let at = instant_of(reading.rows.at());
        let state = registers::fold(reading.rows.nodes());
        let stores = fold::stores(&state, reading.rows.bodies(), at, policy)?;
        let mut specs = BTreeMap::new();
        for (genesis, prodrome) in state.prodromes() {
            let home = fold::prodrome_of(genesis.as_ref());
            for (todo, candidates) in fold::specs(prodrome, at, policy) {
                specs.insert(Node::new(home.clone(), todo.as_str()), candidates);
            }
        }
        Ok(Waits { at, stores, specs })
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
        let mut nodes = self.reads(row.spec(), &home);
        nodes.sort_by_key(|node| (node.prodrome != home, node.clone()));
        nodes.dedup();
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

    /// The rows of `rows` whose references in force name the node of `row`,
    /// in the order of `rows`.
    pub fn by<'r>(&self, rows: &'r [Row], row: &Row) -> Vec<&'r Row> {
        let node = node_of(row);
        rows.iter()
            .filter(|other| self.reads(other.spec(), &home_of(other)).contains(&node))
            .collect()
    }

    /// The nodes that `term`, a term of a function of `home`, reads at the
    /// reading's instant.
    fn reads(&self, term: &Term, home: &Prodrome) -> Vec<Node> {
        fpl::steps(&self.stores, term, home, self.at)
            .into_iter()
            .map(|step| step.to)
            .collect()
    }
}
