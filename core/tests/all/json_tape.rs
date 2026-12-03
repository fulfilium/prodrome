//! Law 127: the tape of `prodrome-json` accepts exactly the texts that
//! `serde_json` reads as a `serde_json::Value`, and it reads each accepted
//! text as the value that `serde_json` reads.

use std::collections::BTreeMap;

use prodrome_json::{At, FromJson, Number, Refused, Tape, DEPTH};
use proptest::prelude::*;
use serde_json::Value;

/// A JSON value, as the tape reads it and as `serde_json` reads it.
#[derive(Debug, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Unsigned(u64),
    Negative(i64),
    /// The bits of a float, so that `-0.0` and `0.0` are two values.
    Float(u64),
    String(String),
    Array(Vec<Json>),
    Object(BTreeMap<String, Json>),
}

impl FromJson for Json {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        if at.present().is_none() {
            return Ok(Json::Null);
        }
        if let Ok(b) = at.boolean() {
            return Ok(Json::Bool(b));
        }
        if let Ok(number) = at.number() {
            return Ok(match number {
                Number::Unsigned(n) => Json::Unsigned(n),
                Number::Negative(n) => Json::Negative(n),
                Number::Float(x) => Json::Float(x.to_bits()),
            });
        }
        if let Ok(s) = at.str() {
            return Ok(Json::String(s.to_owned()));
        }
        if let Ok(items) = at.array() {
            return items
                .items()
                .map(Json::read)
                .collect::<Result<_, _>>()
                .map(Json::Array);
        }
        // A key given twice keeps its last value, as in `serde_json`.
        let mut members = BTreeMap::new();
        for (key, value) in at.object()?.members() {
            members.insert(key.str()?.to_owned(), Json::read(value)?);
        }
        Ok(Json::Object(members))
    }
}

/// The value that `serde_json` reads, in the shape of [`Json`].
fn of_serde(value: &Value) -> Json {
    match value {
        Value::Null => Json::Null,
        Value::Bool(b) => Json::Bool(*b),
        Value::Number(n) => match (n.as_u64(), n.as_i64(), n.as_f64()) {
            (Some(u), _, _) => Json::Unsigned(u),
            (None, Some(i), _) => Json::Negative(i),
            (None, None, Some(x)) => Json::Float(x.to_bits()),
            (None, None, None) => panic!("serde_json holds a number of no kind: {n}"),
        },
        Value::String(s) => Json::String(s.clone()),
        Value::Array(items) => Json::Array(items.iter().map(of_serde).collect()),
        Value::Object(members) => Json::Object(
            members
                .iter()
                .map(|(key, value)| (key.clone(), of_serde(value)))
                .collect(),
        ),
    }
}

/// Checks law 127 on `bytes`: both readers accept the bytes or both refuse
/// them, and where both accept them, both read one value.
fn agree(bytes: &[u8]) {
    let ours = Tape::from_bytes(bytes).and_then(|tape| Json::read(tape.root()));
    let theirs = serde_json::from_slice::<Value>(bytes);
    match (ours, theirs) {
        (Ok(ours), Ok(theirs)) => assert_eq!(
            ours,
            of_serde(&theirs),
            "the readers read two values from {:?}",
            String::from_utf8_lossy(bytes)
        ),
        (Err(_), Err(_)) => {}
        (Ok(_), Err(error)) => panic!(
            "the tape accepts {:?}, which serde_json refuses: {error}",
            String::from_utf8_lossy(bytes)
        ),
        (Err(refused), Ok(_)) => panic!(
            "the tape refuses {:?}, which serde_json accepts: {refused}",
            String::from_utf8_lossy(bytes)
        ),
    }
}

/// Whitespace between tokens, sometimes none.
fn space() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(vec![" ", "\t", "\n", "\r"]), 0..2)
        .prop_map(|parts| parts.concat())
}

