//! Laws 129 and 130: `#[derive(FromJson)]` reads the text that serde prints
//! for a type as the value that serde printed, and as the value that serde's
//! derived `Deserialize` reads; and it refuses a missing field, a wrong
//! shape and an unknown variant with the path of the value.
//!
//! Each type below derives serde's `Serialize` and `Deserialize` and
//! `FromJson`, and together the types use each option of `#[serde]` that
//! the derive reads.

use std::collections::BTreeMap;

use prodrome_json::{from_str, FromJson, Problem, Refused, Step};
use proptest::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A line of a page: the fields of every line, and who said it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
struct Row {
    index: u32,
    text: String,
    #[serde(rename = "when")]
    at: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    note: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty", default)]
    tags: Vec<String>,
    #[serde(default = "seven", skip_serializing_if = "is_seven")]
    weight: u8,
    /// Always 0, its default: serde neither prints nor reads it.
    #[serde(skip)]
    seen: u8,
    maybe: Option<i64>,
    pair: (char, bool),
    nested: Vec<Vec<u16>>,
    counts: BTreeMap<String, i32>,
    big: u64,
    small: i8,
    ratio: f32,
    unit: Unit,
    point: Point,
    id: Id,
    alias: Alias,
    label: Label,
    level: Level,
    kind: Kind,
    shape: Shape,
    loose: Loose,
    strict: Strict,
    filled: Filled,
    person: Person,
    events: Vec<Event>,
    logged: Logged,
    voice: Voice,
    #[serde(flatten)]
    who: Speaker,
}

fn seven() -> u8 {
    7
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_seven(n: &u8) -> bool {
    *n == 7
}

/// Who said a line: a tag inside the line's object.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(tag = "who", rename_all = "snake_case")]
enum Speaker {
    Ada,
    GuestUser { name: String },
    Bot(Bot),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
struct Bot {
    model: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
struct Unit;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
struct Point(i16, i16);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
struct Id(u32);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(transparent)]
struct Alias {
    name: String,
    #[serde(skip)]
    cached: u8,
}

/// A label that is not empty.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(try_from = "String", into = "String")]
struct Label(String);

impl TryFrom<String> for Label {
    type Error = &'static str;

    fn try_from(text: String) -> Result<Label, &'static str> {
        if text.is_empty() {
            Err("a label is not empty")
        } else {
            Ok(Label(text))
        }
    }
}

impl From<Label> for String {
    fn from(label: Label) -> String {
        label.0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(from = "u8", into = "u8")]
struct Level(u8);

impl From<u8> for Level {
    fn from(n: u8) -> Level {
        Level(n)
    }
}

impl From<Level> for u8 {
    fn from(level: Level) -> u8 {
        level.0
    }
}

/// An enum that serde tags outside its content.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(rename_all = "kebab-case")]
enum Kind {
    Plain,
    WithValue(i32),
    Two(u8, u8),
    Named {
        first_field: String,
    },
    #[serde(rename = "renamed")]
    Other,
}

/// An enum that serde tags beside its content.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(tag = "t", content = "c")]
enum Shape {
    Dot,
    Circle(f64),
    Rect { w: f64, h: f64 },
    Segment(f64, f64),
}

/// An enum without a tag.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(untagged)]
enum Loose {
    Number(i64),
    Text(String),
    Flag { on: bool },
    List(Vec<u8>),
    Nothing,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(deny_unknown_fields)]
struct Strict {
    a: u8,
    b: Option<String>,
}

/// A struct whose missing fields come from its `Default`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(default)]
struct Filled {
    x: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    y: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(rename_all = "camelCase")]
struct Person {
    first_name: String,
    r#type: u8,
}

/// An event of a log, tagged inside its object, that refuses unknown keys.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(tag = "kind", deny_unknown_fields, rename_all = "UPPERCASE")]
enum Event {
    Opened {
        by: String,
    },
    Closed,
    #[serde(skip)]
    #[allow(dead_code)]
    Hidden,
}

/// An entry of a log: three flattened fields that refuse unknown keys. serde
/// gives the struct `Place` and the enum `Act` only their own keys, and
/// `Event` the keys that remain after them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
struct Logged {
    seq: u32,
    #[serde(flatten)]
    place: Place,
    #[serde(flatten)]
    act: Act,
    #[serde(flatten)]
    event: Event,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(deny_unknown_fields)]
struct Place {
    room: String,
}

/// An enum that serde tags beside its content, and that refuses unknown keys.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(tag = "op", content = "arg", deny_unknown_fields)]
enum Act {
    Stop,
    Move(i8),
}

/// An enum tagged inside its object, with a newtype variant over a struct
/// that refuses unknown keys: serde reads the struct without the tag.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(tag = "via")]
enum Voice {
    Human,
    Machine(Machine),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
#[serde(deny_unknown_fields)]
struct Machine {
    model: String,
}

/// `Logged` with its flattened fields in the other order: `Event` reads
/// first, so it sees the keys of `Place` and `Act`, and serde refuses them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, FromJson)]
struct Reversed {
    #[serde(flatten)]
    event: Event,
    #[serde(flatten)]
    place: Place,
}

// --- generators ---------------------------------------------------------------

fn a_text() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-z]{0,6}",
        Just(String::new()),
        prop::collection::vec(any::<char>(), 0..4).prop_map(|chars| chars.into_iter().collect()),
        Just("\"quoted\" \\ back\nline\u{1}".to_owned()),
    ]
}

