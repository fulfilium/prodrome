//! A one-time rewrite of the objects of a store, in place (SPEC §3,
//! "Rewrite"): an application moves its old stored forms to new ones with it,
//! and then deletes the readers of the old forms.
//!
//! A [`Plan`] says what to do with each object: keep it, leave it out, or
//! write its event again through a map. The rewrite renames only what must
//! change: an object that is written again, and each object that rests on
//! one whose name changed. Every other object keeps its bytes, its name and
//! its signatures. [`rewrite`] writes under the store's lock; [`dry_run`]
//! computes the same [`Moved`] and writes nothing.
//!
//! The crate names no application type: the schema, the plan and the map
//! come from the caller.

mod images;
mod moved;
mod plan;
mod rebind;
mod refusal;
mod resolve;
mod signers;

pub use moved::{Moved, Outcome};
pub use plan::{Act, Plan};
pub use refusal::Refusal;
pub use signers::Signers;

use std::sync::Arc;

use crate::store::{EventStore, Memory};
use prodrome_dag::dag::Dag;
use prodrome_dag::policy::Policy;
use prodrome_dag::registers;
use prodrome_data::schema::Schema;
use resolve::Resolved;

/// Rewrite the objects of `store` as `plan` says, under the store's lock, and
/// answer what happened to each object that the store held.
///
/// `map` gives the new event for each object that the plan writes again. For
/// a husk it takes the event that the husk holds, with each dropped part, and
/// gives the new event with each dropped part again. `sign` signs again each
/// object that a key it holds signed and that is written again; an object
/// signed by another key loses that signature.
///
/// The new objects are placed first, then the files of the old ones are
/// removed, and the store records its heads and its mark as any write does.
/// A stop between two steps leaves the old objects and some new ones, and the
/// same call again finishes the work.
///
/// # Errors
///
/// [`Refusal`]: nothing is written.
pub fn rewrite<E: Schema, Pol: Policy<E>>(
    store: &EventStore<E, Pol>,
    plan: &Plan,
    map: impl Fn(&E) -> E,
    sign: &Signers,
) -> Result<Moved, Refusal> {
    let mut decision = store.decision()?;
    let resolved = Resolved::of(decision.dag(), plan, &map, sign)?;
    decision.replace(resolved.placed, &resolved.gone)?;
    Ok(resolved.moved)
}

/// The DAG that [`rewrite`] leaves of `dag`, in memory: no store changes. A
/// caller reads it to check what the rewrite means before it writes.
///
/// # Errors
///
/// The refusals of [`rewrite`].
pub fn rewritten<E: Schema>(
    dag: &Dag<E>,
    plan: &Plan,
    map: impl Fn(&E) -> E,
    sign: &Signers,
) -> Result<Arc<Dag<E>>, Refusal> {
    let resolved = Resolved::of(dag, plan, &map, sign)?;
    let folded = registers::fold(&dag.nodes()?);
    let mut memory = Memory::over(Arc::new(dag.clone()), Arc::new(folded));
    let placed = resolved.placed.into_iter();
    memory.admit(
        &resolved.gone,
        placed.map(|(object, _)| (object, None)).collect(),
    );
    Ok(memory.dag().clone())
}

/// What [`rewrite`] with the same arguments does to each object, with nothing
/// written and no lock taken.
///
/// # Errors
///
/// The refusals of [`rewrite`], and the store not read.
pub fn dry_run<E: Schema, Pol: Policy<E>>(
    store: &EventStore<E, Pol>,
    plan: &Plan,
    map: impl Fn(&E) -> E,
    sign: &Signers,
) -> Result<Moved, Refusal> {
    let dag = store.dag()?;
    Ok(Resolved::of(&dag, plan, &map, sign)?.moved)
}
