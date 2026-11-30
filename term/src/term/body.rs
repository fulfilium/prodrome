//! A body: a term of the body language, in which some fields hold
//! parameters (`docs/design-kernel-definitions.md`, section 2). A
//! definition gives a body a name, and a call holds the hash of a body.
//!
//! A [`Draft`] is a body as a writer or a parse builds it. [`mk_body`] admits
//! a draft whose parameters keep the rules of the note's section 2, "What
//! cannot be constructed", and gives a [`Body`]. Only `mk_body` builds a
//! `Body`, so a program that holds one holds a body that `mk_body` admitted.

use std::collections::BTreeMap;
use std::fmt;

use prodrome_data::event::Hash;
use thiserror::Error;

use super::fix::{self, infallible, Fix};
use super::functor::traverse_args;
use super::scalars::{Hole, Holed, Param, Sort};
use super::schema::{body_fields, each_hole};
use super::{Argument, KernelF};

/// One layer of a body. A layer of the kernel holds the fields of
/// [`Holed`], each a literal or a parameter of its sort. A reference names
/// an entity that is an argument, and `Arg` is a parameter of sort `term` at
/// a child.
#[derive(Debug, Clone, PartialEq)]
pub enum BodyF<A> {
    Kernel(KernelF<A, Holed>),
    /// The price of the entity that the parameter `todo` names.
    Ref {
        todo: Param,
    },
    /// A call to another body, whose arguments can hold the parameters of
    /// this one.
    Call {
        definition: Hash,
        args: Vec<Argument<A, Holed>>,
    },
    /// A parameter of sort `term`, at a child.
    Arg(Param),
}

impl<A> BodyF<A> {
    /// The layer with `f` applied to every child in declaration order; it
    /// stops at the first error. The children of a call are its term
    /// arguments.
    pub fn traverse<'a, B, E>(
        &'a self,
        mut f: impl FnMut(&'a A) -> Result<B, E>,
    ) -> Result<BodyF<B>, E> {
        Ok(match self {
            BodyF::Kernel(layer) => BodyF::Kernel(layer.traverse(f)?),
            BodyF::Ref { todo } => BodyF::Ref { todo: *todo },
            BodyF::Call { definition, args } => BodyF::Call {
                definition: definition.clone(),
                args: traverse_args(args, &mut f)?,
            },
            BodyF::Arg(param) => BodyF::Arg(*param),
        })
    }

    pub fn map<'a, B>(&'a self, mut f: impl FnMut(&'a A) -> B) -> BodyF<B> {
        infallible(self.traverse(|child| Ok(f(child))))
    }

    /// The child positions, in declaration order.
    pub fn children(&self) -> Vec<&A> {
        let mut children = Vec::new();
        self.map(|child| children.push(child));
        children
    }
}

/// The fixed point `Draft ≅ BodyF Draft`: a body before [`mk_body`] admits
/// it, built without checks. Each node holds the depth of its draft: 0 for a
/// layer with no child, and otherwise one more than its deepest child, each
/// constructor, call, reference and parameter one level, as the nesting of
/// SPEC §7.5 counts them.
#[derive(Clone, PartialEq)]
pub struct Draft {
    layer: Box<BodyF<Draft>>,
    depth: usize,
}

impl Draft {
    /// A draft of one layer. It is not inlined, as [`Term::new`](super::Term::new)
    /// is not.
    #[inline(never)]
    pub fn new(layer: BodyF<Draft>) -> Draft {
        let depth = super::depth::above(1, layer.children().into_iter().map(Draft::depth).max());
        Draft {
            layer: Box::new(layer),
            depth,
        }
    }

    #[inline]
    pub fn out(&self) -> &BodyF<Draft> {
        &self.layer
    }

    /// The depth of the draft, which [`mk_body`] bounds by
    /// [`DEPTH`](super::DEPTH).
    #[inline]
    #[must_use]
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// The fold of `alg` over each layer, children first.
    pub fn cata<R>(&self, mut alg: impl FnMut(BodyF<R>) -> R) -> R {
        infallible(fix::try_cata(self, &mut |layer| Ok(alg(layer))))
    }
}

/// The draft as its layers, as a derived `Debug` of `Draft(Box<BodyF<Draft>>)`
/// prints it.
impl fmt::Debug for Draft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Draft").field(self.out()).finish()
    }
}

impl Fix for Draft {
    type Layer<B> = BodyF<B>;

