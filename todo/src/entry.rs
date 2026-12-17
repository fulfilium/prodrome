//! What a todo carries for the todos below it (SPEC §4, `EntryRevised`): a
//! note, a decision or a rule, each with an id of its own.

use prodrome_data::event::{field, Actor, Hash, TodoId};
use prodrome_data::literal::codec::Literal;
use prodrome_data::literal::{Call, Datetime, ProdromeError, Value};

use crate::markup::MarkupSource;
use crate::payload::{datetime_field, required, string_field, string_or_empty};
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

/// `EntryRevised(todo, at, actor, entry, kind, words, state, note)`: from
/// `at`, the todo carries the entry `entry` in the state `state`. The fields
/// `kind` and `words` are the entry's, whatever its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryRevised {
    pub todo: TodoId,
    pub at: Datetime,
    pub actor: Actor,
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

    pub(crate) fn to_value(&self) -> Value {
        Value::call(
            "EntryRevised",
            vec![
                field("todo", Value::str(self.todo.as_str())),
                field("at", Value::Datetime(self.at)),
                field("actor", Value::str(self.actor.as_str())),
                field("entry", self.entry.id.to_value()),
                field("kind", Value::str(self.entry.kind.as_str())),
                field("words", self.entry.words.to_value()),
                field("state", Value::str(self.state.as_str())),
                field("note", Value::str(self.note.clone())),
            ],
        )
    }

    pub(crate) fn from_call(call: &mut Call) -> Result<EntryRevised, ProdromeError> {
        mk_entry_revised(
            &string_field(call, "todo")?,
            datetime_field(call, "at")?,
            &string_field(call, "actor")?,
            Hash::from_field(required(call, "entry")?, &"EntryRevised.entry")?,
            &string_field(call, "kind")?,
            &string_field(call, "words")?,
            &string_field(call, "state")?,
            &string_or_empty(call, "note")?,
        )
    }
}

/// The revision of an entry.
///
/// # Errors
///
/// `todo` or `actor` is not valid, `kind` or `state` is not a word of its
/// type, or `words` is blank, in that order.
#[allow(clippy::too_many_arguments)]
pub fn mk_entry_revised(
    todo: &str,
    at: Datetime,
    actor: &str,
    id: Hash,
    kind: &str,
    words: &str,
    state: &str,
    note: &str,
) -> Result<EntryRevised, ProdromeError> {
    let todo = TodoId::new(todo)?;
    let actor = Actor::new(actor)?;
    let kind = EntryKind::parse("EntryRevised.kind", kind)?;
    let state = EntryState::parse("EntryRevised.state", state)?;
    if words.trim().is_empty() {
        return Err(ProdromeError::invalid("EntryRevised.words cannot be empty"));
    }
    Ok(EntryRevised {
        todo,
        at,
        actor,
        entry: Entry {
            id,
            kind,
            words: MarkupSource::new(words),
        },
        state,
        note: note.to_owned(),
    })
}
