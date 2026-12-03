//! The one list of several stores, as a page shows it (SPEC §6.8): the
//! static method `join` of a class of todos.
//!
//! A page fetches the objects of each address of its link, and calls `join`
//! once with all of them. This module reads each address's objects as
//! `new Todos(objects)` reads them, so an object whose bytes do not hash to
//! its name is left out with everything that rests on it (law 40). It groups
//! the addresses with [`prodrome::join::group`], lists the rows with
//! [`prodrome::join::list`], and answers what the page shows: each row with
//! its key, its store and its waits, the words of each notice, and what the
//! page reads of each prodrome. The page sorts no row, checks no object and
//! resolves no wait.

use std::collections::BTreeSet;

use prodrome::composed::Composed;
use prodrome::event::Hash;
use prodrome::fold::prodrome_of;
use prodrome::fpl::{instant_of, iso, Prodrome};
use prodrome::join::{self, Address, Grouped, Line, Listing, Part, Pin, Placed, Wait};
use prodrome::payload::Payload;
use prodrome::sides::Sided;
use prodrome::store::Sender;
use prodrome::words::Words;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::wire::{parse_moment, parse_policy, strings, ObjectIn, Refusal};
use crate::{members, unread, Read, Replica};

/// One address as the page sends it: its label, the genesis it is pinned
/// to (`null` for none), and the objects that the page fetched from it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddressIn {
    label: String,
    pin: Option<String>,
    objects: Vec<ObjectIn>,
}

/// A label: the name of an address in the page, 1 to 32 characters of
/// `a-z`, `0-9`, `_` and `-`, as the page's address grammar has it. A row's
/// key and a link to it are made of labels.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Label(String);

impl Label {
    fn new(text: String) -> Result<Label, Refusal> {
        let fits = (1..=32).contains(&text.len())
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
        if fits {
            Ok(Label(text))
        } else {
            Err(format!(
                "addresses: the label {text:?} is not 1 to 32 characters of a-z, 0-9, _ and -"
            ))
        }
    }
}

/// What the page says about some addresses: a heading label, the labels of
/// the addresses it concerns, and one line for each finding.
struct Notice {
    label: String,
    addresses: Vec<String>,
    lines: Vec<String>,
}

impl Notice {
    fn json(&self) -> Value {
        json!({ "label": self.label, "addresses": self.addresses, "lines": self.lines })
    }
}

/// The first 12 characters of a name, as a notice shows it.
fn short(name: &Hash) -> &str {
    &name.as_str()[..12]
}

/// The objects of one address, read as a stranger's: what the read kept,
/// and a line for each object that it left out.
fn read_address<P: Payload>(
    schema: &<Composed<P> as prodrome::schema::Schema>::Vocabulary,
    objects: Vec<ObjectIn>,
) -> Result<(prodrome::dag::Dag<Composed<P>>, Vec<String>), Refusal> {
    let replica = Replica::<Composed<P>>::sent(schema.clone(), objects, Sender::Stranger);
    let read = replica.read()?;
    let lines = read
        .excluded
        .iter()
        .map(|out| {
            let why = out
                .why
                .as_ref()
                .map_or_else(|| "not held".to_owned(), |why| unread(&out.name, why));
            let resting = match out.resting.len() {
                0 => String::new(),
                1 => ", and 1 object that rests on it is left out with it".to_owned(),
                n => format!(", and {n} objects that rest on it are left out with it"),
            };
            format!("object {} is left out: {why}{resting}", short(&out.name))
        })
        .collect();
    Ok((read.dag.clone(), lines))
}

/// The label of each part: the label of its store's first address where the
/// store holds one prodrome, and otherwise that label, `-`, and the first 8
/// characters of the part's genesis. Where two parts would have one label,
/// or a part would have the label of an address, each such part takes the
/// whole genesis instead, which no label of 32 characters can be.
fn part_labels<E>(grouped: &Grouped<E>, labels: &[Label]) -> Vec<String> {
    let store_label = |part: &Part| labels[grouped.stores[part.store].first].0.clone();
    let several = |part: &Part| {
        grouped
            .parts
            .iter()
            .filter(|other| other.store == part.store)
            .count()
            > 1
    };
    let short: Vec<String> = grouped
        .parts
        .iter()
        .map(|part| {
            if several(part) {
                format!("{}-{}", store_label(part), &part.genesis.as_str()[..8])
            } else {
                store_label(part)
            }
        })
        .collect();
    grouped
        .parts
        .iter()
        .zip(&short)
        .map(|(part, label)| {
            let taken = short.iter().filter(|other| *other == label).count() > 1
                || (several(part) && labels.iter().any(|address| &address.0 == label));
            if taken {
                format!("{}-{}", store_label(part), part.genesis.as_str())
            } else {
                label.clone()
            }
        })
        .collect()
}

