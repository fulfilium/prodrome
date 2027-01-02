//! The events of the todo schema (SPEC §4), and the envelopes, names and
//! hashing of SPEC §3, which `prodrome-data` defines and this module
//! re-exports.
//!
//! Never change the field set of a shipped kind: a new field changes the
//! canonical print, so no stored object would match its hash any more. Store
//! new data in a new kind.

pub use crate::cost::{mk_cost_revised, mk_goal_read, CostRevised, GoalRead, Over};
pub use crate::entry::{mk_entry_revised, Entry, EntryKind, EntryRevised, EntryState};
pub use crate::header::Header;
pub use crate::word::Word;
pub use prodrome_data::event::*;
pub use prodrome_data::level::{Left, Level};

use crate::payload::{datetime_field, required, string_field, string_or_empty, Payload};
use prodrome_data::literal::codec::{Constructor, Literal};
use prodrome_data::literal::{Call, Datetime, ProdromeError, Value};
use prodrome_term::term::Term;

// --- the spec a repricing carries -------------------------------------------
//
// A `SpecRevised` and a record carry a §7 `Term`, and `term::Term` IS that type:
// one parser, one printer, one evaluator. The field is `term::Term` and not a
// wrapper, because a wrapper would be a second name for the same value and a
// place for a second reading to grow. §7's per-field bounds arrive with it
// (`Flat`'s 0..1, `Conj`'s `p`, `Decay`'s lead-up), so a stored spec that
// parses is a spec that evaluates.

// --- the event --------------------------------------------------------------

/// An event of the todo schema (SPEC §4): a fact about one todo, at an
/// instant, by somebody.
#[derive(Debug, Clone, PartialEq)]
pub struct TodoEvent<P> {
    pub header: Header,
    pub kind: EventKind<P>,
}

/// What an event says beyond its header: the closed kinds of the todo schema
/// (SPEC §4), each with its own fields.
#[derive(Debug, Clone, PartialEq)]
pub enum EventKind<P> {
    Created {
        text: String,
        note: String,
    },
    Completed {
        note: String,
    },
    Cancelled {
        note: String,
    },
    Reopened {
        note: String,
    },
    /// A pass at a recurring todo: it records care and changes no state.
    /// `Recur` re-anchors to these events (SPEC §7.3).
    Tended {
        note: String,
    },
    /// A new authored price, effective at the event's instant. It does not
    /// change the environment; the query layer picks the latest spec.
    SpecRevised {
        spec: Term,
        note: String,
    },
    /// What the todo leaves of one goal while it is not done, from the
    /// event's instant.
    CostRevised(Box<CostRevised>),
    /// What somebody saw of the goal, and what each todo left of it then. It
    /// writes the spec register, as a `SpecRevised` does.
    GoalRead(Box<GoalRead>),
    EntryRevised(Box<EntryRevised>),
    /// The todo's whole content, as the payload of [`mk_record`].
    ///
    /// Boxed, because a content record is an order of magnitude wider than a
    /// lifecycle event, and a log holds mostly lifecycle events.
    Authored(Box<P>),
}

/// A content record with its header: a todo's whole content as of the
/// header's instant.
///
/// An edit is a new record for the same id, and the fold keeps the latest.
/// The core reads only the `spec` and the `checklist_len` of the [`Payload`]
/// (SPEC §4).
#[derive(Debug, Clone, PartialEq)]
pub struct Authored<P> {
    pub header: Header,
    pub payload: P,
}

const CREATED: Constructor = ("Created", &["text", "note"]);
const COMPLETED: Constructor = ("Completed", &["note"]);
const CANCELLED: Constructor = ("Cancelled", &["note"]);
const REOPENED: Constructor = ("Reopened", &["note"]);
const TENDED: Constructor = ("Tended", &["note"]);
const SPEC_REVISED: Constructor = ("SpecRevised", &["spec", "note"]);
const COST_REVISED: Constructor = ("CostRevised", &["goal", "left", "note"]);
const GOAL_READ: Constructor = ("GoalRead", &["spec", "over", "note"]);
const ENTRY_REVISED: Constructor = ("EntryRevised", &["entry", "kind", "words", "state", "note"]);

