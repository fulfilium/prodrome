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

use std::collections::BTreeMap;

use prodrome::fpl::{iso, parse_iso, Closed, Linked, Standing};
use prodrome::schedule::Schedule;
use serde_json::{json, Map, Value};

use crate::findings::{unknown_from_json, unknown_keys};
use crate::json::{from_json, to_json};
use crate::wire::object;

/// The kind tag of the JSON of a link, which no term uses.
pub const KIND: &str = "linked";

/// The JSON of `linked`. A link of one `Term` stretch is its closed term,
/// in the JSON of a term, because a closed term links to itself (law 14):
/// a page that links a store with no loop reads the terms that it read
/// before.
pub fn linked_json(linked: &Linked) -> Value {
    match one_term(linked) {
        Some(closed) => to_json(&closed.term()),
        None => standings_json(linked, |closed| {
            object(vec![("term", to_json(&closed.term()))])
        }),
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
/// `Term` stretch beside `"standing": "term"`. The value is built from its
/// parts, and not by `json!`, which copies each part that it is given by
/// one call for each level of the part, so that the JSON of a term at the
/// bound costs no copy and no depth of the stack.
pub fn standings_json<T>(linked: &Linked<T>, term: impl Fn(&T) -> Value) -> Value {
    let schedule = linked.schedule();
    let knots = schedule
        .knots()
        .iter()
        .map(|(at, standing)| {
            object(vec![
                ("at", Value::String(iso(*at))),
                ("standing", standing_json(standing, &term)),
            ])
        })
        .collect();
    object(vec![
        ("kind", Value::String(KIND.to_owned())),
        ("head", standing_json(schedule.head(), &term)),
        ("knots", Value::Array(knots)),
    ])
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
        Standing::Unknown(unknown) => {
            let mut out = Map::new();
            out.insert("standing".into(), Value::String("unknown".into()));
            out.extend(unknown_keys(unknown));
            Value::Object(out)
        }
    }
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
        Some("unknown") => unknown_from_json(value)
            .map(Standing::Unknown)
            .map_err(str::to_owned),
        _ => Err("linked: a standing is \"term\", \"loop\" or \"unknown\"".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    use prodrome::event::Hash;
    use prodrome::fpl::{instant_of, mk_flat, Nesting, Node, Prodrome, Unknown};
    use prodrome::literal::Datetime;
    use prodrome::term::{Sort, Unexpanded, Unfit};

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
                            Node::new(Prodrome::Genesis(genesis.clone()), "eta"),
                        ]),
                        calls: BTreeSet::from([
                            Unexpanded::Undefined(genesis.clone()),
                            Unexpanded::Unfit(
                                genesis.clone(),
                                Unfit::Sort {
                                    index: 1,
                                    sort: Sort::Unit,
                                },
                            ),
                            Unexpanded::Unfit(genesis.clone(), Unfit::Bound("a bound".to_owned())),
                            Unexpanded::TooLarge(genesis.clone(), u128::MAX),
                            Unexpanded::TooDeep(genesis.clone()),
                        ]),
                        nesting: Nesting::TooDeep,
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
