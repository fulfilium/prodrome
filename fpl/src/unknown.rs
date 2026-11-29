//! What a row that does not link lacks: the nodes that the set of stores
//! does not hold, and the calls that did not expand
//! (`docs/design-kernel-definitions.md`, section 3).

use std::collections::BTreeSet;

use prodrome_term::term::Unexpanded;

use crate::node::Node;

/// The nodes that a walk meets and that the set does not hold, and, beside
/// them, the finding of each call that did not expand and that the walk
/// reaches. Linking reads a call that did not expand exactly as a reference
/// to a node that the set does not hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unknown {
    pub nodes: BTreeSet<Node>,
    pub calls: BTreeSet<Unexpanded>,
}

impl Unknown {
    /// The one node `node`.
    #[must_use]
    pub fn node(node: Node) -> Unknown {
        Unknown {
            nodes: BTreeSet::from([node]),
            calls: BTreeSet::new(),
        }
    }

    /// The one call `call`.
    #[must_use]
    pub fn call(call: Unexpanded) -> Unknown {
        Unknown {
            nodes: BTreeSet::new(),
            calls: BTreeSet::from([call]),
        }
    }

    /// Whether the walk met nothing that the set lacks.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty() && self.calls.is_empty()
    }

    /// Adds every node and call of `other`.
    pub fn extend(&mut self, other: Unknown) {
        self.nodes.extend(other.nodes);
        self.calls.extend(other.calls);
    }
}
