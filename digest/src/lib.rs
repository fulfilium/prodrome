//! A digest: a summary tree over an append-only log of lines, read through
//! a view that fits two waters (design §6.5, laws 46, 88 to 91 and 132).
//!
//! The caller writes and records each summary; this module reads only which
//! nodes have a summary and its length in bytes (`summarized(name)`). The
//! caller also says what each line costs in a view (`line(node)`), for
//! example [`Node::bytes`].
//!
//! The crate depends only on `prodrome-data` and `prodrome-memo`.
//! `prodrome-core` re-exports it as `prodrome::digest`.

#![warn(clippy::pedantic)]

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use prodrome_data::event::Hash;
use prodrome_data::topo;
use prodrome_memo::{self as memo, Algebra};

mod cut;
mod prefixes;
mod waters;

use cut::{Arena, Cut};
pub use waters::Waters;

/// The monoid that every node carries up the tree. `join` must be
/// associative, with `empty` as its unit.
pub trait Measure: Clone + Eq {
    /// The measure of no lines.
    fn empty() -> Self;
    /// The measure of `self`'s lines followed by `other`'s.
    #[must_use]
    fn join(&self, other: &Self) -> Self;
}

/// The measure of lines given in order, the monoid's fold: the one fold
/// a chunk and [`Measured`] share.
fn joined<'m, M: Measure + 'm>(measures: impl IntoIterator<Item = &'m M>) -> M {
    measures
        .into_iter()
        .fold(M::empty(), |measure, next| measure.join(next))
}

/// No measure at all.
impl Measure for () {
    fn empty() {}
    fn join(&self, (): &()) {}
}

/// A line of the log.
///
/// The name must be the line's content name, and every other field must be
/// a function of it, because a tree, a [`read`] key and a [`Measured`] fold
/// are keyed by names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaf<M, P = Vec<Hash>> {
    pub name: Hash,
    /// The lines that its writer had seen. A line that names only lines
    /// that the log does not hold rests on nothing. `P` is `()` for a line
    /// whose place in the log is given ([`tree_in_order`]).
    pub parents: P,
    /// The line's length in bytes: what it costs in a view when the caller
    /// charges [`Node::bytes`].
    pub bytes: u32,
    /// What the line carries up the tree.
    pub measure: M,
}

/// A node of the tree: a line, or a chunk of up to
/// [`memo::balance::WIDEST`] consecutive nodes. Only the last chunk of a
/// level can hold one node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node<M> {
    name: Hash,
    span: Range<usize>,
    level: usize,
    bytes: u64,
    measure: M,
    children: Vec<Node<M>>,
}

impl<M> Node<M> {
    /// Its content name: a line's own, or [`memo::name`] over a chunk's
    /// children.
    #[must_use]
    pub fn name(&self) -> &Hash {
        &self.name
    }

    /// The lines it spans, as positions in the log.
    #[must_use]
    pub fn span(&self) -> Range<usize> {
        self.span.clone()
    }

    /// Its height: 0 for a line, one more than its children's for a chunk.
    /// Every line is at one depth, so every child of a node is one level
    /// below it.
    #[must_use]
    pub fn level(&self) -> usize {
        self.level
    }

    /// The sum of [`Leaf::bytes`] over the lines that it spans.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// The fold of its lines' measures.
    #[must_use]
    pub fn measure(&self) -> &M {
        &self.measure
    }

    /// Its children, in the log's order; none for a line.
    #[must_use]
    pub fn children(&self) -> &[Node<M>] {
        &self.children
    }

    /// Whether it is a line.
    #[must_use]
    pub fn is_leaf(&self) -> bool {
        self.children.is_empty()
    }

    /// The node as a part of a view.
    #[must_use]
    pub fn part(&self) -> Part {
        Part {
            node: self.name,
            span: self.span(),
        }
    }

    /// The node and every node beneath it, each before its children, in the
    /// log's order. Its lines are those that [`Node::is_leaf`] keeps.
    pub fn nodes(&self) -> impl Iterator<Item = &Node<M>> {
        let mut stack = vec![self];
        std::iter::from_fn(move || {
            let node = stack.pop()?;
            stack.extend(node.children.iter().rev());
            Some(node)
        })
    }

    /// The nodes that span exactly the lines of this one, this one first. A
    /// chunk of one child spans the lines of that child.
    pub fn same_lines(&self) -> impl Iterator<Item = &Node<M>> {
        std::iter::successors(Some(self), |node| match node.children() {
            [only] => Some(only),
            _ => None,
        })
    }
}

impl<M> memo::Tree for Node<M> {
    fn name(&self) -> &Hash {
        &self.name
    }

    fn children(&self) -> impl Iterator<Item = &Self> {
        self.children.iter()
    }
}

/// The summary tree over a nonempty log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tree<M> {
    root: Node<M>,
}

impl<M> Tree<M> {
    /// The root, spanning the whole log.
    #[must_use]
    pub fn root(&self) -> &Node<M> {
        &self.root
    }

