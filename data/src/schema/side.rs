//! The sum of two types: a value of the left type or of the right type. A
//! composed schema ([`super::both::Both`]) uses it for its events, its keys
//! and its registers.

#![warn(clippy::pedantic)]

/// A value of `L` or a value of `R`.
///
/// The order puts every `Left` before every `Right`, and orders each side by
/// its own order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side<L, R> {
    Left(L),
    Right(R),
}

impl<L, R> Side<L, R> {
    /// The value of the left side, or `None` for a value of the right side.
    #[must_use]
    pub fn left(self) -> Option<L> {
        match self {
            Side::Left(left) => Some(left),
            Side::Right(_) => None,
        }
    }

    /// The value of the right side, or `None` for a value of the left side.
    #[must_use]
    pub fn right(self) -> Option<R> {
        match self {
            Side::Left(_) => None,
            Side::Right(right) => Some(right),
        }
    }

    /// The value, borrowed, on its side.
    #[must_use]
    pub fn as_ref(&self) -> Side<&L, &R> {
        match self {
            Side::Left(left) => Side::Left(left),
            Side::Right(right) => Side::Right(right),
        }
    }
}

/// An iterator of either side yields its items on that side.
impl<L: Iterator, R: Iterator> Iterator for Side<L, R> {
    type Item = Side<L::Item, R::Item>;

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Side::Left(left) => left.next().map(Side::Left),
            Side::Right(right) => right.next().map(Side::Right),
        }
    }
}
