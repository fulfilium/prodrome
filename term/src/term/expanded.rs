//! An expanded term: a term after `expand`, with no call
//! (`docs/design-kernel-definitions.md`, section 3). Where a call cannot
//! expand, a leaf holds the finding. Only linking reads that leaf, and no
//! [`Closed`] term holds one.

use std::fmt;

use prodrome_data::event::Hash;

use super::depth;
use super::fix::{self, infallible, Fix};
use super::{Closed, KernelF, Sort, Stage, Term, TermF};
use crate::schedule::Schedule;

/// One layer of an expanded term: a layer of the kernel, a reference, or the
/// leaf of a call that did not expand.
#[derive(Debug, Clone, PartialEq)]
pub enum ExpandedF<A> {
    Kernel(KernelF<A>),
    /// A reference, as [`TermF::Ref`](super::TermF::Ref) holds it.
    Ref {
        store: Option<String>,
        entity: String,
    },
    /// The place of a call that did not expand.
    Unexpanded(Unexpanded),
}

/// Why a call did not expand. A row whose walk reaches the call does not
/// link, as a reference to a todo that the set does not hold does not link.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unexpanded {
    /// The reading holds no body with the call's hash.
    Undefined(Hash),
    /// The call does not fit the body that its hash names.
    Unfit(Hash, Unfit),
    /// The call costs more gas than the reading's limit: its plain
    /// expansion has this many nodes.
    TooLarge(Hash, u128),
    /// The plain expansion of the call nests deeper than
    /// [`DEPTH`](super::DEPTH) levels (SPEC §7.5, "Nesting").
    TooDeep(Hash),
}

/// How a call does not fit its body.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Unfit {
    /// The call holds `arguments` arguments, and the body has `parameters`
    /// parameters.
    Count { parameters: usize, arguments: usize },
    /// The argument `index` is not of the parameter's sort.
    Sort { index: usize, sort: Sort },
    /// The argument `index` is of the parameter's sort, and the sort refuses
    /// its value.
    Value { index: usize, why: String },
    /// A field's smart constructor refuses the value that the expansion
    /// gives it.
    Bound(String),
}

impl Unexpanded {
    /// The hash of the body that the call names.
    #[must_use]
    pub fn definition(&self) -> &Hash {
        match self {
            Unexpanded::Undefined(hash)
            | Unexpanded::Unfit(hash, _)
            | Unexpanded::TooLarge(hash, _)
            | Unexpanded::TooDeep(hash) => hash,
        }
    }
}

impl Unexpanded {
    /// The finding in the words of its `Display`, with `hash` printed in
    /// place of the hash of the body, so that a reader can print a name
    /// beside the hash and keep the library's words.
    #[must_use]
    pub fn shown<'a>(&'a self, hash: &'a dyn fmt::Display) -> Said<'a> {
        Said {
            finding: self,
            hash,
        }
    }
}

/// A finding in the words of its `Display`, with another print of its hash
/// ([`Unexpanded::shown`]).
pub struct Said<'a> {
    finding: &'a Unexpanded,
    hash: &'a dyn fmt::Display,
}

impl fmt::Display for Said<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hash = self.hash;
        match self.finding {
            Unexpanded::Undefined(_) => write!(f, "definition not held: {hash}"),
            Unexpanded::Unfit(_, unfit) => {
                write!(f, "the call does not fit definition {hash}: {unfit}")
            }
            Unexpanded::TooLarge(_, cost) => write!(
                f,
                "the call of definition {hash} costs {cost} nodes, more than the limit"
            ),
            Unexpanded::TooDeep(_) => write!(
                f,
                "the call of definition {hash} nests deeper than {} levels",
                super::DEPTH
            ),
        }
    }
}

impl fmt::Display for Unexpanded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.shown(self.definition()))
    }
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unfit::Count {
                parameters,
                arguments,
            } => write!(f, "{arguments} arguments for {parameters} parameters"),
            Unfit::Sort { index, sort } => write!(f, "argument {index} is not of sort {sort}"),
            Unfit::Value { index, why } => write!(f, "argument {index}: {why}"),
            Unfit::Bound(why) => f.write_str(why),
        }
    }
}

impl<A> ExpandedF<A> {
    /// The layer with `f` applied to every child in declaration order; it
    /// stops at the first error.
    pub fn traverse<'a, B, E>(
        &'a self,
        f: impl FnMut(&'a A) -> Result<B, E>,
    ) -> Result<ExpandedF<B>, E> {
        Ok(match self {
            ExpandedF::Kernel(layer) => ExpandedF::Kernel(layer.traverse(f)?),
            ExpandedF::Ref { store, entity } => ExpandedF::Ref {
                store: store.clone(),
                entity: entity.clone(),
            },
            ExpandedF::Unexpanded(finding) => ExpandedF::Unexpanded(finding.clone()),
        })
    }

