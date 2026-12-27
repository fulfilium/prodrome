//! Detached signatures, keys registered by objects, and the proof that the
//! history gives (SPEC §3, and SPEC §5, "Proof: who wrote an object, read
//! from the history").
//!
//! The object types, such as [`Signed`] and [`KeyAdded`], are defined in
//! `prodrome-data` and re-exported here.

mod checks;

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::SigningKey;

pub use prodrome_data::sign::*;

use crate::dag::Dag;
use crate::registers::Genesis;
use prodrome_data::event::{Actor, Envelope, Hash};
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::Schema;

pub use checks::Checks;

/// A signing key of a device: a 32-byte seed that the host keeps where it
/// decides, and never in an object.
///
/// The `Debug` output shows only the public key. A clone is the same key.
#[derive(Clone)]
pub struct Secret(SigningKey);

impl Secret {
    /// The key whose seed is `seed`, as 64 lowercase hex. The host must draw
    /// the seed from its own source of randomness; this crate has none.
    ///
    /// # Errors
    ///
    /// A seed that is not 64 lowercase hex.
    pub fn new(seed: &str) -> Result<Secret, ProdromeError> {
        bytes::<32>(seed)
            .map(|seed| Secret(SigningKey::from_bytes(&seed)))
            .ok_or_else(|| ProdromeError::invalid("a secret key must be 64 lowercase hex"))
    }

    #[must_use]
    pub fn public(&self) -> PublicKey {
        public_of(&self.0)
    }

    /// The signature by this key of the object named `object`.
    ///
    /// The signature proves whatever bytes hash to `object`, so the caller
    /// must have hashed the object's bytes to `object` itself. To sign an
    /// object that a DAG holds, use [`Secret::sign_whole`], which refuses a
    /// name for which the DAG holds no such bytes.
    #[must_use]
    pub fn sign(&self, object: &Hash) -> Signed {
        Signed {
            object: *object,
            key: self.public(),
            signature: signature_of(&self.0, &Said::Object(object)),
        }
    }

    /// The signature by this key of `bytes`, which are no object. The
    /// signed bytes begin with `prodrome bytes `, so the signature verifies
    /// as no signature of an object or of a report.
    /// [`PublicKey::verifies`] checks it.
    #[must_use]
    pub fn sign_bytes(&self, bytes: &[u8]) -> Signature {
        signature_of(&self.0, &Said::Bytes(bytes))
    }

    /// The signed print of `unsigned`, with the signature of this key. It is
    /// the print that signing with this key gives (law 286).
    #[must_use]
    pub fn complete(&self, unsigned: &Unsigned) -> String {
        unsigned.by(&self.0)
    }

    /// The seed as [`Secret::new`] reads it. Whoever has this text can sign
    /// as this key, so a program writes it only where it keeps the key.
    #[must_use]
    pub fn expose_seed(&self) -> String {
        hex(self.0.as_bytes())
    }

    /// The signature by this key of `print`, a report for `reader`.
    pub(crate) fn sign_report(&self, reader: &PublicKey, print: &str) -> Signature {
        signature_of(&self.0, &Said::Report { reader, print })
    }
}

impl Secret {
    /// The signature by this key of the object `object`, which `dag` must
    /// hold whole in its history (law 80: no signature is made over a name
    /// whose whole the signer does not hold).
    ///
    /// The clear fields of a husk are not bound to its name, so a signature
    /// over a husk's name could prove another whole that its giver wrote
    /// under that name (SPEC §3, "A husk").
    ///
    /// # Errors
    ///
    /// `object` is held as a husk, or it is not in the history.
    pub fn sign_whole<E>(&self, dag: &Dag<E>, object: &Hash) -> Result<Signed, ProdromeError> {
        if dag.husks().contains(object) {
            return Err(ProdromeError::invalid(format!(
                "object {object} is held as a husk: its whole is not here to sign"
            )));
        }
        if dag.get(object).is_none() {
            return Err(ProdromeError::invalid(format!(
                "object {object} is not held"
            )));
        }
        Ok(self.sign(object))
    }
}

/// No secret is printed, even to a log.
impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("Secret").field(&self.public()).finish()
    }
}

/// Which `KeyAdded` and `KeyRevoked` objects a [`Proof`] counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Registrar {
    /// Every key object counts. `verify` uses this, because a finding must
    /// not depend on the trust of a reader.
    Anyone,
    /// A key object counts only where a verified signature by one of these
    /// root keys covers it. The host chooses the roots (SPEC §5).
    Roots(BTreeSet<PublicKey>),
}

