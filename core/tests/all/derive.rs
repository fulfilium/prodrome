//! `#[derive(Literal)]`: the stored names of the reference payload, pinned
//! as data, and the forms and options of the derive over a neutral record
//! of a review.

use std::collections::BTreeSet;
use std::convert::Infallible;
use std::fmt::Debug;

use prodrome::event::{Actor, Hash, TodoId};
use prodrome::fold::sole::{One, Only, Whole};
use prodrome::literal::codec::{
    assert_pinned, text_field, Constructor, Fields, Literal, Record, Sum,
};
use prodrome::literal::{parse_literal, print_literal, Datetime, ProdromeError, Table, Value};
use prodrome::reference::{Note, Source, SubTodo, Todo};
use prodrome::schema::headed::{Body, Constructors, Event, Stored};
use prodrome::schema::Schema;
use proptest::prelude::*;

/// The constructors of the reference payload, each with its fields in print
/// order. The vectors in `conformance/` hold these names in their stored
/// objects. A rename of a Rust item that changes a stored name fails this
/// test; to rename the item and keep the stored form, give the old name with
/// `#[literal(rename = "...")]`.
#[test]
fn the_reference_payload_pins_its_stored_names() {
    let vocabulary: Vec<Constructor> = [
        Todo::CONSTRUCTORS,
        Source::CONSTRUCTORS,
        Note::CONSTRUCTORS,
        SubTodo::CONSTRUCTORS,
    ]
    .concat();
    assert_pinned(
        &vocabulary,
        "
        Authored(kind, created, body, spec, rationale, category, waiting_on, detail, source, subtodos, notes, note)
        Source(sender, subject, date, hash, thread_id, message_id)
        Note(on, lines)
        SubTodo(body, done)
        ",
    );
}

/// A pin fails when a field changes its name, and when the fields change
/// their order.
#[test]
fn a_changed_name_or_order_fails_its_pin() {
    let note: &[Constructor] = &[("Note", &["on", "lines"])];
    assert_pinned(note, "Note(on, lines)");
    for pinned in [
        "Note(on, line)",
        "Note(lines, on)",
        "Note(on, lines)\nSeen()",
    ] {
        let failed = std::panic::catch_unwind(|| assert_pinned(note, pinned));
        assert!(
            failed.is_err(),
            "{pinned} is not the pin of Note(on, lines)"
        );
    }
}

// --- a neutral schema ---------------------------------------------------------

/// A label: a text leaf whose constructor refuses the empty text. Its impl
/// is written by a macro, not derived.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Tag(String);

impl TryFrom<String> for Tag {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        if text.is_empty() {
            Err("a tag is not empty".to_owned())
        } else {
            Ok(Tag(text))
        }
    }
}

prodrome::text_literal!(Tag => |tag| tag.0.clone());

impl AsRef<str> for Tag {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

/// A count of lines that is never zero: a newtype whose read calls its
/// smart constructor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Literal)]
#[literal(new = Lines::new)]
struct Lines(u32);

impl Lines {
    fn new(count: u32) -> Result<Lines, ProdromeError> {
        if count == 0 {
            Err(ProdromeError::invalid("a review covers at least one line"))
        } else {
            Ok(Lines(count))
        }
    }
}

/// What a reviewer decided: a derived sum, with a variant without fields.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
enum Verdict {
    Accept,
    Revise {
        reason: String,
    },
    #[literal(rename = "Defer")]
    Postpone {
        until: Option<Hash>,
    },
}

/// A record of a review: a derived record whose fields are derived types,
/// types with a hand-written impl, and containers of both.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(rename = "Review")]
struct Reviewed {
    reviewer: Actor,
    of: Vec<Hash>,
    tags: BTreeSet<Tag>,
    verdict: Verdict,
    lines: Lines,
    #[literal(rename = "remark")]
    comment: Option<String>,
    #[literal(default)]
    closed: bool,
    #[literal(skip)]
    seen: bool,
}

/// A hand-written record that holds a derived one, read with [`Fields`].
#[derive(Debug, Clone, PartialEq, Eq)]
struct Thread {
    first: Reviewed,
    replies: Vec<Reviewed>,
}

const THREAD: Constructor = ("Thread", &["first", "replies"]);

impl Literal for Thread {
    fn to_value(&self) -> Value {
        prodrome::literal::codec::record(
            THREAD,
            vec![self.first.to_value(), self.replies.to_value()],
        )
    }

