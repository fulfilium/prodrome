//! Why a rewrite writes nothing.

use prodrome_data::event::Hash;
use prodrome_data::literal::ProdromeError;

/// Why a rewrite wrote nothing.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Refusal {
    /// The store was not read, the lock was not taken, or a write failed.
    #[error("{0}")]
    Store(#[from] ProdromeError),
    /// An object that the rewrite would change is a `Sealed` or a `Woven`.
    /// No append writes these two, and their parents are not named as the
    /// parents of a `Change` are.
    #[error("object {0} is a legacy Sealed or Woven, which a rewrite does not write again")]
    Legacy(Hash),
    /// An object that the rewrite would change is a member of a group, whose
    /// record names the member.
    #[error("object {0} is in a group, whose record a rewrite does not write again")]
    Grouped(Hash),
    /// The event that the caller's map gave for a husk does not print as a
    /// husk of the whole that holds filler in each dropped part.
    #[error("the event that the map gave for the husk {0} does not read as a husk")]
    Husk(Hash),
}
