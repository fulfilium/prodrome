//! The nesting of a literal (SPEC §2): the level of the deepest expression
//! of its print, as the parser counts it. The outermost expression is level
//! 0, and each element of a tuple, each argument of a call and each field of
//! a `datetime` or a `timedelta` is one level below the expression that
//! holds it. The parser refuses a print whose nesting is more than
//! [`MAX_DEPTH`](super::MAX_DEPTH).

use super::{ProdromeError, Value, MAX_DEPTH};

/// The nesting of the print of `value`.
pub fn nesting(value: &Value) -> usize {
    match value {
        Value::None | Value::Bool(_) | Value::Int(_) | Value::Float(_) | Value::Str(_) => 0,
        // The fields of a `datetime` or a `timedelta` are numbers, one
        // level below the call.
        Value::Datetime(_) | Value::Timedelta(_) => 1,
        Value::Tuple(items) => below(items.iter()),
        Value::Call(call) => below(call.fields.iter().map(|(_, value)| value)),
    }
}

/// `value`, where the parser reads its print: where its nesting is at most
/// [`MAX_DEPTH`]. A store calls it before it writes an object, so that it
/// writes no object that a reader cannot parse (SPEC §3, law 126).
///
/// # Errors
///
/// The print of `value` nests deeper than [`MAX_DEPTH`], with its nesting.
pub fn readable(value: &Value) -> Result<&Value, ProdromeError> {
    let nests = nesting(value);
    if nests > MAX_DEPTH {
        return Err(ProdromeError::invalid(format!(
            "the print of the object nests {nests} levels deep, and a reader parses an object to \
             {MAX_DEPTH} levels: write a value that nests less deep"
        )));
    }
    Ok(value)
}

/// The nesting of an expression whose elements are `items`: none for no
/// element, and one more than the deepest element otherwise.
fn below<'v>(items: impl Iterator<Item = &'v Value>) -> usize {
    items.map(|item| nesting(item) + 1).max().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::super::{parse_literal, print_literal, Table, MAX_DEPTH};
    use super::*;

    /// The parser reads exactly the prints whose nesting is at most
    /// `MAX_DEPTH`: a nest of one-element tuples and of calls, around a
    /// `datetime`, at the bound and one level past it.
    #[test]
    fn the_parser_reads_exactly_the_prints_within_the_bound() {
        const NAMES: Table = Table(&[("F", &["x"])]);
        let stamp = parse_literal("datetime(2027, 1, 4, 9, 0, 0)", &NAMES).expect("a datetime");
        assert_eq!(nesting(&stamp), 1);
        for (depth, expected) in [(MAX_DEPTH - 1, true), (MAX_DEPTH, false)] {
            let value = (0..depth).fold(stamp.clone(), |inner, level| match level % 2 {
                0 => Value::Tuple(vec![inner]),
                _ => Value::call("F", vec![("x".to_owned(), inner)]),
            });
            assert_eq!(nesting(&value), depth + 1);
            assert_eq!(
                parse_literal(&print_literal(&value), &NAMES).is_ok(),
                expected,
                "nesting {}",
                depth + 1
            );
        }
    }
}
