//! What one event of the todo schema writes.

use std::fmt;

use prodrome_data::event::Hash;
use prodrome_data::instant::{instant_of, Instant};

use crate::event::{Effects, EntryRevised, EventKind, TodoEvent};
use crate::payload::Payload;
use prodrome_term::fpl::Outcome;
use prodrome_term::term::Term;

/// What one event writes, once for each register that it touches.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Write<'e, P> {
    /// A lifecycle write: bound, or `None` for a `Reopened`.
    State(Option<Outcome>),
    Tend(Instant),
    Spec(&'e Term),
    Effects(&'e Effects),
    /// A revision of one entry, which supersedes in the register of its entry.
    Entry(&'e EntryRevised),
    Content(&'e P),
}

/// The name of a register of a todo: every register whose frontier can hold a
/// conflict. The tendings only accumulate, so no name gives them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    State,
    Spec,
    Content,
    Effects,
    /// The register of the entry with this id.
    Entry(Hash),
}

impl<'e, P: Payload> Write<'e, P> {
    /// The writes of `event`. A record writes its content and, where it
    /// carries a spec, its spec. `Created` writes nothing.
    pub fn of(event: &'e TodoEvent<P>) -> impl Iterator<Item = Write<'e, P>> {
        let at = instant_of(event.header.at);
        let (first, second) = match &event.kind {
            EventKind::Created { .. } => (None, None),
            EventKind::Completed { .. } => (Some(Write::State(Some(Outcome::Completed(at)))), None),
            EventKind::Cancelled { .. } => (Some(Write::State(Some(Outcome::Cancelled(at)))), None),
            EventKind::Reopened { .. } => (Some(Write::State(None)), None),
            EventKind::Tended { .. } => (Some(Write::Tend(at)), None),
            EventKind::SpecRevised { spec, .. } => (Some(Write::Spec(spec)), None),
            EventKind::EffectsRevised { effects, .. } => (Some(Write::Effects(effects)), None),
            EventKind::EntryRevised(e) => (Some(Write::Entry(e)), None),
            EventKind::Authored(e) => (Some(Write::Content(&**e)), e.spec().map(Write::Spec)),
        };
        first.into_iter().chain(second)
    }

    pub fn kind(&self) -> Option<Kind> {
        match self {
            Write::State(_) => Some(Kind::State),
            Write::Spec(_) => Some(Kind::Spec),
            Write::Effects(_) => Some(Kind::Effects),
            Write::Content(_) => Some(Kind::Content),
            Write::Entry(revised) => Some(Kind::Entry(revised.entry.id)),
            Write::Tend(_) => None,
        }
    }
}

impl Kind {
    /// The registers that every todo has, in the order a reading lists them.
    /// A todo also has one [`Kind::Entry`] register for each entry that a
    /// revision wrote.
    pub const FIXED: [Kind; 4] = [Kind::State, Kind::Spec, Kind::Content, Kind::Effects];
}

/// The name of the register, as a reader of a row sees it.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Kind::State => f.write_str("state"),
            Kind::Spec => f.write_str("spec"),
            Kind::Content => f.write_str("content"),
            Kind::Effects => f.write_str("effects"),
            Kind::Entry(id) => write!(f, "entry:{}", id.to_hex()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::{mk_completed, mk_created};
    use crate::reference::Todo;
    use prodrome_data::literal::Datetime;

    #[test]
    fn a_created_event_writes_no_register() {
        let at = Datetime::new(2026, 9, 6, 0, 0, 0, 0).expect("a real instant");
        let created: TodoEvent<Todo> = mk_created("alpha", at, "bob", "", "").expect("valid");
        assert_eq!(Write::of(&created).count(), 0);
        let completed: TodoEvent<Todo> = mk_completed("alpha", at, "bob", "").expect("valid");
        let kinds: Vec<Option<Kind>> = Write::of(&completed).map(|w| w.kind()).collect();
        assert_eq!(kinds, [Some(Kind::State)]);
    }
}
