//! The one combinator of a rewrite: an object, with each name that it rests
//! on replaced by what that name becomes.

use super::images::Images;
use prodrome_data::event::{Envelope, Hash};
use prodrome_data::schema::Schema;
use prodrome_data::sign::{KeyAdded, KeyRevoked, PublicKey};
use prodrome_data::snapshot::Snapshot;

/// An object with its names replaced.
pub(super) enum Rebound<E> {
    /// The object, resting on the names that stand for what it rested on. It
    /// is the object itself where no name changed.
    Object(Envelope<E>),
    /// The signature of a renamed object. Only a holder of `key` can sign the
    /// new name.
    Resign { object: Hash, key: PublicKey },
    /// A name that the object holds in a field of one name is left out, so
    /// the object cannot stand: its genesis, the object that it signs, a
    /// snapshot's `previous`. Or a snapshot has no tip left.
    Cascade,
    /// The object is a `Sealed` or a `Woven` that rests on a changed name.
    Legacy,
}

/// The names that an object rests on in a field of many names, and one
/// optional name of a snapshot, apart from its genesis. Where the object is
/// left out, the names beneath these stand in its place.
pub(super) fn beneath_of<E>(object: &Envelope<E>) -> Vec<&Hash> {
    match object {
        Envelope::Genesis(_) | Envelope::KeyAdded(_) => Vec::new(),
        Envelope::Change(change) => change.deps.iter().collect(),
        Envelope::Snapshot(snapshot) => snapshot.tips.iter().chain(&snapshot.previous).collect(),
        Envelope::Signed(signed) => vec![&signed.object],
        Envelope::KeyRevoked(revoked) => revoked.deps.iter().collect(),
        Envelope::Sealed { prev, .. } => prev.iter().collect(),
        Envelope::Woven { parents, .. } => parents.iter().collect(),
    }
}

/// `object` with each name that it rests on replaced by `images`.
///
/// Laws: where `images` changes no name, the result is `object` (identity).
/// Two renamings in a row give the renaming by their composition (naturality),
/// since each field is a set of names, or a name, and nothing else.
pub(super) fn rebind<E: Schema>(object: &Envelope<E>, images: &Images<'_, E>) -> Rebound<E> {
    match object {
        Envelope::Genesis(_) => Rebound::Object(object.clone()),
        Envelope::KeyAdded(added) => match images.one(&added.genesis) {
            Some(genesis) => Rebound::Object(Envelope::KeyAdded(KeyAdded {
                genesis,
                ..added.clone()
            })),
            None => Rebound::Cascade,
        },
        Envelope::Change(change) => match images.one(&change.genesis) {
            Some(genesis) => Rebound::Object(Envelope::Change(prodrome_data::change::Change {
                genesis,
                deps: images.many(&change.deps),
                event: change.event.clone(),
            })),
            None => Rebound::Cascade,
        },
        Envelope::Snapshot(snapshot) => {
            let previous = match &snapshot.previous {
                None => Some(None),
                Some(previous) => images.one(previous).map(Some),
            };
            let tips = images.many(&snapshot.tips);
            match (images.one(&snapshot.genesis), previous) {
                (Some(genesis), Some(previous)) if !tips.is_empty() => {
                    Rebound::Object(Envelope::Snapshot(Snapshot {
                        genesis,
                        tips,
                        previous,
                    }))
                }
                _ => Rebound::Cascade,
            }
        }
        Envelope::Signed(signed) => match images.one(&signed.object) {
            None => Rebound::Cascade,
            Some(named) if named == signed.object => Rebound::Object(object.clone()),
            Some(named) => Rebound::Resign {
                object: named,
                key: signed.key.clone(),
            },
        },
        Envelope::KeyRevoked(revoked) => match images.one(&revoked.genesis) {
            Some(genesis) => Rebound::Object(Envelope::KeyRevoked(KeyRevoked {
                genesis,
                deps: images.many(&revoked.deps),
                ..revoked.clone()
            })),
            None => Rebound::Cascade,
        },
        Envelope::Sealed { prev, .. } => unchanged(object, images, prev.iter()),
        Envelope::Woven { parents, .. } => unchanged(object, images, parents.iter()),
    }
}

/// `object` where each of `names` stays as it is, and a legacy refusal where
/// one does not.
fn unchanged<'n, E: Schema>(
    object: &Envelope<E>,
    images: &Images<'_, E>,
    mut names: impl Iterator<Item = &'n Hash>,
) -> Rebound<E> {
    if names.all(|name| images.one(name) == Some(*name)) {
        Rebound::Object(object.clone())
    } else {
        Rebound::Legacy
    }
}
