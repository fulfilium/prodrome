//! The set of stores that a standing reads (`docs/design-loops-heal.md`,
//! section 0): each prodrome of a reading, with the function of each of its
//! keys and its environment, and the nodes that the references name.

use std::fmt;

use prodrome_data::event::Hash;
use prodrome_term::term::Term;

use crate::fpl::{Env, Member, Stores};

/// A prodrome as a node names it: by its genesis, or the legacy chain, which
/// has no genesis and which no `RefIn` can name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Prodrome {
    Legacy,
    Genesis(Hash),
}

/// A todo as the walk names it: its prodrome and its key. `Ref(p)` in the
/// prodrome `G` and `RefIn(G, p)` in another prodrome name one node.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Node {
    pub prodrome: Prodrome,
    pub key: String,
}

/// A node as a path shows it: `key` in the legacy chain, `genesis/key` in a
/// prodrome with a genesis.
impl fmt::Display for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.prodrome {
            Prodrome::Legacy => write!(f, "{}", self.key),
            Prodrome::Genesis(genesis) => write!(f, "{genesis}/{}", self.key),
        }
    }
}

/// The one input of a standing: the members of `stores`, keyed by genesis,
/// and the member of the legacy chain where the reading holds one.
#[derive(Debug, Clone, Copy)]
pub struct Set<'a> {
    stores: &'a Stores,
    legacy: Option<&'a Member>,
}

impl<'a> Set<'a> {
    /// The set of the members of `stores`, and of `legacy` as the legacy
    /// chain.
    #[must_use]
    pub fn new(stores: &'a Stores, legacy: Option<&'a Member>) -> Set<'a> {
        Set { stores, legacy }
    }

    fn member(&self, prodrome: &Prodrome) -> Option<&'a Member> {
        match prodrome {
            Prodrome::Legacy => self.legacy,
            Prodrome::Genesis(genesis) => self.stores.member(genesis),
        }
    }

    /// The function of `node` and the environment of its prodrome, or `None`
    /// where the set does not hold the node's prodrome or key.
    #[must_use]
    pub fn function(&self, node: &Node) -> Option<(&'a Term, &'a Env)> {
        let member = self.member(&node.prodrome)?;
        Some((member.specs.get(&node.key)?, &member.env))
    }

    /// The node that a reference in a function of `home` names: `Ref(key)`
    /// names the key of `home`, held or not, and `RefIn(store, key)` names
    /// the key of the member that `store` names. A `RefIn` to a store or a
    /// key that the set does not hold names no node, and reads `∅` (law 41).
    pub(crate) fn target(&self, home: &Prodrome, store: Option<&str>, key: &str) -> Option<Node> {
        match store {
            None => Some(Node {
                prodrome: home.clone(),
                key: key.to_owned(),
            }),
            Some(store) => {
                let (genesis, member) = self.stores.named_by(store)?;
                member.specs.contains_key(key).then(|| Node {
                    prodrome: Prodrome::Genesis(genesis.clone()),
                    key: key.to_owned(),
                })
            }
        }
    }
}
