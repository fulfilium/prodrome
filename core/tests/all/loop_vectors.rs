//! The seven cases of `docs/design-loops-heal.md`, section 4, over
//! `conformance/loops.py`: each case's stores built from their events, read
//! at each instant of the case under its policy, and each row linked in the
//! set of the stores that the reading holds (law 18 (c)). Written by hand
//! from the tables of section 4, and frozen like every other vector.

use crate::common;

use std::collections::BTreeMap;

use common::vectors::{
    call, each, field, integer, maybe_text, moment, strings, text, text_at, vectors,
};
use prodrome::dag::Dag;
use prodrome::event::{mk_sealed, parse_event, seal_hash, Actor, Hash};
use prodrome::fold::{env, flatten, link_specs};
use prodrome::fpl::{self, instant_of, loop_path, Member, Node, Prodrome, Read, Standing, Stores};
use prodrome::literal::{Datetime, Value};
use prodrome::policy::Untrusted;
use prodrome::registers::fold;

type Event = common::Event;

/// The events of a store, each sealed on the event at its parent.
fn events_of(store: &Value) -> Vec<(Event, Option<usize>)> {
    each(store, "events")
        .iter()
        .map(|event| {
            call(event, "LoopEvent");
            let print = text_at(event, "event");
            let parsed = parse_event(&Default::default(), print)
                .unwrap_or_else(|e| panic!("cannot parse {print}: {e}"));
            assert_eq!(prodrome::event::canonical(&parsed), print, "print ∘ parse");
            let parent = field(event, "parent");
            let parent = match parent {
                Value::None => None,
                index => Some(usize::try_from(integer(index)).expect("an index")),
            };
            (parsed, parent)
        })
        .collect()
}

/// The member that a reading of `events` at `t` under `policy` gives, as a
/// reading builds it: the functions of `flatten`, with `Absent` for a known
/// todo with none, and the environment.
fn member(events: &[(Event, Option<usize>)], t: Datetime, policy: &Untrusted) -> Member {
    let mut names: Vec<Hash> = Vec::new();
    let mut objects = Vec::new();
    for (event, parent) in events {
        let envelope = mk_sealed(parent.map(|i| names[i].clone()), event.clone());
        let name = seal_hash(&envelope);
        names.push(name.clone());
        objects.push((name, envelope));
    }
    let dag: Dag<Event> = objects.into_iter().collect();
    let folded = fold(&dag.nodes().expect("a DAG"));
    let prodrome = &folded.prodromes()[&None];
    let now = instant_of(t);
    Member {
        specs: link_specs(
            &flatten(prodrome, now, policy).expect("the functions build"),
            prodrome.keys(),
        ),
        env: env(prodrome, now, policy),
    }
}

/// A row's value as the vector writes it: a number, `'absent'`, or None
/// where it does not link.
fn value_of(standing: &Standing<Option<f64>>) -> Value {
    match standing {
        Standing::Term(Some(value)) => Value::float(*value).expect("a fulfillment is finite"),
        Standing::Term(None) | Standing::OnLoop => Value::Str("absent".to_owned()),
        Standing::Unknown(_) => Value::None,
    }
}

#[test]
fn the_seven_cases_read_as_section_4_gives() {
    let data = vectors("loops.py");
    let cases = each(&data, "cases");
    assert_eq!(cases.len(), 11, "the vector file lost cases");
    let mut rows = 0usize;
    for case in cases {
        let name = text_at(case, "name");
        let stores: BTreeMap<String, &Value> = each(case, "stores")
            .iter()
            .map(|store| (text_at(store, "label").to_owned(), store))
            .collect();
        for asked in each(case, "readings") {
            let t = moment(field(asked, "at"));
            let now = instant_of(t);
            let policy = Untrusted::of(
                strings(asked, "untrusted")
                    .iter()
                    .map(|actor| Actor::new(actor.as_str()).expect("an actor")),
            );
            let mut set = Stores::new();
            let mut prodromes = BTreeMap::new();
            for label in strings(asked, "readers") {
                let store = stores[&label];
                let prodrome = match maybe_text(field(store, "genesis")) {
                    Some(genesis) => {
                        let genesis = Hash::new(genesis).expect("a genesis");
                        if let Some(name) = maybe_text(field(store, "name")) {
                            set = set.named(name, genesis.clone());
                        }
                        Prodrome::Genesis(genesis)
                    }
                    None => Prodrome::Legacy,
                };
                set = set.with(prodrome.clone(), member(&events_of(store), t, &policy));
                prodromes.insert(label, prodrome);
            }
            for row in each(asked, "rows") {
                call(row, "LoopRow");
                let home = &prodromes[text_at(row, "store")];
                let node = Node::new(home.clone(), text_at(row, "todo"));
                let at = format!("{name}, {node} at {now}");
                let linked = fpl::link(&node, &set);
                let (_, env) = set
                    .function(&node)
                    .expect("the row's todo is a todo of its store");
                let standing = linked.fulfillment(now, env);
                common::agrees("value", &value_of(&standing), field(row, "value"))
                    .unwrap_or_else(|e| panic!("{at}: {e}"));
                let unknown: Vec<String> = match &standing {
                    Standing::Unknown(nodes) => {
                        nodes.iter().map(|node| node.shown_from(home)).collect()
                    }
                    Standing::Term(_) | Standing::OnLoop => Vec::new(),
                };
                assert_eq!(unknown, strings(row, "unlinked"), "{at}: unlinked");
                let path = field(row, "path");
                let mine = loop_path(&set, &node, now).map(|path| {
                    path.steps
                        .iter()
                        .map(|step| {
                            let read = match step.read {
                                Read::SameInstant => "same-instant",
                                Read::Moved => "moved",
                            };
                            (step.to.shown_from(home), read.to_owned())
                        })
                        .collect::<Vec<_>>()
                });
                let theirs = path.as_tuple().map(|steps| {
                    steps
                        .iter()
                        .map(|step| {
                            (
                                text_at(step, "to").to_owned(),
                                text(field(step, "read")).to_owned(),
                            )
                        })
                        .collect::<Vec<_>>()
                });
                assert_eq!(mine, theirs, "{at}: the loop path");
                assert_eq!(
                    standing == Standing::OnLoop,
                    mine.is_some(),
                    "{at}: a loop has a path"
                );
                common::standing::law_94(&set, &node, now).unwrap_or_else(|e| panic!("{at}: {e}"));
                rows += 1;
            }
        }
    }
    println!("loops.py: {} cases, {rows} rows", cases.len());
}
