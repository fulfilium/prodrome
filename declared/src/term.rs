//! The value of a `Term()` field (SPEC §6, "A schema may be declared"; law
//! 124): a term of SPEC §7, which the parse of the event builds with the
//! smart constructors, under the bounds of a todo's spec.

use std::cmp::Ordering;

use prodrome_data::event::Hash;
use prodrome_data::literal::{nesting, ProdromeError, Value, MAX_DEPTH};
use prodrome_term::term::Term;

/// The nesting (SPEC §2) that a stored object leaves for the value of a
/// field of its event. The object writes two levels above the value,
/// `Change(event=E(field=…))`, and the parse of the object reads
/// [`MAX_DEPTH`] levels. Each list around the value takes one more level.
pub(crate) const FIELD_ROOM: usize = MAX_DEPTH - 2;

/// The value of a `Term()` field: a term that the smart constructors of
/// SPEC §7 built from the field's literal, and the hash of the term (SPEC
/// §7.4).
///
/// Two values are equal exactly when their hashes are equal, and the order
/// of two values is the order of their hashes. So a register compares the
/// syntax of two terms, as the hash identifies it, and not what the terms
/// mean. A register reads a set of terms in this order, under `Inclusion()`.
#[derive(Debug, Clone)]
pub struct TermDatum {
    term: Term,
    hash: Hash,
}

impl TermDatum {
    /// The term that `value`, the literal of a field, writes. The field may
    /// nest `room` levels below the level of `value` in a stored object.
    ///
    /// # Errors
    ///
    /// The literal nests deeper than `room`, so that no stored object can
    /// hold the event. Otherwise, the refusal of the parse of a term, in the
    /// words of the smart constructor that refused it, after `context`.
    pub(crate) fn parse(
        value: &Value,
        room: usize,
        context: &str,
    ) -> Result<TermDatum, ProdromeError> {
        let nests = nesting(value);
        if nests > room {
            return Err(ProdromeError::invalid(format!(
                "{context} nests {nests} levels deep, and an object that holds the event holds \
                 a term in this field to {room} levels"
            )));
        }
        let term =
            Term::from_value(value).map_err(|why| ProdromeError::from(why).within(&context))?;
        let hash = term.hash();
        Ok(TermDatum { term, hash })
    }

    /// The term, as the parse built it.
    #[must_use]
    pub fn term(&self) -> &Term {
        &self.term
    }

    /// The hash of the term (SPEC §7.4).
    #[must_use]
    pub fn hash(&self) -> &Hash {
        &self.hash
    }

    pub(crate) fn to_value(&self) -> Value {
        self.term.to_value()
    }
}

impl PartialEq for TermDatum {
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash
    }
}

impl Eq for TermDatum {}

impl Ord for TermDatum {
    fn cmp(&self, other: &Self) -> Ordering {
        self.hash.cmp(&other.hash)
    }
}

impl PartialOrd for TermDatum {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
