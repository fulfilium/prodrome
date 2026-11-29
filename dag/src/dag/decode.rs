//! The read of one stored print against its name (SPEC §3): the hash, the
//! text, and the parse. A store's read of an object at its schema and the
//! check of law 1 over a directory both read a print through [`read_print`].

use super::Unread;
use prodrome_data::event::{parse_envelope, Hash};
use prodrome_data::husk::{Hashed, Other, Sender, Stored};
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::Schema;

/// Reads the print `bytes` that is stored under `name`.
///
/// Bytes that hash to `name` must be UTF-8 text, and `parse` reads the
/// text. `husk` reads bytes that do not hash to `name`, and answers `None`
/// where it does not take them.
///
/// # Errors
///
/// [`Unread::Tampered`] with the hash of the bytes, where the bytes do not
/// hash to `name` and `husk` answers `None`. [`Unread::NotText`] where the
/// bytes hash to `name` and are not UTF-8. [`Unread::Unparsed`] with the
/// refusal of `parse`.
pub fn read_print<T>(
    name: &Hash,
    bytes: &[u8],
    parse: impl FnOnce(&str) -> Result<T, ProdromeError>,
    husk: impl FnOnce(&Other<'_>) -> Option<T>,
) -> Result<T, Unread> {
    match Hashed::of(name, bytes) {
        Hashed::Whole(bytes) => {
            let text = std::str::from_utf8(bytes).map_err(|_| Unread::NotText)?;
            parse(text).map_err(Unread::Unparsed)
        }
        Hashed::Other(other) => {
            husk(&other).ok_or_else(|| Unread::Tampered(other.computed().clone()))
        }
    }
}

/// Rehashes a stored print against its name and parses it at `schema`
/// ([`read_print`]).
///
/// A print that does not hash to its name is read as a husk
/// ([`Schema::husk`]) only when `sender` is the keeper of record; otherwise
/// it is [`Unread::Tampered`].
///
/// # Errors
///
/// The errors of [`read_print`].
pub fn decode<E: Schema>(
    schema: &E::Vocabulary,
    name: &Hash,
    bytes: &[u8],
    sender: Sender,
) -> Result<Stored<E>, Unread> {
    read_print(
        name,
        bytes,
        |text| parse_envelope(schema, text).map(Stored::Whole),
        |other| match sender {
            Sender::Keeper => E::husk(other).map(Stored::Husk),
            Sender::Stranger => None,
        },
    )
}
