//! The registers of a todo, as a product of the register algebra.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::{Hash, TodoId};
use prodrome_data::fold::{Frontier, GrowSet, Product, Register};
use prodrome_data::instant::Instant;
use prodrome_data::literal::ProdromeError;
use prodrome_data::stamp::Stamp;

use super::{Content, CostOf, EntryOf, Kind, Spec, State, Write};
use crate::event::{Entry, EventKind, Header, Left, Over, TodoEvent};
use crate::payload::Payload;
use prodrome_term::fpl::{Candidates, Env};
use prodrome_term::term::Term;

/// One todo's registers at a moment (SPEC §6, "The todo schema's
/// registers").
#[derive(Debug, Clone, PartialEq)]
pub struct Registers<'a, P: Payload> {
    pub state: Frontier<'a, TodoEvent<P>>,
    pub spec: Frontier<'a, TodoEvent<P>>,
    pub content: Frontier<'a, TodoEvent<P>>,
    /// The frontier of what the todo costs each goal, by the goal's id.
    /// Each goal has its own register, so a cost of one goal never supersedes
    /// a cost of another.
    pub costs: BTreeMap<TodoId, Frontier<'a, TodoEvent<P>>>,
    /// The frontier of each entry that a revision wrote, by the entry's id.
    /// Each entry has its own register, so a revision of one entry never
    /// supersedes another entry.
    pub entries: BTreeMap<Hash, Frontier<'a, TodoEvent<P>>>,
    pub tended: GrowSet<Instant>,
    /// The `Created` events with a text, none of which descends from
    /// another. Their texts are the content of a todo that no record writes.
    created: Frontier<'a, TodoEvent<P>>,
}

impl<P: Payload> Default for Registers<'_, P> {
    fn default() -> Self {
        Registers {
            state: Frontier::default(),
            spec: Frontier::default(),
            content: Frontier::default(),
            costs: BTreeMap::new(),
            entries: BTreeMap::new(),
            tended: GrowSet::new(),
            created: Frontier::default(),
        }
    }
}

impl<'a, P: Payload> Product<'a> for Registers<'a, P> {
    type Schema = TodoEvent<P>;

    fn registers(&self) -> Vec<Kind> {
        Kind::FIXED
            .into_iter()
            .chain(self.costs.keys().cloned().map(Kind::Cost))
            .chain(self.entries.keys().copied().map(Kind::Entry))
            .collect()
    }

    fn join(&mut self, stamp: &'a Stamp<TodoEvent<P>>) {
        if matches!(&stamp.event.kind, EventKind::Created { text, .. } if !text.is_empty()) {
            self.created.join(stamp);
        }
        for write in Write::of(&stamp.event) {
            match write {
                Write::State(_) => self.join_to(Kind::State, stamp),
                Write::Spec(_) | Write::Read(..) => self.join_to(Kind::Spec, stamp),
                Write::Content(_) => self.join_to(Kind::Content, stamp),
                Write::Cost(revised) => {
                    self.join_to(Kind::Cost(revised.goal.clone()), stamp);
                }
                Write::Entry(revised) => self.join_to(Kind::Entry(revised.entry.id), stamp),
                Write::Tend(at) => self.tended.join(at),
            }
        }
    }

    fn frontier(&self, kind: Kind) -> &Frontier<'a, TodoEvent<P>> {
        match kind {
            Kind::State => &self.state,
            Kind::Spec => &self.spec,
            Kind::Content => &self.content,
            Kind::Cost(goal) => self
                .costs
                .get(&goal)
                .unwrap_or(const { &Frontier::UNWRITTEN }),
            Kind::Entry(id) => self
                .entries
                .get(&id)
                .unwrap_or(const { &Frontier::UNWRITTEN }),
        }
    }

    fn join_to(&mut self, kind: Kind, stamp: &'a Stamp<TodoEvent<P>>) {
        match kind {
            Kind::State => self.state.join(stamp),
            Kind::Spec => self.spec.join(stamp),
            Kind::Content => self.content.join(stamp),
            Kind::Cost(goal) => self.costs.entry(goal).or_default().join(stamp),
            Kind::Entry(id) => self.entries.entry(id).or_default().join(stamp),
        }
    }

    /// The content register is also in conflict where no record writes it and
    /// the `Created` events state two different texts (SPEC §6, law 282).
    fn conflict(&self, kind: Kind) -> Option<Vec<Hash>> {
        match kind {
            Kind::Content => self.content_conflict(),
            Kind::State | Kind::Spec | Kind::Cost(_) | Kind::Entry(_) => {
                let frontier = self.frontier(kind);
                frontier.is_conflict().then(|| frontier.names())
            }
        }
    }

    fn reading(&self, kind: Kind) -> Vec<&'a Stamp<TodoEvent<P>>> {
        match kind {
            Kind::State => self.state.reading::<State>(),
            Kind::Spec => self.spec.reading::<Spec>(),
            Kind::Content => self.content.reading::<Content>(),
            Kind::Cost(_) => self.frontier(kind).reading::<CostOf>(),
            Kind::Entry(_) => self.frontier(kind).reading::<EntryOf>(),
        }
    }

    /// No todo register is inflationary: a `Reopened` after a `Completed`
    /// goes back, which is why a todo's conflicts are shown and priced.
    fn grows(&self, _event: &TodoEvent<P>) -> Result<(), ProdromeError> {
        Ok(())
    }

    /// No todo register is inflationary, so no reading of one must climb.
    fn climbed(&self, _earlier: &Self) -> Result<(), ProdromeError> {
        Ok(())
    }

    fn climbing(&self) -> Vec<Kind> {
        Vec::new()
    }
}

