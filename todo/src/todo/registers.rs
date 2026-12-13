//! The registers of a todo, as a product of the register algebra.

use std::collections::BTreeMap;

use prodrome_data::event::{Hash, TodoId};
use prodrome_data::fold::{Frontier, GrowSet, Product, Register};
use prodrome_data::instant::Instant;
use prodrome_data::literal::ProdromeError;
use prodrome_data::stamp::Stamp;

use super::{Content, EffectsOf, EntryOf, Kind, Spec, State, Write};
use crate::event::{Authored, Effects, Entry, TodoEvent};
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
    pub effects: Frontier<'a, TodoEvent<P>>,
    /// The frontier of each entry that a revision wrote, by the entry's id.
    /// Each entry has its own register, so a revision of one entry never
    /// supersedes another entry.
    pub entries: BTreeMap<Hash, Frontier<'a, TodoEvent<P>>>,
    pub tended: GrowSet<Instant>,
}

impl<P: Payload> Default for Registers<'_, P> {
    fn default() -> Self {
        Registers {
            state: Frontier::default(),
            spec: Frontier::default(),
            content: Frontier::default(),
            effects: Frontier::default(),
            entries: BTreeMap::new(),
            tended: GrowSet::new(),
        }
    }
}

impl<'a, P: Payload> Product<'a> for Registers<'a, P> {
    type Schema = TodoEvent<P>;

    fn registers(&self) -> Vec<Kind> {
        Kind::ALL.to_vec()
    }

    fn join(&mut self, stamp: &'a Stamp<TodoEvent<P>>) {
        for write in Write::of(&stamp.event) {
            self.route(stamp, write);
        }
    }

    fn frontier(&self, kind: Kind) -> &Frontier<'a, TodoEvent<P>> {
        match kind {
            Kind::State => &self.state,
            Kind::Spec => &self.spec,
            Kind::Content => &self.content,
            Kind::Effects => &self.effects,
        }
    }

    fn join_to(&mut self, kind: Kind, stamp: &'a Stamp<TodoEvent<P>>) {
        match kind {
            Kind::State => self.state.join(stamp),
            Kind::Spec => self.spec.join(stamp),
            Kind::Content => self.content.join(stamp),
            Kind::Effects => self.effects.join(stamp),
        }
    }

    fn reading(&self, kind: Kind) -> Vec<&'a Stamp<TodoEvent<P>>> {
        match kind {
            Kind::State => self.state.reading::<State>(),
            Kind::Spec => self.spec.reading::<Spec>(),
            Kind::Content => self.content.reading::<Content>(),
            Kind::Effects => self.effects.reading::<EffectsOf>(),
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
    fn route(&mut self, stamp: &'a Stamp<TodoEvent<P>>, write: Write<'a, P>) {
        match write {
            Write::State(_) => self.state.join(stamp),
            Write::Spec(_) => self.spec.join(stamp),
            Write::Content(_) => self.content.join(stamp),
            Write::Effects(_) => self.effects.join(stamp),
            Write::Entry(revised) => self
                .entries
                .entry(revised.entry.id)
                .or_default()
                .join(stamp),
            Write::Tend(at) => self.tended.join(at),
        }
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
        self.spec
            .reading::<Spec>()
            .into_iter()
            .flat_map(|stamp| Write::of(&stamp.event))
            .filter_map(|write| match write {
                Write::Spec(spec) => Some(spec),
                _ => None,
            })
            .collect()
    }

    /// The effects that the reading of the effects register names: one, or
    /// each candidate of a conflict. A todo that no `EffectsRevised` wrote
    /// has the one candidate [`Effects::default`], as an open todo has the
    /// one outcome `None`.
    pub fn effects_in_force(&self) -> Vec<Effects> {
        let mut candidates: Vec<Effects> = self
            .effects
            .reading::<EffectsOf>()
            .into_iter()
            .flat_map(|stamp| Write::of(&stamp.event))
            .filter_map(|write| match write {
                Write::Effects(effects) => Some(effects.clone()),
                _ => None,
            })
            .collect();
        if candidates.is_empty() {
            candidates.push(Effects::default());
        }
        candidates
    }

    /// The entries in force: for each entry that a revision wrote, in the
    /// order of the ids, each candidate of its register that leaves it in
    /// force. An entry with a conflict gives each candidate that leaves it
    /// in force, and a retired entry gives none. [`Registers::entry_conflicts`]
    /// names the entries with a conflict.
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
                | Write::Effects(_)
                | Write::Content(_) => None,
            })
            .collect()
    }

    /// Every entry whose register has more than one write in its frontier,
    /// with the names of those writes, as [`Product::conflicts`] gives for
    /// the named registers.
    pub fn entry_conflicts(&self) -> BTreeMap<Hash, Vec<Hash>> {
        self.entries
            .iter()
            .filter(|(_, frontier)| frontier.is_conflict())
            .map(|(id, frontier)| (*id, frontier.names()))
            .collect()
    }

    pub fn records(&self) -> Vec<&'a Authored<P>> {
        self.content
            .reading::<Content>()
            .into_iter()
            .flat_map(|stamp| Write::of(&stamp.event))
            .filter_map(|write| match write {
                Write::Content(record) => Some(record),
                _ => None,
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
