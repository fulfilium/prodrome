//! §7 as JSON, rendered from the term schema: lowercase kind tags, ISO
//! instants and spans in hours, frozen by `conformance/term-json.json`.

use std::collections::BTreeMap;

use prodrome::event::Hash;
use prodrome::fpl::{
    delta_from_hours, explained, hours, iso, parse_iso, scalar, wire_key, Closed, Delta, Env,
    Explanation, FplError, Instant, Note, Scalar,
};
use prodrome::term::schema::{build, fields, kernel_fields, Field, FieldSource, Fields, Slot};
use prodrome::term::{Argument, Given, Term, TermF, DEPTH};
use serde_json::{Map, Value};

use crate::json_text::LAYERS;

fn scalar_json(s: &Scalar) -> Value {
    match s {
        Scalar::Text(t) => Value::String(t.clone()),
        Scalar::Float(f) => Value::from(*f),
        Scalar::Int(i) => Value::from(*i),
        Scalar::Bool(b) => Value::Bool(*b),
    }
}

fn note_json(n: &Note) -> Value {
    match n {
        Note::One(s) => scalar_json(s),
        Note::Many(xs) => Value::Array(xs.iter().map(scalar_json).collect()),
        Note::Maps(ms) => Value::Array(ms.iter().map(scalars_json).collect()),
    }
}

/// `to_json`'s shape with each node's `value` (`null` for `∅`) and notes, its
/// scalars read from the notes.
pub fn explanation_json(node: &Explanation) -> Value {
    let (kind, fields) = kernel_fields(&node.node);
    let mut out = Map::new();
    out.insert("kind".into(), Value::String(node.node.kind().to_owned()));
    out.insert("value".into(), Value::from(node.value));
    for (k, n) in &node.notes {
        out.insert(k.clone(), note_json(n));
    }
    for (name, slot) in fields {
        // The piece in force rides in `Piecewise`'s `head` slot, keyed "term".
        let name = if kind == "Piecewise" { "term" } else { name };
        match slot {
            Slot::Child(child) => {
                out.insert(name.into(), explanation_json(child));
            }
            Slot::Children(children) => {
                out.insert(
                    name.into(),
                    children.into_iter().map(explanation_json).collect(),
                );
            }
            // The members of a `Mean`: each row's fields, its child explained.
            // A `Piecewise` explains its piece in force in `head`, and its
            // `pieces` are empty, so they hold no term.
            Slot::Rows(_, rows) if rows.iter().flatten().any(|(_, slot)| slot.holds_term()) => {
                out.insert(name.into(), rows.into_iter().map(explained_row).collect());
            }
            _ => {}
        }
    }
    Value::Object(out)
}

/// A row of a layer of an explanation: its scalar fields, and its child
/// explained.
fn explained_row(row: Fields<&Explanation>) -> Value {
    Value::Object(
        row.into_iter()
            .filter_map(|(name, slot)| {
                let key = wire_key(name, matches!(slot, Slot::Span(_)));
                let value = match slot {
                    Slot::Child(child) => explanation_json(child),
                    leaf => scalar_json(&scalar(&leaf)?),
                };
                Some((key, value))
            })
            .collect(),
    )
}

pub fn explain(term: &Closed, now: Instant, env: &Env) -> Value {
    explanation_json(&explained(term, now, env))
}

pub fn to_json(term: &Term) -> Value {
    let mut out = match term.out() {
        TermF::Call { definition, args } => call_object(definition, args),
        TermF::Kernel(_) | TermF::Ref { .. } => object(fields(term.out()).1),
    };
    out.insert("kind".into(), Value::String(term.out().kind().to_owned()));
    Value::Object(out)
}

/// The fields of a call: the hash of its body, and each argument as an
/// object with one key, the kind of the argument: `term`, `number`,
/// `instant`, `spanHours` or `entity`. So a span and a number do not look
/// alike.
fn call_object(definition: &Hash, args: &[Argument<Term>]) -> Map<String, Value> {
    let args = args
        .iter()
        .map(|arg| {
            let (key, value) = match arg {
                Argument::Term(term) => ("term", to_json(term)),
                Argument::Number(number) => ("number", Value::from(*number)),
                Argument::At(at) => ("instant", Value::String(iso(*at))),
                Argument::Span(span) => ("spanHours", Value::from(hours(*span))),
                Argument::Entity(entity) => ("entity", Value::String(entity.clone())),
            };
            let mut one = Map::new();
            one.insert(key.to_owned(), value);
            Value::Object(one)
        })
        .collect();
    let mut out = Map::new();
    out.insert("definition".into(), Value::String(definition.to_hex()));
    out.insert("args".into(), Value::Array(args));
    out
}