    /// How many lines the log holds: one or more.
    #[must_use]
    pub fn lines(&self) -> usize {
        self.root.span.end
    }

    /// Whether `node` is settled: it does not hold the last line, so no
    /// appended line renames it. A summary of a node that holds the last line
    /// goes stale at the next line.
    #[must_use]
    pub fn settled(&self, node: &Node<M>) -> bool {
        node.span.end < self.lines()
    }

    #[must_use]
    pub fn node(&self, name: &Hash) -> Option<&Node<M>> {
        self.root.nodes().find(|node| node.name() == name)
    }

    /// The largest nodes that lie within the lines `span`, in order (law 50).
    /// `None` for an empty span, or one that reaches past the last line.
    #[must_use]
    pub fn cover(&self, span: Range<usize>) -> Option<Vec<&Node<M>>> {
        fn within<'t, M>(node: &'t Node<M>, span: &Range<usize>, out: &mut Vec<&'t Node<M>>) {
            let lines = node.span();
            if span.start <= lines.start && lines.end <= span.end {
                out.push(node);
            } else if lines.start < span.end && span.start < lines.end {
                for child in node.children() {
                    within(child, span, out);
                }
            }
        }
        if span.is_empty() || span.end > self.lines() {
            return None;
        }
        let mut out = Vec::new();
        within(&self.root, &span, &mut out);
        Some(out)
    }
}

/// A log whose lines rest on one another in a cycle, with the least line
/// that no order places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle(pub Hash);

/// The tree over the set of `leaves`, given in any order and any number of
/// times, or `None` for no lines (law 46).
///
/// # Errors
///
/// [`Cycle`] when the lines rest on one another in a cycle.
pub fn tree<M: Measure>(leaves: Vec<Leaf<M>>) -> Result<Option<Tree<M>>, Cycle> {
    let mut lines: BTreeMap<Hash, Leaf<M>> = BTreeMap::new();
    for leaf in leaves {
        lines.entry(leaf.name).or_insert(leaf);
    }
    let rests_on: BTreeMap<&Hash, Vec<&Hash>> = lines
        .iter()
        .map(|(name, leaf)| (name, leaf.parents.iter().collect()))
        .collect();
    let order: Vec<Hash> = topo::linear(&rests_on)
        .map_err(|stuck| Cycle(*stuck))?
        .into_iter()
        .copied()
        .collect();
    let ordered = order
        .into_iter()
        .filter_map(|name| lines.remove(&name))
        .map(|leaf| Leaf {
            name: leaf.name,
            parents: (),
            bytes: leaf.bytes,
            measure: leaf.measure,
        });
    Ok(tree_in_order(ordered))
}

/// The tree over `lines` in the order given, or `None` for no lines: the
/// [`tree`] of the same lines where each rests on the one before (law 46). A
/// line given again adds nothing. No order of lines is a cycle, so there is
/// no [`Cycle`] to return.
pub fn tree_in_order<M: Measure>(lines: impl IntoIterator<Item = Leaf<M, ()>>) -> Option<Tree<M>> {
    let mut seen = BTreeSet::new();
    let nodes = lines
        .into_iter()
        .filter(|line| seen.insert(line.name))
        .enumerate()
        .map(|(at, line)| Node {
            name: line.name,
            span: at..at + 1,
            level: 0,
            bytes: u64::from(line.bytes),
            measure: line.measure,
            children: Vec::new(),
        })
        .collect();
    memo::balance(nodes, |children: Vec<Node<M>>| Node {
        name: memo::name(b"digest", children.iter().map(Node::name)),
        span: children[0].span.start..children[children.len() - 1].span.end,
        level: children[0].level + 1,
        bytes: children.iter().map(Node::bytes).sum(),
        measure: joined(children.iter().map(Node::measure)),
        children,
    })
    .map(|root| Tree { root })
}

/// The measure as an algebra for [`fn@memo::fold`]. A fold can memoise it
/// by node name because a line's measure is a function of its name
/// ([`Leaf`]).
#[derive(Debug, Clone)]
pub struct Measured(Hash);

impl Default for Measured {
    fn default() -> Self {
        Measured(memo::name(b"digest measure", []))
    }
}

impl<M: Measure> Algebra<Node<M>> for Measured {
    type Out = M;
    fn name(&self) -> &Hash {
        &self.0
    }
    fn apply(&self, node: &Node<M>, children: Vec<M>) -> M {
        if node.is_leaf() {
            node.measure.clone()
        } else {
            joined(&children)
        }
    }
}

/// The name of the tree as read under its costs: its root's name, and, in
/// order, every line's cost and every inner node's summary length or absence.
///
/// A cache of [`view`] or [`pending`] keyed by this name and the waters is
/// never stale (law 46). A line's measure is not covered, because it is a
/// function of the line's name ([`Leaf`]).
#[must_use]
pub fn read<M>(
    tree: &Tree<M>,
    line: impl Fn(&Node<M>) -> u64,
    summarized: impl Fn(&Hash) -> Option<u32>,
) -> Hash {
    let mut own = Vec::new();
    for node in tree.root.nodes() {
        if node.is_leaf() {
            own.extend(line(node).to_be_bytes());
        } else {
            match summarized(&node.name) {
                Some(bytes) => {
                    own.push(1);
                    own.extend(bytes.to_be_bytes());
                }
                None => own.push(0),
            }
        }
    }
    memo::name(&own, [&tree.root.name])
}

