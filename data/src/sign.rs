//! Detached signatures and the objects that register and revoke keys (SPEC
//! §3).

mod unsigned;

use ed25519_dalek::{Signer, SigningKey, VerifyingKey};

pub use unsigned::Unsigned;

use crate::event::{field, hashes, hashes_value, lower_hex, sorted_distinct, Actor, Hash};
use crate::literal::codec::Literal;
use crate::literal::{print_literal, Call, ProdromeError, Value};
use crate::payload::string_field;

crate::newtype_str! {
    /// An Ed25519 public key: its 32 bytes as 64 lowercase hex.
    PublicKey
}

crate::newtype_str! {
    /// An Ed25519 signature: its 64 bytes as 128 lowercase hex.
    Signature
}

impl PublicKey {
    /// Accepts only 64 lowercase hex that encode a point on the Ed25519 curve.
    pub fn new(text: impl Into<String>) -> Result<PublicKey, ProdromeError> {
        let text = text.into();
        bytes::<32>(&text)
            .filter(|bytes| VerifyingKey::from_bytes(bytes).is_ok())
            .map(|_| PublicKey(text.clone()))
            .ok_or_else(|| {
                ProdromeError::invalid(format!(
                    "a public key must be 64 lowercase hex encoding an Ed25519 point, got {text:?}"
                ))
            })
    }

    /// Whether `signature` is a signature by this key of `bytes`, which
    /// `Secret::sign_bytes` of the `dag` crate makes. A signature of an
    /// object or of a report is none.
    #[must_use]
    pub fn verifies(&self, bytes: &[u8], signature: &Signature) -> bool {
        self.verifies_said(&Said::Bytes(bytes), signature)
    }

    /// For this library's own code; no promise. Whether `signature` is a signature by this key
    /// of `said`. The check is strict (SPEC §3), so that a forger cannot compute a second valid
    /// encoding for one key and one message from the first.
    #[doc(hidden)]
    #[must_use]
    pub fn verifies_said(&self, said: &Said<'_>, signature: &Signature) -> bool {
        let signature = bytes::<64>(signature.as_str())
            .map(|bytes| ed25519_dalek::Signature::from_bytes(&bytes));
        signature.is_some_and(|signature| {
            self.verifying()
                .verify_strict(&said.message(), &signature)
                .is_ok()
        })
    }

    fn verifying(&self) -> VerifyingKey {
        let bytes = bytes::<32>(&self.0).expect("checked by the constructor");
        VerifyingKey::from_bytes(&bytes).expect("checked by the constructor")
    }
}

impl Signature {
    /// Accepts 128 lowercase hex, and does not check that the signature
    /// verifies ([`Signed::verifies`] does).
    pub fn new(text: impl Into<String>) -> Result<Signature, ProdromeError> {
        let text = text.into();
        if lower_hex(&text, 128) {
            Ok(Signature(text))
        } else {
            Err(ProdromeError::invalid(format!(
                "a signature must be 128 lowercase hex, got {text:?}"
            )))
        }
    }
}

/// For this library's own code; no promise. `text` as `N` bytes, where it is `2N` lowercase hex.
#[doc(hidden)]
pub fn bytes<const N: usize>(text: &str) -> Option<[u8; N]> {
    unhex(text)?.try_into().ok()
}

/// For this library's own code; no promise. The bytes that `text` spells, where it is lowercase
/// hex of an even length.
#[doc(hidden)]
pub fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !lower_hex(text, text.len()) {
        return None;
    }
    text.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

/// For this library's own code; no promise. `bytes` as lowercase hex, which [`unhex`] reads.
#[doc(hidden)]
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    // A table and not the formatter: a program can spell thousands of names
    // in one step, and the formatter costs about nine times as much.
    let digit = |half: u8| char::from(b"0123456789abcdef"[usize::from(half)]);
    let mut out = String::with_capacity(2 * bytes.len());
    for &byte in bytes {
        out.push(digit(byte >> 4));
        out.push(digit(byte & 15));
    }
    out
}

/// The literal of a public key is its text.
impl Literal for PublicKey {
    fn to_value(&self) -> Value {
        Value::str(self.as_str())
    }

    fn from_value(value: Value) -> Result<Self, ProdromeError> {
        PublicKey::new(String::from_value(value)?)
    }
}

/// The literal of a signature is its text.
impl Literal for Signature {
    fn to_value(&self) -> Value {
        Value::str(self.as_str())
    }

    fn from_value(value: Value) -> Result<Self, ProdromeError> {
        Signature::new(String::from_value(value)?)
    }
}

/// For this library's own code; no promise. What a key signs (SPEC §3). Each kind has its own
/// word at the start of the signed bytes, and no word begins another, so a signature of one kind
/// verifies as no other kind.
#[doc(hidden)]
#[derive(Debug, Clone, Copy)]
pub enum Said<'s> {
    /// The object of this name.
    Object(&'s Hash),
    /// A report for the holder of the key `reader`, by its print.
    Report {
        reader: &'s PublicKey,
        print: &'s str,
    },
    /// Bytes of an application.
    Bytes(&'s [u8]),
}

/// The word that begins the signed bytes of an object.
const OBJECT: &str = "prodrome object ";

/// The word that begins the signed bytes of a report.
const REPORT: &str = "prodrome report ";

fn object_says(name: &Hash) -> String {
    format!("{OBJECT}{}", name.to_hex())
}

fn report_says(reader: &PublicKey, print: &str) -> String {
    format!("{REPORT}{} {print}", reader.as_str())
}

impl Said<'_> {
    fn message(&self) -> Vec<u8> {
        match self {
            Said::Object(name) => object_says(name).into_bytes(),
            Said::Report { reader, print } => report_says(reader, print).into_bytes(),
            Said::Bytes(bytes) => [b"prodrome bytes ", *bytes].concat(),
        }
    }
}

