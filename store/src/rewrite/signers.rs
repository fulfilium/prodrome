//! The keys that a rewrite signs with.

use std::collections::BTreeMap;

use prodrome_dag::sign::Secret;
use prodrome_data::sign::PublicKey;

/// The secret keys that a rewrite holds, by their public keys. A rewrite
/// signs again, with a key that it holds, each object that the key signed
/// and that the rewrite wrote again.
#[derive(Debug, Default)]
pub struct Signers(BTreeMap<PublicKey, Secret>);

impl Signers {
    /// The secret of `key`, where the rewrite holds it.
    pub(super) fn holding(&self, key: &PublicKey) -> Option<&Secret> {
        self.0.get(key)
    }
}

/// The keys of `secrets`. The public key of each is computed once here.
impl FromIterator<Secret> for Signers {
    fn from_iter<I: IntoIterator<Item = Secret>>(secrets: I) -> Signers {
        Signers(
            secrets
                .into_iter()
                .map(|secret| (secret.public(), secret))
                .collect(),
        )
    }
}
