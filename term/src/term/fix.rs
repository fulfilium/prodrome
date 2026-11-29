//! The folds of a fixed point of a layer functor, written once for
//! [`Term`](super::Term) and [`Closed`](super::Closed).

use std::convert::Infallible;

/// A fixed point of a layer functor: a tree whose root is one layer with
/// children of the same type.
pub(crate) trait Fix: Sized {
    /// The layer at the root, with children of type `B`.
    type Layer<B>;

    /// The root layer with `f` applied to every child in declaration order;
    /// it stops at the first error.
    fn traverse<'a, B, E>(
        &'a self,
        f: impl FnMut(&'a Self) -> Result<B, E>,
    ) -> Result<Self::Layer<B>, E>;

    /// The children of a layer, in declaration order.
    fn children<B>(layer: &Self::Layer<B>) -> Vec<&B>;
}

pub(crate) fn infallible<T>(result: Result<T, Infallible>) -> T {
    match result {
        Ok(value) => value,
        Err(never) => match never {},
    }
}

/// The fold of `alg` over each layer, children first, stopping at the first
/// error in declaration order.
pub(crate) fn try_cata<T: Fix, R, E>(
    term: &T,
    alg: &mut impl FnMut(T::Layer<R>) -> Result<R, E>,
) -> Result<R, E> {
    let layer = term.traverse(|child| try_cata(child, alg))?;
    alg(layer)
}

/// The fold that also sees each subterm that it folded.
pub(crate) fn para<'a, T: Fix, R>(
    term: &'a T,
    alg: &mut impl FnMut(T::Layer<(&'a T, R)>) -> R,
) -> R {
    let layer = infallible(term.traverse(|child| Ok((child, para(child, alg)))));
    alg(layer)
}

/// Whether `node` holds of `term` or of any term beneath it.
pub(crate) fn any<T: Fix>(term: &T, node: &impl Fn(&T::Layer<bool>) -> bool) -> bool {
    infallible(try_cata(term, &mut |layer: T::Layer<bool>| {
        Ok(node(&layer) || T::children(&layer).into_iter().any(|below| *below))
    }))
}
