//! A closed term: a term over the kernel alone (SPEC §7.2). A store holds a
//! [`Term`], which can hold a reference. `prodrome-fpl`'s `link` replaces
//! every reference and builds a `Closed`, and every evaluator reads a
//! `Closed`. The type has no constructor for a reference, so a reader of a
//! closed term has no case for one.

use std::fmt;

use super::depth;
use super::fix::{self, infallible, Fix};
use super::{normalize, KernelF, Term, TermF};
use crate::fpl::{made, FplError};

/// The fixed point `Closed ≅ KernelF Closed`. Each node holds the depth of
/// its term (SPEC §7, "Depth").
#[derive(Clone, PartialEq)]
pub struct Closed {
    layer: Box<KernelF<Closed>>,
    depth: usize,
}

impl Closed {
    /// A closed term of one layer, built without the checks of the `mk_*`
    /// constructors, as [`Term::new`] is. It is not inlined, as
    /// [`Term::new`] is not.
    #[inline(never)]
    pub fn new(layer: KernelF<Closed>) -> Closed {
        let depth = depth::of_kernel(&layer, Closed::depth);
        Closed {
            layer: Box::new(layer),
            depth,
        }
    }

    /// A closed term of one layer, if the layer keeps the bounds of SPEC §7
    /// that the `mk_*` constructors check: the smart constructor of a closed
    /// term.
    ///
    /// # Errors
    ///
    /// The refusal of the layer's smart constructor.
    pub fn checked(layer: KernelF<Closed>) -> Result<Closed, FplError> {
        made(layer)
    }

    #[inline]
    pub fn out(&self) -> &KernelF<Closed> {
        &self.layer
    }

    #[inline]
    pub(crate) fn into_out(self) -> KernelF<Closed> {
        *self.layer
    }

    /// The depth of the term (SPEC §7, "Depth"): the link gives no closed
    /// term deeper than [`DEPTH`](super::DEPTH).
    #[inline]
    #[must_use]
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// `term` as a closed term, where it holds no reference and no call;
    /// `None` where it must be expanded or linked.
    #[must_use]
    pub fn of(term: &Term) -> Option<Closed> {
        term.try_cata(|layer| match layer {
            TermF::Kernel(layer) => Ok(Closed::new(layer)),
            TermF::Ref { .. } | TermF::Call { .. } => Err(()),
        })
        .ok()
    }

    /// The closed term as a term of a store, which prints and hashes as any
    /// term.
    #[must_use]
    pub fn term(&self) -> Term {
        self.cata(|layer| Term::new(TermF::Kernel(layer)))
    }

    /// The closed term as a term of a store that prints: each layer rebuilt
    /// by its smart constructor, as the parse of its print rebuilds it. A
    /// program that stores a closed term, such as the writer of a snapshot
    /// (SPEC §7.2, "A snapshot"), calls this function first, because
    /// [`Closed::term`] keeps no bound of the grammar.
    ///
    /// # Errors
    ///
    /// The first refusal of a smart constructor, from the leaves up: an
    /// instant outside the years 1 to 9999, which the normal form or the
    /// chain compiler can build, or a term deeper than
    /// [`DEPTH`](super::DEPTH).
    pub fn printable(&self) -> Result<Term, FplError> {
        fix::try_cata(self, &mut |layer| made(layer))
    }

    /// The term in normal form (SPEC §7), for evaluation and analysis. A shift
    /// can move a knot outside the years that the grammar prints, and then
    /// the print of [`Closed::term`] fails.
    #[must_use]
    pub fn normalize(&self) -> Closed {
        self.cata(normalize::layer)
    }

    /// The fold of `alg` over each layer, children first.
    pub fn cata<R>(&self, mut alg: impl FnMut(KernelF<R>) -> R) -> R {
        infallible(fix::try_cata(self, &mut |layer| Ok(alg(layer))))
    }

    /// The fold that also sees each subterm it folded.
    pub fn para<R>(&self, mut alg: impl FnMut(KernelF<(&Closed, R)>) -> R) -> R {
        fix::para(self, &mut alg)
    }

    /// Whether `node` holds of this term or of any term beneath it.
    pub fn any(&self, node: impl Fn(&KernelF<bool>) -> bool) -> bool {
        fix::any(self, &node)
    }
}

/// The term as its layers, as a derived `Debug` of
/// `Closed(Box<KernelF<Closed>>)` prints it.
impl fmt::Debug for Closed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Closed").field(self.out()).finish()
    }
}

impl Fix for Closed {
    type Layer<B> = KernelF<B>;

    fn traverse<'a, B, E>(
        &'a self,
        f: impl FnMut(&'a Closed) -> Result<B, E>,
    ) -> Result<KernelF<B>, E> {
        self.out().traverse(f)
    }

    fn children<B>(layer: &KernelF<B>) -> Vec<&B> {
        layer.children()
    }
}