impl<'a, P: Payload> Registers<'a, P> {
    /// The candidates of the content conflict, where there is one: each
    /// record of the content register or, where no record writes it, for each
    /// text of the `Created` events the first of them by name.
    fn content_conflict(&self) -> Option<Vec<Hash>> {
        if !self.content.writes().is_empty() {
            return self.content.is_conflict().then(|| self.content.names());
        }
        let mut texts = BTreeSet::new();
        // The writes of a frontier are in the order of their names.
        let names: Vec<Hash> = self
            .created
            .writes()
            .iter()
            .filter(|stamp| match &stamp.event.kind {
                EventKind::Created { text, .. } => texts.insert(text.as_str()),
                EventKind::Authored(_)
                | EventKind::Completed { .. }
                | EventKind::Cancelled { .. }
                | EventKind::Reopened { .. }
                | EventKind::Tended { .. }
                | EventKind::SpecRevised { .. }
                | EventKind::CostRevised(_)
                | EventKind::GoalRead(_)
                | EventKind::EntryRevised(_) => false,
            })
            .map(|stamp| stamp.name)
            .collect();
        (names.len() > 1).then_some(names)
    }

    /// The candidate bindings, `{None}` for an open todo.
    pub fn outcomes(&self) -> Candidates {
        let mut out: Candidates = self
            .state
            .reading::<State>()
            .into_iter()
            .flat_map(|stamp| Write::of(&stamp.event))
            .filter_map(|write| match write {
                Write::State(binding) => Some(binding),
                _ => None,
            })
            .collect();
        if out.is_empty() {
            out.insert(None);
        }
        out
    }

    /// The writes that the reading of the spec register names: one, or
    /// each candidate of a conflict. [`Registers::specs`] gives their
    /// terms.
    pub fn spec_writes(&self) -> Vec<&'a Stamp<TodoEvent<P>>> {
        self.spec.reading::<Spec>()
    }

    pub fn specs(&self) -> Vec<&'a Term> {
        self.readings().into_iter().map(|(spec, _)| spec).collect()
    }

    /// Each term of [`Registers::specs`], with what each todo left of the
    /// goal where the write is a reading over todos.
    pub fn readings(&self) -> Vec<(&'a Term, Option<&'a Over>)> {
        self.spec
            .reading::<Spec>()
            .into_iter()
            .flat_map(|stamp| Write::of(&stamp.event))
            .filter_map(|write| match write {
                Write::Spec(spec) => Some((spec, None)),
                Write::Read(spec, over) => Some((spec, Some(over))),
                Write::State(_)
                | Write::Tend(_)
                | Write::Cost(_)
                | Write::Entry(_)
                | Write::Content(_) => None,
            })
            .collect()
    }

    /// What the todo leaves of each goal whose cost somebody wrote. Where
    /// writes conflict, the least cost is in force, which is the greatest
    /// number (SPEC §7.6).
    pub fn costs_in_force(&self) -> BTreeMap<TodoId, Left> {
        let mut costs: BTreeMap<TodoId, Left> = BTreeMap::new();
        for stamp in self.costs.values().flat_map(Frontier::reading::<CostOf>) {
            if let EventKind::CostRevised(revised) = &stamp.event.kind {
                costs
                    .entry(revised.goal.clone())
                    .and_modify(|left| {
                        if revised.left > *left {
                            *left = revised.left;
                        }
                    })
                    .or_insert(revised.left);
            }
        }
        costs
    }

    /// The entries in force: for each entry that a revision wrote, in the
    /// order of the ids, each candidate of its register that leaves it in
    /// force. An entry with a conflict gives each candidate that leaves it
    /// in force, and a retired entry gives none.
    pub fn entries_in_force(&self) -> Vec<Entry> {
        self.entries
            .values()
            .flat_map(|frontier| frontier.reading::<EntryOf>())
            .flat_map(|stamp| Write::of(&stamp.event))
            .filter_map(|write| match write {
                Write::Entry(revised) => revised.in_force().cloned(),
                Write::State(_)
                | Write::Tend(_)
                | Write::Spec(_)
                | Write::Read(..)
                | Write::Cost(_)
                | Write::Content(_) => None,
            })
            .collect()
    }

    /// The records that the reading of the content register names, each with
    /// the header of its event.
    pub fn records(&self) -> Vec<(&'a Header, &'a P)> {
        self.content
            .reading::<Content>()
            .into_iter()
            .flat_map(|stamp| Write::of(&stamp.event).map(|write| (&stamp.event.header, write)))
            .filter_map(|(header, write)| match write {
                Write::Content(payload) => Some((header, payload)),
                Write::State(_)
                | Write::Tend(_)
                | Write::Spec(_)
                | Write::Read(..)
                | Write::Cost(_)
                | Write::Entry(_) => None,
            })
            .collect()
    }

    /// Records this todo in `env`: its candidate bindings unless it is simply
    /// open, and its tendings.
    pub fn bind(&self, todo: &TodoId, env: &mut Env) {
        let outcomes = self.outcomes();
        if outcomes != Candidates::from([None]) {
            env.outcomes.insert(todo.as_str().to_owned(), outcomes);
        }
        if !self.tended.is_empty() {
            env.tended
                .insert(todo.as_str().to_owned(), self.tended.clone());
        }
    }
}