/// The nine kinds of the core, each with the fields that are its own.
pub(crate) const KINDS: &[Constructor] = &[
    CREATED,
    COMPLETED,
    CANCELLED,
    REOPENED,
    TENDED,
    SPEC_REVISED,
    COST_REVISED,
    GOAL_READ,
    ENTRY_REVISED,
];

impl<P: Payload> EventKind<P> {
    /// The constructor of the kind; for a record, the payload's.
    fn constructor(&self) -> Constructor {
        match self {
            EventKind::Created { .. } => CREATED,
            EventKind::Completed { .. } => COMPLETED,
            EventKind::Cancelled { .. } => CANCELLED,
            EventKind::Reopened { .. } => REOPENED,
            EventKind::Tended { .. } => TENDED,
            EventKind::SpecRevised { .. } => SPEC_REVISED,
            EventKind::CostRevised(_) => COST_REVISED,
            EventKind::GoalRead(_) => GOAL_READ,
            EventKind::EntryRevised(_) => ENTRY_REVISED,
            EventKind::Authored(_) => P::CONSTRUCTOR,
        }
    }

    /// The value of each field of [`EventKind::constructor`], in its order.
    fn values(&self) -> Vec<Value> {
        match self {
            EventKind::Created { text, note } => {
                vec![Value::str(text.clone()), Value::str(note.clone())]
            }
            EventKind::Completed { note }
            | EventKind::Cancelled { note }
            | EventKind::Reopened { note }
            | EventKind::Tended { note } => vec![Value::str(note.clone())],
            EventKind::SpecRevised { spec, note } => {
                vec![spec.to_value(), Value::str(note.clone())]
            }
            EventKind::CostRevised(revised) => revised.values(),
            EventKind::GoalRead(read) => read.values(),
            EventKind::EntryRevised(revised) => revised.values(),
            EventKind::Authored(payload) => payload.values(),
        }
    }
}

// --- smart constructors ------------------------------------------------------

fn mk<P>(
    todo: &str,
    at: Datetime,
    actor: &str,
    kind: EventKind<P>,
) -> Result<TodoEvent<P>, ProdromeError> {
    let header = Header::new(todo, at, actor)?;
    Ok(TodoEvent { header, kind })
}

pub fn mk_created<P: Payload>(
    todo: &str,
    at: Datetime,
    actor: &str,
    text: &str,
    note: &str,
) -> Result<TodoEvent<P>, ProdromeError> {
    mk(
        todo,
        at,
        actor,
        EventKind::Created {
            text: text.to_owned(),
            note: note.to_owned(),
        },
    )
}

pub fn mk_completed<P: Payload>(
    todo: &str,
    at: Datetime,
    actor: &str,
    note: &str,
) -> Result<TodoEvent<P>, ProdromeError> {
    mk(
        todo,
        at,
        actor,
        EventKind::Completed {
            note: note.to_owned(),
        },
    )
}

pub fn mk_cancelled<P: Payload>(
    todo: &str,
    at: Datetime,
    actor: &str,
    note: &str,
) -> Result<TodoEvent<P>, ProdromeError> {
    mk(
        todo,
        at,
        actor,
        EventKind::Cancelled {
            note: note.to_owned(),
        },
    )
}

pub fn mk_reopened<P: Payload>(
    todo: &str,
    at: Datetime,
    actor: &str,
    note: &str,
) -> Result<TodoEvent<P>, ProdromeError> {
    mk(
        todo,
        at,
        actor,
        EventKind::Reopened {
            note: note.to_owned(),
        },
    )
}