    fn traverse<'a, B, E>(
        &'a self,
        f: impl FnMut(&'a Draft) -> Result<B, E>,
    ) -> Result<BodyF<B>, E> {
        self.out().traverse(f)
    }

    fn children<B>(layer: &BodyF<B>) -> Vec<&B> {
        layer.children()
    }
}

/// A body that [`mk_body`] admitted, with the sort of each parameter and the
/// hash of the body (SPEC §7.4).
#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    draft: Draft,
    sorts: Vec<Sort>,
    hash: Hash,
}

impl Body {
    /// The body's layers.
    #[must_use]
    pub fn draft(&self) -> &Draft {
        &self.draft
    }

    /// The sort of each parameter, by index.
    #[must_use]
    pub fn sorts(&self) -> &[Sort] {
        &self.sorts
    }

    /// The hash of the body, which a call to it holds.
    #[must_use]
    pub fn hash(&self) -> &Hash {
        &self.hash
    }
}

/// Why [`mk_body`] refuses a body: the first of the note's three rules that
/// fails, in their order (`docs/design-kernel-definitions.md`, section 2,
/// "What cannot be constructed"). A draft keeps rules 2 and 3 by its type,
/// so only the parse of a body's literal, which reads text that any program
/// may have written, finds their refusals.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Inadmissible {
    /// Rule 1: one index holds two sorts.
    #[error("parameter {} has two sorts, {first} and {second}", index.0)]
    TwoSorts {
        index: Param,
        first: Sort,
        second: Sort,
    },
    /// Rule 1: an index that no parameter holds, below one that a parameter
    /// holds.
    #[error("parameter {} is not used, but a later one is", .0.0)]
    Unused(Param),
    /// Rule 2: a parameter at a field of another sort, or at a field that
    /// takes no parameter.
    #[error("{constructor}.{field} cannot hold a parameter of sort {}", hole.sort)]
    Misplaced {
        constructor: String,
        field: &'static str,
        hole: Hole,
    },
    /// Rule 3: an entity field that holds a literal name. A body names an
    /// entity only through a parameter.
    #[error("{constructor}.{field} must hold a parameter of sort entity, not a name")]
    Named {
        constructor: String,
        field: &'static str,
    },
    /// Rule 3: a reference into another store.
    #[error("a body cannot hold a RefIn")]
    RefIn,
    /// Before the three rules: a draft deeper than
    /// [`DEPTH`](super::DEPTH), with its depth. The parse of a body never
    /// gives one, because a literal nests at most 128 levels.
    #[error("a body nests at most {depth} levels deep, and this one nests {0}", depth = super::DEPTH)]
    TooDeep(usize),
}

/// The draft as a body, where its parameters keep rule 1: their indices are
/// `0 … n − 1`, each used, each with one sort. Rules 2 and 3 hold of every
/// draft by its type.
///
/// Law 103.
///
/// # Errors
///
/// Returns [`Inadmissible::TooDeep`] for a draft deeper than
/// [`DEPTH`](super::DEPTH), and otherwise the [`Inadmissible`] of rule 1
/// that the first parameter in declaration order breaks.
pub fn mk_body(draft: Draft) -> Result<Body, Inadmissible> {
    if draft.depth() > super::DEPTH {
        return Err(Inadmissible::TooDeep(draft.depth()));
    }
    let mut holes = Vec::new();
    draft.cata(|layer| {
        each_hole(&body_fields(&layer), &mut |hole| holes.push(*hole));
    });
    let sorts = sorts_of(holes)?;
    let hash = draft.hash();
    Ok(Body { draft, sorts, hash })
}

/// The sort of each index of `holes`, given in declaration order, where
/// they keep rule 1.
pub(crate) fn sorts_of(holes: impl IntoIterator<Item = Hole>) -> Result<Vec<Sort>, Inadmissible> {
    let mut sorts: BTreeMap<Param, Sort> = BTreeMap::new();
    for hole in holes {
        match sorts.get(&hole.index) {
            Some(first) if *first != hole.sort => {
                return Err(Inadmissible::TwoSorts {
                    index: hole.index,
                    first: *first,
                    second: hole.sort,
                })
            }
            Some(_) => {}
            None => {
                sorts.insert(hole.index, hole.sort);
            }
        }
    }
    let mut admitted = Vec::with_capacity(sorts.len());
    for (expected, (index, sort)) in (0u16..).zip(sorts) {
        if index != Param(expected) {
            return Err(Inadmissible::Unused(Param(expected)));
        }
        admitted.push(sort);
    }
    Ok(admitted)
}
