use std::fmt::Debug;

use crate::fold::{Climb, Frontier, Inflationary, Register, RegisterType};
use crate::literal::ProdromeError;
use crate::schema::Schema;
use crate::stamp::Stamp;

/// How a [`Product`](crate::fold::Product) holds one register of the type
/// `R`: a value of the register's semilattice, and what an append may do to
/// it. The derive of `Product` gives the holder only events that write the
/// register. A program implements it for a holder of its own, such as one with
/// a further refusal.
pub trait Hold<'a, R>: Default + Clone + Debug + PartialEq {
    type Schema: Schema;

    fn join(&mut self, stamp: &'a Stamp<Self::Schema>);

    fn frontier(&self) -> &Frontier<'a, Self::Schema>;

    fn reading(&self) -> Vec<&'a Stamp<Self::Schema>>;

    /// [`Product::grows`](crate::fold::Product::grows).
    ///
    /// # Errors
    ///
    /// Returns an error where the value of a write falls below the reading
    /// or is incomparable with it.
    fn grows(&self, event: &Self::Schema) -> Result<(), ProdromeError>;

    /// [`Product::climbed`](crate::fold::Product::climbed).
    ///
    /// # Errors
    ///
    /// Returns an error where a reading fell.
    fn climbed(&self, earlier: &Self) -> Result<(), ProdromeError>;

    /// `name`, the register's name in its product, where the register is
    /// inflationary ([`Product::climbing`](crate::fold::Product::climbing)).
    fn climbing<N>(&self, name: N) -> Vec<N>;
}

/// A register that may go back, read by its frontier, refuses no write.
impl<'a, E: Schema, R: RegisterType<E>> Hold<'a, R> for Frontier<'a, E> {
    type Schema = E;

    fn join(&mut self, stamp: &'a Stamp<E>) {
        Register::join(self, stamp);
    }

    fn frontier(&self) -> &Frontier<'a, E> {
        self
    }

    fn reading(&self) -> Vec<&'a Stamp<E>> {
        Frontier::reading::<R>(self)
    }

    fn grows(&self, _: &E) -> Result<(), ProdromeError> {
        Ok(())
    }

    fn climbed(&self, _: &Self) -> Result<(), ProdromeError> {
        Ok(())
    }

    fn climbing<N>(&self, _: N) -> Vec<N> {
        Vec::new()
    }
}

/// An inflationary register, read by the greatest of all its writes, refuses
/// a write below its reading.
impl<'a, E: Schema, R: RegisterType<E>> Hold<'a, R> for Climb<'a, E>
where
    for<'v> R::Value<'v>: Inflationary,
{
    type Schema = E;

    fn join(&mut self, stamp: &'a Stamp<E>) {
        Climb::join::<R>(self, stamp);
    }

    fn frontier(&self) -> &Frontier<'a, E> {
        Climb::frontier(self)
    }

    fn reading(&self) -> Vec<&'a Stamp<E>> {
        Climb::reading::<R>(self)
    }

    fn grows(&self, event: &E) -> Result<(), ProdromeError> {
        Climb::grows::<R>(self, event)
    }

    fn climbed(&self, earlier: &Self) -> Result<(), ProdromeError> {
        Climb::climbed::<R>(self, earlier)
    }

    fn climbing<N>(&self, name: N) -> Vec<N> {
        vec![name]
    }
}
