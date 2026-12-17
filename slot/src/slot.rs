//! A slot: a part of an event that holds content sealed under one key, or the name of that key
//! where a husk dropped the content (SPEC §3, "A sealed slot").

use prodrome_data::event::{field, Hash};
use prodrome_data::literal::codec::{self, Constructor};
use prodrome_data::literal::{ProdromeError, Value};
use prodrome_data::payload::string_field;
use prodrome_data::sign::{bytes, hex, unhex};

/// The print of a sealed slot. A schema's vocabulary for wholes names it.
pub const SEALED: Constructor = ("SealedSlot", &["key", "nonce", "box"]);
/// The print of a dropped slot. A schema's vocabulary for husks names it.
pub const DROPPED: Constructor = ("DroppedSlot", &["key"]);

/// The length of the tag that Poly1305 appends to every box.
const TAG: usize = 16;

/// A slot of an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Slot {
    /// Content that only a holder of the key opens.
    Sealed(Sealed),
    /// The name of the key, where a husk dropped the content. No key opens it.
    Dropped(Hash),
}

/// Content sealed under a key. Only a seal and the parse of a print make one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealed {
    key: Hash,
    nonce: [u8; 24],
    sealed: Vec<u8>,
}

impl Sealed {
    pub(crate) fn new(key: Hash, nonce: [u8; 24], sealed: Vec<u8>) -> Sealed {
        Sealed { key, nonce, sealed }
    }

    /// The name of the key that the content is sealed under.
    #[must_use]
    pub fn key(&self) -> &Hash {
        &self.key
    }

    pub(crate) fn nonce(&self) -> &[u8; 24] {
        &self.nonce
    }

    pub(crate) fn sealed(&self) -> &[u8] {
        &self.sealed
    }
}

impl Slot {
    /// The name of the key, in both forms.
    #[must_use]
    pub fn key(&self) -> &Hash {
        match self {
            Slot::Sealed(sealed) => sealed.key(),
            Slot::Dropped(key) => key,
        }
    }

    /// The slot as a whole holds it, where a husk dropped the content: a sealed slot under the
    /// same key whose box holds no content, only the length of a tag. Nothing opens it, so a
    /// whole that holds it stands only as the name that a husk is kept under. A sealed slot
    /// stays as it is.
    #[must_use]
    pub fn filled(&self) -> Slot {
        match self {
            Slot::Sealed(_) => self.clone(),
            Slot::Dropped(key) => Slot::Sealed(Sealed::new(*key, [0; 24], vec![0; TAG])),
        }
    }

    /// The slot as a husk holds it. A register reads this form, or [`Slot::key`], so that a
    /// whole and its husk write the same value.
    #[must_use]
    pub fn dropped(&self) -> Slot {
        Slot::Dropped(*self.key())
    }

    #[must_use]
    pub fn to_value(&self) -> Value {
        match self {
            Slot::Sealed(sealed) => Value::call(
                SEALED.0,
                vec![
                    field("key", Value::str(sealed.key.to_hex())),
                    field("nonce", Value::str(hex(&sealed.nonce))),
                    field("box", Value::str(hex(&sealed.sealed))),
                ],
            ),
            Slot::Dropped(key) => {
                Value::call(DROPPED.0, vec![field("key", Value::str(key.to_hex()))])
            }
        }
    }

    /// Reads both forms. A schema's vocabulary admits the form that its prints may hold: a
    /// whole's admits [`SEALED`], and a husk's admits [`DROPPED`].
    ///
    /// # Errors
    ///
    /// A value that is no slot: another constructor, a key that is no name, a nonce that is not
    /// 48 lowercase hex, or a box that is not lowercase hex at least as long as its tag.
    pub fn from_value(value: Value) -> Result<Slot, ProdromeError> {
        let mut call = codec::call(value)?;
        let call = &mut call;
        let key = Hash::new(string_field(call, "key")?)?;
        match call.name.as_str() {
            "SealedSlot" => {
                let nonce = string_field(call, "nonce")?;
                let nonce = bytes::<24>(&nonce).ok_or_else(|| {
                    ProdromeError::invalid(format!(
                        "a slot's nonce must be 48 lowercase hex, got {nonce:?}"
                    ))
                })?;
                let sealed = string_field(call, "box")?;
                let sealed = unhex(&sealed)
                    .filter(|sealed| sealed.len() >= TAG)
                    .ok_or_else(|| {
                        ProdromeError::invalid(format!(
                            "a slot's box must be lowercase hex of {TAG} bytes or more, got {sealed:?}"
                        ))
                    })?;
                Ok(Slot::Sealed(Sealed::new(key, nonce, sealed)))
            }
            "DroppedSlot" => Ok(Slot::Dropped(key)),
            other => Err(codec::no_arm("Slot", other)),
        }
    }
}
