//! A JSON reader in two steps. The first step, [`Tape::new`], checks a text
//! once and writes a tape: one node of 16 bytes for each value, which holds
//! the value's span in the text, its number, or the extent of its array or
//! object. The second step, [`FromJson::read`], reads a typed value from
//! the tape. A read of an object looks up its members by comparing their
//! keys with the names of the type's fields, and it allocates only the
//! strings that the value keeps.
//!
//! `#[derive(FromJson)]` writes the read of a struct or an enum from its
//! declaration and its `#[serde(...)]` options, so that a read accepts the
//! text that serde's `Serialize` prints. The derive refuses an option of
//! `#[serde]` that it does not read. See [`macro@FromJson`] for the forms,
//! the options and the rules of a read.
//!
//! The tape accepts exactly the texts that `serde_json` reads as a value
//! (law 128). A read of a derived type gives the value that serde printed,
//! and that serde's derived `Deserialize` gives (law 129). A read refuses a
//! missing field, a wrong shape and an unknown variant with the path of the
//! value (law 130).
//!
//! ```
//! use prodrome_json::{from_str, FromJson};
//!
//! #[derive(Debug, PartialEq, FromJson)]
//! struct Remark {
//!     author: String,
//!     lines: Vec<String>,
//! }
//!
//! let remark: Remark = from_str(r#"{"author": "ada", "lines": ["one"]}"#).expect("a remark");
//! assert_eq!(remark.lines, ["one"]);
//! ```

#![forbid(unsafe_code)]
#![warn(clippy::pedantic)]

mod arm;
mod array;
mod at;
mod claimed;
mod impls;
mod object;
mod refused;
mod tape;

pub use arm::Arm;
pub use array::{Arr, Items};
pub use at::{At, Number};
pub use claimed::{Claimed, View};
pub use object::{Members, Obj, Unknown};
pub use prodrome_derive::FromJson;
pub use refused::{Problem, Refused, Shape, Step, Syntax};
pub use tape::{Tape, DEPTH};

/// A type that reads from a value of a tape.
pub trait FromJson: Sized {
    /// The value that `at` holds, read as this type.
    ///
    /// # Errors
    ///
    /// A value that does not read as this type, with the path from `at` to
    /// the value that the read refused.
    fn read(at: At<'_>) -> Result<Self, Refused>;
}

/// A type that reads from the members of an object, which it can share with
/// other fields of a struct: a struct with named fields, or an enum that
/// serde tags inside the object or beside its content. A field marked
/// `#[serde(flatten)]` reads by it, and so does the content of a newtype
/// variant of an enum that serde tags inside its object.
pub trait FromMembers: Sized {
    /// The keys that a read of this type as a flattened field takes from the
    /// object. A later flattened field of the same struct does not see these
    /// keys. serde takes the keys of a struct without a flattened field, and
    /// the tag and the content of an enum that it tags beside its content.
    /// serde takes no key for a struct with a flattened field or for an enum
    /// that it tags inside its object.
    const CLAIMS: &'static [&'static str];

    /// The value that the members of `members` hold, read as this type.
    /// The read sees the members as `view` says.
    ///
    /// # Errors
    ///
    /// Members that do not read as this type.
    fn read_in(members: Obj<'_>, view: View<'_>) -> Result<Self, Refused>;
}

/// The value of the JSON text `text`, read as `T`.
///
/// # Errors
///
/// A text that is not one JSON value, and a value that does not read as `T`.
pub fn from_str<T: FromJson>(text: &str) -> Result<T, Refused> {
    T::read(Tape::new(text)?.root())
}

/// The value of the JSON text in `bytes`, read as `T`.
///
/// # Errors
///
/// Bytes that are not UTF-8, a text that is not one JSON value, and a value
/// that does not read as `T`.
pub fn from_slice<T: FromJson>(bytes: &[u8]) -> Result<T, Refused> {
    T::read(Tape::from_bytes(bytes)?.root())
}
