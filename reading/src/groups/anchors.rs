//! The anchors of the link reading: the judgments of each situation and the
//! fulfillment of each action (SPEC §7.6).

use prodrome_data::instant::instant_of;
use prodrome_fpl::fpl::{fulfillment, Env, Instant, Standing, Stores};
use prodrome_fpl::plan::{Anchors, Fulfillment, Judgment};
use prodrome_term::term::KernelF;
use prodrome_todo::event::TodoEvent;
use prodrome_todo::payload::Payload;

use super::{key_of, located, Groups, Moves};
use crate::view::Entry;

/// The anchors of the todos of `entries` that `moves` holds as situations,
/// and of the open todos outside it that are actions, read at `now`.
///
/// The judgments of an open situation are the instants up to `now` at which
/// its function has a stretch of its own: the instant from which the todo
/// exists, and each knot of its link. The level of a judgment is the
/// fulfillment of the stretch in force, read at that instant. A judgment at
/// which the function does not link, or reads `∅`, is left out.
///
/// An action recurs where its function in force is a `Recur`. Any other
/// action is done once.
pub(super) fn read<P: Payload>(
    moves: &Moves,
    entries: &[Entry<TodoEvent<P>>],
    groups: &Groups,
    now: Instant,
    against: &Stores,
) -> Anchors {
    let env_of = |at: &super::Located| {
        against
            .members()
            .find(|(prodrome, _)| **prodrome == at.0)
            .map(|(_, member)| &member.env)
    };
    let mut anchors = Anchors::default();
    for entry in entries
        .iter()
        .filter(|entry| entry.is_open() && groups.group(&located(entry)).is_none())
    {
        let at = located(entry);
        let env = env_of(&at).cloned().unwrap_or_default();
        if moves.contains(&at) {
            anchors
                .judged
                .insert(key_of(&at), judgments(entry, &env, now));
        } else if let Standing::Term(closed) = entry.linked().at(now) {
            if let KernelF::Recur { todo, .. } = closed.out() {
                anchors.fulfillments.insert(
                    key_of(&at),
                    Fulfillment::Recurring {
                        todo: todo.clone(),
                        term: closed.clone(),
                    },
                );
            }
        }
    }
    anchors
}

/// The judgments of an open situation up to `now`, from the earliest.
fn judgments<P: Payload>(entry: &Entry<TodoEvent<P>>, env: &Env, now: Instant) -> Vec<Judgment> {
    let linked = entry.linked();
    let knots = linked.schedule().knots().iter().map(|(at, _)| *at);
    let mut instants: Vec<Instant> = std::iter::once(instant_of(entry.begun))
        .chain(knots)
        .filter(|at| *at <= now)
        .collect();
    instants.sort();
    instants.dedup();
    instants
        .into_iter()
        .filter_map(|at| match linked.at(at) {
            Standing::Term(closed) => Some(Judgment {
                at,
                level: fulfillment(closed, at, env)?,
            }),
            Standing::OnLoop | Standing::Unknown(_) => None,
        })
        .collect()
}
