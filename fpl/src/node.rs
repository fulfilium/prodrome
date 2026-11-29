//! A todo as a link names it: the pair of a prodrome and a key
//! (`docs/design-loops-heal.md`, section 0).

use std::fmt;

use prodrome_data::event::Hash;

/// A prodrome as a node names it: by its genesis, or the legacy chain, which
/// has no genesis and which no `RefIn` can name.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Prodrome {
    Legacy,
    Genesis(Hash),
}

/// A todo as a link names it: its prodrome and its key. `Ref(p)` in the
/// prodrome `G` and `RefIn(G, p)` in another prodrome name one node.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Node {
    pub prodrome: Prodrome,
    pub key: String,
}

impl Node {
    /// The node `key` of `prodrome`.
    pub fn new(prodrome: Prodrome, key: impl Into<String>) -> Node {
        Node {
            prodrome,
            key: key.into(),
        }
    }
}

impl Node {
    /// The node as a reader in `home` names it: by its key where it is a node
    /// of `home`, and as `genesis/key` where it is a node of another
    /// prodrome.
    #[must_use]
    pub fn shown_from(&self, home: &Prodrome) -> String {
        if self.prodrome == *home {
            self.key.clone()
        } else {
            self.to_string()
        }
    }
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
