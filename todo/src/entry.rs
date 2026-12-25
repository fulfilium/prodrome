//! What a todo carries for the todos below it (SPEC §4, `EntryRevised`): a
//! note, a decision or a rule, each with an id of its own.

use prodrome_data::event::Hash;
use prodrome_data::literal::codec::Literal;
use prodrome_data::literal::{Datetime, ProdromeError, Value};

use crate::event::{EventKind, TodoEvent};
use crate::header::Header;
use crate::markup::MarkupSource;
use crate::word::Word;

/// What an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntryKind {
    /// A fact that a reader needs.
    Note,
    /// A choice that the group made, with its reason.
    Decision,
    /// A constraint that each todo below the group follows.
    Rule,
}

impl Word for EntryKind {
    const ALL: &'static [EntryKind] = &[EntryKind::Note, EntryKind::Decision, EntryKind::Rule];

    fn as_str(self) -> &'static str {
        match self {
            EntryKind::Note => "note",
            EntryKind::Decision => "decision",
            EntryKind::Rule => "rule",
        }
    }
}

/// Whether an entry reaches the todos below its todo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EntryState {
    InForce,
    Retired,
}

impl Word for EntryState {
    const ALL: &'static [EntryState] = &[EntryState::InForce, EntryState::Retired];

    fn as_str(self) -> &'static str {
        match self {
            EntryState::InForce => "in_force",
            EntryState::Retired => "retired",
        }
    }
}

/// An entry of a todo: its id, its kind and its words.
///
/// The id has the type of an object's name, 64 lowercase hex digits, and it
/// names no object. A writer chooses the id of a new entry, and each later
/// event with the same id revises or retires that entry. The register of an
/// entry is named by its id, so the id is `Copy`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: Hash,
    pub kind: EntryKind,
    pub words: MarkupSource,
}

/// What an `EntryRevised` says: from its instant, its todo carries the entry
/// `entry` in the state `state`. The fields `kind` and `words` are the
/// entry's, whatever its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryRevised {
    pub entry: Entry,
    pub state: EntryState,
    pub note: String,
}

impl EntryRevised {
    /// The entry, where this event leaves it in force.
    #[must_use]
    pub fn in_force(&self) -> Option<&Entry> {
        match self.state {
            EntryState::InForce => Some(&self.entry),
            EntryState::Retired => None,
        }
    }

    /// The values of the fields `entry, kind, words, state, note`.
    pub(crate) fn values(&self) -> Vec<Value> {
        vec![
            self.entry.id.to_value(),
            Value::str(self.entry.kind.as_str()),
            self.entry.words.to_value(),
            Value::str(self.state.as_str()),
            Value::str(self.note.clone()),
        ]
    }
}

/// The revision of an entry.
///
/// # Errors
///
/// `todo` or `actor` is not valid, `kind` or `state` is not a word of its
/// type, or `words` is blank, in that order.
#[allow(clippy::too_many_arguments)]
pub fn mk_entry_revised<P>(
    todo: &str,
    at: Datetime,
    actor: &str,
    id: Hash,
    kind: &str,
    words: &str,
    state: &str,
    note: &str,
) -> Result<TodoEvent<P>, ProdromeError> {
    let header = Header::new(todo, at, actor)?;
    let kind = EntryKind::parse("EntryRevised.kind", kind)?;
    let state = EntryState::parse("EntryRevised.state", state)?;
    if words.trim().is_empty() {
        return Err(ProdromeError::invalid("EntryRevised.words cannot be empty"));
    }
    Ok(TodoEvent {
        header,
        kind: EventKind::EntryRevised(Box::new(EntryRevised {
            entry: Entry {
                id,
                kind,
                words: MarkupSource::new(words),
            },
            state,
            note: note.to_owned(),
        })),
    })
}
