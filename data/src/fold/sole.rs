//! The product [`One`] of a schema whose events write one register, [`Only`].
//! The register's type implements [`Sole`], and through [`Sole::Held`] it
//! chooses a [`Frontier`] or, for an inflationary register, a
//! [`Climb`](crate::fold::Climb).

#![warn(clippy::pedantic)]

use std::marker::PhantomData;

use crate::fold::{Discrete, Frontier, Hold, Order, Product, RegisterType};
use crate::schema::headed::{Body, Event};
use crate::schema::Schema;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Only;

/// The type of the one register of [`Sole::Schema`].
pub trait Sole: RegisterType<Self::Schema> + Sized + 'static {
    type Schema: Schema<Register = Only>;

    /// `Frontier<'a, Self::Schema>` for a register that may go back, and
    /// `Climb<'a, Self::Schema>` for an inflationary one.
    type Held<'a>: Hold<'a, Self, Schema = Self::Schema>;
}

/// The registers of one entity at the schema of `R`: [`Only`], held as `R`
/// chooses.
#[derive(Product)]
#[product(crate = crate)]
pub struct One<'a, R: Sole>(#[register(Only = R)] R::Held<'a>);

impl<R: Sole> Default for One<'_, R> {
    fn default() -> Self {
        Self(Default::default())
    }
}

impl<R: Sole> Clone for One<'_, R> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<R: Sole> PartialEq for One<'_, R> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl<R: Sole> std::fmt::Debug for One<'_, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("One").field(&self.0).finish()
    }
}

/// The register type whose value is the whole event under the discrete
/// order, so the register reads the frontier's candidates.
pub struct Whole<E>(PhantomData<fn() -> E>);

impl<E: Schema<Register = Only>> RegisterType<E> for Whole<E> {
    type Value<'e> = Discrete<&'e E>;

    fn value(event: &E) -> Option<Discrete<&E>> {
        event.writes().next().map(|Only| Discrete(event))
    }
}

impl<E: Schema<Register = Only>> Sole for Whole<E> {
    type Schema = E;
    type Held<'a> = Frontier<'a, E>;
}

/// The register type whose value is the body of an [`Event`], under the
/// body's own [`Order`]. Two writes whose bodies are equal under the order are
/// one value, named by the least write, whoever wrote them and whenever.
pub struct Bodies<B>(PhantomData<fn() -> B>);

impl<B: Body<Register = Only> + Order> RegisterType<Event<B>> for Bodies<B> {
    type Value<'e> = &'e B;

    fn value(event: &Event<B>) -> Option<&B> {
        let body = event.body();
        body.writes().next().map(|Only| body)
    }
}

impl<B: Body<Register = Only> + Order> Sole for Bodies<B> {
    type Schema = Event<B>;
    type Held<'a> = Frontier<'a, Event<B>>;
}
