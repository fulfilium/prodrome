//! One row (§6.7) as JSON.

use prodrome_fpl::fpl;
use prodrome_reading::fold;
use prodrome_reading::names::{Head, Names, Reads};
use prodrome_reading::schema::Row;
use prodrome_reading::view::{Entry, Loop, Standing};
use prodrome_reading::words::{self, Words};
use prodrome_todo::event::{Hash, TodoEvent};
use prodrome_todo::payload::Payload;
use serde_json::{json, Map, Value};

/// Object names as a JSON array of strings.
fn hashes<'a>(names: impl IntoIterator<Item = &'a Hash>) -> Value {
    Value::Array(
        names
            .into_iter()
            .map(|name| Value::String(name.to_hex()))
            .collect(),
    )
}

/// One §6.7 entry as a JSON object with seventeen keys. The browser and the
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
///
/// The four keys of a row's calls are [`json_calls`]'s, read with `words`,
/// the words of the row's own prodrome, at the instant `at` of the reading.
pub fn json_entry<P: Payload>(
    entry: &Entry<TodoEvent<P>>,
    words: &Words<'_>,
    at: fpl::Instant,
) -> Value {
    let mut row = json!({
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
        "loop": entry.looped().map_or(Value::Null, json_path),
        "unconfirmed": entry.confidence.is_provisional(),
        "conflicts": Value::Object(
            entry
                .conflicts
                .iter()
                .map(|(kind, writes)| {
                    (
                        kind.to_string(),
                        hashes(writes),
                    )
                })
                .collect(),
        ),
        "content": match entry.content() {
            [] => Value::Null,
            [one] => json!(one.to_hex()),
            many => hashes(many),
        },
        "spec": fpl::print_term(entry.spec()),
        "stream": hashes(&entry.stream),
        "begun": fpl::iso(fpl::instant_of(entry.begun)),
    });
    if let Value::Object(keys) = &mut row {
        keys.extend(
            json_calls(entry, words, at)
                .into_iter()
                .map(|(key, value)| (key.to_owned(), value)),
        );
    }
    row
}