/// The detached signature by `key` of the object named `object` (SPEC §3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signed {
    pub object: Hash,
    pub key: PublicKey,
    pub signature: Signature,
}

impl Signed {
    /// Whether the signature verifies under its key over its object's name.
    #[must_use]
    pub fn verifies(&self) -> bool {
        self.key
            .verifies_said(&Said::Object(&self.object), &self.signature)
    }

    /// The print of the signature by `key` of the object named `object`,
    /// without the signature, for a key that another program holds. With the
    /// signature that RFC 8032 gives, it is the print of what `Secret::sign`
    /// of the `dag` crate gives (law 286). The caller must have hashed the object's bytes to
    /// `object`, as for `Secret::sign`.
    #[must_use]
    pub fn unsigned(object: Hash, key: PublicKey) -> Unsigned {
        Unsigned::around(object_says(&object), |signature| {
            let signed = Signed {
                object,
                key: key.clone(),
                signature,
            };
            print_literal(&signed.to_value())
        })
    }

    #[must_use]
    pub fn to_value(&self) -> Value {
        Value::call(
            "Signed",
            vec![
                field("object", Value::str(self.object.to_hex())),
                field("key", Value::str(self.key.as_str())),
                field("signature", Value::str(self.signature.as_str())),
            ],
        )
    }

    pub(crate) fn from_call(call: &mut Call) -> Result<Signed, ProdromeError> {
        Ok(Signed {
            object: Hash::new(string_field(call, "object")?)?,
            key: PublicKey::new(string_field(call, "key")?)?,
            signature: Signature::new(string_field(call, "signature")?)?,
        })
    }
}

/// `KeyAdded(genesis, actor, key)`: in the prodrome `genesis`, `key`
/// speaks for `actor` (SPEC §3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyAdded {
    pub genesis: Hash,
    pub actor: Actor,
    pub key: PublicKey,
}

impl KeyAdded {
    #[must_use]
    pub(crate) fn to_value(&self) -> Value {
        Value::call(
            "KeyAdded",
            vec![
                field("genesis", Value::str(self.genesis.to_hex())),
                field("actor", Value::str(self.actor.as_str())),
                field("key", Value::str(self.key.as_str())),
            ],
        )
    }

    pub(crate) fn from_call(call: &mut Call) -> Result<KeyAdded, ProdromeError> {
        Ok(KeyAdded {
            genesis: Hash::new(string_field(call, "genesis")?)?,
            actor: Actor::new(string_field(call, "actor")?)?,
            key: PublicKey::new(string_field(call, "key")?)?,
        })
    }
}

/// `KeyRevoked(genesis, deps, actor, key)`: `key` no longer speaks for
/// `actor`, except in the signatures that this object rests on (SPEC §5,
/// "Proof").
///
/// `deps` are sorted and distinct.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyRevoked {
    pub genesis: Hash,
    pub deps: Vec<Hash>,
    pub actor: Actor,
    pub key: PublicKey,
}

/// A revocation with its deps sorted; refuses a dep named twice.
pub fn mk_key_revoked(
    genesis: Hash,
    deps: Vec<Hash>,
    actor: Actor,
    key: PublicKey,
) -> Result<KeyRevoked, ProdromeError> {
    Ok(KeyRevoked {
        genesis,
        deps: sorted_distinct("KeyRevoked.deps", "dep", deps)?,
        actor,
        key,
    })
}

impl KeyRevoked {
    #[must_use]
    pub(crate) fn to_value(&self) -> Value {
        Value::call(
            "KeyRevoked",
            vec![
                field("genesis", Value::str(self.genesis.to_hex())),
                field("deps", hashes_value(&self.deps)),
                field("actor", Value::str(self.actor.as_str())),
                field("key", Value::str(self.key.as_str())),
            ],
        )
    }

    pub(crate) fn from_call(call: &mut Call) -> Result<KeyRevoked, ProdromeError> {
        mk_key_revoked(
            Hash::new(string_field(call, "genesis")?)?,
            hashes(call, "deps")?,
            Actor::new(string_field(call, "actor")?)?,
            PublicKey::new(string_field(call, "key")?)?,
        )
    }
}

/// For this library's own code; no promise. The public key of the signing key `secret`.
#[doc(hidden)]
pub fn public_of(secret: &SigningKey) -> PublicKey {
    PublicKey(hex(secret.verifying_key().as_bytes()))
}

/// For this library's own code; no promise. The signature by `secret` of `said`.
#[doc(hidden)]
pub fn signature_of(secret: &SigningKey, said: &Said<'_>) -> Signature {
    signature_over(secret, &said.message())
}

fn signature_over(secret: &SigningKey, message: &[u8]) -> Signature {
    Signature(hex(&secret.sign(message).to_bytes()))
}