    fn from_value(value: Value) -> Result<Self, ProdromeError> {
        let mut fields = Fields::of(value, THREAD)?;
        Ok(Thread {
            first: fields.get("first")?,
            replies: fields.get("replies")?,
        })
    }
}

/// A record whose field prints as its text and reads as a `String` that
/// the record's smart constructor checks.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(new = Labelled::new)]
struct Labelled {
    #[literal(with = text_field)]
    label: Tag,
}

impl Labelled {
    fn new(label: String) -> Result<Labelled, ProdromeError> {
        Tag::try_from(label)
            .map(|label| Labelled { label })
            .map_err(ProdromeError::invalid)
    }
}

/// The constructors that a print of a thread uses.
const VOCABULARY: Table = Table(&[
    THREAD,
    (
        "Review",
        &[
            "reviewer", "of", "tags", "verdict", "lines", "remark", "closed",
        ],
    ),
    ("Accept", &[]),
    ("Revise", &["reason"]),
    ("Defer", &["until"]),
]);

pub(crate) fn a_hash() -> impl Strategy<Value = Hash> {
    "[0-9a-f]{64}".prop_map(|text| Hash::new(text).expect("the pattern is a name"))
}

fn a_verdict() -> impl Strategy<Value = Verdict> {
    prop_oneof![
        Just(Verdict::Accept),
        any::<String>().prop_map(|reason| Verdict::Revise { reason }),
        prop::option::of(a_hash()).prop_map(|until| Verdict::Postpone { until }),
    ]
}

fn a_review() -> impl Strategy<Value = Reviewed> {
    (
        "[a-z][a-z0-9_-]{0,8}".prop_map(|text| Actor::new(text).expect("the pattern is an actor")),
        prop::collection::vec(a_hash(), 0..3),
        prop::collection::btree_set("[a-z]{1,6}".prop_map(Tag), 0..4),
        a_verdict(),
        (1u32.., any::<Option<String>>(), any::<bool>()),
    )
        .prop_map(
            |(reviewer, of, tags, verdict, (lines, comment, closed))| Reviewed {
                reviewer,
                of,
                tags,
                verdict,
                lines: Lines::new(lines).expect("not zero"),
                comment,
                closed,
                seen: false,
            },
        )
}

fn a_thread() -> impl Strategy<Value = Thread> {
    (a_review(), prop::collection::vec(a_review(), 0..3))
        .prop_map(|(first, replies)| Thread { first, replies })
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// A derived value reads back from its literal, and from the canonical
    /// print of its literal, inside a hand-written record and around
    /// hand-written leaves.
    #[test]
    fn a_derived_value_reads_back_from_its_literal(thread in a_thread()) {
        let value = thread.to_value();
        prop_assert_eq!(Thread::from_value(value.clone()), Ok(thread.clone()));
        let parsed = parse_literal(&print_literal(&value), &VOCABULARY).expect("a print parses");
        prop_assert_eq!(Thread::from_value(parsed), Ok(thread));
    }
}

/// A refusal inside a nested record names each field on the path to it.
#[test]
fn a_nested_refusal_reads_as_a_path() {
    let thread = Thread {
        first: review(),
        replies: vec![],
    };
    let Value::Call(mut call) = thread.to_value() else {
        panic!("a record prints as a call");
    };
    if let Some((_, Value::Call(first))) = call.fields.iter_mut().find(|(name, _)| name == "first")
    {
        if let Some((_, remark)) = first.fields.iter_mut().find(|(name, _)| name == "remark") {
            *remark = Value::Bool(true);
        }
    }
    assert_eq!(
        Thread::from_value(Value::Call(call)),
        Err(ProdromeError::invalid(
            "Thread.first: Review.remark must be a string, got Bool(true)"
        ))
    );
}

fn review() -> Reviewed {
    Reviewed {
        reviewer: Actor::new("ada").expect("an actor"),
        of: vec![],
        tags: BTreeSet::from([Tag("style".to_owned())]),
        verdict: Verdict::Postpone { until: None },
        lines: Lines::new(3).expect("not zero"),
        comment: None,
        closed: true,
        seen: true,
    }
}

/// A record prints each stored field under its stored name, in
/// declaration order, and leaves a skipped field out.
#[test]
fn a_record_prints_its_stored_names_in_order() {
    assert_eq!(
        print_literal(&review().to_value()),
        "Review(reviewer='ada', of=(), tags=('style',), verdict=Defer(until=None), \
         lines=3, remark=None, closed=True)"
    );
    assert_eq!(
        Reviewed::CONSTRUCTOR,
        (
            "Review",
            &["reviewer", "of", "tags", "verdict", "lines", "remark", "closed"][..]
        )
    );
    let names: Vec<&str> = review()
        .fields()
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    assert_eq!(names, Reviewed::CONSTRUCTOR.1);
}

/// A read sets a skipped field to its default, and reads a missing
/// `default` field as its default.
#[test]
fn a_read_fills_a_skipped_and_a_defaulted_field() {
    let Value::Call(mut call) = review().to_value() else {
        panic!("a record prints as a call");
    };
    call.fields.retain(|(name, _)| name != "closed");
    let read = Reviewed::from_value(Value::Call(call)).expect("a review");
    assert_eq!(
        read,
        Reviewed {
            closed: false,
            seen: false,
            ..review()
        }
    );
}

/// A derived read names the constructor, the field and the context of each
/// refusal, with the messages of the core's own kinds.
#[test]
fn a_derived_read_names_what_it_refuses() {
    let refusal = |value: &Value| match Reviewed::from_value(value.clone()) {
        Ok(read) => panic!("{read:?} is read"),
        Err(error) => error.to_string(),
    };
    let with = |name: &str, field: Value| {
        let Value::Call(mut call) = review().to_value() else {
            panic!("a record prints as a call");
        };
        match call.fields.iter_mut().find(|(named, _)| named == name) {
            Some((_, value)) => *value = field,
            None => panic!("no field {name}"),
        }
        Value::Call(call)
    };
    assert_eq!(refusal(&Value::int(1)), "expected a Review(...), got None");
    let mut missing = review().to_value();
    if let Value::Call(call) = &mut missing {
        call.fields.retain(|(name, _)| name != "lines");
    }
    assert_eq!(refusal(&missing), "Review(...) is missing lines");
    assert_eq!(
        refusal(&with("remark", Value::int(1))),
        "Review.remark must be a string, got Int(Int { negative: false, digits: \"1\" })"
    );
    assert_eq!(
        refusal(&with("closed", Value::None)),
        "Review.closed must be a bool, got None"
    );
    assert_eq!(
        refusal(&with("lines", Value::int(0))),
        "Review.lines: a review covers at least one line"
    );
    assert_eq!(
        refusal(&with("verdict", Value::call("Reject", vec![]))),
        "Review.verdict: Reject is not one of Verdict's constructors"
    );
    assert_eq!(
        refusal(&with("verdict", Value::str("Accept"))),
        "Review.verdict: expected a constructor call, got Str(\"Accept\")"
    );
    assert_eq!(
        refusal(&with("tags", Value::Tuple(vec![Value::str("")]))),
        "Review.tags: a tag is not empty"
    );
    assert_eq!(
        refusal(&with("of", Value::Tuple(vec![Value::str("f")]))),
        "Review.of: object name must be 64 lowercase hex, got \"f\""
    );
}

/// A field with its own codec prints as its text, and the record's smart
/// constructor checks the text that the read gives it.
#[test]
fn a_field_with_its_own_codec_reads_through_the_smart_constructor() {
    let labelled = Labelled {
        label: Tag("draft".to_owned()),
    };
    assert_eq!(
        print_literal(&labelled.to_value()),
        "Labelled(label='draft')"
    );
    assert_eq!(Labelled::from_value(labelled.to_value()), Ok(labelled));
    let empty = Value::call("Labelled", vec![("label".to_owned(), Value::str(""))]);
    assert_eq!(
        Labelled::from_value(empty),
        Err(ProdromeError::invalid("a tag is not empty"))
    );
}

// --- a record whose sum names its constructor ------------------------------

/// What a line of a log of work says: a sum whose variant names the
/// constructor of the line that holds it.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
enum Shape {
    Opened { title: String },
    Closed { why: Option<String> },
    Paused,
}

/// A line of a log of work: the fields common to every line, and the shape
/// of the line. It prints as `Opened(at, actor, rests_on, title)`,
/// `Closed(at, actor, rests_on, why)` or `Paused(at, actor, rests_on)`.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
struct Line {
    at: Datetime,
    actor: Actor,
    #[literal(sum)]
    shape: Shape,
    rests_on: Vec<Hash>,
}

/// The same codec, written by hand: a table of fields for each shape and two
/// matches, with the core's reads.
mod by_hand {
    use super::*;
    use prodrome::literal::codec::{call, headed, no_arm};
    use prodrome::payload::{as_string, datetime_field, required, string_field, tuple_field};

