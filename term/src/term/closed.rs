//! A closed term: a term over the kernel alone (SPEC §7.2). A store holds a
//! [`Term`], which can hold a reference. `prodrome-fpl`'s `link` replaces
//! every reference and builds a `Closed`, and every evaluator reads a
//! `Closed`. The type has no constructor for a reference, so a reader of a
//! closed term has no case for one.

use super::fix::{self, infallible, Fix};
use super::{normalize, KernelF, Term, TermF};

/// The fixed point `Closed ≅ KernelF Closed`.
#[derive(Debug, Clone, PartialEq)]
pub struct Closed(Box<KernelF<Closed>>);

impl Closed {
    /// A closed term of one layer, built without the checks of the `mk_*`
    /// constructors, as [`Term::new`] is.
    #[inline]
    pub fn new(layer: KernelF<Closed>) -> Closed {
        Closed(Box::new(layer))
    }

    #[inline]
    pub fn out(&self) -> &KernelF<Closed> {
        &self.0
    }

    #[inline]
    pub(crate) fn into_out(self) -> KernelF<Closed> {
        *self.0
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
