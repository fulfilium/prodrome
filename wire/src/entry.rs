//! One row (§6.7) as JSON.

use prodrome_fpl::fpl;
use prodrome_reading::fold;
use prodrome_reading::view::Entry;
use prodrome_todo::event::{Hash, TodoEvent};
use prodrome_todo::payload::Payload;
use serde_json::{json, Value};

/// Object names as a JSON array of strings.
fn hashes<'a>(names: impl IntoIterator<Item = &'a Hash>) -> Value {
    Value::Array(
        names
            .into_iter()
            .map(|name| Value::String(name.as_str().to_owned()))
            .collect(),
    )
}

/// One §6.7 entry as a JSON object with thirteen keys. The browser and the
/// command line's `--json` read the same object.
///
/// `value` is a number, `"absent"` where the function reads `∅`, or `null`
/// where it does not link, and `unlinked` then says why. `loop` is `null`,
/// or, where the row is on a loop and reads `"absent"`, the path of the loop
/// from the row ([`json_path`]).
///
/// `spec` is the todo's §6.4 function as its canonical print, and not as
/// the JSON shape of a term. The print is the identity of the value (§3), and
/// the vectors compare it. A caller that wants a term as JSON uses the wasm
/// export `term_json`.
pub fn json_entry<P: Payload>(entry: &Entry<TodoEvent<P>>) -> Value {
    json!({
        "todo": entry.key.as_str(),
        "state": entry.state(),
        "at": entry.at(),
        "claimed": entry.claimed(),
        "value": match entry.value() {
            Ok(Some(value)) => json!(value),
            Ok(None) => json!("absent"),
            Err(_) => Value::Null,
        },
        "unlinked": entry.unlinked().map(|unlinked| unlinked.to_string()),
        "loop": entry
            .loop_path()
            .map_or(Value::Null, |path| json_path(path, &fold::prodrome_of(entry.genesis.as_ref()))),
        "unconfirmed": entry.confidence.is_provisional(),
        "conflicts": Value::Object(
            entry
                .conflicts
                .iter()
                .map(|(kind, writes)| {
                    (
                        kind.as_str().to_owned(),
                        hashes(writes),
                    )
                })
                .collect(),
        ),
        "content": match entry.content() {
            [] => Value::Null,
            [one] => json!(one.as_str()),
            many => hashes(many),
        },
        "spec": fpl::print_term(entry.spec()),
        "stream": hashes(&entry.stream),
        "begun": fpl::iso(fpl::instant_of(entry.begun)),
    })
}

