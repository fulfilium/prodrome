//! What a rewrite does to each object, decided over the history and written
//! nowhere.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use super::images::Images;
use super::moved::{Moved, Outcome};
use super::plan::{Act, Plan};
use super::rebind::{beneath_of, rebind, Rebound};
use super::refusal::Refusal;
use super::signers::Signers;
use crate::store::{Hashed, Printed, Verified};
use prodrome_dag::dag::Dag;
use prodrome_data::change::Change;
use prodrome_data::event::{canonical_envelope, rests_on, Envelope, Hash};
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::Schema;
use prodrome_data::topo::linear;

/// What a rewrite does: what it reports, the objects it places, and the names
/// whose files it removes.
pub(super) struct Resolved<E> {
    pub(super) moved: Moved,
    /// The new objects, parents first.
    pub(super) placed: Vec<Printed<E>>,
    /// The old names whose files go, children first.
    pub(super) gone: Vec<Hash>,
}

/// What happens to one object.
enum Fate<E> {
    /// The object keeps its bytes and its name.
    Stays,
    /// The object is written again, and this is its new print.
    Written(Printed<E>),
    /// The object is not written again.
    Left,
}

impl<E: Schema> Resolved<E> {
    /// The rewrite of every object that `dag` holds, in the history or
    /// waiting, by `plan`, with the event of each object that the plan writes
    /// again given by `map`, and each signature made again by `sign`.
    ///
    /// # Errors
    ///
    /// An object that `dag` holds is a `Sealed` or a `Woven` that would
    /// change, or is in a group; a husk is written again as no husk; a print
    /// is nested deeper than a reader parses; or the history has no order.
    pub(super) fn of(
        dag: &Dag<E>,
        plan: &Plan,
        map: &impl Fn(&E) -> E,
        sign: &Signers,
    ) -> Result<Resolved<E>, Refusal> {
        let objects: BTreeMap<&Hash, &Envelope<E>> = dag.held().collect();
        let rests: BTreeMap<&Hash, Vec<&Hash>> = objects
            .iter()
            .map(|(name, object)| (*name, rests_on(object)))
            .collect();
        let order = linear(&rests).map_err(|stuck| {
            ProdromeError::Store(format!("the objects rest on each other at {stuck}"))
        })?;
        let mut images = Images::new(dag)?;
        let mut outcomes: Vec<(Hash, Outcome)> = Vec::new();
        let mut placed: Vec<Printed<E>> = Vec::new();
        for name in order {
            let Some(object) = objects.get(name) else {
                continue;
            };
            let husk = dag.husks().contains(name);
            let outcome = match fate(name, object, husk, plan, map, sign, &images)? {
                Fate::Stays => Outcome::Stays,
                Fate::Left => {
                    images.leave(*name, images.beneath(beneath_of(object)));
                    Outcome::Left
                }
                Fate::Written(printed) => {
                    let new = *printed.0.name();
                    images.rename(*name, new);
                    if new == *name {
                        Outcome::Stays
                    } else {
                        placed.push(printed);
                        Outcome::Renamed(new)
                    }
                }
            };
            outcomes.push((*name, outcome));
        }
        grouped_members_stay(dag, &outcomes)?;
        let mut seen = BTreeSet::new();
        placed.retain(|(verified, _)| seen.insert(*verified.name()));
        let gone = outcomes
            .iter()
            .rev()
            .filter(|(name, outcome)| *outcome != Outcome::Stays && !seen.contains(name))
            .map(|(name, _)| *name)
            .collect();
        Ok(Resolved {
            moved: outcomes.into_iter().collect(),
            placed,
            gone,
        })
    }
}

/// What happens to the object `name`, by what the plan says of it and by what
/// its names became.
fn fate<E: Schema>(
    name: &Hash,
    object: &Envelope<E>,
    husk: bool,
    plan: &Plan,
    map: &impl Fn(&E) -> E,
    sign: &Signers,
    images: &Images<'_, E>,
) -> Result<Fate<E>, Refusal> {
    let act = plan.act(name);
    if act == Some(Act::Leave) {
        return Ok(Fate::Left);
    }
    match rebind(object, images) {
        Rebound::Cascade => Ok(Fate::Left),
        Rebound::Legacy => Err(Refusal::Legacy(*name)),
        Rebound::Resign { object, key } => match sign.holding(&key) {
            Some(secret) => Ok(Fate::Written(Verified::sealed(Envelope::Signed(
                secret.sign(&object),
            ))?)),
            None => Ok(Fate::Left),
        },
        Rebound::Object(rebound) => match act {
            None if rebound == *object => Ok(Fate::Stays),
            None | Some(Act::Leave) => printed(name, rebound, husk).map(Fate::Written),
            Some(Act::Again) => {
                let again = again(name, rebound, map)?;
                printed(name, again, husk).map(Fate::Written)
            }
        },
    }
}

/// `object` with its event given by `map`.
fn again<E: Schema>(
    name: &Hash,
    object: Envelope<E>,
    map: &impl Fn(&E) -> E,
) -> Result<Envelope<E>, Refusal> {
    match object {
        Envelope::Change(change) => Ok(Envelope::Change(Change {
            event: Arc::new(map(&change.event)),
            ..change
        })),
        Envelope::Sealed { .. } | Envelope::Woven { .. } => Err(Refusal::Legacy(*name)),
        Envelope::Genesis(_)
        | Envelope::Snapshot(_)
        | Envelope::Signed(_)
        | Envelope::KeyAdded(_)
        | Envelope::KeyRevoked(_) => Ok(object),
    }
}

/// The print of `object`. Where `object` was held as a husk, the whole that
/// it stands for is `object` with filler in each dropped part. The whole is
/// hashed and never placed: its name is the name of the husk, which is
/// placed.
fn printed<E: Schema>(name: &Hash, object: Envelope<E>, husk: bool) -> Result<Printed<E>, Refusal> {
    if !husk {
        return Ok(Verified::sealed(object)?);
    }
    let whole = Verified::sealed(filled(&object))?;
    let new = *whole.0.name();
    let print = canonical_envelope(&object);
    match Hashed::of(&new, print.as_bytes()) {
        Hashed::Whole(_) => Ok(Verified::sealed(object)?),
        Hashed::Other(other) => E::husk(&other)
            .map(|husk| Verified::husked(new, husk))
            .ok_or(Refusal::Husk(*name)),
    }
}

/// `object` with filler in each part that a husk dropped.
fn filled<E: Schema>(object: &Envelope<E>) -> Envelope<E> {
    match object {
        Envelope::Change(change) => Envelope::Change(Change {
            event: Arc::new(change.event.filled()),
            ..change.clone()
        }),
        Envelope::Sealed { .. }
        | Envelope::Woven { .. }
        | Envelope::Genesis(_)
        | Envelope::Snapshot(_)
        | Envelope::Signed(_)
        | Envelope::KeyAdded(_)
        | Envelope::KeyRevoked(_) => object.clone(),
    }
}

/// Each member of a group stays as it is: a record of a group names its
/// members, and a rewrite does not write a record again.
fn grouped_members_stay<E>(dag: &Dag<E>, outcomes: &[(Hash, Outcome)]) -> Result<(), Refusal> {
    let moved = outcomes
        .iter()
        .filter(|(_, outcome)| *outcome != Outcome::Stays)
        .map(|(name, _)| name)
        .find(|name| {
            dag.groups()
                .iter()
                .any(|group| group.members().contains(name))
        });
    match moved {
        Some(member) => Err(Refusal::Grouped(*member)),
        None => Ok(()),
    }
}
