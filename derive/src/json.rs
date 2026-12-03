//! `#[derive(FromJson)]`: the read of a type from JSON, written from the
//! type declaration and its `#[serde(...)]` options.

mod attrs;
mod case;
mod expand;
mod shape;

pub use expand::expand;
pub use shape::Derived;

#[cfg(test)]
mod tests;