/// The answer of a [`Proof`] for one object (SPEC §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proved {
    /// A signature by a key that speaks for the object's actor covers its
    /// name, and the object is the bytes that hash to the name.
    Proven,
    /// Such a signature covers the name of a husk, which stands on the word
    /// of its maker (SPEC §3).
    Vouched,
    /// No such signature covers it.
    Unsigned,
}

/// The objects of a history that registered keys sign for their actors,
/// and the actors that have a registered key, each in its prodrome (SPEC
/// §5, "Proof: who wrote an object, read from the history").
///
/// Law 42: the proof depends only on the object set, not on the order of
/// arrival. Law 77: no signature proves a husk, and no object from a party
/// other than its keeper is proven unless the receiver hashed its bytes.
///
/// A proof keeps the facts that it is read from, so that [`Proof::grow`]
/// reads only the objects that a history gains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proof {
    registrar: Registrar,
    /// For each signed object, the names of its verified signatures, each
    /// with its key.
    signatures: BTreeMap<Hash, BTreeMap<Hash, PublicKey>>,
    /// The objects that each key signs.
    signed: BTreeMap<PublicKey, BTreeSet<Hash>>,
    /// The keys that the counted `KeyAdded` objects register.
    keys: BTreeMap<(Genesis, Actor), BTreeSet<PublicKey>>,
    /// The counted `KeyRevoked` objects of each actor.
    revoked: BTreeMap<(Genesis, Actor), BTreeMap<Hash, Revoked>>,
    // Two sets of names and no third: an object in neither is unsigned.
    proven: BTreeSet<Hash>,
    vouched: BTreeSet<Hash>,
}

/// What one `KeyRevoked` object says.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Revoked {
    key: PublicKey,
    /// What the object rests on. A signature of the key in this set stays
    /// good.
    past: BTreeSet<Hash>,
}

impl Proof {
    /// The proof of the objects of `dag`, with key objects counted as
    /// `registrar` decides.
    #[must_use]
    pub fn of<E: Schema>(dag: &Dag<E>, registrar: &Registrar) -> Proof {
        Proof::read(dag, registrar, Signed::verifies)
    }

    /// [`Proof::of`], with each signature checked through `checks`, so that
    /// a second read checks only the signatures that `checks` does not hold.
    /// Law 49: the answer equals that of [`Proof::of`].
    #[must_use]
    pub fn through<E: Schema>(dag: &Dag<E>, registrar: &Registrar, checks: &Checks) -> Proof {
        Proof::read(dag, registrar, |signed| checks.verifies(signed))
    }

    fn read<E: Schema>(
        dag: &Dag<E>,
        registrar: &Registrar,
        verifies: impl Fn(&Signed) -> bool,
    ) -> Proof {
        let mut proof = Proof {
            registrar: registrar.clone(),
            signatures: BTreeMap::new(),
            signed: BTreeMap::new(),
            keys: BTreeMap::new(),
            revoked: BTreeMap::new(),
            proven: BTreeSet::new(),
            vouched: BTreeSet::new(),
        };
        proof.join(dag, dag.objects().keys(), verifies);
        proof
    }

    /// Makes this proof of a history the proof of `dag`, which is that
    /// history after a [`Dag::grow`] that answered `taken`. It reads the
    /// objects of `taken` and the objects whose answer they change, and no
    /// other object. It checks each signature in `taken` through `checks`,
    /// so that several proofs that share a table check a signature once
    /// while the table holds it. A program that keeps no table passes
    /// `&Checks::new(0)`, which remembers nothing.
    ///
    /// Law 276: the result equals [`Proof::of`] the grown history, whatever
    /// `checks` holds. A history that lost an object, or that holds one as a
    /// husk that was whole, needs a new proof.
    pub fn grow<E: Schema>(&mut self, dag: &Dag<E>, taken: &[Hash], checks: &Checks) {
        self.join(dag, taken, |signed| checks.verifies(signed));
    }

