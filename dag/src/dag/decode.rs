//! The read of one stored print against its name (SPEC §3): the hash, the
//! text, and the parse. A store's read of an object at its schema and the
//! check of law 1 over a directory both read a print through [`read_print`].

use super::Unread;
use prodrome_data::event::{parse_canonical, parse_envelope, Envelope, Hash};
use prodrome_data::husk::{Hashed, Other, Sender, Stored};
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::Schema;

/// For this library's own code; no promise. Reads the print `bytes` that is
/// stored under `name`.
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
#[doc(hidden)]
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
        Hashed::Other(other) => husk(&other).ok_or_else(|| Unread::Tampered(*other.computed())),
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

/// Reads a text that came from outside, with no name: the name is computed
/// here, and the text is an object only where it is the canonical print of
/// one ([`parse_canonical`]). [`Dag::from_texts`](super::Dag::from_texts)
/// reads a set of them.
///
/// The text comes as bytes, because a stranger can send bytes that are no
/// text. The name is the name of these bytes also where they are no object.
///
/// # Errors
///
/// [`Unread::NotText`] where the bytes are not UTF-8, and
/// [`Unread::Unparsed`] with the refusal of [`parse_canonical`].
pub fn read_text<E: Schema>(
    schema: &E::Vocabulary,
    text: &[u8],
) -> (Hash, Result<Envelope<E>, Unread>) {
    let read = std::str::from_utf8(text)
        .map_err(|_| Unread::NotText)
        .and_then(|text| parse_canonical(schema, text).map_err(Unread::Unparsed));
    (Hash::of_bytes(text), read)
}
