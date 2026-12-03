//! A record that a store writes beside its objects (the record of heads,
//! the record of a group), read only in its canonical print.

use prodrome_data::literal::codec::Record;
use prodrome_data::literal::{parse_literal, print_literal, ProdromeError, Table};

/// `text` read as a `T`, only where `text` is the canonical print of the
/// value that it parses to. A print ends with the closing parenthesis of
/// its constructor, so no proper prefix of a print reads, and nor does a
/// print with a space, a comment or a newline added.
///
/// # Errors
///
/// The text does not parse as a call of the constructor of `T`, the call
/// does not read as a `T`, or the text is not the canonical print of what
/// it reads as, which refuses with `uncanonical`.
pub(super) fn read_canonical<T: Record>(
    text: &str,
    uncanonical: &'static str,
) -> Result<T, ProdromeError> {
    let read = T::from_value(&parse_literal(text, &Table(&[T::CONSTRUCTOR]))?)?;
    if print_literal(&read.to_value()) == text {
        Ok(read)
    } else {
        Err(ProdromeError::invalid(uncanonical))
    }
}