/// The argument at `index` that [`call_object`] wrote, whose term holds at
/// most `layers` layers on a path. A refusal names the index and the kind
/// of the argument, and not its value, which can be as long as the text.
fn argument_from_json(
    index: usize,
    value: &Value,
    layers: usize,
) -> Result<Argument<Term>, FplError> {
    let Some((key, inner)) = value.as_object().and_then(|one| match one.len() {
        1 => one.iter().next(),
        _ => None,
    }) else {
        return Err(FplError(format!(
            "a call's argument {index} is not an object of one key, `term`, `number`, \
             `instant`, `spanHours` or `entity`"
        )));
    };
    let malformed = || {
        FplError(format!(
            "a call's argument {index} of kind {key:?} is malformed"
        ))
    };
    match key.as_str() {
        "term" => layer_from_json(inner, layers).map(Argument::Term),
        "number" => inner.as_f64().map(Argument::Number).ok_or_else(malformed),
        "instant" => inner
            .as_str()
            .ok_or_else(malformed)
            .and_then(parse_iso)
            .map(Argument::At),
        "spanHours" => inner
            .as_f64()
            .map(|hours| Argument::Span(delta_from_hours(hours)))
            .ok_or_else(malformed),
        "entity" => inner
            .as_str()
            .map(|entity| Argument::Entity(entity.to_owned()))
            .ok_or_else(malformed),
        _ => Err(malformed()),
    }
}

/// Every field, its leaves as their notes are; an unset optional or empty text omitted.
fn object(fields: Fields<&Term>) -> Map<String, Value> {
    fields
        .into_iter()
        .filter_map(|(name, slot)| {
            let key = wire_key(name, matches!(slot, Slot::Span(_)));
            let value = match slot {
                Slot::Child(term) => to_json(term),
                Slot::Children(terms) => terms.into_iter().map(to_json).collect(),
                Slot::Rows(_, rows) => rows
                    .into_iter()
                    .map(|row| Value::Object(object(row)))
                    .collect(),
                leaf => scalar_json(&scalar(&leaf)?),
            };
            Some((key, value))
        })
        .collect()
}

/// A map of scalars as a JSON object.
pub fn scalars_json(scalars: &BTreeMap<String, Scalar>) -> Value {
    Value::Object(
        scalars
            .iter()
            .map(|(k, v)| (k.clone(), scalar_json(v)))
            .collect(),
    )
}

/// The term that `d` holds.
///
/// # Errors
///
/// A value that is not the JSON of a term, a term that a smart constructor
/// refuses, or a path of more layers than a term within the bound on the
/// depth of a term holds ([`LAYERS`]). The reader reads each layer by one
/// call of its own, so it refuses such a path before it reads the layers
/// below the bound.
pub fn from_json(d: &Value) -> Result<Term, FplError> {
    layer_from_json(d, LAYERS)
}

/// The term that `d` holds, where the path from `d` holds at most `layers`
/// layers.
fn layer_from_json(d: &Value, layers: usize) -> Result<Term, FplError> {
    let Some(below) = layers.checked_sub(1) else {
        return Err(FplError(format!(
            "a path of the JSON of a term holds more than {LAYERS} layers, the most that a \
             term within the bound of {DEPTH} levels holds (SPEC §7, \"Depth\")"
        )));
    };
    let tag = d.get("kind").and_then(Value::as_str).unwrap_or("");
    let mut chars = tag.chars();
    match chars.next() {
        Some(initial) if initial.is_ascii_lowercase() => build(
            &format!("{}{}", initial.to_ascii_uppercase(), chars.as_str()),
            &mut JsonSource { value: d, below },
        ),
        _ => Err(FplError(format!("unknown term kind: {tag:?}"))),
    }
}

/// An object's fields, `null` or left out being absent, and the most layers
/// that a term below it may hold on a path.
struct JsonSource<'a> {
    value: &'a Value,
    below: usize,
}

