//! The set of stores that a link reads (SPEC §7.2): each prodrome of a
//! reading, with the function of each of its keys and its environment. The
//! home prodrome of a term is a member like every other.

use std::collections::BTreeMap;

use prodrome_data::event::Hash;
use prodrome_term::term::{expand, Bodies, Expanded, Term, LIMIT};

use crate::fpl::Env;
use crate::lack::Lack;
use crate::node::{Node, Prodrome};

/// The bodies of each prodrome, which the calls of its functions call
/// (SPEC §7.5). A prodrome that the map does not hold holds no body.
pub type Library = BTreeMap<Prodrome, Bodies>;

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
///
/// The set also holds the bodies of each prodrome and the limit of the gas
/// of one call. A link reads each function expanded with the bodies of its
/// own prodrome under that limit (`docs/design-kernel-definitions.md`,
/// section 3): a call in the prodrome `G` calls the bodies of `G`, also
/// where another member reads `G` through a `RefIn`.
#[derive(Debug, Clone, PartialEq)]
pub struct Stores {
    members: BTreeMap<Prodrome, Member>,
    names: BTreeMap<String, Hash>,
    bodies: BTreeMap<Prodrome, Bodies>,
    limit: u128,
    /// The function of each entity of each member, expanded: a function of
    /// the fields above, computed when one of them changes.
    expanded: BTreeMap<Prodrome, BTreeMap<String, Expanded>>,
}

impl Default for Stores {
    fn default() -> Stores {
        Stores {
            members: BTreeMap::new(),
            names: BTreeMap::new(),
            bodies: BTreeMap::new(),
            limit: LIMIT,
            expanded: BTreeMap::new(),
        }
    }
}

impl Stores {
    /// The empty set: every reference names a node that the set does not
    /// hold, and every qualified reference reads `∅`. It holds no body, and
    /// its limit is [`LIMIT`].
    #[must_use]
    pub fn new() -> Stores {
        Stores::default()
    }

    /// These stores with `member` as the reading of `prodrome`. It replaces
    /// an earlier reading of `prodrome`.
    #[must_use]
    pub fn with(mut self, prodrome: Prodrome, member: Member) -> Stores {
        self.members.insert(prodrome.clone(), member);
        self.expand(&prodrome);
        self
    }

    /// These stores with `bodies` as the bodies of `prodrome`, which the
    /// calls of its functions call. It replaces the earlier bodies of
    /// `prodrome`.
    #[must_use]
    pub fn defining(mut self, prodrome: Prodrome, bodies: Bodies) -> Stores {
        self.bodies.insert(prodrome.clone(), bodies);
        self.expand(&prodrome);
        self
    }

    /// These stores with `limit` as the limit of the gas of one call.
    #[must_use]
    pub fn limited(mut self, limit: u128) -> Stores {
        self.limit = limit;
        let prodromes: Vec<Prodrome> = self.members.keys().cloned().collect();
        for prodrome in &prodromes {
            self.expand(prodrome);
        }
        self
    }

    /// Expands each function of the member of `prodrome` again.
    fn expand(&mut self, prodrome: &Prodrome) {
        let Some(member) = self.members.get(prodrome) else {
            return;
        };
        let bodies = self.bodies(prodrome);
        let expanded = member
            .specs
            .iter()
            .map(|(key, spec)| (key.clone(), expand(spec, bodies, self.limit)))
            .collect();
        self.expanded.insert(prodrome.clone(), expanded);
    }

    /// The bodies of `prodrome`; none where the set holds none.
    #[must_use]
    pub fn bodies(&self, prodrome: &Prodrome) -> &Bodies {
        static NONE: Bodies = Bodies::new();
        self.bodies.get(prodrome).unwrap_or(&NONE)
    }

    /// The limit of the gas of one call.
    #[must_use]
    pub fn limit(&self) -> u128 {
        self.limit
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

    /// The function of `node` expanded, which a link reads, and the
    /// environment of its prodrome.
    pub(crate) fn expanded(&self, node: &Node) -> Option<(&Expanded, &Env)> {
        let member = self.members.get(&node.prodrome)?;
        let function = self.expanded.get(&node.prodrome)?.get(&node.key)?;
        Some((function, &member.env))
    }

    /// The node that a reference in a function of `home` names: `Ref(key)`
    /// names the key of `home`, held or not, and `RefIn(store, key)` names
    /// the key of the member that `store` names. A `RefIn` to a store or a
    /// key that the set does not hold names no node, and reads `∅` (law 41).
    #[must_use]
    pub fn target(&self, home: &Prodrome, store: Option<&str>, key: &str) -> Option<Node> {
        self.reach(home, store, key).ok()
    }

    /// The node that a reference in a function of `home` names, as
    /// [`Stores::target`] gives it, or why a `RefIn` names none: the set
    /// holds no member that `store` names, or the member holds no `key`.
    ///
    /// # Errors
    ///
    /// The [`Lack`] of a `RefIn` that names no node. A `Ref` always names a
    /// node.
    pub fn reach(&self, home: &Prodrome, store: Option<&str>, key: &str) -> Result<Node, Lack> {
        match store {
            None => Ok(Node::new(home.clone(), key)),
            Some(store) => match self.named_by(store) {
                Some((prodrome, member)) if member.specs.contains_key(key) => {
                    Ok(Node::new(prodrome.clone(), key))
                }
                Some((prodrome, _)) => Err(Lack::Entity(Node::new(prodrome.clone(), key))),
                None => Err(Lack::Store {
                    store: store.to_owned(),
                    entity: key.to_owned(),
                }),
            },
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
        members
            .into_iter()
            .fold(Stores::new(), |stores, (prodrome, member)| {
                stores.with(prodrome, member)
            })
    }
}