pub fn mk_tended<P: Payload>(
    todo: &str,
    at: Datetime,
    actor: &str,
    note: &str,
) -> Result<TodoEvent<P>, ProdromeError> {
    mk(
        todo,
        at,
        actor,
        EventKind::Tended {
            note: note.to_owned(),
        },
    )
}

pub fn mk_spec_revised<P: Payload>(
    todo: &str,
    at: Datetime,
    actor: &str,
    spec: Term,
    note: &str,
) -> Result<TodoEvent<P>, ProdromeError> {
    mk(
        todo,
        at,
        actor,
        EventKind::SpecRevised {
            spec,
            note: note.to_owned(),
        },
    )
}

/// A content record: the core's three fields and the host's payload.
///
/// This function checks only the three fields; the caller must build
/// `payload` through the payload's own smart constructor.
pub fn mk_record<P: Payload>(
    todo: &str,
    at: Datetime,
    actor: &str,
    payload: P,
) -> Result<TodoEvent<P>, ProdromeError> {
    mk(todo, at, actor, EventKind::Authored(Box::new(payload)))
}

// --- the literal round trip --------------------------------------------------

impl<P: Payload> TodoEvent<P> {
    /// The constructor name of the kind; for a record, the payload's
    /// constructor name.
    pub fn kind_name(&self) -> &'static str {
        self.kind.constructor().0
    }

    /// The event as a literal with every field, in declared order and in
    /// keyword form, so the print does not depend on how the value was built.
    pub fn to_value(&self) -> Value {
        self.header
            .print(self.kind.constructor(), self.kind.values())
    }
}

impl<P: Payload> Authored<P> {
    /// The record as a literal, the same as [`TodoEvent::to_value`] of the
    /// event that wrote it, because a consumer compares the prints of the
    /// content fold's records (SPEC §6.3).
    pub fn to_value(&self) -> Value {
        self.header.print(P::CONSTRUCTOR, self.payload.values())
    }
}

