//! Caches as tabulations of pure functions (design §6.2; SPEC §6, "A cache
//! is a tabulation of a pure function").
//!
//! A reading through a cache equals the function (`memo f = f`), so a
//! program may drop any entry. A [`Holder`] keeps the pairs, and every
//! holder obeys the same laws (law 57). [`fold()`] is the memoised fold over
//! a content-addressed tree, over any holder. [`balance()`] gives a long
//! sequence a balanced shape, so that a change renames a logarithmic number
//! of nodes.
//!
//! The crate depends only on `prodrome-data`, for the hash type and the
//! literal codec. It uses no schema, no store and no FPL.

#![warn(clippy::pedantic)]

pub mod balance;
pub mod cache;
#[cfg(unix)]
pub mod file;
pub mod fold;
pub mod front;
pub mod holder;

pub use balance::balance;
pub use cache::{Cache, Evict, Finding, Keep, Key, Lookup, Lru};
#[cfg(unix)]
pub use file::File;
pub use fold::{fold, Algebra, Counts, Outcome, Report, Tree, Visit};
pub use front::Front;
pub use holder::{Holder, Memory};

use prodrome_data::event::Hash;
use sha2::{Digest, Sha256};

/// The content name of a node, over its own bytes and its children's names
/// in order, so that a change anywhere below renames exactly the path up to
/// the node.
///
/// The own bytes are length-prefixed and a name is fixed-width, so no two
/// nodes print alike. The same function names an algebra: its code's bytes,
/// and the names of what that code reads as its children. The name is the
/// SHA-256 of `memo `, the length of `own` in decimal, `:`, `own`, and then a
/// space and the 64 hex digits of each child's name.
pub fn name<'a>(own: &[u8], children: impl IntoIterator<Item = &'a Hash>) -> Hash {
    let mut namer = Namer::new(own);
    for child in children {
        namer.child(child);
    }
    namer.finish()
}

/// A [`name`] that a caller builds one child at a time, so that it need not
/// collect the children first. It hashes as it goes and allocates nothing.
pub struct Namer(Sha256);

impl Namer {
    /// The name's start: the length of `own`, then `own`.
    #[must_use]
    pub fn new(own: &[u8]) -> Namer {
        let mut digits = [0_u8; 20];
        let mut start = digits.len();
        let mut length = own.len();
        loop {
            start -= 1;
            digits[start] = b"0123456789"[length % 10];
            length /= 10;
            if length == 0 {
                break;
            }
        }
        let mut sha = Sha256::new();
        sha.update(b"memo ");
        sha.update(&digits[start..]);
        sha.update(b":");
        sha.update(own);
        Namer(sha)
    }

    /// Adds the name of the next child.
    pub fn child(&mut self, child: &Hash) {
        self.0.update(b" ");
        self.0.update(child.to_hex().as_bytes());
    }

    /// The name of the node.
    #[must_use]
    pub fn finish(self) -> Hash {
        Hash::of_digest(self.0.finalize().into())
    }
}