/// §6.8: the one list of the stores at `addresses`, `[{label, pin,
/// objects}]`, at `at` under `untrusted`, as [`crate::entries`] reads one
/// store. The answer is `{at, entries, parts, addresses, notices, prices,
/// definitions}`:
///
/// - `entries`: the rows in the list order of SPEC §6.7, each the row of
///   [`prodrome_wire::json_entry`], which the command line's `list --json`
///   prints, with `key`, `store` (its part's label), `waits` and
///   `waitedBy`. A row's key is its todo where the list shows one part, and
///   `<part label>/<todo>` where it shows several. A wait is `{kind:
///   "loaded", key}`, `{kind: "unheld", label}` for a todo that a listed
///   store does not hold, or `{kind: "elsewhere", label}` for a store that
///   the list does not hold. A wait on a missing key of the row's own
///   store is not a wait: `waits` omits it, because the row's `unlinked`
///   field already reports the missing todo, as it does for a single
///   store. `waitedBy` is `[{kind: "loaded", key}]`.
/// - `parts`: each prodrome that the list shows, `{label, genesis,
///   addresses, objects}`: `genesis` as `prices` names the prodrome,
///   `null` for a legacy chain, and `addresses` the labels of its store's
///   addresses.
/// - `addresses`: for each address, `{label, kept}`: the objects that its
///   read kept, or `null` where its objects are not a set of objects.
/// - `notices`: `[{label, addresses, lines}]`, what the page says about an
///   address or a store: what a read left out, a pin that the address does
///   not hold, addresses joined into one store, a store of several
///   prodromes, and a legacy chain beside another one.
/// - `prices` and `definitions`: the members of [`crate::prices`] and the
///   names of [`crate::entries`], over every listed prodrome, which the
///   page's reading of each item links against.
///
/// # Errors
///
/// `addresses` is not that shape, a label breaks its rule or two addresses
/// share one, a pin is not a name; then what [`crate::entries`] refuses
/// over the union of the listed prodromes.
pub fn join<P: Payload>(
    addresses: &str,
    at: Option<String>,
    untrusted: &str,
) -> Result<String, Refusal> {
    let schema = prodrome::composed::vocabulary::<P>()
        .map_err(|collision| format!("schema: {collision}"))?;
    let given: Vec<AddressIn> = serde_json::from_str(addresses)
        .map_err(|e| format!("addresses: expected [{{label, pin, objects}}] ({e})"))?;
    let mut labels: Vec<Label> = Vec::new();
    let mut notices = Vec::new();
    let mut kept: Vec<Value> = Vec::new();
    // The addresses that read, each with its index in `labels`.
    let mut read: Vec<(usize, Address<Composed<P>>)> = Vec::new();
    for AddressIn {
        label,
        pin,
        objects,
    } in given
    {
        let label = Label::new(label)?;
        if labels.contains(&label) {
            return Err(format!(
                "addresses: two addresses have the label {:?}",
                label.0
            ));
        }
        let pin = match pin {
            None => Pin::Any,
            Some(text) => {
                Pin::Genesis(Hash::new(text).map_err(|e| format!("addresses: pin: {e}"))?)
            }
        };
        let mut notice = Notice {
            label: label.0.clone(),
            addresses: vec![label.0.clone()],
            lines: Vec::new(),
        };
        match read_address::<P>(&schema, objects) {
            Ok((dag, lines)) => {
                notice.lines = lines;
                kept.push(json!({
                    "label": label.0,
                    "kept": strings(dag.objects().keys().map(|name| name.as_str().to_owned())),
                }));
                read.push((labels.len(), Address { dag, pin }));
            }
            Err(why) => {
                notice
                    .lines
                    .push(format!("the core could not read this store: {why}"));
                kept.push(json!({ "label": label.0, "kept": null }));
            }
        }
        notices.push(notice);
        labels.push(label);
    }
    let (index, addresses): (Vec<usize>, Vec<Address<Composed<P>>>) = read.into_iter().unzip();
    let held: Vec<BTreeSet<Hash>> = addresses
        .iter()
        .map(|address| address.dag.objects().keys().cloned().collect())
        .collect();
    let grouped = join::group(addresses);
    // The labels in the order of the addresses that `grouped` read.
    let named: Vec<Label> = index.iter().map(|at| labels[*at].clone()).collect();
    for (at, place) in grouped.placed.iter().enumerate() {
        if let Placed::Unpinned { wanted, held } = place {
            let found = if held.is_empty() {
                "none".to_owned()
            } else {
                held.iter().map(short).collect::<Vec<_>>().join(", ")
            };
            notices[index[at]].lines.push(format!(
                "the link expects the genesis {}, and this store holds {found}",
                short(wanted)
            ));
        }
    }
    let part_labels = part_labels(&grouped, &named);
    let store_labels = |store: usize| -> Vec<String> {
        grouped.stores[store]
            .addresses()
            .map(|at| named[at].0.clone())
            .collect()
    };
    for (store, one) in grouped.stores.iter().enumerate() {
        let shown = store_labels(store);
        let mut lines = Vec::new();
        if !one.others.is_empty() {
            lines.push(format!(
                "these {} addresses hold the same prodrome, and the page shows them as one store: {}",
                shown.len(),
                shown.join(", ")
            ));
            for at in one.addresses() {
                let only: Vec<&str> = held[at]
                    .iter()
                    .filter(|name| {
                        one.addresses()
                            .all(|other| other == at || !held[other].contains(*name))
                    })
                    .map(short)
                    .collect();
                if !only.is_empty() {
                    lines.push(format!(
                        "{} of its objects come only from {}: {}",
                        only.len(),
                        named[at].0,
                        only.join(", ")
                    ));
                }
            }
        }
        let parts: Vec<&String> = grouped
            .parts
            .iter()
            .zip(&part_labels)
            .filter(|(part, _)| part.store == store)
            .map(|(_, label)| label)
            .collect();
        if parts.len() > 1 {
            lines.push(format!(
                "this store holds {} prodromes, shown as {}",
                parts.len(),
                parts
                    .iter()
                    .map(|label| label.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        for (part, label) in grouped.parts.iter().zip(&part_labels) {
            if part.store == store && part.listing == Listing::BesideLegacy {
                lines.push(format!(
                    "{label} is a legacy chain with no genesis, and so is another store of the link; one list cannot tell the items of two legacy chains apart, so the page shows neither: open each store alone"
                ));
            }
        }
        if !lines.is_empty() {
            notices.push(Notice {
                label: named[one.first].0.clone(),
                addresses: shown,
                lines,
            });
        }
    }
    let union = grouped.union.nodes().map_err(|e| e.to_string())?;
    let policy = parse_policy(untrusted, &grouped.union)?;
    let reading = Read {
        dag: &grouped.union,
        nodes: &union,
        excluded: &[],
    };
    let moment = reading.moment(parse_moment("at", at)?)?;
    let now = instant_of(moment);
    let names = Composed::<P>::names(&union, &policy);
    let (side, bodies) = Composed::<P>::sides(union.clone());
    let listed = join::list(&grouped, moment, &policy).map_err(|e| e.to_string())?;
    let several = grouped
        .parts
        .iter()
        .filter(|part| part.listing == Listing::Listed)
        .count()
        > 1;
    let key_of = |part: usize, key: &str| {
        if several {
            format!("{}/{key}", part_labels[part])
        } else {
            key.to_owned()
        }
    };
    let keys: Vec<String> = listed
        .lines
        .iter()
        .map(|line| key_of(line.part, line.entry.key.as_str()))
        .collect();
    let entries: Vec<Value> = listed
        .lines
        .iter()
        .zip(&keys)
        .map(|(line, key): (&Line<_>, &String)| {
            let home = prodrome_of(line.entry.genesis.as_ref());
            let words = Words::of(&listed.set, home.clone(), names.of(&home));
            let mut row = prodrome_wire::json_entry(&line.entry, &words, now);
            let waits: Vec<Value> = line
                .waits
                .iter()
                .filter_map(|wait| match wait {
                    Wait::Loaded { row } => Some(json!({"kind": "loaded", "key": keys[*row]})),
                    Wait::Unheld { part, .. } if *part == line.part => None,
                    Wait::Unheld { part, key } => {
                        Some(json!({"kind": "unheld", "label": key_of(*part, key)}))
                    }
                    Wait::Elsewhere { store, entity } => Some(json!({
                        "kind": "elsewhere",
                        "label": format!("{}/{entity}", shown_qualifier(store)),
                    })),
                })
                .collect();
            let by: Vec<Value> = line
                .by
                .iter()
                .map(|row| json!({"kind": "loaded", "key": keys[*row]}))
                .collect();
            if let Value::Object(fields) = &mut row {
                fields.insert("key".to_owned(), json!(key));
                fields.insert("store".to_owned(), json!(part_labels[line.part]));
                fields.insert("waits".to_owned(), Value::Array(waits));
                fields.insert("waitedBy".to_owned(), Value::Array(by));
            }
            row
        })
        .collect();
    let parts: Vec<Value> = grouped
        .parts
        .iter()
        .zip(&part_labels)
        .filter(|(part, _)| part.listing == Listing::Listed)
        .map(|(part, label)| {
            json!({
                "label": label,
                "genesis": match &part.prodrome {
                    Prodrome::Genesis(genesis) => json!(genesis.as_str()),
                    Prodrome::Legacy => Value::Null,
                },
                "addresses": store_labels(part.store),
                "objects": strings(part.objects.iter().map(|name| name.as_str().to_owned())),
            })
        })
        .collect();
    let notices: Vec<Value> = notices
        .iter()
        .filter(|notice| !notice.lines.is_empty())
        .map(Notice::json)
        .collect();
    reading.answer(vec![
        ("at", Value::String(iso(now))),
        ("entries", Value::Array(entries)),
        ("parts", Value::Array(parts)),
        ("addresses", Value::Array(kept)),
        ("notices", Value::Array(notices)),
        (
            "prices",
            Value::Array(members(&side, &bodies, now, &policy)?),
        ),
        ("definitions", prodrome_wire::json_definitions(&names)),
    ])
}

/// The qualifier of a `RefIn` to a store that the list does not hold, as a
/// wait names it: a genesis by its first 12 characters, and a declared name
/// as it is.
fn shown_qualifier(store: &str) -> String {
    Hash::new(store).map_or_else(
        |_| store.to_owned(),
        |genesis| format!("{}…", short(&genesis)),
    )
}

#[cfg(test)]
mod tests {
    use prodrome::change::mk_change;
    use prodrome::composed::Composed;
    use prodrome::event::{canonical_envelope, mk_created, mk_spec_revised, seal_hash, Envelope};
    use prodrome::fpl::{mk_flat, mk_ref_in};
    use prodrome::genesis::mk_genesis;
    use prodrome::literal::Datetime;
    use prodrome::reference::Todo;
    use prodrome::schema::both::Both;
    use prodrome::schema::side::Side;
    use prodrome::term::Term;
    use serde_json::{json, Value};

    type Object = Envelope<Composed<Todo>>;

    fn at(minute: u32) -> Datetime {
        Datetime::new(2026, 11, 1, 9, minute, 0, 0).expect("an instant")
    }

    /// A store of the reference payload: its genesis, and for each todo a
    /// `Created` and a `SpecRevised` to its term, each resting on the genesis.
    fn store(label: &str, todos: &[(&str, Term)]) -> (String, Vec<Value>) {
        let genesis: Object =
            Envelope::Genesis(mk_genesis(label, &"0".repeat(32)).expect("a genesis"));
        let root = seal_hash(&genesis);
        let mut objects = vec![genesis];
        for (n, (todo, spec)) in todos.iter().enumerate() {
            let minute = u32::try_from(n).expect("few todos");
            let created = mk_created(todo, at(minute), "ada", "a todo", "").expect("an event");
            let revised =
                mk_spec_revised(todo, at(minute + 30), "ada", spec.clone(), "").expect("an event");
            for event in [created, revised] {
                let change =
                    mk_change(root.clone(), vec![], Both::of(Side::Left(event))).expect("a change");
                objects.push(Envelope::Change(change));
            }
        }
        let sent = objects
            .iter()
            .map(|object| json!({"hash": seal_hash(object).as_str(), "text": canonical_envelope(object)}))
            .collect();
        (root.as_str().to_owned(), sent)
    }

    fn flat(value: f64) -> Term {
        mk_flat(value).expect("a term")
    }

    fn answer(addresses: &Value) -> Value {
        let text = super::join::<Todo>(
            &addresses.to_string(),
            Some("2026-11-02T00:00:00".to_owned()),
            "[]",
        )
        .unwrap_or_else(|why| panic!("join answers: {why}"));
        serde_json::from_str(&text).expect("JSON")
    }

    fn address(label: &str, pin: Option<&str>, objects: &[Value]) -> Value {
        json!({"label": label, "pin": pin, "objects": objects})
    }

    /// The keys of the rows, in the list's order.
    fn keys(answer: &Value) -> Vec<String> {
        answer["entries"]
            .as_array()
            .expect("rows")
            .iter()
            .map(|row| row["key"].as_str().expect("a key").to_owned())
            .collect()
    }

    fn row<'a>(answer: &'a Value, key: &str) -> &'a Value {
        answer["entries"]
            .as_array()
            .expect("rows")
            .iter()
            .find(|row| row["key"] == key)
            .unwrap_or_else(|| panic!("a row {key}"))
    }

    /// Every line of every notice, as one text.
    fn said(answer: &Value) -> String {
        answer["notices"].to_string()
    }

    /// The rows of two stores, keyed by their labels, in the core's order;
    /// a wait across them linked both ways where both are loaded; and a wait
    /// on a store that is not loaded, or on a todo that a loaded store does
    /// not hold, named as such. The page receives every rule as data.
    #[test]
    fn a_join_answers_keys_waits_and_notices() {
        let (alpha, of_alpha) = store("alpha", &[("a1", flat(0.4)), ("a2", flat(0.8))]);
        let refer = |entity: &str| mk_ref_in(alpha.clone(), entity.to_owned()).expect("a term");
        let (_, of_beta) = store(
            "beta",
            &[("b1", refer("a1")), ("b2", refer("zz")), ("b3", flat(0.6))],
        );

        let both = answer(&json!([
            address("alpha", None, &of_alpha),
            address("beta", None, &of_beta)
        ]));
        let mut listed = keys(&both);
        listed[..2].sort();
        assert_eq!(
            listed,
            ["alpha/a1", "beta/b1", "beta/b3", "alpha/a2", "beta/b2"]
        );
        assert_eq!(row(&both, "beta/b1")["value"], json!(0.4));
        assert_eq!(row(&both, "beta/b1")["store"], json!("beta"));
        assert_eq!(
            row(&both, "beta/b1")["waits"],
            json!([{"kind": "loaded", "key": "alpha/a1"}])
        );
        assert_eq!(
            row(&both, "alpha/a1")["waitedBy"],
            json!([{"kind": "loaded", "key": "beta/b1"}])
        );
        assert_eq!(
            row(&both, "beta/b2")["waits"],
            json!([{"kind": "unheld", "label": "alpha/zz"}])
        );
        assert_eq!(row(&both, "beta/b2")["value"], json!("absent"));
        assert_eq!(both["notices"], json!([]));
        assert_eq!(both["parts"].as_array().map(Vec::len), Some(2));

        let alone = answer(&json!([address("beta", None, &of_beta)]));
        assert_eq!(keys(&alone), ["b3", "b1", "b2"]);
        let waits = row(&alone, "b1")["waits"].clone();
        assert_eq!(
            waits,
            json!([{"kind": "elsewhere", "label": format!("{}…/a1", &alpha[..12])}])
        );
        assert_eq!(row(&alone, "b1")["value"], json!("absent"));

        // One byte of a2's spec changed: the object is left out, with what
        // rests on it, and the page says why.
        let mut changed = of_alpha.clone();
        let text = changed[4]["text"]
            .as_str()
            .expect("a print")
            .replace("0.8", "0.7");
        changed[4]["text"] = json!(text);
        let tampered = answer(&json!([address("alpha", None, &changed)]));
        assert_eq!(keys(&tampered), ["a1", "a2"]);
        assert!(
            said(&tampered).contains("does not hash to its own name"),
            "{}",
            said(&tampered)
        );

        // A pin that the address does not hold: no row of it, and a notice.
        let wrong = "e".repeat(64);
        let pinned = answer(&json!([
            address("alpha", Some(&wrong), &of_alpha),
            address("beta", None, &of_beta)
        ]));
        assert_eq!(keys(&pinned), ["b3", "b1", "b2"]);
        assert!(
            said(&pinned).contains("the link expects the genesis eeeeeeeeeeee"),
            "{}",
            said(&pinned)
        );
        let own = answer(&json!([address("alpha", Some(&alpha), &of_alpha)]));
        assert_eq!(keys(&own), ["a1", "a2"]);

        // Two copies of one store: one store, said so.
        let copies = answer(&json!([
            address("one", None, &of_alpha[..3]),
            address("two", None, &of_alpha)
        ]));
        assert_eq!(keys(&copies), ["a1", "a2"]);
        assert!(
            said(&copies).contains("these 2 addresses hold the same prodrome"),
            "{}",
            said(&copies)
        );
        assert!(
            said(&copies).contains("come only from two"),
            "{}",
            said(&copies)
        );

        // A label is parsed at the edge.
        for refused in [
            json!([
                address("alpha", None, &of_alpha),
                address("alpha", None, &of_beta)
            ]),
            json!([address("Alpha", None, &of_alpha)]),
            json!([address("alpha", Some("not a name"), &of_alpha)]),
        ] {
            assert!(
                super::join::<Todo>(&refused.to_string(), None, "[]").is_err(),
                "{refused}"
            );
        }
    }
}
