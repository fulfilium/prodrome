//! What a row that does not link lacks: the nodes that the set of stores
//! does not hold, the calls that did not expand
//! (`docs/design-kernel-definitions.md`, section 3), and whether the link
//! would be deeper than the bound on the depth of a term (SPEC §7.2).

use std::collections::BTreeSet;
use std::fmt;

use prodrome_term::term::{Unexpanded, DEPTH};

use crate::node::Node;

/// The nodes that a walk meets and that the set does not hold, and, beside
/// them, the finding of each call that did not expand and that the walk
/// reaches, and whether a term that the link builds would be deeper than
/// [`DEPTH`](prodrome_term::term::DEPTH). Linking reads a call that did not
/// expand exactly as a reference to a node that the set does not hold, and
/// a term too deep in the same way.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unknown {
    pub nodes: BTreeSet<Node>,
    pub calls: BTreeSet<Unexpanded>,
    pub nesting: Nesting,
}

/// Whether the link of a row would build a closed term deeper than
/// [`DEPTH`](prodrome_term::term::DEPTH) (SPEC §7.2, "Depth"). The link gives
/// no such term: the row does not link where it would.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Nesting {
    #[default]
    Within,
    TooDeep,
}

/// The sentence that a reader prints for the nesting of a link.
impl fmt::Display for Nesting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Nesting::Within => write!(f, "the linked term nests within {DEPTH} levels"),
            Nesting::TooDeep => write!(f, "the linked term nests deeper than {DEPTH} levels"),
        }
    }
}

impl Unknown {
    /// The one node `node`.
    #[must_use]
    pub fn node(node: Node) -> Unknown {
        Unknown {
            nodes: BTreeSet::from([node]),
            ..Unknown::default()
        }
    }

    /// The one call `call`.
    #[must_use]
    pub fn call(call: Unexpanded) -> Unknown {
        Unknown {
            calls: BTreeSet::from([call]),
            ..Unknown::default()
        }
    }

    /// A term too deep, and nothing else.
    #[must_use]
    pub fn too_deep() -> Unknown {
        Unknown {
            nesting: Nesting::TooDeep,
            ..Unknown::default()
        }
    }

    /// Whether the walk met nothing that the set lacks and no term too deep.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty() && self.calls.is_empty() && self.nesting == Nesting::Within
    }

    /// Adds every node and call of `other`, and its term too deep.
    pub fn extend(&mut self, other: Unknown) {
        self.nodes.extend(other.nodes);
        self.calls.extend(other.calls);
        self.nesting = self.nesting.max(other.nesting);
    }
}