/// The path of a loop as JSON: `{"from": node, "steps": [{"to": node,
/// "read": "same-instant" | "moved"}], "text": text}`. A node of `home` is
/// its key, and a node of another prodrome is `genesis/key`. The last step
/// returns to `from`. `text` is the path and the revise that ends the loop,
/// in the words that the command line's `show` prints after `absent: `
/// ([`fpl::Path::shown_from`]).
pub fn json_path(path: &fpl::Path, home: &fpl::Prodrome) -> Value {
    json!({
        "from": path.from.shown_from(home),
        "steps": path
            .steps
            .iter()
            .map(|step| json!({
                "to": step.to.shown_from(home),
                "read": match step.read {
                    fpl::Read::SameInstant => "same-instant",
                    fpl::Read::Moved => "moved",
                },
            }))
            .collect::<Vec<Value>>(),
        "text": path.shown_from(home),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use prodrome_data::literal::Datetime;
    use prodrome_fpl::fpl::{
        instant_of, mk_flat, Env, Linked, Member, Node, Outcome, Prodrome, Stores,
    };
    use prodrome_reading::fold::Kind;
    use prodrome_reading::todo::Reading;
    use prodrome_reading::view::{Confidence, Price, Provisional};
    use prodrome_todo::event::{Hash, TodoId};
    use prodrome_todo::reference::Todo;

    type Row = Entry<TodoEvent<Todo>>;

    fn at(day: u32) -> Datetime {
        Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
    }

    fn name(byte: char) -> Hash {
        Hash::new(byte.to_string().repeat(64)).expect("64 hex")
    }

    /// THE ENTRY'S WIRE SHAPE (§6.7), pinned here rather than inferred from
    /// the struct: `conformance/view/*.py` freezes ten of these fields' VALUES
    /// in the core, and this freezes the JSON keys and forms the browser reads
    /// them under — the lowercased state, `isoformat(" ")`, `""` for an absent
    /// claim, `"absent"` for an absent value, a term as its §2 PRINT and
    /// never as `to_json`'s shape, and `begun` as an ISO instant, which the
    /// page compares with the answer's `at` (law 87).
    #[test]
    fn an_entry_crosses_as_the_thirteen_keys_the_page_reads() {
        let entry: Row = Entry {
            genesis: None,
            key: TodoId::new("alpha").expect("valid"),
            reading: Reading {
                outcome: [Some(Outcome::Completed(instant_of(at(3))))].into(),
                content: vec![name('a')],
            },
            claim: None,
            confidence: Confidence::Provisional(Provisional::Content),
            price: closed_price(fpl::Closed::of(mk_flat(0.25).expect("valid")).expect("closed")),
            conflicts: [(Kind::State, vec![name('b'), name('c')])]
                .into_iter()
                .collect(),
            stream: vec![name('a'), name('b')],
            begun: at(1),
        };
        assert_eq!(
            json_entry(&entry),
            json!({
                "todo": "alpha",
                "state": "completed",
                "at": "2026-09-03 12:00:00",
                "claimed": "",
                "value": 0.25,
                "unlinked": Value::Null,
                "loop": Value::Null,
                "unconfirmed": true,
                "conflicts": {"state": ["b".repeat(64), "c".repeat(64)]},
                "content": "a".repeat(64),
                "spec": "Flat(value=0.25)",
                "stream": ["a".repeat(64), "b".repeat(64)],
                "begun": "2026-09-01T12:00:00",
            })
        );
    }

    /// The absences, which are the half a shape test usually misses: an OPEN
    /// todo with no record and no price is `"open"`, `""`, `"absent"`,
    /// `Absent()` and `null` — never a zero and never a missing key.
    #[test]
    fn an_open_unpriced_todo_crosses_as_absences_and_not_as_zeroes() {
        let entry: Row = Entry {
            genesis: None,
            key: TodoId::new("beta").expect("valid"),
            reading: Reading {
                outcome: [None].into(),
                content: vec![],
            },
            claim: Some(Reading {
                outcome: [Some(Outcome::Cancelled(instant_of(at(5))))].into(),
                content: vec![],
            }),
            confidence: Confidence::Provisional(Provisional::Claimed),
            price: closed_price(fpl::Closed::of(fpl::mk_absent()).expect("closed")),
            conflicts: BTreeMap::new(),
            stream: vec![],
            begun: at(1),
        };
        assert_eq!(
            json_entry(&entry),
            json!({
                "todo": "beta",
                "state": "open",
                "at": "",
                "claimed": "cancelled",
                "value": "absent",
                "unlinked": Value::Null,
                "loop": Value::Null,
                "unconfirmed": true,
                "conflicts": {},
                "content": Value::Null,
                "spec": "Absent()",
                "stream": [],
                "begun": "2026-09-01T12:00:00",
            })
        );
    }

    /// A function that does not link crosses with no value and the reason.
    #[test]
    fn an_unlinked_entry_crosses_with_its_reason() {
        let entry = open_entry(None, "alpha", linked_price("alpha", "ghost"));
        let json = json_entry(&entry);
        assert_eq!(json["value"], Value::Null);
        assert_eq!(json["unlinked"], "Ref(\"ghost\") names no known todo");
        assert_eq!(json["spec"], "Ref(todo='ghost')");
        assert_eq!(json["loop"], Value::Null);
    }

    /// A row on a loop crosses as `"absent"`, with no reason to refuse, and
    /// with the path of the loop from the row.
    #[test]
    fn a_row_on_a_loop_crosses_with_its_path() {
        let entry = open_entry(None, "alpha", linked_price("alpha", "alpha"));
        let json = json_entry(&entry);
        assert_eq!(json["value"], "absent");
        assert_eq!(json["unlinked"], Value::Null);
        assert_eq!(
            json["loop"],
            json!({
                "from": "alpha",
                "steps": [{"to": "alpha", "read": "same-instant"}],
                "text": "on a loop: alpha → alpha; to end the loop, revise alpha to remove its reference",
            })
        );
    }

    /// The `"loop"` of three loops: two todos, a loop through a moved step,
    /// and a loop across two prodromes. `viewer/test/view.test.ts` reads
    /// these three objects as the wire gives them.
    #[test]
    fn three_loops_cross_with_their_steps_and_their_text() {
        let spec = |key: &str, term| (key.to_owned(), term);
        let refer = |to: &str| fpl::mk_ref(to.to_owned()).expect("valid");
        let legacy = |specs: Vec<_>| {
            Stores::new().with(
                Prodrome::Legacy,
                Member {
                    specs: specs.into_iter().collect(),
                    env: Env::new(),
                },
            )
        };

        let two = legacy(vec![spec("a", refer("b")), spec("b", refer("a"))]);
        assert_eq!(
            loop_of(None, "a", &two),
            json!({
                "from": "a",
                "steps": [{"to": "b", "read": "same-instant"}, {"to": "a", "read": "same-instant"}],
                "text": "on a loop: a → b → a; to end the loop, revise a or b to remove its reference",
            })
        );

        let shifted = fpl::mk_shift(fpl::Delta::days(-1), refer("b")).expect("valid");
        let moved = legacy(vec![spec("a", shifted), spec("b", refer("a"))]);
        assert_eq!(
            loop_of(None, "b", &moved),
            json!({
                "from": "b",
                "steps": [{"to": "a", "read": "same-instant"}, {"to": "b", "read": "moved"}],
                "text": "on a loop: b → a → b (read at another time); \
                         to end the loop, revise b or a to remove its reference",
            })
        );

        let (home, other) = (name('1'), name('2'));
        let member = |key: &str, store: &str, entity: &str| Member {
            specs: [(
                key.to_owned(),
                fpl::mk_ref_in(store.to_owned(), entity.to_owned()).expect("valid"),
            )]
            .into(),
            env: Env::new(),
        };
        let across = Stores::new()
            .with(Prodrome::Genesis(home.clone()), member("p", "there", "c"))
            .with(Prodrome::Genesis(other.clone()), member("c", "here", "p"))
            .named("here", home.clone())
            .named("there", other);
        let c = format!("{}/c", "2".repeat(64));
        assert_eq!(
            loop_of(Some(home), "p", &across),
            json!({
                "from": "p",
                "steps": [{"to": c, "read": "same-instant"}, {"to": "p", "read": "same-instant"}],
                "text": format!("on a loop: p → {c} → p; to end the loop, revise p or {c} to remove its reference"),
            })
        );
    }

    /// The `"loop"` of the row of `key` in the prodrome `genesis`, read in
    /// `stores` at day 9.
    fn loop_of(genesis: Option<Hash>, key: &str, stores: &Stores) -> Value {
        let node = Node::new(fold::prodrome_of(genesis.as_ref()), key);
        let (spec, _) = stores.function(&node).expect("a todo of the set");
        let price = Price::read(
            spec.clone(),
            fpl::link(&node, stores),
            &node,
            stores,
            instant_of(at(9)),
            &Env::new(),
        );
        json_entry(&open_entry(genesis, key, price))["loop"].clone()
    }

    /// An open, confirmed row of `key` in the prodrome `genesis`, with `price`.
    fn open_entry(genesis: Option<Hash>, key: &str, price: Price) -> Row {
        Entry {
            genesis,
            key: TodoId::new(key).expect("valid"),
            reading: Reading {
                outcome: [None].into(),
                content: vec![],
            },
            claim: None,
            confidence: Confidence::Confirmed,
            price,
            conflicts: BTreeMap::new(),
            stream: vec![],
            begun: at(1),
        }
    }

    /// The price of a term with no reference, at day 9.
    fn closed_price(closed: fpl::Closed) -> Price {
        let spec = closed.term().clone();
        let node = Node::new(Prodrome::Legacy, "alpha");
        Price::read(
            spec,
            Linked::from(closed),
            &node,
            &Stores::new(),
            instant_of(at(9)),
            &Env::new(),
        )
    }

    /// The price of `key`, whose function is `Ref(target)`, in a legacy
    /// store that holds only `key`, at day 9.
    fn linked_price(key: &str, target: &str) -> Price {
        let spec = fpl::mk_ref(target.to_owned()).expect("valid");
        let member = Member {
            specs: [(key.to_owned(), spec.clone())].into(),
            env: Env::new(),
        };
        let stores = Stores::new().with(Prodrome::Legacy, member);
        let node = Node::new(Prodrome::Legacy, key);
        let linked = fpl::link(&node, &stores);
        Price::read(spec, linked, &node, &stores, instant_of(at(9)), &Env::new())
    }
}