impl<'a> JsonSource<'a> {
    fn read<T>(
        &self,
        name: &'static str,
        span: bool,
        decode: impl FnOnce(&'a Value) -> Option<T>,
    ) -> Field<T> {
        let key = wire_key(name, span);
        Field::new(
            name,
            match self.value.get(&key) {
                None | Some(Value::Null) => Ok(None),
                Some(value) => decode(value)
                    .map(Some)
                    .ok_or_else(|| FplError(format!("term json {key:?} is malformed"))),
            },
        )
    }
}

impl FieldSource for JsonSource<'_> {
    type Scalars = Given;
    type Child = Term;

    fn real(&mut self, name: &'static str) -> Field<f64> {
        self.read(name, false, Value::as_f64)
    }

    fn at(&mut self, name: &'static str) -> Field<Instant> {
        self.read(name, false, Value::as_str).and_then(parse_iso)
    }

    fn span(&mut self, name: &'static str) -> Field<Delta> {
        self.read(name, true, |value| value.as_f64().map(delta_from_hours))
    }

    fn text(&mut self, name: &'static str) -> Field<String> {
        self.read(name, false, |value| value.as_str().map(str::to_owned))
    }

    fn entity(&mut self, name: &'static str) -> Result<String, FplError> {
        self.text(name).or_default()
    }

    fn hash(&mut self, name: &'static str) -> Field<Hash> {
        self.read(name, false, |value| {
            value.as_str().and_then(|text| Hash::new(text).ok())
        })
    }

    fn child(&mut self, name: &'static str) -> Field<Term> {
        let below = self.below;
        self.read(name, false, Some)
            .and_then(|value| layer_from_json(value, below))
    }

    fn arguments(&mut self, name: &'static str) -> Field<Vec<Argument<Term>>> {
        let below = self.below;
        self.read(name, false, Value::as_array).and_then(|items| {
            items
                .iter()
                .enumerate()
                .map(|(index, item)| argument_from_json(index, item, below))
                .collect()
        })
    }

    fn children(&mut self, name: &'static str) -> Field<Vec<Term>> {
        let below = self.below;
        self.read(name, false, Value::as_array).and_then(|items| {
            items
                .iter()
                .map(|item| layer_from_json(item, below))
                .collect()
        })
    }