    pub fn to_value(line: &Line) -> Value {
        let head = vec![
            ("at", Value::Datetime(line.at)),
            ("actor", Value::str(line.actor.as_str())),
            (
                "rests_on",
                Value::Tuple(
                    line.rests_on
                        .iter()
                        .map(|hash| Value::str(hash.to_hex()))
                        .collect(),
                ),
            ),
        ];
        match &line.shape {
            Shape::Opened { title } => {
                headed(head, ("Opened", &["title"]), vec![Value::str(title)])
            }
            Shape::Closed { why } => headed(
                head,
                ("Closed", &["why"]),
                vec![why.as_ref().map_or(Value::None, Value::str)],
            ),
            Shape::Paused => headed(head, ("Paused", &[]), vec![]),
        }
    }

    pub fn from_value(value: Value) -> Result<Line, ProdromeError> {
        let mut call = call(value)?;
        let call = &mut call;
        let shape = match call.name.as_str() {
            "Opened" => Shape::Opened {
                title: string_field(call, "title")?,
            },
            "Closed" => Shape::Closed {
                why: match required(call, "why")? {
                    Value::None => None,
                    other => Some(as_string(other, &format!("{}.why", call.name))?),
                },
            },
            "Paused" => Shape::Paused,
            other => return Err(no_arm("Shape", other)),
        };
        Ok(Line {
            at: datetime_field(call, "at")?,
            actor: Actor::new(string_field(call, "actor")?)
                .map_err(|refused| refused.within(&format!("{}.actor", call.name)))?,
            shape,
            rests_on: tuple_field(call, "rests_on")?
                .into_iter()
                .map(|hash| {
                    Hash::from_value(hash)
                        .map_err(|refused| refused.within(&format!("{}.rests_on", call.name)))
                })
                .collect::<Result<_, _>>()?,
        })
    }
}

/// Every constructor of a line, with the common fields first, as data.
#[test]
fn a_record_with_a_sum_lists_each_constructor_with_all_its_fields() {
    assert_pinned(
        Line::CONSTRUCTORS,
        "
        Opened(at, actor, rests_on, title)
        Closed(at, actor, rests_on, why)
        Paused(at, actor, rests_on)
        ",
    );
}

pub(crate) fn a_datetime() -> impl Strategy<Value = Datetime> {
    (
        1i32..=9999,
        1u32..=12,
        1u32..=28,
        0u32..24,
        0u32..60,
        0u32..60,
    )
        .prop_map(|(y, mo, d, h, mi, s)| Datetime::new(y, mo, d, h, mi, s, 0).expect("in range"))
}

fn a_line() -> impl Strategy<Value = Line> {
    (
        a_datetime(),
        "[a-z][a-z0-9_-]{0,8}".prop_map(|text| Actor::new(text).expect("the pattern is an actor")),
        prop_oneof![
            any::<String>().prop_map(|title| Shape::Opened { title }),
            any::<Option<String>>().prop_map(|why| Shape::Closed { why }),
            Just(Shape::Paused),
        ],
        prop::collection::vec(a_hash(), 0..3),
    )
        .prop_map(|(at, actor, shape, rests_on)| Line {
            at,
            actor,
            shape,
            rests_on,
        })
}

/// A value that a field of a line expects, or one that none expects.
pub(crate) fn a_leaf() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::None),
        any::<bool>().prop_map(Value::Bool),
        any::<i64>().prop_map(Value::int),
        prop_oneof![
            Just(String::new()),
            Just("Ada".to_owned()),
            "[a-z]{1,4}",
            "[0-9a-f]{64}"
        ]
        .prop_map(Value::Str),
        a_datetime().prop_map(Value::Datetime),
        Just(Value::Tuple(vec![])),
        prop::collection::vec(a_hash().prop_map(|hash| Value::str(hash.to_hex())), 1..3)
            .prop_map(Value::Tuple),
        Just(Value::call("Paused", vec![])),
    ]
}