/// The four keys of a row that name the calls of its function, read with
/// `words`, the words of the row's own prodrome, at the instant `at` of the
/// reading:
///
/// - `shown`: the function as `prodrome show` prints it, each call by its
///   name ([`words::Shown`]). For a function with no call, it is `spec`.
/// - `calls`: each body that the function calls, in the order of
///   [`words::calls`], as `{definition, head, names, text}`: the hash of the
///   body; the word that `show` prints for it, tagged (`{"kind": "name",
///   "word": …}`, `{"kind": "conflict", "word": …}`, printed with `?`, or
///   `{"kind": "none"}`, printed as `#` and 8 characters of the hash); the
///   names whose register reads the body and no other, sorted; and the line
///   that `show` prints for it ([`words::Called`]).
/// - `unexpanded`: where the row does not link at the instant because a call
///   did not expand, the finding of each such call, with the name beside
///   the hash ([`words::Finding`]); `null` otherwise.
/// - `waits`: the references in force of the function at the instant, as
///   `{store, entity}`, `store` `null` for the row's own prodrome
///   ([`Words::waits`]): what the command line's `show` names on its line
///   `waits on`. A reference inside a call is the one of its expansion.
pub fn json_calls<E: Row>(
    entry: &Entry<E>,
    words: &Words<'_>,
    at: fpl::Instant,
) -> [(&'static str, Value); 4] {
    let spec = entry.spec();
    let calls: Vec<Value> = words::calls(spec)
        .into_iter()
        .map(|hash| {
            let naming = words.named.naming(hash);
            let head = match words.named.head(hash) {
                Head::Name(word) => json!({"kind": "name", "word": word.as_str()}),
                Head::InConflict(word) => json!({"kind": "conflict", "word": word.as_str()}),
                Head::Unnamed => json!({"kind": "none"}),
            };
            json!({
                "definition": hash.to_hex(),
                "head": head,
                "names": naming.names.iter().map(|name| name.as_str()).collect::<Vec<_>>(),
                "text": words.called(hash).to_string(),
            })
        })
        .collect();
    let unexpanded = match entry.price.standing() {
        Standing::Unknown(unknown) if !unknown.calls.is_empty() => Value::Array(
            unknown
                .calls
                .iter()
                .map(|finding| Value::String(words.finding(finding).to_string()))
                .collect(),
        ),
        Standing::Unknown(_) | Standing::Value(_) | Standing::OnLoop(_) => Value::Null,
    };
    let waits: Vec<Value> = words
        .waits(spec, at)
        .into_iter()
        .map(|(store, entity)| json!({"store": store, "entity": entity}))
        .collect();
    [
        ("shown", Value::String(words.shown(spec).to_string())),
        ("calls", Value::Array(calls)),
        ("unexpanded", unexpanded),
        ("waits", Value::Array(waits)),
    ]
}

/// The names of the bodies of `names` as JSON, one member for each prodrome
/// that holds a `Defined`, in the order of the prodromes: `{genesis, names}`,
/// `genesis` `null` for a legacy chain, and `names` each word of the
/// prodrome with the hash of each body that its register reads under the
/// policy of the reading, sorted. A word in conflict has two hashes or more.
/// A word that the policy binds no `Defined` of has none: only a writer whom
/// the policy does not trust gives it a body.
pub fn json_definitions(names: &Names) -> Value {
    Value::Array(
        names
            .iter()
            .map(|(prodrome, named)| {
                let words: Map<String, Value> = named
                    .iter()
                    .map(|(word, reads)| {
                        let held: Vec<String> = match reads {
                            Reads::One(hash) => vec![hash.to_hex()],
                            Reads::Conflict(hashes) => {
                                hashes.iter().map(|hash| hash.to_hex()).collect()
                            }
                            Reads::Claimed(_) => Vec::new(),
                        };
                        (word.to_string(), json!(held))
                    })
                    .collect();
                let genesis = match prodrome {
                    fpl::Prodrome::Genesis(genesis) => json!(genesis.to_hex()),
                    fpl::Prodrome::Legacy => Value::Null,
                };
                json!({"genesis": genesis, "names": words})
            })
            .collect(),
    )
}

/// The path of a loop as JSON: `{"from": node, "steps": [{"to": node,
/// "read": "same-instant" | "moved"}], "text": text}`. A node of `home` is
/// its key, and a node of another prodrome is `genesis/key`. The last step
/// returns to `from`. `text` is the path and the revise that ends the loop,
/// in the words that the command line's `show` prints after `absent: `
/// ([`Loop`]'s `Display`).
pub fn json_path(looped: Loop<'_>) -> Value {
    let (path, home) = (looped.path, &fold::prodrome_of(looped.home.as_ref()));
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
        "text": looped.to_string(),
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

    /// The JSON of a row of a reading that holds no `Defined`, at day 9.
    fn plain(entry: &Row) -> Value {
        let stores = Stores::new();
        let words = Words::of(
            &stores,
            Prodrome::Legacy,
            prodrome_reading::names::Named::none(),
        );
        json_entry(entry, &words, instant_of(at(9)))
    }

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
    /// never as `to_json`'s shape, `begun` as an ISO instant, which the
    /// page compares with the answer's `at` (law 87), and, for a function
    /// with no call and no reference, `shown` as `spec`, no `calls`, no
    /// `unexpanded` and no `waits`.
    #[test]
    fn an_entry_crosses_as_the_seventeen_keys_the_page_reads() {
        let entry: Row = Entry {
            genesis: None,
            key: TodoId::new("alpha").expect("valid"),
            reading: Reading {
                outcome: [Some(Outcome::Completed(instant_of(at(3))))].into(),
                content: vec![name('a')],
                costs: std::collections::BTreeMap::new(),
                seen: vec![],
                checklists: vec![0],
            },
            claim: None,
            confidence: Confidence::Provisional(Provisional::Content),
            price: closed_price(fpl::Closed::of(&mk_flat(0.25).expect("valid")).expect("closed")),
            conflicts: [(Kind::State, vec![name('b'), name('c')])]
                .into_iter()
                .collect(),
            stream: vec![name('a'), name('b')],
            begun: at(1),
        };
        assert_eq!(
            plain(&entry),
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
                "shown": "Flat(value=0.25)",
                "calls": [],
                "unexpanded": Value::Null,
                "waits": [],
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
                costs: std::collections::BTreeMap::new(),
                seen: vec![],
                checklists: vec![0],
            },
            claim: Some(Reading {
                outcome: [Some(Outcome::Cancelled(instant_of(at(5))))].into(),
                content: vec![],
                costs: std::collections::BTreeMap::new(),
                seen: vec![],
                checklists: vec![0],
            }),
            confidence: Confidence::Provisional(Provisional::Claimed),
            price: closed_price(fpl::Closed::of(&fpl::mk_absent()).expect("closed")),
            conflicts: BTreeMap::new(),
            stream: vec![],
            begun: at(1),
        };
        assert_eq!(
            plain(&entry),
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
                "shown": "Absent()",
                "calls": [],
                "unexpanded": Value::Null,
                "waits": [],
            })
        );
    }

    /// A function that does not link crosses with no value and the reason.
    #[test]
    fn an_unlinked_entry_crosses_with_its_reason() {
        let entry = open_entry(None, "alpha", linked_price("alpha", "ghost"));
        let json = plain(&entry);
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
        let json = plain(&entry);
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
    /// and a loop across two prodromes.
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
            .with(Prodrome::Genesis(home), member("p", "there", "c"))
            .with(Prodrome::Genesis(other), member("c", "here", "p"))
            .named("here", home)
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
        plain(&open_entry(genesis, key, price))["loop"].clone()
    }

    /// An open, confirmed row of `key` in the prodrome `genesis`, with `price`.
    fn open_entry(genesis: Option<Hash>, key: &str, price: Price) -> Row {
        Entry {
            genesis,
            key: TodoId::new(key).expect("valid"),
            reading: Reading {
                outcome: [None].into(),
                content: vec![],
                costs: std::collections::BTreeMap::new(),
                seen: vec![],
                checklists: vec![0],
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
        let spec = closed.term();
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
