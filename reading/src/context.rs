//! The context of a todo: the entries on the groups above it, nearest first
//! (SPEC §6, "The context of a todo").
//!
//! A todo has these parents:
//!
//! - the groups that name it as a member ([`Groups::groups_of`]);
//! - the goals that the todo costs something
//!   ([`Registers::costs_in_force`]).
//!
//! A goal is a todo, so it has parents too, and it can carry entries.
//! The context of a todo is the entries in force of the todo and of each
//! ancestor, with the distance from the todo to the ancestor.
//!
//! [`Registers::costs_in_force`]: prodrome_todo::todo::Registers::costs_in_force

use std::collections::BTreeSet;

use prodrome_dag::policy::Policy;
use prodrome_dag::registers::Prodrome;
use prodrome_fpl::fpl::{Instant, Prodrome as Store};
use prodrome_todo::event::{Entry, Left, TodoEvent, TodoId};
use prodrome_todo::payload::Payload;

use crate::fold::read;
use crate::groups::Groups;

/// The distance from the todo to the ancestor that holds an entry, that
/// ancestor, and the entry.
pub type Reached = (usize, TodoId, Entry);

/// The entries in force at `at` of `todo` and of each ancestor of `todo`,
/// under `policy`.
///
/// The function reads each ancestor once, at its least distance from `todo`.
/// The result lists the distances in rising order: the entries of `todo`
/// first, at distance 0, and the entries of the farthest ancestors last. At
/// one distance, the ancestors are in id order, and the entries of one
/// ancestor are in the order of [`Registers::entries_in_force`]. A todo under
/// two groups has both lines of ancestors. A todo with no group above it and
/// no goal that it costs something has only its own entries.
///
/// A todo that `prodrome` does not hold has no entry and no cost. The
/// function reads the one store `home`, the store that `prodrome` holds, so a
/// group of another store that names a todo is no ancestor of it.
///
/// [`Registers::entries_in_force`]: prodrome_todo::todo::Registers::entries_in_force
#[must_use]
pub fn context<P: Payload>(
    groups: &Groups,
    home: &Store,
    prodrome: &Prodrome<TodoEvent<P>>,
    todo: &TodoId,
    at: Instant,
    policy: &impl Policy<TodoEvent<P>>,
) -> Vec<Reached> {
    let mut reached = Vec::new();
    let mut seen = BTreeSet::from([todo.clone()]);
    let mut level = seen.clone();
    let mut distance = 0;
    while !level.is_empty() {
        let mut parents = BTreeSet::new();
        for node in &level {
            let stream = prodrome.get(node).map_or(&[][..], Vec::as_slice);
            let registers = read(stream, Some(at), policy);
            reached.extend(
                registers
                    .entries_in_force()
                    .into_iter()
                    .map(|entry| (distance, node.clone(), entry)),
            );
            parents.extend(
                groups
                    .groups_of(&(home.clone(), node.clone()))
                    .filter(|(store, _)| store == home)
                    .map(|(_, group)| group.clone()),
            );
            parents.extend(
                registers
                    .costs_in_force()
                    .into_iter()
                    .filter(|(_, left)| *left < Left::ALL)
                    .map(|(goal, _)| goal),
            );
        }
        parents.retain(|parent| !seen.contains(parent));
        seen.extend(parents.iter().cloned());
        level = parents;
        distance += 1;
    }
    reached
}

/// The entries of `context` that fit in `budget` bytes of words, from the
/// nearest entry. The function stops at the first entry that does not fit,
/// so it drops the farthest entries, and the entries of the root go first.
#[must_use]
pub fn cut(context: Vec<Reached>, budget: usize) -> Vec<Reached> {
    let mut spent = 0;
    context
        .into_iter()
        .take_while(|(_, _, entry)| {
            spent += entry.words.as_str().len();
            spent <= budget
        })
        .collect()
}