/// A part of a view: a node, standing for the lines it spans.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Part {
    /// The node's content name.
    pub node: Hash,
    /// The lines it spans.
    pub span: Range<usize>,
}

impl Part {
    /// A handle to show a reader, `first+lines`. A line that arrives before the
    /// part moves the handle; only the node's name stays the same.
    #[must_use]
    pub fn handle(&self) -> String {
        format!("{}+{}", self.span.start, self.span.len())
    }
}

/// A cut through the tree under two waters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct View {
    /// The parts, in the log's order, tiling it.
    pub parts: Vec<Part>,
    /// What the parts cost in bytes: each line's cost and each summary's.
    pub bytes: u64,
    /// The nodes to summarise next for this view, in the log's order
    /// (design §6.5, "What waits is what to summarise").
    pub waiting: Vec<Hash>,
}

/// The nodes whose summary can be written now, smallest first and then
/// leftmost (law 46). A caller can write summaries of different nodes in
/// any order, or at once.
#[must_use]
pub fn pending<M>(tree: &Tree<M>, summarized: impl Fn(&Hash) -> Option<u32>) -> Vec<Hash> {
    let mut ready: Vec<&Node<M>> = tree
        .root
        .nodes()
        .filter(|node| {
            !node.is_leaf()
                && tree.settled(node)
                && summarized(&node.name).is_none()
                && node
                    .children
                    .iter()
                    .all(|child| child.is_leaf() || summarized(&child.name).is_some())
        })
        .collect();
    ready.sort_by_key(|node| (node.span.len(), node.span.start));
    ready.into_iter().map(|node| node.name).collect()
}

/// The children of `name` as parts; `None` when the tree has no inner node
/// of that name (a line does not open).
#[must_use]
pub fn zoom<M>(tree: &Tree<M>, name: &Hash) -> Option<Vec<Part>> {
    let node = tree.node(name).filter(|node| !node.is_leaf())?;
    Some(node.children.iter().map(Node::part).collect())
}

/// The view of the log under the two `waters` (design §6.5, laws 46, 88,
/// 89 and 132). A line costs `line(node)`, and an inner node with a summary
/// costs `summarized(name)`. Each of the two must be a function of the
/// node's name. To charge each line its [`Leaf::bytes`], pass
/// [`Node::bytes`].
///
/// The view is greedy: it can stop over its waters although a fit with a
/// coarser node to the left exists.
///
/// The most due node closes first, where the due of a node is its age over its
/// size in lines, and a tie goes to the older node. An arrival that makes no
/// merge adds one part at the end of the view and changes no other part (law
/// 89). A merge ends at or under the low water, or where no admissible
/// closing is left (law 132). With [`Waters::at`], the view closes only
/// until it fits (law 88).
///
/// # Cost
///
/// For a tree of `n` nodes and depth `d`, a line's arrival and each closing
/// update `d` ancestors in time `O(d log n)`, and each node closes, or comes
/// to lie within a part, at most once. Trying a closing takes time
/// `O(log n)`, and a search for a closing keeps at most `d` candidate nodes
/// for each part of the view. Each arrival ends at most one search that
/// finds no closing. So the waters do not change the bound: a low water
/// under the high water makes the same closings at fewer arrivals.
#[must_use]
pub fn view<M>(
    tree: &Tree<M>,
    line: impl Fn(&Node<M>) -> u64,
    summarized: impl Fn(&Hash) -> Option<u32>,
    waters: Waters,
) -> View {
    let arena = Arena::of(tree);
    let cost: Vec<Option<u64>> = arena
        .nodes
        .iter()
        .map(|node| {
            if node.is_leaf() {
                Some(line(node))
            } else {
                summarized(&node.name).map(u64::from)
            }
        })
        .collect();
    // What `pending` offers, by id.
    let ready: BTreeSet<usize> = (0..arena.nodes.len())
        .filter(|&id| {
            let node = arena.nodes[id];
            !node.is_leaf()
                && tree.settled(node)
                && cost[id].is_none()
                && arena.children(id).all(|child| cost[child].is_some())
        })
        .collect();
    let mut cut = Cut::new(&arena, &cost, &ready);
    for (at, &id) in arena.leaves.iter().enumerate() {
        cut.arrive(at, id, line(arena.nodes[id]));
        if cut.bytes() > waters.high() {
            while cut.bytes() > waters.low() && cut.close_most_due() {}
        }
    }
    View {
        parts: cut
            .parts()
            .into_iter()
            .map(|id| arena.nodes[id].part())
            .collect(),
        bytes: cut.bytes(),
        waiting: cut.waiting().map(|id| arena.nodes[id].name).collect(),
    }
}