/// The text of a number: sometimes `-`, an integer part of up to 25 digits
/// (beyond `u64` and `i64`), a fraction, and an exponent of up to 4 digits
/// (beyond the range of `f64`).
fn a_number() -> impl Strategy<Value = String> {
    let int = prop_oneof![
        Just("0".to_owned()),
        "[1-9][0-9]{0,3}",
        "[1-9][0-9]{15,24}",
        Just("18446744073709551615".to_owned()),
        Just("18446744073709551616".to_owned()),
        Just("9223372036854775808".to_owned()),
        Just("9223372036854775809".to_owned()),
    ];
    (
        prop::bool::ANY,
        int,
        prop::option::of("[0-9]{1,20}"),
        prop::option::of(("[eE]", "[+-]?", "[0-9]{1,4}")),
    )
        .prop_map(|(minus, int, fraction, exponent)| {
            let mut text = String::new();
            if minus {
                text.push('-');
            }
            text.push_str(&int);
            if let Some(fraction) = fraction {
                text.push('.');
                text.push_str(&fraction);
            }
            if let Some((e, sign, digits)) = exponent {
                text.push_str(&e);
                text.push_str(&sign);
                text.push_str(&digits);
            }
            text
        })
}

/// One piece of the content of a string: a plain character, an escape, an
/// escape of a code unit (a surrogate among them), or a character that
/// takes several bytes of UTF-8.
fn a_piece() -> impl Strategy<Value = String> {
    prop_oneof![
        4 => "[a-z ]{1,4}",
        1 => prop::sample::select(vec!["\\\"", "\\\\", "\\/", "\\b", "\\f", "\\n", "\\r", "\\t"])
            .prop_map(str::to_owned),
        1 => prop_oneof![0u32..0x80, 0x80..0xD800u32, 0xD800..0xE000u32, 0xE000..0x1_0000u32]
            .prop_map(|unit| format!("\\u{unit:04x}")),
        1 => (0xD800..0xDC00u32, 0xDC00..0xE000u32)
            .prop_map(|(high, low)| format!("\\u{high:04X}\\u{low:04x}")),
        1 => prop::sample::select(vec!["é", "€", "😀", "\u{7f}"]).prop_map(str::to_owned),
    ]
}

fn a_string() -> impl Strategy<Value = String> {
    prop::collection::vec(a_piece(), 0..4).prop_map(|pieces| format!("\"{}\"", pieces.concat()))
}

/// The text of a JSON value, with whitespace between its tokens.
fn a_text() -> impl Strategy<Value = String> {
    let leaf = prop_oneof![
        Just("null".to_owned()),
        Just("true".to_owned()),
        Just("false".to_owned()),
        a_number(),
        a_string(),
    ];
    let value = leaf.prop_recursive(5, 48, 5, |inner| {
        prop_oneof![
            prop::collection::vec((space(), inner.clone(), space()), 0..5).prop_map(|items| {
                let items: Vec<String> = items
                    .into_iter()
                    .map(|(before, item, after)| format!("{before}{item}{after}"))
                    .collect();
                format!("[{}]", items.join(","))
            }),
            prop::collection::vec((space(), a_string(), space(), inner, space()), 0..5).prop_map(
                |members| {
                    let members: Vec<String> = members
                        .into_iter()
                        .map(|(a, key, b, value, c)| format!("{a}{key}{b}:{value}{c}"))
                        .collect();
                    format!("{{{}}}", members.join(","))
                }
            ),
        ]
    });
    (space(), value, space()).prop_map(|(before, value, after)| format!("{before}{value}{after}"))
}

/// One change to the bytes of a text.
#[derive(Clone, Debug)]
enum Mutation {
    Delete(prop::sample::Index),
    Insert(prop::sample::Index, u8),
    Replace(prop::sample::Index, u8),
    Truncate(prop::sample::Index),
}

/// A byte that the grammar cares about, or that is not UTF-8 alone.
fn a_byte() -> impl Strategy<Value = u8> {
    prop::sample::select(
        b"{}[],:\"\\/0123456789-+.eEtrufalsn \t\n\rx\x00\x1f\x7f\xc3\xa9\xff".to_vec(),
    )
}

