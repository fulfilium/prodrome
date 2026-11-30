//! The JSON of what a stretch that does not link lacks
//! (`docs/design-kernel-definitions.md`, section 3): the nodes that the set
//! of stores does not hold, as `"nodes"`, and, where a call did not expand,
//! the finding of each such call, as `"calls"`. A stretch with no such call
//! has no key `"calls"`. A stretch whose link would be deeper than the bound
//! on the depth of a term (SPEC §7.2) has the key `"tooDeep"`, `true`, and
//! any other stretch has no such key.

use std::collections::BTreeSet;

use prodrome::event::Hash;
use prodrome::fpl::{Nesting, Node, Prodrome, Unknown};
use prodrome::term::{Sort, Unexpanded, Unfit, DEPTH};
use serde_json::{json, Map, Value};

/// The keys of an `Unknown`: `"nodes"`, `"calls"` where a call did not
/// expand, and `"tooDeep"` where the link would be too deep.
pub fn unknown_keys(unknown: &Unknown) -> Map<String, Value> {
    let mut keys = Map::new();
    keys.insert("nodes".into(), nodes_json(&unknown.nodes));
    if !unknown.calls.is_empty() {
        keys.insert(
            "calls".into(),
            Value::Array(unknown.calls.iter().map(finding_json).collect()),
        );
    }
    match unknown.nesting {
        Nesting::Within => {}
        Nesting::TooDeep => {
            keys.insert("tooDeep".into(), Value::Bool(true));
        }
    }
    keys
}

/// The `Unknown` that `value`'s keys `"nodes"`, `"calls"` and `"tooDeep"`
/// hold.
///
/// # Errors
///
/// A key `"nodes"` that is missing or is not a list of nodes, a finding
/// that does not parse, or a key `"tooDeep"` that is not `true`.
pub fn unknown_from_json(value: &Value) -> Result<Unknown, &'static str> {
    let nodes = value
        .get("nodes")
        .and_then(Value::as_array)
        .ok_or("linked: an unknown stretch has no nodes")?
        .iter()
        .map(|node| {
            node.as_str()
                .ok_or("linked: a node is not text")
                .and_then(node_of)
        })
        .collect::<Result<BTreeSet<Node>, _>>()?;
    let calls = match value.get("calls") {
        None => BTreeSet::new(),
        Some(calls) => calls
            .as_array()
            .ok_or("linked: the calls of a stretch are not a list")?
            .iter()
            .map(finding_from_json)
            .collect::<Result<_, _>>()?,
    };
    let nesting = match value.get("tooDeep") {
        None => Nesting::Within,
        Some(Value::Bool(true)) => Nesting::TooDeep,
        Some(_) => return Err("linked: the key tooDeep of a stretch is not true"),
    };
    Ok(Unknown {
        nodes,
        calls,
        nesting,
    })
}

/// The unknown nodes and the findings as a reader's text: the nodes as their
/// JSON, then each finding, then the depth where the link would be too
/// deep.
#[must_use]
pub fn unknown_text(unknown: &Unknown) -> String {
    let mut text = nodes_json(&unknown.nodes).to_string();
    for call in &unknown.calls {
        text.push_str("; ");
        text.push_str(&call.to_string());
    }
    match unknown.nesting {
        Nesting::Within => {}
        Nesting::TooDeep => {
            text.push_str(&format!(
                "; the linked term nests deeper than {DEPTH} levels"
            ));
        }
    }
    text
}

/// Each node as its text.
pub fn nodes_json(nodes: &BTreeSet<Node>) -> Value {
    Value::Array(
        nodes
            .iter()
            .map(|node| Value::String(node.to_string()))
            .collect(),
    )
}