    /// Adds the facts of the objects `taken` of `dag`, then decides again
    /// each object whose facts changed.
    fn join<'n, E: Schema>(
        &mut self,
        dag: &Dag<E>,
        taken: impl IntoIterator<Item = &'n Hash>,
        verifies: impl Fn(&Signed) -> bool,
    ) {
        let mut changed: BTreeSet<Hash> = BTreeSet::new();
        for name in taken {
            changed.insert(*name);
            if let Some(Envelope::Signed(signed)) = dag.get(name) {
                if verifies(signed) {
                    changed.insert(signed.object);
                    self.signatures
                        .entry(signed.object)
                        .or_default()
                        .insert(*name, signed.key.clone());
                    self.signed
                        .entry(signed.key.clone())
                        .or_default()
                        .insert(signed.object);
                }
            }
        }
        // A key object counts from its root's signature on, so a signature
        // can change what an object says of a key, and the key what each
        // object that it signed is.
        let keys: BTreeSet<PublicKey> = changed
            .iter()
            .filter_map(|name| self.register(dag, name))
            .collect();
        for key in &keys {
            changed.extend(self.signed.get(key).into_iter().flatten());
        }
        for name in changed {
            self.proven.remove(&name);
            self.vouched.remove(&name);
            if self.speaks(dag, &name) {
                let husk = dag.husks().contains(&name);
                let answer = if husk {
                    &mut self.vouched
                } else {
                    &mut self.proven
                };
                answer.insert(name);
            }
        }
    }

    /// Records what the object `name` says of a key, and gives the key,
    /// where the object is one that the registrar counts.
    fn register<E: Schema>(&mut self, dag: &Dag<E>, name: &Hash) -> Option<PublicKey> {
        let object = dag.get(name).filter(|_| self.counts(name))?;
        let whose = |actor: &Actor| (dag.prodrome(name, object), actor.clone());
        match object {
            Envelope::KeyAdded(added) => {
                let keys = self.keys.entry(whose(&added.actor)).or_default();
                keys.insert(added.key.clone());
                Some(added.key.clone())
            }
            Envelope::KeyRevoked(revocation) => {
                let gone = Revoked {
                    key: revocation.key.clone(),
                    past: dag.closure(revocation.deps.iter().copied()),
                };
                let revoked = self.revoked.entry(whose(&revocation.actor)).or_default();
                revoked.insert(*name, gone);
                Some(revocation.key.clone())
            }
            Envelope::Sealed { .. }
            | Envelope::Woven { .. }
            | Envelope::Genesis(_)
            | Envelope::Change(_)
            | Envelope::Snapshot(_)
            | Envelope::Signed(_) => None,
        }
    }

    /// Whether the registrar counts the key object `name`.
    fn counts(&self, name: &Hash) -> bool {
        match &self.registrar {
            Registrar::Anyone => true,
            Registrar::Roots(roots) => self
                .signatures
                .get(name)
                .is_some_and(|by| by.values().any(|key| roots.contains(key))),
        }
    }

    /// Whether a key of the actor of the event `name` signed it, before
    /// each revocation of that key.
    fn speaks<E: Schema>(&self, dag: &Dag<E>, name: &Hash) -> bool {
        let (Some(object), Some(by)) = (dag.get(name), self.signatures.get(name)) else {
            return false;
        };
        let Some(event) = object.event() else {
            return false;
        };
        let whose = (dag.prodrome(name, object), event.actor().clone());
        let (keys, revoked) = (self.keys.get(&whose), self.revoked.get(&whose));
        by.iter().any(|(signature, key)| {
            keys.is_some_and(|keys| keys.contains(key))
                && revoked
                    .into_iter()
                    .flat_map(BTreeMap::values)
                    .all(|gone| gone.key != *key || gone.past.contains(signature))
        })
    }

    /// Whether `object` is proven, vouched for as a husk, or unsigned.
    #[must_use]
    pub fn standing(&self, object: &Hash) -> Proved {
        if self.proven.contains(object) {
            Proved::Proven
        } else if self.vouched.contains(object) {
            Proved::Vouched
        } else {
            Proved::Unsigned
        }
    }

    /// Whether [`Proof::standing`] is [`Proved::Proven`]; never true for a
    /// husk.
    #[must_use]
    pub fn proves(&self, object: &Hash) -> bool {
        self.standing(object) == Proved::Proven
    }

    /// Whether `actor` has a registered key, revoked or not, in the prodrome
    /// `genesis`. If it has, its objects must be signed, and `verify`
    /// reports an unsigned one.
    #[must_use]
    pub fn keyed(&self, genesis: &Genesis, actor: &Actor) -> bool {
        self.keys.contains_key(&(*genesis, actor.clone()))
    }
}