fn a_label() -> impl Strategy<Value = Label> {
    "[a-z]{1,6}".prop_map(Label)
}

fn a_float() -> impl Strategy<Value = f64> {
    prop_oneof![
        prop::num::f64::NORMAL | prop::num::f64::SUBNORMAL | prop::num::f64::ZERO,
        (-1000i32..1000).prop_map(f64::from),
        Just(-0.0),
    ]
}

fn a_kind() -> impl Strategy<Value = Kind> {
    prop_oneof![
        Just(Kind::Plain),
        any::<i32>().prop_map(Kind::WithValue),
        (any::<u8>(), any::<u8>()).prop_map(|(a, b)| Kind::Two(a, b)),
        a_text().prop_map(|first_field| Kind::Named { first_field }),
        Just(Kind::Other),
    ]
}

fn a_shape() -> impl Strategy<Value = Shape> {
    prop_oneof![
        Just(Shape::Dot),
        a_float().prop_map(Shape::Circle),
        (a_float(), a_float()).prop_map(|(w, h)| Shape::Rect { w, h }),
        (a_float(), a_float()).prop_map(|(a, b)| Shape::Segment(a, b)),
    ]
}

fn a_loose() -> impl Strategy<Value = Loose> {
    prop_oneof![
        any::<i64>().prop_map(Loose::Number),
        a_text().prop_map(Loose::Text),
        any::<bool>().prop_map(|on| Loose::Flag { on }),
        prop::collection::vec(any::<u8>(), 0..3).prop_map(Loose::List),
        Just(Loose::Nothing),
    ]
}

fn a_speaker() -> impl Strategy<Value = Speaker> {
    prop_oneof![
        Just(Speaker::Ada),
        a_text().prop_map(|name| Speaker::GuestUser { name }),
        a_text().prop_map(|model| Speaker::Bot(Bot { model })),
    ]
}

fn an_event() -> impl Strategy<Value = Event> {
    prop_oneof![
        a_text().prop_map(|by| Event::Opened { by }),
        Just(Event::Closed),
    ]
}

fn a_logged() -> impl Strategy<Value = Logged> {
    (
        any::<u32>(),
        a_text(),
        prop_oneof![Just(Act::Stop), any::<i8>().prop_map(Act::Move)],
        an_event(),
    )
        .prop_map(|(seq, room, act, event)| Logged {
            seq,
            place: Place { room },
            act,
            event,
        })
}

fn a_voice() -> impl Strategy<Value = Voice> {
    prop_oneof![
        Just(Voice::Human),
        a_text().prop_map(|model| Voice::Machine(Machine { model })),
    ]
}

prop_compose! {
    fn a_head()(
        index in any::<u32>(),
        text in a_text(),
        at in a_float(),
        note in prop::option::of(a_text()),
        tags in prop::collection::vec(a_text(), 0..3),
        weight in prop_oneof![Just(7u8), any::<u8>()],
    ) -> (u32, String, f64, Option<String>, Vec<String>, u8) {
        (index, text, at, note, tags, weight)
    }
}

