//! `migrate-costs`: the verb that moves a store from the form of release
//! 0.14.0 to the form in which a todo costs a goal. [`migrate::migrate`] gives
//! the events. This module checks the moved store in memory, writes it, and
//! prints what changed. The release after the next one deletes the verb.

use std::collections::BTreeMap;

use prodrome::composed;
use prodrome::definitions::{Definitions, DefinitionsVocabulary};
use prodrome::event::{Hash, TodoId};
use prodrome::fpl::instant_of;
use prodrome::groups::Plan;
use prodrome::literal::ProdromeError;
use prodrome::migrate::{self, Changed, Migration, Then, ThenVocabulary, Unmoved, When};
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::rewrite::{rewrite, rewritten, Act, Refusal, Signers};
use prodrome::schema::both::{Both, Union};
use prodrome::schema::side::Side;
use prodrome::store::{EventStore, MemoryStore, Replica};
use prodrome::work::Hand;
use prodrome_wire::Rows;

use crate::command::Stamp;
use crate::{actor_of, of_todos, others, price, Error, Outcome, Store};

/// A store whose events are in the form of release 0.14.0, or in both forms.
type OldStore = EventStore<Both<Then<Todo>, Definitions>, Untrusted>;

impl From<Unmoved> for Error {
    fn from(unmoved: Unmoved) -> Error {
        match unmoved {
            Unmoved::Refused(refused) => refused.into(),
            Unmoved::Abroad(_) | Unmoved::Both => {
                Error::usage(format!("{unmoved}: nothing was written"))
            }
        }
    }
}

impl From<Refusal> for Error {
    fn from(refusal: Refusal) -> Error {
        match refusal {
            Refusal::Store(error) => Error::Store(error),
            Refusal::Legacy(_) | Refusal::Grouped(_) | Refusal::Husk(_) => {
                Error::usage(format!("{refusal}: nothing was written"))
            }
        }
    }
}

/// `migrate-costs`: it moves the store, and prints each level that the owner
/// reads otherwise from then on.
///
/// # Errors
///
/// Each [`Unmoved`] and each [`Refusal`], and a store of which some todo would
/// read another level. The verb then writes nothing.
pub fn migrate(store: &Store, dry_run: bool, stamp: &Stamp) -> Result<Outcome, Error> {
    let at = price::instant(stamp.at.as_deref())?;
    let now = instant_of(at);
    let actor = actor_of(stamp)?;
    let vocabulary = Union::new(ThenVocabulary::default(), DefinitionsVocabulary::default())
        .map_err(|collision| ProdromeError::invalid(collision.to_string()))?;
    let old: OldStore = EventStore::at(store.root(), store.policy().clone(), vocabulary);
    let dag = old.dag()?;
    let nodes = dag.nodes()?;
    let plan: BTreeMap<Hash, Act> = nodes
        .iter()
        .filter(|node| {
            matches!(
                node.event().map(Both::side),
                Some(Side::Left(Then::Effects(_)))
            )
        })
        .map(|node| (*node.name(), Act::Leave))
        .collect();
    let removed = plan.len();
    let plan = plan.into_iter().collect();
    let keep = |event: &Both<Then<Todo>, Definitions>| event.clone();
    let signers = Signers::default();

    let bare = rewritten(&dag, &plan, keep, &signers)?;
    let vocabulary = composed::vocabulary::<Todo>()
        .map_err(|collision| ProdromeError::invalid(collision.to_string()))?;
    let trial = MemoryStore::over(vocabulary, bare.tips(), |name| bare.print(name))?;
    let bare = trial.held()?.dag;
    let home = others::home(&bare);
    let rows = Rows::of(&*bare, at, store.policy())?;
    let hand = Hand {
        store: &home,
        at,
        actor: &actor,
        note: &stamp.note,
    };
    let before = migrate::before(nodes, rows.nodes(), now, store.policy());
    let migration = migrate::migrate(rows.entries(), rows.stores(), before, hand)?;

    for event in &migration.events {
        trial.append(of_todos(event.clone()))?;
    }
    let moved = trial.held()?.dag;
    let rows = Rows::of(&*moved, at, store.policy())?;
    let after = Plan::read_unpriced(rows.entries(), now, rows.stores())?;
    let differ = migration.differ(&after, &home);
    if !differ.is_empty() {
        let names: Vec<&str> = differ.into_iter().map(TodoId::as_str).collect();
        return Err(Error::usage(format!(
            "these todos would read another level than before, which is a fault of this verb: {}: nothing was written",
            names.join(", ")
        )));
    }

    let wrote = migration.events.len();
    let said = told(&migration);
    if dry_run {
        return Ok(Outcome::said(format!(
            "would write {wrote} events and remove {removed} of the old form\n{said}nothing was written"
        )));
    }
    let events = migration.events.into_iter();
    old.append_all(events.map(|event| Both::of(Side::Left(Then::Todo(Box::new(event))))))
        .map_err(|stopped| stopped.why)?;
    rewrite(&old, &plan, keep, &signers)?;
    Ok(Outcome::said(format!(
        "{said}wrote {wrote} events and removed {removed} of the old form"
    )))
}

/// What the owner of the store reads of the move: one line for each level that
/// changes, and one for each part of the old form that the new form drops.
fn told(migration: &Migration<Todo>) -> String {
    let changed = |goal: &TodoId, when: When| {
        let of = migration.changed.iter();
        of.filter(move |changed| changed.goal == *goal && changed.when == when)
            .map(
                |Changed {
                     todo,
                     before,
                     after,
                     ..
                 }| (todo.clone(), *before, *after),
            )
            .collect::<Vec<_>>()
    };
    let mut lines = Vec::new();
    for (goal, level) in &migration.smaller {
        lines.push(format!("made smaller  {goal}  {level:.3} now"));
        for (todo, before, after) in changed(goal, When::Done) {
            lines.push(format!("  {todo}  done {before:.3} -> {after:.3}"));
        }
    }
    let others = migration.changed.iter();
    for changed in others.filter(|changed| {
        changed.when == When::Missed || !migration.smaller.contains_key(&changed.goal)
    }) {
        let when = match changed.when {
            When::Done => "done",
            When::Missed => "missed",
        };
        lines.push(format!(
            "changed  {}  with {} {when} {:.3} -> {:.3}",
            changed.goal, changed.todo, changed.before, changed.after
        ));
    }
    lines.extend(migration.dropped.iter().map(ToString::to_string));
    lines.iter().map(|line| format!("{line}\n")).collect()
}
