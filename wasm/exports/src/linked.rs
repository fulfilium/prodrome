//! A link (SPEC §7.2) as JSON: the schedule of its standings.
//!
//! ```text
//! {"kind": "linked", "head": <standing>, "knots": [{"at": <ISO>, "standing": <standing>}]}
//! <standing> = {"standing": "term", "term": <term>}
//!            | {"standing": "loop"}
//!            | {"standing": "unknown", "nodes": ["<key>" | "<genesis>/<key>"]}
//! ```
//!
//! A node of the legacy chain is its key, and a node of a prodrome with a
//! genesis is `genesis/key`. A key holds no `/`, so the text names one node.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::event::Hash;
use prodrome::fpl::{iso, parse_iso, Closed, Linked, Node, Prodrome, Standing, Unknown};
use prodrome::schedule::Schedule;
use serde_json::{json, Value};

use crate::json::{from_json, to_json};

/// The kind tag of the JSON of a link, which no term uses.
pub const KIND: &str = "linked";

/// The JSON of `linked`. A link of one `Term` stretch is its closed term,
/// in the JSON of a term, because a closed term links to itself (law 14):
/// a page that links a store with no loop reads the terms that it read
/// before.
pub fn linked_json(linked: &Linked) -> Value {
    match one_term(linked) {
        Some(closed) => to_json(&closed.term()),
        None => standings_json(linked, |closed| json!({"term": to_json(&closed.term())})),
    }
}

/// The closed term of a link of one `Term` stretch.
pub fn one_term<T>(linked: &Linked<T>) -> Option<&T> {
    match (linked.schedule().head(), linked.schedule().knots()) {
        (Standing::Term(term), []) => Some(term),
        (Standing::Term(_) | Standing::OnLoop | Standing::Unknown(_), _) => None,
    }
}

/// The JSON of a link of any term type, with `term` writing the keys of a
/// `Term` stretch beside `"standing": "term"`.
pub fn standings_json<T>(linked: &Linked<T>, term: impl Fn(&T) -> Value) -> Value {
    let schedule = linked.schedule();
    json!({
        "kind": KIND,
        "head": standing_json(schedule.head(), &term),
        "knots": schedule
            .knots()
            .iter()
            .map(|(at, standing)| json!({"at": iso(*at), "standing": standing_json(standing, &term)}))
            .collect::<Vec<Value>>(),
    })
}

/// The JSON of one standing.
pub fn standing_json<T>(standing: &Standing<T>, term: impl Fn(&T) -> Value) -> Value {
    match standing {
        Standing::Term(inner) => {
            let mut out = json!({"standing": "term"});
            if let (Value::Object(out), Value::Object(keys)) = (&mut out, term(inner)) {
                out.extend(keys);
            }
            out
        }
        Standing::OnLoop => json!({"standing": "loop"}),
        // The JSON of this version carries the unknown nodes, and not the
        // findings of the calls that did not expand.
        Standing::Unknown(unknown) => {
            json!({"standing": "unknown", "nodes": nodes_json(&unknown.nodes)})
        }
    }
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

/// The link that `value` holds: the JSON of a link, or a closed term, which
/// links to itself.
///
/// # Errors
///
/// A value that is neither, a term that holds a reference, an instant that
/// does not parse, or knots out of order.
pub fn linked_from_json(value: &Value) -> Result<Linked, String> {
    if value.get("kind").and_then(Value::as_str) != Some(KIND) {
        let term = from_json(value).map_err(|e| e.0)?;
        return Closed::of(&term)
            .map(Linked::from)
            .ok_or_else(|| "holds a ref; link it first".to_owned());
    }
    let head = standing_from_json(value.get("head").unwrap_or(&Value::Null))?;
    let mut knots = BTreeMap::new();
    for knot in value
        .get("knots")
        .and_then(Value::as_array)
        .ok_or("linked.knots: not an array")?
    {
        let at = knot
            .get("at")
            .and_then(Value::as_str)
            .ok_or("linked.knots.at: not an instant")?;
        let at = parse_iso(at).map_err(|e| format!("linked.knots.at: {}", e.0))?;
        let standing = standing_from_json(knot.get("standing").unwrap_or(&Value::Null))?;
        if knots.insert(at, standing).is_some() {
            return Err(format!("linked.knots: {} twice", iso(at)));
        }
    }
    Ok(Linked::new(Schedule::of(head, knots)))
}

fn standing_from_json(value: &Value) -> Result<Standing, String> {
    match value.get("standing").and_then(Value::as_str) {
        Some("term") => {
            let term = from_json(value.get("term").unwrap_or(&Value::Null)).map_err(|e| e.0)?;
            Closed::of(&term)
                .map(Standing::Term)
                .ok_or_else(|| "linked: a term stretch holds a ref".to_owned())
        }
        Some("loop") => Ok(Standing::OnLoop),
        Some("unknown") => value
            .get("nodes")
            .and_then(Value::as_array)
            .ok_or("linked: an unknown stretch has no nodes")?
            .iter()
            .map(|node| {
                node.as_str()
                    .ok_or("linked: a node is not text")
                    .and_then(node_of)
            })
            .collect::<Result<BTreeSet<Node>, _>>()
            .map(|nodes| {
                Standing::Unknown(Unknown {
                    nodes,
                    calls: BTreeSet::new(),
                })
            })
            .map_err(str::to_owned),
        _ => Err("linked: a standing is \"term\", \"loop\" or \"unknown\"".to_owned()),
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use prodrome::fpl::{instant_of, mk_flat};
    use prodrome::literal::Datetime;

    /// The JSON of a link reads back as the link, each case of a standing
    /// with it, and a closed term reads as its own link.
    #[test]
    fn a_link_crosses_as_its_schedule() {
        let at = instant_of(Datetime::new(2026, 9, 4, 12, 0, 0, 0).expect("an instant"));
        let genesis = Hash::new("ab".repeat(32)).expect("a genesis");
        let flat = Closed::of(&mk_flat(0.5).expect("valid")).expect("closed");
        let linked = Linked::new(Schedule::of(
            Standing::Term(flat.clone()),
            BTreeMap::from([
                (at, Standing::OnLoop),
                (
                    prodrome::fpl::advance(at, prodrome::fpl::delta_from_hours(24.0)),
                    Standing::Unknown(Unknown {
                        nodes: BTreeSet::from([
                            Node::new(Prodrome::Legacy, "zeta"),
                            Node::new(Prodrome::Genesis(genesis), "eta"),
                        ]),
                        calls: BTreeSet::new(),
                    }),
                ),
            ]),
        ));
        let json = linked_json(&linked);
        assert_eq!(json["knots"][0]["standing"], json!({"standing": "loop"}));
        assert_eq!(
            linked_json(&Linked::from(flat.clone())),
            to_json(&flat.term())
        );
        assert_eq!(linked_from_json(&json), Ok(linked));
        assert_eq!(
            linked_from_json(&to_json(&flat.term())),
            Ok(Linked::from(flat))
        );
        assert!(linked_from_json(&json!({"kind": "ref", "todo": "a"})).is_err());
    }
}
