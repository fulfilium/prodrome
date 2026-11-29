//! The set of stores that a link reads (SPEC §7.2): each prodrome of a
//! reading, with the function of each of its keys and its environment. The
//! home prodrome of a term is a member like every other.

use std::collections::BTreeMap;

use prodrome_data::event::Hash;
use prodrome_term::term::Term;

use crate::fpl::Env;
use crate::node::{Node, Prodrome};

/// One prodrome as a reference reads it (SPEC §7.2): the function of each
/// entity, under the key that an unqualified `Ref` inside the prodrome uses,
/// and the environment that its `After` and `Recur` nodes read.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Member {
    pub specs: BTreeMap<String, Term>,
    pub env: Env,
}

/// The set of prodromes that a link reads (SPEC §7.2), keyed by prodrome: a
/// genesis, or the legacy chain. The host declares names for the members
/// with a genesis, and a `RefIn` names a member by such a name or by its
/// genesis.
///
/// Law 41: a reference into one member reads that member and nothing else.
/// A member is one reading of one prodrome: to join two replicas, sync their
/// objects and read the union.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stores {
    members: BTreeMap<Prodrome, Member>,
    names: BTreeMap<String, Hash>,
}

impl Stores {
    /// The empty set: every reference names a node that the set does not
    /// hold, and every qualified reference reads `∅`.
    #[must_use]
    pub fn new() -> Stores {
        Stores::default()
    }

    /// These stores with `member` as the reading of `prodrome`. It replaces
    /// an earlier reading of `prodrome`.
    #[must_use]
    pub fn with(mut self, prodrome: Prodrome, member: Member) -> Stores {
        self.members.insert(prodrome, member);
        self
    }

    /// These stores with `name` declared for the prodrome `genesis`.
    #[must_use]
    pub fn named(mut self, name: impl Into<String>, genesis: Hash) -> Stores {
        self.names.insert(name.into(), genesis);
        self
    }

    /// The member of `prodrome`, if the set holds it.
    #[must_use]
    pub fn member(&self, prodrome: &Prodrome) -> Option<&Member> {
        self.members.get(prodrome)
    }

    /// Every member, by prodrome.
    pub fn members(&self) -> impl Iterator<Item = (&Prodrome, &Member)> {
        self.members.iter()
    }

    /// The function of `node` and the environment of its prodrome, or `None`
    /// where the set does not hold the node's prodrome or key.
    #[must_use]
    pub fn function(&self, node: &Node) -> Option<(&Term, &Env)> {
        let member = self.members.get(&node.prodrome)?;
        Some((member.specs.get(&node.key)?, &member.env))
    }

    /// The node that a reference in a function of `home` names: `Ref(key)`
    /// names the key of `home`, held or not, and `RefIn(store, key)` names
    /// the key of the member that `store` names. A `RefIn` to a store or a
    /// key that the set does not hold names no node, and reads `∅` (law 41).
    #[must_use]
    pub fn target(&self, home: &Prodrome, store: Option<&str>, key: &str) -> Option<Node> {
        match store {
            None => Some(Node::new(home.clone(), key)),
            Some(store) => {
                let (prodrome, member) = self.named_by(store)?;
                member
                    .specs
                    .contains_key(key)
                    .then(|| Node::new(prodrome.clone(), key))
            }
        }
    }

    /// The member that a qualifier names: a declared name's genesis, else
    /// the qualifier read as a genesis. No qualifier names the legacy chain.
    fn named_by(&self, store: &str) -> Option<(&Prodrome, &Member)> {
        let genesis = match self.names.get(store) {
            Some(genesis) => genesis.clone(),
            None => Hash::new(store).ok()?,
        };
        self.members.get_key_value(&Prodrome::Genesis(genesis))
    }
}

impl FromIterator<(Prodrome, Member)> for Stores {
    fn from_iter<I: IntoIterator<Item = (Prodrome, Member)>>(members: I) -> Stores {
        Stores {
            members: members.into_iter().collect(),
            names: BTreeMap::new(),
        }
    }
}
