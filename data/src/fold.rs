//! The register algebra (SPEC §6, "A schema's registers", and SPEC §6.6):
//! each register is a semilattice, and an entity's registers are their
//! product, which a fold joins one write at a time.

mod climb;
mod frontier;
mod hold;
mod order;
mod product;
mod register;
pub mod sole;

/// The derive of [`Product`] names the type by this path.
pub use crate::stamp::Stamp;
pub use climb::Climb;
pub use frontier::Frontier;
pub use hold::Hold;
pub use order::{grows, maximal, Discrete, Inflationary, Order, Total};
pub use prodrome_derive::Product;
pub use product::Product;
pub use register::{GrowSet, Register, RegisterType};