pub(crate) fn event_from_value<P: Payload>(value: Value) -> Result<TodoEvent<P>, ProdromeError> {
    let Value::Call(mut call) = value else {
        return Err(ProdromeError::invalid(format!(
            "an event must be a constructor call, got {value:?}"
        )));
    };
    let call = &mut call;
    /// Reads the kind's own fields, then builds the event with the fields of
    /// its header.
    type Read<P> = fn(&str, Datetime, &str, &mut Call) -> Result<TodoEvent<P>, ProdromeError>;
    let read: Read<P> = match call.name.as_str() {
        "Created" => |todo, at, actor, call| {
            let text = string_or_empty(call, "text")?;
            mk_created(todo, at, actor, &text, &string_or_empty(call, "note")?)
        },
        "Completed" => {
            |todo, at, actor, call| mk_completed(todo, at, actor, &string_or_empty(call, "note")?)
        }
        "Cancelled" => {
            |todo, at, actor, call| mk_cancelled(todo, at, actor, &string_or_empty(call, "note")?)
        }
        "Reopened" => {
            |todo, at, actor, call| mk_reopened(todo, at, actor, &string_or_empty(call, "note")?)
        }
        "Tended" => {
            |todo, at, actor, call| mk_tended(todo, at, actor, &string_or_empty(call, "note")?)
        }
        "SpecRevised" => |todo, at, actor, call| {
            let spec = Term::from_value(&required(call, "spec")?)?;
            mk_spec_revised(todo, at, actor, spec, &string_or_empty(call, "note")?)
        },
        "CostRevised" => |todo, at, actor, call| {
            let goal = TodoId::from_field(required(call, "goal")?, &"CostRevised.goal")?;
            let left = Left::from_field(required(call, "left")?, &"CostRevised.left")?;
            mk_cost_revised(todo, at, actor, goal, left, &string_or_empty(call, "note")?)
        },
        "GoalRead" => |todo, at, actor, call| {
            let spec = Term::from_value(&required(call, "spec")?)?;
            let over = Over::from_field(required(call, "over")?, &"GoalRead.over")?;
            mk_goal_read(todo, at, actor, spec, over, &string_or_empty(call, "note")?)
        },
        "EntryRevised" => |todo, at, actor, call| {
            mk_entry_revised(
                todo,
                at,
                actor,
                Hash::from_field(required(call, "entry")?, &"EntryRevised.entry")?,
                &string_field(call, "kind")?,
                &string_field(call, "words")?,
                &string_field(call, "state")?,
                &string_or_empty(call, "note")?,
            )
        },
        // THE PAYLOAD'S KIND IS TRIED LAST, so a payload cannot name its record
        // after one of §4's own and take its place.
        name if name == P::CONSTRUCTOR.0 => {
            |todo, at, actor, call| mk_record(todo, at, actor, P::from_call(call)?)
        }
        other => {
            return Err(ProdromeError::invalid(format!(
                "{other} is not one of SPEC §4's kinds"
            )))
        }
    };
    let todo = string_field(call, "todo")?;
    let at = datetime_field(call, "at")?;
    let actor = string_field(call, "actor")?;
    read(&todo, at, &actor, call)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reference::Todo;
    use prodrome_data::literal::parse_literal;

    type Event = TodoEvent<Todo>;

    fn at() -> Datetime {
        Datetime::new(2026, 9, 6, 7, 3, 0, 0).expect("a real instant")
    }

    #[test]
    fn genesis_has_no_parents_and_prints_an_empty_prev() {
        let event: Event = mk_created("alpha", at(), "bob", "", "").expect("valid");
        let genesis = mk_sealed(None, event);
        assert!(parents_of(&genesis).is_empty());
        assert_eq!(
            canonical_envelope(&genesis),
            "Sealed(prev='', event=Created(todo='alpha', at=datetime(2026, 9, 6, 7, 3, 0), actor='bob', text='', note=''))"
        );
    }

    #[test]
    fn the_constructors_are_the_only_door() {
        assert!(mk_created::<Todo>("Alpha", at(), "bob", "", "").is_err());
        assert!(mk_created::<Todo>("alpha", at(), "Bob", "", "").is_err());
        assert!(mk_created::<Todo>("", at(), "bob", "", "").is_err());
        assert!(Hash::new("nothex").is_err());
    }

    #[test]
    fn a_woven_sorts_its_parents_and_refuses_fewer_than_two() {
        let a = Hash::new("a".repeat(64)).expect("hex");
        let b = Hash::new("b".repeat(64)).expect("hex");
        assert!(mk_woven::<TodoEvent<Todo>>(vec![a], None).is_err());
        assert!(mk_woven::<TodoEvent<Todo>>(vec![a, a], None).is_err());
        let woven = mk_woven::<TodoEvent<Todo>>(vec![b, a], None).expect("two distinct parents");
        assert_eq!(parents_of(&woven), vec![a, b]);
        assert!(woven.event().is_none());
    }

    #[test]
    fn a_spec_must_be_one_of_the_terms() {
        let schema = crate::todo::TodoVocabulary::default();
        let vocabulary = EventVocabulary::<TodoEvent<Todo>>::new(&schema);
        let flat = parse_literal("Flat(value=0.5)", &vocabulary).expect("parses");
        assert!(Term::from_value(&flat).is_ok());
        let not_a_term =
            parse_literal("Note(on='block', lines=('x',))", &vocabulary).expect("parses");
        assert!(Term::from_value(&not_a_term).is_err());
        assert!(Term::from_value(&Value::None).is_err());
        // And §7's BOUNDS travel with the kind: a term that parses is a term
        // that evaluates.
        let out_of_range = parse_literal("Flat(value=1.5)", &vocabulary).expect("parses");
        assert!(Term::from_value(&out_of_range).is_err());
    }
}