/// A change to one part of a value.
#[derive(Debug, Clone)]
pub(crate) enum Change {
    /// The part's call loses its field at the index.
    Drop(usize),
    /// The part becomes the leaf.
    Replace(Value),
    /// The part's call takes the name.
    Rename(&'static str),
}

/// A change to the part at an index, which renames a call to one of
/// `names`.
pub(crate) fn a_change(names: &[&'static str]) -> impl Strategy<Value = (usize, Change)> {
    (
        any::<usize>(),
        prop_oneof![
            any::<usize>().prop_map(Change::Drop),
            a_leaf().prop_map(Change::Replace),
            prop::sample::select(names.to_vec()).prop_map(Change::Rename),
        ],
    )
}

/// `value` with each of `changes` applied, in order, to the part at its
/// index modulo the number of parts.
pub(crate) fn changed(mut value: Value, changes: &[(usize, Change)]) -> Value {
    for (index, change) in changes {
        let mut index = index % parts(&value);
        apply(&mut value, &mut index, change);
    }
    value
}

fn parts(value: &Value) -> usize {
    1 + match value {
        Value::Tuple(items) => items.iter().map(parts).sum(),
        Value::Call(call) => call.fields.iter().map(|(_, value)| parts(value)).sum(),
        _ => 0,
    }
}

/// Applies `change` to the part at `index`, in preorder.
fn apply(value: &mut Value, index: &mut usize, change: &Change) {
    if *index == 0 {
        match (change, &mut *value) {
            (Change::Replace(leaf), _) => *value = leaf.clone(),
            (Change::Drop(at), Value::Call(call)) if !call.fields.is_empty() => {
                let at = at % call.fields.len();
                call.fields.remove(at);
            }
            (Change::Rename(name), Value::Call(call)) => call.name = (*name).to_owned(),
            _ => {}
        }
        *index = usize::MAX;
        return;
    }
    *index -= 1;
    match value {
        Value::Tuple(items) => items.iter_mut().for_each(|item| apply(item, index, change)),
        Value::Call(call) => call
            .fields
            .iter_mut()
            .for_each(|(_, value)| apply(value, index, change)),
        _ => {}
    }
}

proptest! {
    #![proptest_config(crate::common::cases::cases(2048))]

    /// The derived print of a record with a sum is the hand-written print,
    /// and the derived read reads it back.
    #[test]
    fn a_record_with_a_sum_prints_as_the_hand_written_codec(line in a_line()) {
        prop_assert_eq!(line.to_value(), by_hand::to_value(&line));
        prop_assert_eq!(Line::from_value(line.to_value()), Ok(line));
    }

    /// The derived read of a line changed in up to four places is the
    /// hand-written read: the same line, or the same refusal with the same
    /// message.
    #[test]
    fn a_record_with_a_sum_reads_as_the_hand_written_codec(
        line in a_line(),
        changes in prop::collection::vec(a_change(&["Opened", "Closed", "Paused", "Other"]), 0..5),
    ) {
        let value = changed(line.to_value(), &changes);
        prop_assert_eq!(Line::from_value(value.clone()), by_hand::from_value(value));
    }
}

// --- a program that names the core by another path --------------------------

/// A schema that names the core `renamed`, as a program does that imports
/// `prodrome-core` under another name. The derive writes `renamed::...`
/// for each path of the core.
mod renamed_core {
    use prodrome as renamed;
    use renamed::literal::codec::Literal;

    /// A derived record, sum and newtype, each with `crate = renamed`.
    #[derive(Debug, Clone, PartialEq, Eq, Literal)]
    #[literal(crate = renamed)]
    pub struct Mark {
        pub by: Label,
        pub kind: Kind,
    }

    #[derive(Debug, Clone, PartialEq, Eq, Literal)]
    #[literal(crate = renamed)]
    pub enum Kind {
        Seen,
        Noted { text: String },
    }

    #[derive(Debug, Clone, PartialEq, Eq, Literal)]
    #[literal(crate = renamed)]
    pub struct Label(pub String);
}

/// A type that gives `crate = path` prints and reads as the same type
/// without it.
#[test]
fn a_type_that_names_the_core_by_another_path_reads_back() {
    use renamed_core::{Kind, Label, Mark};
    let mark = Mark {
        by: Label("ada".to_owned()),
        kind: Kind::Noted {
            text: "one".to_owned(),
        },
    };
    assert_eq!(
        print_literal(&mark.to_value()),
        "Mark(by='ada', kind=Noted(text='one'))"
    );
    assert_eq!(Mark::from_value(mark.to_value()), Ok(mark));
}

// --- a host's newtype over a todo's identifier ------------------------------

/// A host's name for a todo: a newtype over [`TodoId`], which derives its
/// codec because `TodoId` is a `Literal`.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
struct Ticket(TodoId);

/// A todo's identifier prints as its text, and a read checks the text with
/// `TodoId::new`, through a newtype over it too.
#[test]
fn a_newtype_over_a_todo_id_derives() {
    let ticket = Ticket(TodoId::new("t-1").expect("a todo id"));
    assert_eq!(print_literal(&ticket.to_value()), "'t-1'");
    assert_eq!(Ticket::from_value(ticket.to_value()), Ok(ticket));
    assert_eq!(
        Ticket::from_value(Value::str("T 1")),
        Err(ProdromeError::invalid(
            "todo id must match ^[a-z0-9_-]+$ (nonempty), got \"T 1\""
        ))
    );
    assert_eq!(
        Ticket::from_field(Value::None, &"Mark.ticket"),
        Err(ProdromeError::invalid(
            "Mark.ticket must be a string, got None"
        ))
    );
}

// --- a sum whose variant holds a record ---------------------------------------

/// A mail that a proposal would send: a record whose stored name is `Email`.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(rename = "Email")]
struct Draft {
    to: Actor,
    subject: String,
}

/// A note that a proposal would leave.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
struct Memo {
    lines: Vec<String>,
}

/// What a proposal would do: two variants that hold a record, and one with
/// a constructor of its own.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
enum Proposal {
    Email(Draft),
    Memo(Memo),
    Dropped { why: Option<String> },
}

/// A filed proposal: a record whose sum's variants hold records.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
struct Filed {
    at: Datetime,
    #[literal(sum)]
    proposal: Proposal,
}

/// A sum that holds a record whose own sum field names the constructor.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
enum Entry {
    Logged(Line),
    Filed(Filed),
}

/// A record with a field marked `sum` is itself a sum, so a variant holds it.
#[test]
fn a_headed_record_is_a_sum_that_a_variant_holds() {
    let constructors = [Line::CONSTRUCTORS, Filed::CONSTRUCTORS].concat();
    assert_eq!(Entry::CONSTRUCTORS, constructors);
    let filed = Filed {
        at: noon(),
        proposal: Proposal::Dropped { why: None },
    };
    let entry = Entry::Filed(filed.clone());
    assert_eq!(entry.to_value(), filed.to_value());
    assert_eq!(Entry::from_value(filed.to_value()), Ok(entry));
}

/// The constructors of a sum whose variants hold records are the records'
/// constructors, in the order of the variants.
#[test]
fn a_held_record_gives_the_sum_its_constructor() {
    assert_pinned(
        Proposal::CONSTRUCTORS,
        "
        Email(to, subject)
        Memo(lines)
        Dropped(why)
        ",
    );
    assert_pinned(
        Filed::CONSTRUCTORS,
        "
        Email(at, to, subject)
        Memo(at, lines)
        Dropped(at, why)
        ",
    );
    assert_eq!(
        Proposal::from_value(Value::call("Draft", vec![])),
        Err(ProdromeError::invalid(
            "Draft is not one of Proposal's constructors"
        ))
    );
}

fn a_proposal() -> impl Strategy<Value = Proposal> {
    prop_oneof![
        (
            "[a-z][a-z0-9_-]{0,8}"
                .prop_map(|text| Actor::new(text).expect("the pattern is an actor")),
            any::<String>()
        )
            .prop_map(|(to, subject)| Proposal::Email(Draft { to, subject })),
        prop::collection::vec(any::<String>(), 0..3)
            .prop_map(|lines| Proposal::Memo(Memo { lines })),
        any::<Option<String>>().prop_map(|why| Proposal::Dropped { why }),
    ]
}

proptest! {
    #![proptest_config(crate::common::cases::cases(1024))]

    /// A variant that holds a record prints as the record's call, and a read
    /// of a call, changed in up to four places, reads that variant exactly
    /// where the record's own read reads the record.
    #[test]
    fn a_held_record_prints_and_reads_as_its_own_call(
        proposal in a_proposal(),
        at in a_datetime(),
        changes in prop::collection::vec(a_change(&["Email", "Memo", "Dropped", "Other"]), 0..5),
    ) {
        let value = proposal.to_value();
        match &proposal {
            Proposal::Email(draft) => prop_assert_eq!(&value, &draft.to_value()),
            Proposal::Memo(memo) => prop_assert_eq!(&value, &memo.to_value()),
            Proposal::Dropped { .. } => {}
        }
        prop_assert_eq!(Proposal::from_value(value.clone()), Ok(proposal.clone()));
        let filed = Filed { at, proposal };
        prop_assert_eq!(Filed::from_value(filed.to_value()), Ok(filed));

        let value = changed(value, &changes);
        let read = Proposal::from_value(value.clone());
        let by_name = match value.as_call().map(|call| call.name.as_str()) {
            Some("Email") => Draft::from_value(value.clone()).map(Proposal::Email),
            Some("Memo") => Memo::from_value(value.clone()).map(Proposal::Memo),
            _ => read.clone(),
        };
        prop_assert_eq!(read, by_name);
    }
}

// --- a sum whose variant holds a sum, and the body of an event ---------------

/// What a question asks for: two constructors, stored as `AskedForget` and
/// `AskedRetract`.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
enum AskKind {
    #[literal(rename = "AskedForget")]
    Forget { topic: String },
    #[literal(rename = "AskedRetract")]
    Retract { topic: String, why: Option<String> },
}

/// How a question was answered: two constructors, stored as `AnsweredDone`
/// and `AnsweredLater`.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
enum AnswerKind {
    #[literal(rename = "AnsweredDone")]
    Done,
    #[literal(rename = "AnsweredLater")]
    Later { until: Datetime },
}

/// A refusal of a question: one constructor.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(rename = "Refused")]
struct Refusal {
    reason: String,
}

/// What an event of a conversation says: a variant that holds a sum of two
/// constructors, one that holds another sum, and one that holds a record.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
enum Said {
    Asked(AskKind),
    Answered(AnswerKind),
    Refused(Refusal),
}

/// A line of a conversation: its head, and what it says.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
struct Turn {
    note: String,
    at: Datetime,
    actor: Actor,
    #[literal(sum)]
    said: Said,
}

/// What an event of a notebook says of its note. The derive writes the
/// stored form, and the host writes the rest of the body.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(key = "note")]
enum Memory {
    Remembered {
        text: String,
        #[literal(rename = "because")]
        reason: String,
    },
    #[literal(rename = "Gone")]
    Forgotten {
        why: String,
    },
    Consolidated {
        into: String,
    },
}

type Notebook = Event<Memory>;

impl Body for Memory {
    type Key = String;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<Notebook>>;
    type Refusal = Infallible;

    const NAME: &'static str = "Memory";

    const EVENTS: &'static [Constructor] = <Self as Stored>::HEADED;

    fn writes(&self) -> impl Iterator<Item = Only> {
        Some(Only).into_iter()
    }

    fn fields(&self) -> (Constructor, Vec<Value>) {
        self.headed_arm()
    }

    fn parse(fields: &mut Fields) -> Result<Notebook, ProdromeError> {
        <Self as Stored>::parse_event(fields)
    }
}

fn ada() -> Actor {
    Actor::new("ada").expect("a valid actor")
}

fn noon() -> Datetime {
    Datetime::new(2026, 10, 1, 12, 0, 0, 0).expect("in range")
}

/// One value of each constructor of the sum `Said`, with the constructors of
/// the two sums that it holds.
fn each_said() -> Vec<Said> {
    vec![
        Said::Asked(AskKind::Forget {
            topic: "tea".to_owned(),
        }),
        Said::Asked(AskKind::Retract {
            topic: "tea".to_owned(),
            why: Some("stale".to_owned()),
        }),
        Said::Answered(AnswerKind::Done),
        Said::Answered(AnswerKind::Later { until: noon() }),
        Said::Refused(Refusal {
            reason: "no".to_owned(),
        }),
    ]
}

fn each_memory() -> Vec<Memory> {
    vec![
        Memory::Remembered {
            text: "tea".to_owned(),
            reason: "asked".to_owned(),
        },
        Memory::Forgotten {
            why: "stale".to_owned(),
        },
        Memory::Consolidated {
            into: "n2".to_owned(),
        },
    ]
}

fn each_turn() -> Vec<Turn> {
    each_said()
        .into_iter()
        .map(|said| Turn {
            note: "n1".to_owned(),
            at: noon(),
            actor: ada(),
            said,
        })
        .collect()
}

fn each_event() -> Vec<Notebook> {
    each_memory()
        .into_iter()
        .map(|memory| Event::of("n1".to_owned(), noon(), ada(), memory))
        .collect()
}

/// The contract of `Literal`, over a derived table: each constructor that
/// the table lists has an example, each example prints as a call of a listed
/// constructor with its fields in order, and the print reads back as the
/// example and prints to the same bytes. `print` and `read` are the type's own
/// print and read.
pub(crate) fn every_constructor_reads_back<T: Debug + PartialEq>(
    table: &'static [Constructor],
    examples: &[T],
    print: impl Fn(&T) -> Value,
    read: impl Fn(Value) -> Result<T, ProdromeError>,
) {
    let vocabulary = Table(table);
    let mut shown = BTreeSet::new();
    for example in examples {
        let value = print(example);
        let call = value.as_call().expect("a print is a call");
        let (_, fields) = table
            .iter()
            .find(|(name, _)| *name == call.name)
            .unwrap_or_else(|| panic!("{} is not in the table", call.name));
        let printed: Vec<&str> = call.fields.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            printed.as_slice(),
            *fields,
            "{} prints its fields in order",
            call.name
        );
        shown.insert(call.name.clone());

        let text = print_literal(&value);
        let parsed = parse_literal(&text, &vocabulary).expect("the table parses its own print");
        assert_eq!(parsed, value);
        let back = read(parsed).expect("a print reads back");
        assert_eq!(&back, example);
        assert_eq!(print_literal(&print(&back)), text, "the same bytes");
    }
    let listed: BTreeSet<String> = table.iter().map(|(name, _)| (*name).to_owned()).collect();
    assert_eq!(
        shown, listed,
        "an example for each constructor of the table"
    );
}

#[test]
fn every_derived_constructor_prints_and_reads_back() {
    every_constructor_reads_back(
        Said::CONSTRUCTORS,
        &each_said(),
        Literal::to_value,
        Said::from_value,
    );
    every_constructor_reads_back(
        Turn::CONSTRUCTORS,
        &each_turn(),
        Literal::to_value,
        Turn::from_value,
    );
    every_constructor_reads_back(
        Memory::CONSTRUCTORS,
        &each_memory(),
        Literal::to_value,
        Memory::from_value,
    );
    every_constructor_reads_back(Memory::HEADED, &each_event(), Schema::to_value, |value| {
        Notebook::from_value(&Constructors::default(), value)
    });
    every_constructor_reads_back(
        Proposal::CONSTRUCTORS,
        &[
            Proposal::Email(Draft {
                to: ada(),
                subject: "hi".to_owned(),
            }),
            Proposal::Memo(Memo { lines: Vec::new() }),
            Proposal::Dropped { why: None },
        ],
        Literal::to_value,
        Proposal::from_value,
    );
}

/// `Sum::position` is the place of the variant's constructor in the table,
/// whatever the sum holds.
#[test]
fn a_variant_knows_its_place_in_the_table() {
    for said in each_said() {
        assert_eq!(Said::CONSTRUCTORS[said.position()].0, said.arm().0 .0);
    }
    for memory in each_memory() {
        assert_eq!(Memory::CONSTRUCTORS[memory.position()].0, memory.arm().0 .0);
    }
}

/// The tables of a held sum are the held sums' tables, in the order of the
/// variants, and a body's table has the head first.
#[test]
fn a_held_sum_gives_its_constructors_to_the_sum() {
    assert_pinned(
        Said::CONSTRUCTORS,
        "
        AskedForget(topic)
        AskedRetract(topic, why)
        AnsweredDone()
        AnsweredLater(until)
        Refused(reason)
        ",
    );
    assert_pinned(
        Turn::CONSTRUCTORS,
        "
        AskedForget(note, at, actor, topic)
        AskedRetract(note, at, actor, topic, why)
        AnsweredDone(note, at, actor)
        AnsweredLater(note, at, actor, until)
        Refused(note, at, actor, reason)
        ",
    );
    assert_pinned(
        Memory::HEADED,
        "
        Remembered(note, at, actor, text, because)
        Gone(note, at, actor, why)
        Consolidated(note, at, actor, into)
        ",
    );
    assert_eq!(Memory::KEY, "note");
}

/// Lines written by hand. The derive's print is checked against bytes that
/// it did not write, and each line reads back as its event.
#[test]
fn a_body_prints_the_lines_that_were_written_by_hand() {
    let lines = [
        "Remembered(note='n1', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', \
         text='tea', because='asked')",
        "Gone(note='n1', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', why='stale')",
        "Consolidated(note='n1', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', into='n2')",
    ];
    let vocabulary = Constructors::<Memory>::default();
    for (event, line) in each_event().iter().zip(lines) {
        assert_eq!(print_literal(&event.to_value()), line);
        let value = parse_literal(line, &vocabulary).expect("a line of the schema");
        assert_eq!(Notebook::from_value(&vocabulary, value).as_ref(), Ok(event));
    }

    let turns = [
        "AskedForget(note='n1', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', topic='tea')",
        "AskedRetract(note='n1', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', \
         topic='tea', why='stale')",
        "AnsweredDone(note='n1', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada')",
        "AnsweredLater(note='n1', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', \
         until=datetime(2026, 10, 1, 12, 0, 0))",
        "Refused(note='n1', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', reason='no')",
    ];
    for (turn, line) in each_turn().iter().zip(turns) {
        assert_eq!(print_literal(&turn.to_value()), line);
    }
}

/// A derived body prints the calls that the record with a sum of the same
/// head prints.
#[test]
fn a_body_prints_as_the_record_with_a_sum_of_its_head() {
    /// The same head and the same variants as `Memory`, as a record.
    #[derive(Debug, Clone, PartialEq, Eq, Literal)]
    struct Head {
        note: String,
        at: Datetime,
        actor: Actor,
        #[literal(sum)]
        memory: Memory,
    }
    assert_eq!(Head::CONSTRUCTORS, Memory::HEADED);
    for memory in each_memory() {
        let head = Head {
            note: "n1".to_owned(),
            at: noon(),
            actor: ada(),
            memory: memory.clone(),
        };
        let event = Event::of("n1".to_owned(), noon(), ada(), memory);
        assert_eq!(Schema::to_value(&event), head.to_value());
    }
}

#[test]
fn a_read_of_a_held_sum_refuses_in_the_words_of_a_sum() {
    assert_eq!(
        Said::from_value(Value::call("Asked", vec![])),
        Err(ProdromeError::invalid(
            "Asked is not one of Said's constructors"
        ))
    );
    assert_eq!(
        Said::from_value(Value::call("AskedForget", vec![])),
        Err(ProdromeError::invalid("AskedForget(...) is missing topic"))
    );
    let vocabulary = Constructors::<Memory>::default();
    let unknown = Value::call("Remembered", vec![]);
    assert_eq!(
        Notebook::from_value(&vocabulary, unknown),
        Err(ProdromeError::invalid("Remembered(...) is missing text"))
    );
    assert_eq!(
        Notebook::from_value(&vocabulary, Value::call("Other", vec![])),
        Err(ProdromeError::invalid(
            "Other is not one of Memory's constructors"
        ))
    );
}