fn a_mutation() -> impl Strategy<Value = Mutation> {
    prop_oneof![
        any::<prop::sample::Index>().prop_map(Mutation::Delete),
        (any::<prop::sample::Index>(), a_byte()).prop_map(|(at, byte)| Mutation::Insert(at, byte)),
        (any::<prop::sample::Index>(), a_byte()).prop_map(|(at, byte)| Mutation::Replace(at, byte)),
        any::<prop::sample::Index>().prop_map(Mutation::Truncate),
    ]
}

fn mutate(text: &str, mutations: &[Mutation]) -> Vec<u8> {
    let mut bytes = text.as_bytes().to_vec();
    for mutation in mutations {
        if bytes.is_empty() {
            break;
        }
        match mutation {
            Mutation::Delete(at) => {
                bytes.remove(at.index(bytes.len()));
            }
            Mutation::Insert(at, byte) => bytes.insert(at.index(bytes.len() + 1), *byte),
            Mutation::Replace(at, byte) => {
                let at = at.index(bytes.len());
                bytes[at] = *byte;
            }
            Mutation::Truncate(at) => bytes.truncate(at.index(bytes.len())),
        }
    }
    bytes
}

proptest! {
    #![proptest_config(crate::common::cases::cases(2048))]

    /// Law 127, on texts that a generator writes: valid texts with escapes,
    /// surrogate pairs and lone surrogates, numbers beyond `u64` and beyond
    /// `f64`, and whitespace.
    #[test]
    fn the_tape_reads_a_text_as_serde_json_reads_it(text in a_text()) {
        agree(text.as_bytes());
    }

    /// Law 127, on the texts of the generator after up to three changes to
    /// their bytes.
    #[test]
    fn the_tape_refuses_a_changed_text_as_serde_json_refuses_it(
        text in a_text(),
        mutations in prop::collection::vec(a_mutation(), 1..4),
    ) {
        agree(&mutate(&text, &mutations));
    }
}

/// Law 127 at the bound on nesting: `DEPTH` levels of arrays or of objects
/// read, and one level more is refused, in both readers.
#[test]
fn the_tape_nests_as_deep_as_serde_json() {
    for depth in [DEPTH - 1, DEPTH, DEPTH + 1, DEPTH + 2] {
        agree(("[".repeat(depth) + &"]".repeat(depth)).as_bytes());
        agree(("{\"a\":".repeat(depth) + "1" + &"}".repeat(depth)).as_bytes());
        agree(("[{\"a\":".repeat(depth / 2) + "[]" + &"}]".repeat(depth / 2)).as_bytes());
    }
    assert!(Tape::new(&("[".repeat(DEPTH) + &"]".repeat(DEPTH))).is_ok());
    assert!(Tape::new(&("[".repeat(DEPTH + 1) + &"]".repeat(DEPTH + 1))).is_err());
}

/// Law 127 on texts at the edges of the grammar.
#[test]
fn the_tape_agrees_with_serde_json_at_the_edges() {
    for text in [
        "",
        " ",
        "0",
        "-0",
        "-0.0",
        "01",
        "-",
        "1.",
        ".5",
        "+1",
        "1e",
        "1e+",
        "1E-2",
        "1e400",
        "-1e400",
        "1e-400",
        "0e99999999999999999999",
        "1e99999999999999999999",
        "18446744073709551615",
        "18446744073709551616",
        "-9223372036854775808",
        "-9223372036854775809",
        "NaN",
        "Infinity",
        "tru",
        "nul",
        "true false",
        "[1,]",
        "[,1]",
        "{\"a\":1,}",
        "{\"a\" 1}",
        "{1:1}",
        "{\"a\":1,\"a\":2}",
        "\"\\ud800\"",
        "\"\\udc00\"",
        "\"\\ud800\\udc00\"",
        "\"\\ud800\\u0041\"",
        "\"\\u00\"",
        "\"\\x\"",
        "\"\t\"",
        "\"\u{7f}\"",
        "\u{feff}1",
        "[] ",
        " [] x",
        "\"a",
        "[\"a\" \"b\"]",
    ] {
        agree(text.as_bytes());
    }
    agree(b"\"\xff\"");
    agree(b"\"\xc3\"");
}