    fn rows<T>(
        &mut self,
        name: &'static str,
        _row: &'static str,
        mut read: impl FnMut(&mut Self) -> Result<T, FplError>,
    ) -> Field<Vec<T>> {
        let below = self.below;
        self.read(name, false, Value::as_array).and_then(|items| {
            items
                .iter()
                .map(|item| read(&mut JsonSource { value: item, below }))
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prodrome::fpl::{parse_term, Outcome};

    /// THE FROZEN ANSWERS. `conformance/fpl.json` held a `json` and an
    /// `explain` beside every term until 0.4; when the codec moved here its
    /// evidence moved with it, unchanged — same 150 terms, same bytes, checked
    /// the same way. The core's own vectors (`conformance/fpl.py`) keep the
    /// rest: the print, the normal form, the samples and the explanation's
    /// values.
    ///
    /// `include_str!`, inside `#[cfg(test)]`, so none of it reaches the `.wasm`.
    const VECTORS: &str = include_str!("../../conformance/term-json.json");

    /// SPEC §9.8: shapes and strings exactly, floats to 1e-9.
    fn agrees(path: &str, mine: &Value, theirs: &Value) -> Result<(), String> {
        match (mine, theirs) {
            (Value::Number(a), Value::Number(b)) => {
                let (a, b) = (
                    a.as_f64().unwrap_or(f64::NAN),
                    b.as_f64().unwrap_or(f64::NAN),
                );
                let delta = (a - b).abs();
                if delta <= 1e-9 * a.abs().max(b.abs()).max(1.0) {
                    Ok(())
                } else {
                    Err(format!("{path}: {a} != {b} (off by {delta:e})"))
                }
            }
            (Value::Array(a), Value::Array(b)) => {
                if a.len() != b.len() {
                    return Err(format!("{path}: {} items, expected {}", a.len(), b.len()));
                }
                for (i, (x, y)) in a.iter().zip(b).enumerate() {
                    agrees(&format!("{path}[{i}]"), x, y)?;
                }
                Ok(())
            }
            (Value::Object(a), Value::Object(b)) => {
                let (mine, theirs): (Vec<&String>, Vec<&String>) =
                    (a.keys().collect(), b.keys().collect());
                if mine != theirs {
                    return Err(format!("{path}: keys {mine:?} != {theirs:?}"));
                }
                for (k, x) in a {
                    agrees(&format!("{path}.{k}"), x, &b[k])?;
                }
                Ok(())
            }
            (x, y) if x == y => Ok(()),
            (x, y) => Err(format!("{path}: {x} != {y}")),
        }
    }

    fn env_of(v: &Value) -> Env {
        Env {
            outcomes: v
                .as_object()
                .expect("env is an object")
                .iter()
                .map(|(name, binding)| {
                    let at =
                        parse_iso(binding["at"].as_str().expect("an instant")).expect("an instant");
                    let outcome = match binding["kind"].as_str().expect("a kind") {
                        "Completed" => Outcome::Completed(at),
                        "Cancelled" => Outcome::Cancelled(at),
                        other => panic!("unknown env kind {other:?}"),
                    };
                    (name.clone(), [Some(outcome)].into())
                })
                .collect(),
            tended: Default::default(),
        }
    }

    /// Law 121: the JSON of a term at the bound on the depth of a term
    /// (SPEC §7, "Depth"), and the JSON of its explanation, are written,
    /// printed and read on a stack of one MiB, the stack of a program built
    /// for `wasm32-unknown-unknown`. The JSON of the term nests more than
    /// `serde_json` reads, and the reader of the exports reads it (law 124).
    /// Each layer is one level of an `Offset` and one of a `Least`, so the
    /// term is at the bound.
    #[test]
    fn a_term_at_the_bound_crosses_on_a_stack_of_one_mib() {
        use prodrome::fpl::{mk_flat, mk_least, mk_offset};
        use prodrome::term::DEPTH;
        let flat = || mk_flat(0.5).expect("a unit");
        let term = (0..DEPTH / 2).fold(flat(), |inner, _| {
            let offset = mk_offset(0.0, inner).expect("an offset");
            mk_least(vec![flat(), offset]).expect("a least")
        });
        assert_eq!(term.depth(), DEPTH);
        let now = parse_iso("2026-09-01T00:00:00").expect("an instant");
        std::thread::scope(|scope| {
            std::thread::Builder::new()
                .stack_size(1 << 20)
                .spawn_scoped(scope, || {
                    let json = to_json(&term);
                    let text = serde_json::to_string(&json).expect("a print");
                    assert!(serde_json::from_str::<Value>(&text).is_err());
                    let read = crate::json_text::read(&text).expect("the JSON of a term");
                    assert_eq!(from_json(&read), Ok(term.clone()));
                    let closed = Closed::of(&term).expect("a closed term");
                    let explained = explain(&closed, now, &Env::new());
                    serde_json::to_string(&explained).expect("a print");
                })
                .expect("a thread")
                .join()
                .expect("the JSON crosses on a stack of one MiB");
        });
    }

    /// `Absent` crosses as its bare kind, and `∅` as `null` wherever a node
    /// has no value — never as a number.
    /// The JSON of a call holds the hash of its body and each argument
    /// with its kind, and reads back as the call: a span and a number do
    /// not look alike.
    #[test]
    fn a_call_crosses_as_its_definition_and_its_arguments() {
        let hash = "ab".repeat(32);
        let term = parse_term(&format!(
            "Call(definition='{hash}', args=(Flat(value=0.5), 0.25, \
             datetime(2026, 9, 1, 12, 0, 0), timedelta(seconds=10800), 'alpha'))"
        ))
        .expect("a call in its literal form");
        let json = to_json(&term);
        assert_eq!(json["kind"], "call");
        assert_eq!(json["definition"], hash.as_str());
        assert_eq!(json["args"][1], serde_json::json!({"number": 0.25}));
        assert_eq!(json["args"][3], serde_json::json!({"spanHours": 3.0}));
        assert_eq!(from_json(&json), Ok(term));
    }

    #[test]
    fn absent_crosses_as_its_kind_and_its_value_as_null() {
        let term = parse_term("Conj(terms=(Flat(value=0.25), Absent()), p=-4.0)").expect("a term");
        let json = to_json(&term);
        assert_eq!(
            json,
            serde_json::json!({"kind": "conj", "p": -4.0, "terms": [
                {"kind": "flat", "value": 0.25}, {"kind": "absent"}
            ]})
        );
        assert_eq!(from_json(&json).expect("a term"), term);
        let at = parse_iso("2026-09-01T00:00:00").expect("an instant");
        let tree = explain(&Closed::of(&term).expect("closed"), at, &Env::new());
        assert_eq!(tree["value"], 0.25);
        assert_eq!(tree["shares"], serde_json::json!([1.0, 0.0]));
        assert_eq!(
            tree["terms"][1],
            serde_json::json!({"kind": "absent", "value": null})
        );
        let alone = explain(
            &Closed::of(&parse_term("Absent()").expect("a term")).expect("closed"),
            at,
            &Env::new(),
        );
        assert_eq!(alone, serde_json::json!({"kind": "absent", "value": null}));
    }

    #[test]
    fn least_crosses_as_its_kind_and_its_members() {
        let term = parse_term("Least(terms=(Flat(value=0.25), Absent()))").expect("a term");
        let json = to_json(&term);
        assert_eq!(
            json,
            serde_json::json!({"kind": "least", "terms": [
                {"kind": "flat", "value": 0.25}, {"kind": "absent"}
            ]})
        );
        assert_eq!(from_json(&json).expect("a term"), term);
        let at = parse_iso("2026-09-01T00:00:00").expect("an instant");
        let tree = explain(&Closed::of(&term).expect("closed"), at, &Env::new());
        assert_eq!(tree["value"], 0.25);
        assert_eq!(tree["terms"][0]["value"], 0.25);
    }

    /// A `Mean` crosses as its kind, its members and its exponent, and its
    /// explanation holds each member's weight and the explanation of its
    /// term.
    #[test]
    fn mean_crosses_as_its_kind_and_its_members() {
        let term = parse_term(
            "Mean(members=(Member(weight=2.0, term=Flat(value=0.25)), \
             Member(weight=0.5, term=Absent())), p=-1.0)",
        )
        .expect("a term");
        let json = to_json(&term);
        assert_eq!(
            json,
            serde_json::json!({"kind": "mean", "p": -1.0, "members": [
                {"weight": 2.0, "term": {"kind": "flat", "value": 0.25}},
                {"weight": 0.5, "term": {"kind": "absent"}}
            ]})
        );
        assert_eq!(from_json(&json).expect("a term"), term);
        let at = parse_iso("2026-09-01T00:00:00").expect("an instant");
        let tree = explain(&Closed::of(&term).expect("closed"), at, &Env::new());
        assert_eq!(tree["value"], 0.25);
        assert_eq!(
            tree["members"],
            serde_json::json!([
                {"weight": 2.0, "term": {"kind": "flat", "value": 0.25}},
                {"weight": 0.5, "term": {"kind": "absent", "value": null}}
            ])
        );
    }

    /// A qualified reference crosses as `refIn`, beside `ref`.
    #[test]
    fn a_qualified_ref_crosses_as_its_kind() {
        let term =
            parse_term("Conj(terms=(Ref(todo='a'), RefIn(store='todos', entity='b')), p=-4.0)")
                .expect("a term");
        let json = to_json(&term);
        assert_eq!(
            json,
            serde_json::json!({"kind": "conj", "p": -4.0, "terms": [
                {"kind": "ref", "todo": "a"},
                {"kind": "refIn", "store": "todos", "entity": "b"}
            ]})
        );
        assert_eq!(from_json(&json).expect("a term"), term);
    }

    #[test]
    fn every_term_has_the_json_and_explain_shape_the_vectors_froze() {
        let doc: Value = serde_json::from_str(VECTORS).expect("the fixture is JSON");
        let terms = doc["terms"].as_array().expect("a terms array");
        assert_eq!(terms.len(), 150, "the fixture lost cases");
        for (seed, case) in terms.iter().enumerate() {
            let print = case["term"].as_str().expect("a print");
            // The core parses the term; only the JSON is this module's.
            let term = parse_term(print).unwrap_or_else(|e| panic!("seed {seed}: {e}"));

            agrees("json", &to_json(&term), &case["json"])
                .unwrap_or_else(|e| panic!("seed {seed}: to_json {e}"));

            // `from_json` is the other door into the same term, and the print
            // is what says it arrived at the same one.
            let back = from_json(&case["json"]).unwrap_or_else(|e| panic!("seed {seed}: {e}"));
            assert_eq!(
                prodrome::fpl::print_term(&back),
                print,
                "seed {seed}: from_json ∘ to_json"
            );

            let at = parse_iso(case["explain_at"].as_str().expect("an instant")).expect("valid");
            let env = env_of(&case["env"]);
            let closed = Closed::of(&term).expect("the frozen terms hold no ref");
            agrees("explain", &explain(&closed, at, &env), &case["explain"])
                .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        }
    }
}
