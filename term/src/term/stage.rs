//! What the normal form and the smart constructors of a `Piecewise` read of
//! a stage of a term.

use super::{Closed, KernelF, Term, TermF, DEPTH};
use crate::schedule::Schedule;

/// For this library's own code; no promise. A stage of a term: a fixed
/// point whose layers include the kernel's. [`Term`] adds a reference to
/// the kernel, and [`Closed`] adds nothing.
pub trait Stage: Sized + Clone + PartialEq {
    /// The term whose root is `layer`, built without checks.
    fn layer(layer: KernelF<Self>) -> Self;

    /// The schedule of the `Piecewise` at the root, or the term itself where
    /// the root is not a `Piecewise`.
    ///
    /// # Errors
    ///
    /// Returns the term where its root is not a `Piecewise`.
    fn into_schedule(self) -> Result<Schedule<Self>, Self>;

    /// The term, where it keeps the bound that the smart constructors keep
    /// for its stage: a [`Term`] no deeper than [`DEPTH`] (SPEC §7,
    /// "Depth"). The link keeps the bound of a [`Closed`] term, and
    /// `expand` keeps its own, so their smart constructors keep none.
    ///
    /// # Errors
    ///
    /// Returns the depth of a term deeper than the bound of its stage.
    fn bounded(self) -> Result<Self, usize>;
}

impl Stage for Term {
    fn layer(layer: KernelF<Term>) -> Term {
        Term::new(TermF::Kernel(layer))
    }

    fn into_schedule(self) -> Result<Schedule<Term>, Term> {
        match self.into_out() {
            TermF::Kernel(KernelF::Piecewise(schedule)) => Ok(schedule),
            layer => Err(Term::new(layer)),
        }
    }

    fn bounded(self) -> Result<Term, usize> {
        match self.depth() {
            depth if depth > DEPTH => Err(depth),
            _ => Ok(self),
        }
    }
}

impl Stage for Closed {
    fn layer(layer: KernelF<Closed>) -> Closed {
        Closed::new(layer)
    }

    fn into_schedule(self) -> Result<Schedule<Closed>, Closed> {
        match self.into_out() {
            KernelF::Piecewise(schedule) => Ok(schedule),
            layer => Err(Closed::new(layer)),
        }
    }

    fn bounded(self) -> Result<Closed, usize> {
        Ok(self)
    }
}
