//! Law 122's judge: what an append of an event answers by the plain
//! definition of SPEC §3, read from the writer's whole stream of the entity.
//!
//! The store answers from what its fold keeps for each entity
//! (`prodrome_dag::registers::deps_for`). The judge keeps nothing. It reads
//! every write to the entity for each append: the heads are the writes that
//! no other write descends from, and the refusal is asked of the product of
//! every write. So it is slow, and it has no kept state of its own to get
//! wrong.

use crate::change::mk_change;
use crate::dag::Unmet;
use crate::event::{canonical, canonical_envelope, Envelope, Hash};
use crate::fold::{read, Product};
use crate::laws::Broken;
use crate::literal::ProdromeError;
use crate::policy::Everything;
use crate::registers::Stamp;
use crate::schema::Schema;
use crate::store::Held;

/// What an append answers, by the definition.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Judged {
    /// The prodrome holds a twin of the event: the append answers the first
    /// one in the linearisation and writes nothing.
    Twin(Hash),
    /// The append refuses, with these words: the event names a held object
    /// of another constructor than its field requires, or it does not stand
    /// on the reading that it supersedes, or no change can carry it.
    Refused(String),
    /// The append writes the change of this name.
    Writes(Hash),
}

/// What an append of `event`, into the prodrome that `genesis` begins,
/// answers in a replica that holds `held`.
pub(super) fn judged<E: Schema>(held: &Held<E>, genesis: &Hash, event: &E) -> Judged {
    let stream = held.folded.stream(&held.dag.key(genesis), event.key());
    let print = canonical(event);
    if let Some(twin) = stream
        .iter()
        .find(|stamp| canonical(&*stamp.event) == print)
    {
        return Judged::Twin(twin.name.clone());
    }
    for reference in event.references() {
        if let Some(ref why @ Unmet::Mistyped { ref to }) = held.dag.unmet(&reference) {
            return Judged::Refused(
                ProdromeError::invalid(format!(
                    "{}: write the name of a {to} event",
                    why.explain(reference.field, reference.named)
                ))
                .to_string(),
            );
        }
    }
    let written = read(stream, None, &Everything)
        .grows(event)
        .and_then(|()| mk_change(genesis.clone(), heads(stream), event.clone()));
    match written {
        Ok(change) => Judged::Writes(Hash::of_bytes(
            canonical_envelope(&Envelope::Change(change)).as_bytes(),
        )),
        Err(why) => Judged::Refused(why.to_string()),
    }
}

/// Law 122: the append answered `answer` where the judge answers `judged`.
///
/// # Errors
///
/// The two differ: another name, a refusal where the judge writes, or a
/// write where it refuses, or a refusal in other words.
pub(super) fn agrees(judged: &Judged, answer: &Result<Hash, ProdromeError>) -> Result<(), Broken> {
    let lawful = match (judged, answer) {
        (Judged::Twin(name) | Judged::Writes(name), Ok(answered)) => name == answered,
        (Judged::Refused(words), Err(why)) => *words == why.to_string(),
        (Judged::Twin(_) | Judged::Writes(_), Err(_)) | (Judged::Refused(_), Ok(_)) => false,
    };
    if lawful {
        Ok(())
    } else {
        Err(Broken::of(
            122,
            format!("an append answered {answer:?}, and the scan of its stream {judged:?}"),
        ))
    }
}

/// The writes of `stream` that no other write of it descends from, sorted
/// by name.
fn heads<E: Schema>(stream: &[Stamp<E>]) -> Vec<Hash> {
    let mut heads: Vec<Hash> = stream
        .iter()
        .filter(|stamp| !stream.iter().any(|other| other.descends(stamp)))
        .map(|stamp| stamp.name.clone())
        .collect();
    heads.sort();
    heads
}
