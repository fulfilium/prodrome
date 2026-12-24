//! A record that a store writes beside its objects (the record of heads,
//! the record of a group) or sends (a letter), read only in its canonical
//! print.

use prodrome_data::literal::codec::Literal;
use prodrome_data::literal::{parse_literal, print_literal, ProdromeError, Table};

/// `text` read at `vocabulary` as a `T`, only where `text` is the canonical
/// print of the value that it parses to. A print ends with the closing parenthesis of
/// its constructor, so no proper prefix of a print reads, and nor does a
/// print with a space, a comment or a newline added.
///
/// # Errors
///
/// The text does not parse at `vocabulary`, the value does not read as a
/// `T`, or the text is not the canonical print of what it reads as, which
/// refuses with `uncanonical`.
pub(crate) fn read_canonical<T: Literal>(
    text: &str,
    vocabulary: &Table,
    uncanonical: &'static str,
) -> Result<T, ProdromeError> {
    let read = T::from_value(parse_literal(text, vocabulary)?)?;
    if print_literal(&read.to_value()) == text {
        Ok(read)
    } else {
        Err(ProdromeError::invalid(uncanonical))
    }
}