prop_compose! {
    fn a_body()(
        maybe in prop::option::of(any::<i64>()),
        pair in (any::<char>(), any::<bool>()),
        nested in prop::collection::vec(prop::collection::vec(any::<u16>(), 0..3), 0..3),
        counts in prop::collection::btree_map(a_text(), any::<i32>(), 0..3),
        big in any::<u64>(),
        small in any::<i8>(),
        ratio in (-4096i16..4096).prop_map(|n| f32::from(n) / 8.0),
    ) -> (Option<i64>, (char, bool), Vec<Vec<u16>>, BTreeMap<String, i32>, u64, i8, f32) {
        (maybe, pair, nested, counts, big, small, ratio)
    }
}

prop_compose! {
    fn a_row()(
        head in a_head().boxed(),
        body in a_body().boxed(),
        point in (any::<i16>(), any::<i16>()),
        id in any::<u32>(),
        alias in a_text(),
        label in a_label(),
        level in any::<u8>(),
        kind in a_kind(),
        shape in a_shape(),
        loose in a_loose(),
        strict in (any::<u8>(), prop::option::of(a_text())),
        filled in (any::<u32>(), a_text()),
        person in (a_text(), any::<u8>()),
        events in prop::collection::vec(an_event(), 0..3),
        tail in (a_logged(), a_voice()).boxed(),
        who in a_speaker(),
    ) -> Row {
        let (logged, voice) = tail;
        let (index, text, at, note, tags, weight) = head;
        let (maybe, pair, nested, counts, big, small, ratio) = body;
        Row {
            index,
            text,
            at,
            note,
            tags,
            weight,
            seen: 0,
            maybe,
            pair,
            nested,
            counts,
            big,
            small,
            ratio,
            unit: Unit,
            point: Point(point.0, point.1),
            id: Id(id),
            alias: Alias { name: alias, cached: 0 },
            label,
            level: Level(level),
            kind,
            shape,
            loose,
            strict: Strict { a: strict.0, b: strict.1 },
            filled: Filled { x: filled.0, y: filled.1 },
            person: Person { first_name: person.0, r#type: person.1 },
            events,
            logged,
            voice,
            who,
        }
    }
}

fn some_rows() -> impl Strategy<Value = Vec<Row>> {
    prop::collection::vec(a_row(), 1..4)
}

// --- the laws -----------------------------------------------------------------

/// Checks law 129 on `text`, which serde printed for `rows`.
fn reads_as_serde(rows: &[Row], text: &str) {
    let ours: Vec<Row> = from_str(text).unwrap_or_else(|refused| panic!("{refused}: {text}"));
    let theirs: Vec<Row> = serde_json::from_str(text).expect("serde reads what it prints");
    assert_eq!(ours, rows, "{text}");
    assert_eq!(ours, theirs, "{text}");
}

/// The keys of a row's object that a read requires.
const REQUIRED: [&str; 26] = [
    "index", "text", "when", "maybe", "pair", "nested", "counts", "big", "small", "ratio", "unit",
    "point", "id", "alias", "label", "level", "kind", "shape", "loose", "strict", "filled",
    "person", "events", "logged", "voice", "who",
];

/// The value of a row's object at `key` in the printed rows.
fn member<'a>(rows: &'a mut Value, row: usize, key: &str) -> &'a mut Value {
    &mut rows[row][key]
}

/// The refusal of a read of `rows` as a `Vec<Row>`.
fn ours(rows: &Value) -> Refused {
    let text = rows.to_string();
    match from_str::<Vec<Row>>(&text) {
        Ok(_) => panic!("the derive reads {text}"),
        Err(refused) => refused,
    }
}

/// The refusal of a read of `rows` as a `Vec<Row>`, which serde refuses too.
fn refusal(rows: &Value) -> Refused {
    let text = rows.to_string();
    assert!(
        serde_json::from_str::<Vec<Row>>(&text).is_err(),
        "serde reads {text}"
    );
    ours(rows)
}