/// The node that `text` names: `genesis/key`, or a key of the legacy chain.
fn node_of(text: &str) -> Result<Node, &'static str> {
    match text.split_once('/') {
        None => Ok(Node::new(Prodrome::Legacy, text)),
        Some((genesis, key)) => Hash::new(genesis)
            .map(|genesis| Node::new(Prodrome::Genesis(genesis), key))
            .map_err(|_| "linked: a node's prodrome is not a genesis"),
    }
}

/// One finding: the hash of the body, the case, what the case holds, and
/// the reader's text. A gas is a decimal text, because it can be larger than
/// a JSON number holds exactly.
pub fn finding_json(finding: &Unexpanded) -> Value {
    let mut out = match finding {
        Unexpanded::Undefined(_) => json!({"finding": "undefined"}),
        Unexpanded::Unfit(_, unfit) => json!({"finding": "unfit", "unfit": unfit_json(unfit)}),
        Unexpanded::TooLarge(_, gas) => json!({"finding": "tooLarge", "gas": gas.to_string()}),
        Unexpanded::TooDeep(_) => json!({"finding": "tooDeep"}),
    };
    if let Value::Object(out) = &mut out {
        out.insert(
            "definition".into(),
            Value::String(finding.definition().as_str().to_owned()),
        );
        out.insert("text".into(), Value::String(finding.to_string()));
    }
    out
}

fn unfit_json(unfit: &Unfit) -> Value {
    match unfit {
        Unfit::Count {
            parameters,
            arguments,
        } => json!({"count": {"parameters": parameters, "arguments": arguments}}),
        Unfit::Sort { index, sort } => json!({"sort": {"index": index, "sort": sort.name()}}),
        Unfit::Value { index, why } => json!({"value": {"index": index, "why": why}}),
        Unfit::Bound(why) => json!({"bound": why}),
    }
}

/// The finding that [`finding_json`] wrote.
///
/// # Errors
///
/// A key that is missing or of another kind.
pub fn finding_from_json(value: &Value) -> Result<Unexpanded, &'static str> {
    let malformed = "linked: a finding is malformed";
    let definition = value
        .get("definition")
        .and_then(Value::as_str)
        .and_then(|text| Hash::new(text).ok())
        .ok_or(malformed)?;
    match value.get("finding").and_then(Value::as_str) {
        Some("undefined") => Ok(Unexpanded::Undefined(definition)),
        Some("tooLarge") => value
            .get("gas")
            .and_then(Value::as_str)
            .and_then(|gas| gas.parse().ok())
            .map(|gas| Unexpanded::TooLarge(definition.clone(), gas))
            .ok_or(malformed),
        Some("tooDeep") => Ok(Unexpanded::TooDeep(definition)),
        Some("unfit") => value
            .get("unfit")
            .and_then(unfit_from_json)
            .map(|unfit| Unexpanded::Unfit(definition.clone(), unfit))
            .ok_or(malformed),
        _ => Err(malformed),
    }
}

fn unfit_from_json(value: &Value) -> Option<Unfit> {
    let index = |inner: &Value| {
        inner
            .get("index")
            .and_then(Value::as_u64)
            .and_then(|index| usize::try_from(index).ok())
    };
    let count = |inner: &Value, key: &str| {
        inner
            .get(key)
            .and_then(Value::as_u64)
            .and_then(|count| usize::try_from(count).ok())
    };
    if let Some(inner) = value.get("count") {
        return Some(Unfit::Count {
            parameters: count(inner, "parameters")?,
            arguments: count(inner, "arguments")?,
        });
    }
    if let Some(inner) = value.get("sort") {
        return Some(Unfit::Sort {
            index: index(inner)?,
            sort: inner
                .get("sort")
                .and_then(Value::as_str)
                .and_then(Sort::named)?,
        });
    }
    if let Some(inner) = value.get("value") {
        return Some(Unfit::Value {
            index: index(inner)?,
            why: inner.get("why").and_then(Value::as_str)?.to_owned(),
        });
    }
    value
        .get("bound")
        .and_then(Value::as_str)
        .map(|why| Unfit::Bound(why.to_owned()))
}
