//! A sum whose variant names the constructor of a record that holds it.
//!
//! A record that marks one field `#[literal(sum)]` prints as the constructor
//! of that field's variant, with the record's other fields first:
//! `Opened(at=…, actor=…, title=…)`. The `const` functions exist for the
//! derive, which builds the record's table of constructors at compile time.

#![warn(clippy::pedantic)]

use super::{Constructor, Literal, Record};
use crate::literal::{Call, ProdromeError, Value};

/// A type whose values each name one constructor of
/// [`Literal::CONSTRUCTORS`]: an enum, or a record.
pub trait Sum: Literal {
    /// The constructor of `self`, and the values of its fields, in print
    /// order.
    fn arm(&self) -> (Constructor, Vec<Value>);

    /// The place of the constructor of `self` in [`Literal::CONSTRUCTORS`].
    fn position(&self) -> usize;

    /// Reads the value of the constructor that `call` names, and ignores a
    /// field that the constructor does not name. Each read removes its field
    /// from `call`.
    ///
    /// # Errors
    ///
    /// No constructor has the name of `call`, or a field is missing or does
    /// not read.
    fn from_arm(call: &mut Call) -> Result<Self, ProdromeError>;
}

/// Every record is a sum of one constructor, so a variant of a derived sum
/// holds a record and a sum in the same way.
impl<R: Record> Sum for R {
    fn arm(&self) -> (Constructor, Vec<Value>) {
        (R::CONSTRUCTOR, self.values())
    }

    fn position(&self) -> usize {
        0
    }

    fn from_arm(call: &mut Call) -> Result<Self, ProdromeError> {
        R::from_call(call)
    }
}

/// For this library's own code; no promise. Whether `table` has a
/// constructor named `name`.
#[doc(hidden)]
#[must_use]
pub fn lists(table: &[Constructor], name: &str) -> bool {
    table.iter().any(|(listed, _)| *listed == name)
}

/// For this library's own code; no promise. The length of the constructors
/// of `parts` together.
#[doc(hidden)]
#[must_use]
pub const fn joined_len(parts: &[&[Constructor]]) -> usize {
    let mut total = 0;
    let mut part = 0;
    while part < parts.len() {
        total += parts[part].len();
        part += 1;
    }
    total
}

/// For this library's own code; no promise. The constructors of `parts`
/// one after the other: the table of a sum whose variants each print one
/// part.
#[doc(hidden)]
#[must_use]
pub const fn joined<const TOTAL: usize>(parts: &[&[Constructor]]) -> [Constructor; TOTAL] {
    let mut table: [Constructor; TOTAL] = [("", &[]); TOTAL];
    let mut at = 0;
    let mut part = 0;
    while part < parts.len() {
        let mut one = 0;
        while one < parts[part].len() {
            table[at] = parts[part][one];
            at += 1;
            one += 1;
        }
        part += 1;
    }
    table
}

/// For this library's own code; no promise. The length of a name table.
#[doc(hidden)]
#[must_use]
pub const fn headed_len(head: &[&str], arms: &[Constructor], tail: &[&str]) -> usize {
    let mut total = 0;
    let mut arm = 0;
    while arm < arms.len() {
        total += head.len() + arms[arm].1.len() + tail.len();
        arm += 1;
    }
    total
}

/// For this library's own code; no promise. The names of a table: for each
/// arm, the names of `head`, the arm's own and the names of `tail`.
#[doc(hidden)]
#[must_use]
pub const fn headed_names<const TOTAL: usize>(
    head: &[&'static str],
    arms: &[Constructor],
    tail: &[&'static str],
) -> [&'static str; TOTAL] {
    let mut names = [""; TOTAL];
    let mut at = 0;
    let mut arm = 0;
    while arm < arms.len() {
        let mut field = 0;
        while field < head.len() {
            names[at] = head[field];
            at += 1;
            field += 1;
        }
        let own = arms[arm].1;
        let mut field = 0;
        while field < own.len() {
            names[at] = own[field];
            at += 1;
            field += 1;
        }
        let mut field = 0;
        while field < tail.len() {
            names[at] = tail[field];
            at += 1;
            field += 1;
        }
        arm += 1;
    }
    names
}

/// For this library's own code; no promise. The table of [`headed_names`],
/// where each arm has `head` names before its own and `tail` names after.
#[doc(hidden)]
#[must_use]
pub const fn headed_table<const ARMS: usize>(
    names: &'static [&'static str],
    head: usize,
    tail: usize,
    arms: &[Constructor],
) -> [Constructor; ARMS] {
    let mut table: [Constructor; ARMS] = [("", &[]); ARMS];
    let mut rest = names;
    let mut arm = 0;
    while arm < ARMS {
        let (fields, after) = rest.split_at(head + arms[arm].1.len() + tail);
        table[arm] = (arms[arm].0, fields);
        rest = after;
        arm += 1;
    }
    table
}

/// For this library's own code; no promise. Whether an arm has a field `name`.
#[doc(hidden)]
#[must_use]
pub const fn names_field(arms: &[Constructor], name: &str) -> bool {
    let mut arm = 0;
    while arm < arms.len() {
        let fields = arms[arm].1;
        let mut field = 0;
        while field < fields.len() {
            if same(fields[field], name) {
                return true;
            }
            field += 1;
        }
        arm += 1;
    }
    false
}

/// For this library's own code; no promise. Whether the names of `table` differ.
#[doc(hidden)]
#[must_use]
pub const fn distinct(table: &[Constructor]) -> bool {
    let mut one = 0;
    while one < table.len() {
        let mut other = one + 1;
        while other < table.len() {
            if same(table[one].0, table[other].0) {
                return false;
            }
            other += 1;
        }
        one += 1;
    }
    true
}

const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut at = 0;
    while at < a.len() {
        if a[at] != b[at] {
            return false;
        }
        at += 1;
    }
    true
}