fn path(refused: &Refused) -> Vec<Step> {
    refused.path().cloned().collect()
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 129: the read of the text that serde prints for a value, compact
    /// or pretty, gives the value, and the value that serde's `Deserialize`
    /// gives.
    #[test]
    fn a_derived_read_reads_what_serde_prints(rows in some_rows()) {
        reads_as_serde(&rows, &serde_json::to_string(&rows).expect("serde prints rows"));
        reads_as_serde(&rows, &serde_json::to_string_pretty(&rows).expect("serde prints rows"));
    }

    /// Law 129: a key that no field declares is passed over, outside a
    /// struct that refuses unknown keys.
    #[test]
    fn a_derived_read_passes_over_an_unknown_key(rows in some_rows(), at in any::<prop::sample::Index>()) {
        let mut value = serde_json::to_value(&rows).expect("serde prints rows");
        let row = at.index(rows.len());
        value[row]["unknown"] = Value::from(vec![1, 2]);
        value[row]["filled"]["unknown"] = Value::Null;
        reads_as_serde(&rows, &value.to_string());
    }

    /// Law 130: a read refuses a row that lacks a required field, an
    /// `Option` field and the tag of a flattened enum among them, with the
    /// path of the row and the name of the field.
    #[test]
    fn a_missing_field_is_refused_with_its_path(
        rows in some_rows(),
        at in any::<prop::sample::Index>(),
        key in prop::sample::select(REQUIRED.to_vec()),
    ) {
        let mut value = serde_json::to_value(&rows).expect("serde prints rows");
        let row = at.index(rows.len());
        value[row].as_object_mut().expect("a row is an object").remove(key);
        // serde reads a missing `Option` field as `None`; the derive
        // refuses it.
        let refused = if key == "maybe" { ours(&value) } else { refusal(&value) };
        prop_assert_eq!(path(&refused), vec![Step::Index(row)]);
        prop_assert_eq!(refused.problem(), &Problem::Missing(key));
        prop_assert_eq!(refused.to_string(), format!("[{row}]: missing field `{key}`"));
    }

    /// Law 130: a read refuses a value of a wrong shape with its path.
    #[test]
    fn a_wrong_shape_is_refused_with_its_path(rows in some_rows(), at in any::<prop::sample::Index>()) {
        let mut value = serde_json::to_value(&rows).expect("serde prints rows");
        let row = at.index(rows.len());
        let cases: [(&str, &[Step], Value, &str); 5] = [
            ("text", &[Step::Field("text")], Value::from(1), "expected a string, found an integer"),
            ("big", &[Step::Field("big")], Value::from(1.5), "expected an integer, found a number"),
            ("strict", &[Step::Field("strict"), Step::Field("a")], serde_json::json!({"a": "x"}),
             "expected a number, found a string"),
            ("nested", &[Step::Field("nested"), Step::Index(0)], serde_json::json!([null]),
             "expected an array, found null"),
            ("filled", &[Step::Field("filled"), Step::Field("y")], serde_json::json!({"y": []}),
             "expected a string, found an array"),
        ];
        for (key, steps, wrong, words) in cases {
            let mut changed = value.clone();
            *member(&mut changed, row, key) = wrong;
            let refused = refusal(&changed);
            let mut expected = vec![Step::Index(row)];
            expected.extend(steps.iter().cloned());
            prop_assert_eq!(path(&refused), expected);
            prop_assert!(refused.to_string().ends_with(words), "{}", refused);
        }
        *member(&mut value, row, "small") = Value::from(300);
        let refused = refusal(&value);
        prop_assert_eq!(refused.to_string(), format!("[{row}].small: expected an integer in the range of i8"));
    }

    /// Law 130: a read refuses a name that no variant has, with the path of
    /// the name, wherever serde writes the name; and a read refuses an
    /// unknown key under `deny_unknown_fields`, in a struct, in the content
    /// of a newtype variant, and in a flattened enum tagged inside its
    /// object.
    #[test]
    fn an_unknown_arm_is_refused_with_its_path(rows in some_rows(), at in any::<prop::sample::Index>()) {
        let value = serde_json::to_value(&rows).expect("serde prints rows");
        let row = at.index(rows.len());
        let cases: [(&str, Value, Vec<Step>); 4] = [
            ("kind", Value::from("nope"), vec![Step::Field("kind")]),
            ("who", Value::from("nope"), vec![Step::Field("who")]),
            ("shape", serde_json::json!({"t": "nope", "c": 1}), vec![Step::Field("shape"), Step::Field("t")]),
            ("events", serde_json::json!([{"kind": "nope"}]), vec![Step::Field("events"), Step::Index(0), Step::Field("kind")]),
        ];
        for (key, wrong, steps) in cases {
            let mut changed = value.clone();
            *member(&mut changed, row, key) = wrong;
            let refused = refusal(&changed);
            let mut expected = vec![Step::Index(row)];
            expected.extend(steps);
            prop_assert_eq!(path(&refused), expected);
            prop_assert!(matches!(refused.problem(), Problem::Arm { arm, .. } if arm == "nope"), "{}", refused);
        }
        let mut changed = value.clone();
        changed[row]["strict"]["c"] = Value::from(1);
        let refused = refusal(&changed);
        prop_assert_eq!(
            refused.to_string(),
            format!("[{row}].strict: unknown field `c`, expected one of `a`, `b`")
        );
        let mut changed = value.clone();
        changed[row]["voice"] = serde_json::json!({"via": "Machine", "model": "m", "extra": 1});
        let refused = refusal(&changed);
        prop_assert_eq!(
            refused.to_string(),
            format!("[{row}].voice: unknown field `extra`, expected `model`")
        );
        let mut changed = value;
        changed[row]["logged"]["extra"] = Value::from(1);
        changed[row]["logged"]["kind"] = Value::from("OPENED");
        changed[row]["logged"]["by"] = Value::from("ada");
        let refused = refusal(&changed);
        prop_assert_eq!(
            refused.to_string(),
            format!("[{row}].logged: unknown field `extra`, expected `by`")
        );
    }
}

