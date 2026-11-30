//! The value of a `Term()` field (SPEC §6, "A schema may be declared"; law
//! 124): a term of SPEC §7, which the parse of the event builds with the
//! smart constructors of a todo's spec.

use std::cmp::Ordering;

use prodrome_data::literal::{print_literal, ProdromeError, Value};
use prodrome_term::term::Term;

/// The value of a `Term()` field: a term that the smart constructors of
/// SPEC §7 built from the field's literal, and the canonical print of the
/// term (SPEC §2).
///
/// Two values are equal exactly when their prints are equal, and the order
/// of two values is the order of their prints. So two values are one value
/// exactly when an object stores them as the same bytes. Two terms with one
/// hash (SPEC §7.4) can have two prints, such as `Flat(value=0.0)` and
/// `Flat(value=-0.0)`, and they are two values: a register reads them as a
/// conflict, and a set of terms holds both.
#[derive(Debug, Clone)]
pub struct TermDatum {
    term: Term,
    print: String,
}

impl TermDatum {
    /// The term that `value`, the literal of a field, writes.
    ///
    /// # Errors
    ///
    /// The refusal of the parse of a term, in the words of the smart
    /// constructor that refused it, after `context`.
    pub(crate) fn parse(value: &Value, context: &str) -> Result<TermDatum, ProdromeError> {
        let term =
            Term::from_value(value).map_err(|why| ProdromeError::from(why).within(&context))?;
        let print = print_literal(&term.to_value());
        Ok(TermDatum { term, print })
    }

    /// The term, as the parse built it.
    #[must_use]
    pub fn term(&self) -> &Term {
        &self.term
    }

    /// The canonical print of the term (SPEC §2), which the event stores.
    #[must_use]
    pub fn print(&self) -> &str {
        &self.print
    }

    pub(crate) fn to_value(&self) -> Value {
        self.term.to_value()
    }
}

impl PartialEq for TermDatum {
    fn eq(&self, other: &Self) -> bool {
        self.print == other.print
    }
}

impl Eq for TermDatum {}

impl Ord for TermDatum {
    fn cmp(&self, other: &Self) -> Ordering {
        self.print.cmp(&other.print)
    }
}

impl PartialOrd for TermDatum {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