    pub fn map<'a, B>(&'a self, mut f: impl FnMut(&'a A) -> B) -> ExpandedF<B> {
        infallible(self.traverse(|child| Ok(f(child))))
    }

    /// The child positions, in declaration order.
    pub fn children(&self) -> Vec<&A> {
        let mut children = Vec::new();
        if let ExpandedF::Kernel(layer) = self {
            layer.each_child(|child| children.push(child));
        }
        children
    }
}

/// The fixed point `Expanded ≅ ExpandedF Expanded`. Each node holds the
/// depth of its term (SPEC §7, "Depth").
#[derive(Clone, PartialEq)]
pub struct Expanded {
    layer: Box<ExpandedF<Expanded>>,
    depth: usize,
}

impl Expanded {
    /// An expanded term of one layer, built without checks. It is not
    /// inlined, as [`Term::new`](super::Term::new) is not.
    #[inline(never)]
    pub fn new(layer: ExpandedF<Expanded>) -> Expanded {
        let depth = match &layer {
            ExpandedF::Kernel(layer) => depth::of_kernel(layer, Expanded::depth),
            ExpandedF::Ref { .. } | ExpandedF::Unexpanded(_) => 0,
        };
        Expanded {
            layer: Box::new(layer),
            depth,
        }
    }

    #[inline]
    pub fn out(&self) -> &ExpandedF<Expanded> {
        &self.layer
    }

    #[inline]
    pub(crate) fn into_out(self) -> ExpandedF<Expanded> {
        *self.layer
    }

    /// The depth of the term (SPEC §7, "Depth").
    #[inline]
    #[must_use]
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// The fold of `alg` over each layer, children first.
    pub fn cata<R>(&self, mut alg: impl FnMut(ExpandedF<R>) -> R) -> R {
        infallible(self.try_cata(|layer| Ok(alg(layer))))
    }

    /// The fold of `alg` over each layer, children first, stopping at the
    /// first error in declaration order.
    pub fn try_cata<R, E>(
        &self,
        mut alg: impl FnMut(ExpandedF<R>) -> Result<R, E>,
    ) -> Result<R, E> {
        fix::try_cata(self, &mut alg)
    }

    /// The term as a closed term, where it holds no reference and no
    /// finding; `None` where it must be linked.
    #[must_use]
    pub fn closed(&self) -> Option<Closed> {
        self.try_cata(|layer| match layer {
            ExpandedF::Kernel(layer) => Ok(Closed::new(layer)),
            ExpandedF::Ref { .. } | ExpandedF::Unexpanded(_) => Err(()),
        })
        .ok()
    }

    /// The expansion as a stored term without a call; `None` where a call did
    /// not expand.
    #[must_use]
    pub fn stored(&self) -> Option<Term> {
        self.try_cata(|layer| match layer {
            ExpandedF::Kernel(layer) => Ok(Term::new(TermF::Kernel(layer))),
            ExpandedF::Ref { store, entity } => Ok(Term::new(TermF::Ref { store, entity })),
            ExpandedF::Unexpanded(_) => Err(()),
        })
        .ok()
    }

    /// The first finding of the term, in declaration order.
    #[must_use]
    pub fn finding(&self) -> Option<Unexpanded> {
        self.try_cata(|layer| match layer {
            ExpandedF::Kernel(_) | ExpandedF::Ref { .. } => Ok(()),
            ExpandedF::Unexpanded(finding) => Err(finding),
        })
        .err()
    }
}

/// The term as its layers, as a derived `Debug` of
/// `Expanded(Box<ExpandedF<Expanded>>)` prints it.
impl fmt::Debug for Expanded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Expanded").field(self.out()).finish()
    }
}

impl Fix for Expanded {
    type Layer<B> = ExpandedF<B>;

    fn traverse<'a, B, E>(
        &'a self,
        f: impl FnMut(&'a Expanded) -> Result<B, E>,
    ) -> Result<ExpandedF<B>, E> {
        self.out().traverse(f)
    }

    fn children<B>(layer: &ExpandedF<B>) -> Vec<&B> {
        layer.children()
    }
}

impl Stage for Expanded {
    fn layer(layer: KernelF<Expanded>) -> Expanded {
        Expanded::new(ExpandedF::Kernel(layer))
    }

    fn into_schedule(self) -> Result<Schedule<Expanded>, Expanded> {
        match self.into_out() {
            ExpandedF::Kernel(KernelF::Piecewise(schedule)) => Ok(schedule),
            layer => Err(Expanded::new(layer)),
        }
    }

    fn bounded(self) -> Result<Expanded, usize> {
        Ok(self)
    }
}