/// Law 130 for a hidden variant and a conversion: serde never reads a
/// variant marked `skip`, and a read refuses a value that `try_from`
/// refuses, with the message of the conversion.
#[test]
fn a_skipped_variant_and_a_refused_conversion_are_refused() {
    let hidden = from_str::<Event>(r#"{"kind": "HIDDEN"}"#).map_err(|refused| refused.to_string());
    assert_eq!(
        hidden,
        Err("kind: unknown variant `HIDDEN`, expected one of `OPENED`, `CLOSED`".to_owned())
    );
    assert!(serde_json::from_str::<Event>(r#"{"kind": "HIDDEN"}"#).is_err());
    let empty = from_str::<Label>(r#""""#).map_err(|refused| refused.to_string());
    assert_eq!(empty, Err("a label is not empty".to_owned()));
}

/// Law 129: a flattened field that reads every key that remains refuses the
/// keys of a later flattened field under `deny_unknown_fields`, as serde
/// refuses them; the earlier fields of `Logged` take their keys first.
#[test]
fn a_flattened_field_sees_the_keys_that_remain() {
    let text = r#"{"seq": 1, "room": "a", "op": "Stop", "kind": "OPENED", "by": "ada"}"#;
    let theirs: Logged = serde_json::from_str(text).expect("serde reads the entry");
    assert_eq!(
        from_str::<Logged>(text).map_err(|refused| refused.to_string()),
        Ok(theirs)
    );
    // serde's read of a unit variant passes over the other keys, so the
    // text names a struct variant.
    let text = r#"{"kind": "OPENED", "by": "ada", "room": "a"}"#;
    assert!(serde_json::from_str::<Reversed>(text).is_err());
    assert_eq!(
        from_str::<Reversed>(text).map_err(|refused| refused.to_string()),
        Err("unknown field `room`, expected `by`".to_owned())
    );
}

/// Law 130: a key given twice for one field is refused, as serde refuses it.
#[test]
fn a_field_given_twice_is_refused() {
    let text = r#"{"a": 1, "a": 2, "b": null}"#;
    assert!(serde_json::from_str::<Strict>(text).is_err());
    assert_eq!(
        from_str::<Strict>(text).map_err(|refused| refused.to_string()),
        Err("duplicate field `a`".to_owned())
    );
}

/// Law 129: a derived type reads as any other `FromJson` type inside a
/// hand-written read.
#[test]
fn a_derived_type_reads_inside_a_hand_written_read() {
    struct Page(Vec<Event>);
    impl FromJson for Page {
        fn read(at: prodrome_json::At<'_>) -> Result<Page, Refused> {
            at.object()?
                .members()
                .map(|(_, value)| value.read())
                .collect::<Result<_, _>>()
                .map(Page)
        }
    }
    let page: Page =
        from_str(r#"{"one": {"kind": "CLOSED"}, "two": {"kind": "OPENED", "by": "ada"}}"#)
            .expect("a page");
    assert_eq!(
        page.0,
        [
            Event::Closed,
            Event::Opened {
                by: "ada".to_owned()
            }
        ]
    );
}
