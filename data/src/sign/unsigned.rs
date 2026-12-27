//! A signed print that lacks its one signature, for a key that another
//! program holds (SPEC §3).

use ed25519_dalek::{Signer, SigningKey};

use super::{hex, report_says, PublicKey, Signature, OBJECT, REPORT};
use crate::literal::ProdromeError;

/// A signed print that lacks its one signature.
///
/// The holder of the key signs the bytes of [`Unsigned::says`] with Ed25519,
/// and the signed print is the text before the signature, the signature as
/// 128 lowercase hex, and the text after it ([`Unsigned::with`]).
///
/// [`Signed::unsigned`](super::Signed::unsigned) and `Letter::unsigned` of
/// the `dag` crate make one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsigned {
    says: String,
    before: String,
    after: String,
}

impl Unsigned {
    /// Reads back the three texts of an unsigned print. It does not check
    /// `before` and `after`, which no signature covers.
    ///
    /// # Errors
    ///
    /// `says` does not begin with the word of an object or of a report, so a
    /// program that completes the print would sign other bytes.
    pub fn new(
        says: impl Into<String>,
        before: impl Into<String>,
        after: impl Into<String>,
    ) -> Result<Unsigned, ProdromeError> {
        let says = says.into();
        if !(says.starts_with(OBJECT) || says.starts_with(REPORT)) {
            return Err(ProdromeError::invalid(format!(
                "an unsigned print says {OBJECT:?} or {REPORT:?} and more, not {says:?}"
            )));
        }
        Ok(Unsigned {
            says,
            before: before.into(),
            after: after.into(),
        })
    }

    /// For this library's own code; no promise. The unsigned print of a
    /// report for `reader`, which has the print `report`. `signed` gives the
    /// whole print with the signature that it gets, at one place.
    #[doc(hidden)]
    pub fn report(
        reader: &PublicKey,
        report: &str,
        signed: impl FnMut(Signature) -> String,
    ) -> Unsigned {
        Unsigned::around(report_says(reader, report), signed)
    }

    /// The print that `signed` gives, without its signature. Two prints with
    /// two signatures differ in the signature alone, and these two
    /// signatures differ in their first character, so the first difference is
    /// where the signature starts.
    pub(super) fn around(says: String, signed: impl FnMut(Signature) -> String) -> Unsigned {
        let [zeros, ones] = ["0", "1"]
            .map(|digit| Signature(digit.repeat(128)))
            .map(signed);
        let start = zeros
            .bytes()
            .zip(ones.bytes())
            .take_while(|(zero, one)| zero == one)
            .count();
        Unsigned {
            says,
            before: zeros[..start].to_owned(),
            after: zeros[start + 128..].to_owned(),
        }
    }

    /// The text whose UTF-8 bytes the key signs.
    #[must_use]
    pub fn says(&self) -> &str {
        &self.says
    }

    /// The text of the print before the signature.
    #[must_use]
    pub fn before(&self) -> &str {
        &self.before
    }

    /// The text of the print after the signature.
    #[must_use]
    pub fn after(&self) -> &str {
        &self.after
    }

    /// The signed print, with `signature` in its place. It does not check
    /// the signature: whoever reads the print checks it.
    #[must_use]
    pub fn with(&self, signature: &Signature) -> String {
        format!("{}{signature}{}", self.before, self.after)
    }

    /// For this library's own code; no promise. The signed print, with the
    /// signature by `secret` of [`Unsigned::says`].
    #[doc(hidden)]
    #[must_use]
    pub fn by(&self, secret: &SigningKey) -> String {
        self.with(&Signature(hex(&secret
            .sign(self.says.as_bytes())
            .to_bytes())))
    }
}
