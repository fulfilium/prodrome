//! The todo schema (SPEC §4, and SPEC §6, "The todo schema's registers"):
//! what a reading asks of it, its price, its binding for FPL and its row.
//! Its vocabulary, its registers and what each event writes are defined in
//! the module that this module re-exports.

use std::collections::{BTreeMap, BTreeSet};

pub use prodrome_todo::todo::*;

use prodrome_dag::policy::Policy;
use prodrome_data::event::Hash;
use prodrome_term::fpl::{self, Candidates, Env, FplError, Outcome};
use prodrome_term::term::Term;
use prodrome_todo::event::{Header, Left, Over, TodoEvent, TodoId};
use prodrome_todo::payload::Payload;

use crate::schema::{Bind, History, Price, Row};

/// What a todo's row shows (SPEC §6.7): its candidate outcomes, with `None`
/// for open, the sorted names of its candidate content records, what it leaves
/// of each goal whose cost somebody wrote, its specs in force (one, or the
/// candidates of a conflict), and the length of the checklist of each
/// candidate record.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub outcome: Candidates,
    pub content: Vec<Hash>,
    pub costs: BTreeMap<TodoId, Left>,
    pub seen: Vec<Seen>,
    pub checklists: Vec<usize>,
}

impl Reading {
    /// The goals that the todo costs something, with what it leaves of each.
    /// A cost of 1 costs nothing, so its goal is not one of them.
    pub fn holds_down(&self) -> impl Iterator<Item = (&TodoId, Left)> {
        self.costs
            .iter()
            .filter(|(_, left)| **left < Left::ALL)
            .map(|(goal, left)| (goal, *left))
    }
}

/// A spec in force, and what each todo left of the goal at that instant where
/// the spec is a reading over todos. `over` is empty where it is not.
#[derive(Debug, Clone, PartialEq)]
pub struct Seen {
    pub spec: Term,
    pub over: BTreeMap<TodoId, Left>,
}

/// FPL prices a todo (§6.4, §7): a flat 1.0 while resolved, else its spec on
/// its checklist, one term per WORLD, one candidate from each register.
impl<P: Payload> Price for TodoEvent<P> {
    fn terms(registers: &Registers<'_, P>) -> Result<Vec<Term>, FplError> {
        worlds(registers, &Registers::default())
    }
}

/// A todo's price is a function of time: a register unwritten yet reads as
/// first written.
impl<P: Payload> History for TodoEvent<P> {
    fn moment(now: &Registers<'_, P>, first: &Registers<'_, P>) -> Result<Vec<Term>, FplError> {
        worlds(now, first)
    }
}

/// A todo's row shows its candidate outcomes and records.
impl<P: Payload> Row for TodoEvent<P> {
    type Reading = Reading;

    fn reading(registers: &Registers<'_, P>) -> Reading {
        Reading {
            outcome: registers.outcomes(),
            content: registers
                .content
                .reading::<Content>()
                .iter()
                .map(|stamp| stamp.name)
                .collect(),
            costs: registers.costs_in_force(),
            seen: registers
                .readings()
                .into_iter()
                .map(|(spec, over)| Seen {
                    spec: spec.clone(),
                    over: over.map(|over| over.left().clone()).unwrap_or_default(),
                })
                .collect(),
            checklists: checklists(registers.records()),
        }
    }

    /// The candidates' kinds, `"open"` for none: the instants alone do not
    /// dispute a binding.
    fn disputes(confirmed: &Reading, claimed: &Reading) -> bool {
        kinds(&confirmed.outcome) != kinds(&claimed.outcome)
    }

    /// A candidate content record the policy does not confirm: it binds, and
    /// it is still its writer's.
    fn unconfirmed(registers: &Registers<'_, P>, policy: &impl Policy<Self>) -> bool {
        registers
            .content
            .reading::<Content>()
            .iter()
            .any(|stamp| !policy.confirms(&stamp.name, &stamp.event))
    }
}

/// A `Ref` to a todo reads its candidate bindings and its tendings.
impl<P: Payload> Bind for TodoEvent<P> {
    fn bind(todo: &TodoId, registers: &Registers<'_, P>, env: &mut Env) {
        registers.bind(todo, env);
    }
}

fn kinds(candidates: &Candidates) -> BTreeSet<&'static str> {
    candidates
        .iter()
        .map(|binding| binding.as_ref().map_or("open", Outcome::kind))
        .collect()
}

/// The length of the checklist of each record, and one empty checklist where
/// no record stands.
fn checklists<P: Payload>(records: Vec<(&Header, &P)>) -> Vec<usize> {
    let mut items: Vec<usize> = records
        .into_iter()
        .map(|(_, payload)| payload.checklist_len())
        .collect();
    if items.is_empty() {
        items.push(0);
    }
    items
}

/// The term that an open todo reads for the spec `spec` and a checklist of
/// `items` items. A spec that is `bare` stands on its checklist. A reading over
/// todos does not, because somebody saw the goal with its checklist.
///
/// # Errors
///
/// A term that a smart constructor refuses.
pub(crate) fn demand(
    spec: Option<&Term>,
    bare: bool,
    items: usize,
) -> Result<Option<Term>, FplError> {
    fpl::checklist(spec.cloned(), if bare { items } else { 0 })
}

/// The price of each world in force at `now`, one candidate from each register,
/// falling back to `first` where a register is unwritten yet: a flat 1.0
/// while resolved, else its [`demand`], and `Absent` where that is no term. A
/// reading in which no world has a term has no price, and gives none.
fn worlds<P: Payload>(
    now: &Registers<'_, P>,
    first: &Registers<'_, P>,
) -> Result<Vec<Term>, FplError> {
    let mut specs: Vec<(Option<&Term>, Option<&Over>)> = or_first(now.readings(), first.readings())
        .into_iter()
        .map(|(spec, over)| (Some(spec), over))
        .collect();
    if specs.is_empty() {
        specs.push((None, None));
    }
    let items = checklists(or_first(now.records(), first.records()));
    let closed: BTreeSet<bool> = now.outcomes().iter().map(Option::is_some).collect();
    let mut demands = Vec::new();
    for closed in closed {
        for (spec, over) in &specs {
            for items in &items {
                demands.push(if closed {
                    Some(fpl::mk_flat(1.0)?)
                } else {
                    demand(*spec, over.is_none(), *items)?
                });
            }
        }
    }
    if demands.iter().all(Option::is_none) {
        return Ok(Vec::new());
    }
    Ok(demands
        .into_iter()
        .map(|demand| demand.unwrap_or_else(fpl::mk_absent))
        .collect())
}

/// `mine`, or `theirs` where `mine` is empty.
fn or_first<T>(mine: Vec<T>, theirs: Vec<T>) -> Vec<T> {
    if mine.is_empty() {
        theirs
    } else {
        mine
    }
}
