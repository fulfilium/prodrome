//! What the normal form and the smart constructors of a `Piecewise` read of
//! a stage of a term.

use super::{Closed, KernelF, Term, TermF};
use crate::schedule::Schedule;

/// A stage of a term: a fixed point whose layers include the kernel's.
/// [`Term`] adds a reference to the kernel, and [`Closed`] adds nothing.
pub trait Stage: Sized + Clone + PartialEq {
    /// The term whose root is `layer`, built without checks.
    fn layer(layer: KernelF<Self>) -> Self;

    /// The schedule of the `Piecewise` at the root, where the root is one.
    fn schedule(&self) -> Option<&Schedule<Self>>;

    /// The schedule of the `Piecewise` at the root, or the term itself where
    /// the root is not a `Piecewise`.
    ///
    /// # Errors
    ///
    /// Returns the term where its root is not a `Piecewise`.
    fn into_schedule(self) -> Result<Schedule<Self>, Self>;
}

impl Stage for Term {
    fn layer(layer: KernelF<Term>) -> Term {
        Term::new(TermF::Kernel(layer))
    }

    fn schedule(&self) -> Option<&Schedule<Term>> {
        let TermF::Kernel(KernelF::Piecewise(schedule)) = self.out() else {
            return None;
        };
        Some(schedule)
    }

    fn into_schedule(self) -> Result<Schedule<Term>, Term> {
        match self.into_out() {
            TermF::Kernel(KernelF::Piecewise(schedule)) => Ok(schedule),
            layer => Err(Term::new(layer)),
        }
    }
}

impl Stage for Closed {
    fn layer(layer: KernelF<Closed>) -> Closed {
        Closed::new(layer)
    }

    fn schedule(&self) -> Option<&Schedule<Closed>> {
        let KernelF::Piecewise(schedule) = self.out() else {
            return None;
        };
        Some(schedule)
    }

    fn into_schedule(self) -> Result<Schedule<Closed>, Closed> {
        match self.into_out() {
            KernelF::Piecewise(schedule) => Ok(schedule),
            layer => Err(Closed::new(layer)),
        }
    }
}
