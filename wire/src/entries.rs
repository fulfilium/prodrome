//! The answer that lists rows (§6.7), as JSON.

use std::collections::BTreeMap;

use prodrome::dag::Dag;
use prodrome::event::{Authored, Created, Envelope, TodoEvent, TodoId};
use prodrome::fpl::{self, instant_of};
use prodrome::literal::Datetime;
use prodrome::payload::Payload;
use prodrome::registers::Node;
use prodrome::view::{list_order, Entry};
use serde_json::{json, Map, Value};

use crate::entry::json_entry;
use crate::record::json_record;
use crate::value::{object, strings};

/// Which rows an answer holds. Every selection is a filter of the rows that
/// [`prodrome::view::entries`] returns, and the answer has the same shape for
/// each.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Select {
    /// Every row: the todos that the store has ever mentioned, the future's
    /// included. The browser reads this.
    Every,
    /// The rows that exist at the instant of the reading and have no
    /// outcome there: what `prodrome list` shows.
    Open,
    /// The row of one todo, or no row when the store never mentioned it:
    /// what `prodrome show` shows.
    One(TodoId),
}

impl Select {
    fn keeps<P: Payload>(&self, entry: &Entry<TodoEvent<P>>, at: Datetime) -> bool {
        match self {
            Select::Every => true,
            Select::Open => entry.is_open() && entry.exists_at(at),
            Select::One(todo) => &entry.key == todo,
        }
    }
}

/// The answer, as a JSON object with five keys:
///
/// - `at`: the instant of the reading, as ISO text.
/// - `entries`: the selected rows, each in the shape of [`json_entry`], in
///   the order of `rows`.
/// - `order`: the ids of those rows in the order of §6.7: most urgent first,
///   then each row with no number, by id. A program lists in this order and
///   does not sort for itself.
/// - `records`: the content records that the rows name, by object name, each
///   in the shape of [`json_record`].
/// - `created`: for each selected todo that has a `Created` event, the
///   instant of its first one and the text of its last one. A reader uses
///   this as the body of a todo that has no record. Every `Created` in the
///   store counts, whether it is dated before `at` or after.
///
/// `rows` are the rows of `nodes` at `at`, and `dag` holds the objects of
/// `nodes`.
pub fn json_entries<P: Payload>(
    dag: &Dag<TodoEvent<P>>,
    nodes: &[Node<TodoEvent<P>>],
    at: Datetime,
    rows: &[Entry<TodoEvent<P>>],
    select: &Select,
) -> Value {
    let kept: Vec<&Entry<TodoEvent<P>>> = rows
        .iter()
        .filter(|entry| select.keeps(entry, at))
        .collect();
    let mut listed = kept.clone();
    listed.sort_by(|a, b| list_order(a, b));

    let records: Map<String, Value> = kept
        .iter()
        .flat_map(|entry| entry.content())
        .filter_map(|name| {
            let record = authored(dag.get(name).and_then(Envelope::event)?)?;
            Some((name.as_str().to_owned(), json_record(record)))
        })
        .collect();

    let mut firsts: BTreeMap<&TodoId, (String, &str)> = BTreeMap::new();
    for created in nodes.iter().filter_map(|node| created(node.event()?)) {
        firsts
            .entry(&created.todo)
            .and_modify(|(_, text)| *text = &created.text)
            .or_insert((fpl::iso(instant_of(created.at)), &created.text));
    }
    let created: Map<String, Value> = kept
        .iter()
        .filter_map(|entry| {
            let (first, text) = firsts.get(&entry.key)?;
            Some((
                entry.key.as_str().to_owned(),
                json!({ "at": first, "text": text }),
            ))
        })
        .collect();

    object(vec![
        ("at", Value::String(fpl::iso(instant_of(at)))),
        (
            "entries",
            Value::Array(kept.iter().map(|entry| json_entry(entry)).collect()),
        ),
        (
            "order",
            strings(listed.iter().map(|entry| entry.key.as_str().to_owned())),
        ),
        ("records", Value::Object(records)),
        ("created", Value::Object(created)),
    ])
}

fn authored<P>(event: &TodoEvent<P>) -> Option<&Authored<P>> {
    match event {
        TodoEvent::Authored(record) => Some(record),
        TodoEvent::Created(_)
        | TodoEvent::Completed(_)
        | TodoEvent::Cancelled(_)
        | TodoEvent::Reopened(_)
        | TodoEvent::Tended(_)
        | TodoEvent::SpecRevised(_) => None,
    }
}

fn created<P>(event: &TodoEvent<P>) -> Option<&Created> {
    match event {
        TodoEvent::Created(created) => Some(created),
        TodoEvent::Completed(_)
        | TodoEvent::Cancelled(_)
        | TodoEvent::Reopened(_)
        | TodoEvent::Tended(_)
        | TodoEvent::SpecRevised(_)
        | TodoEvent::Authored(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prodrome::dag::Dag;
    use prodrome::event::{canonical_envelope, mk_completed, mk_created, mk_sealed, seal_hash};
    use prodrome::policy::Untrusted;
    use prodrome::reference::Todo;
    use prodrome::store::Sender;
    use prodrome::todo::TodoVocabulary;
    use prodrome::view::entries;

    type Event = TodoEvent<Todo>;

    fn at(day: u32) -> Datetime {
        Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
    }

    /// `alpha` is created on day 1 and completed on day 2, `beta` is created
    /// on day 3 and `gamma` on day 5.
    fn a_store() -> (Dag<Event>, Vec<Node<Event>>) {
        let events: Vec<Event> = vec![
            mk_created("alpha", at(1), "ada", "first", "").expect("an event"),
            mk_completed("alpha", at(2), "ada", "").expect("an event"),
            mk_created("beta", at(3), "ada", "second", "").expect("an event"),
            mk_created("gamma", at(5), "ada", "third", "").expect("an event"),
        ];
        let mut prints = Vec::new();
        let mut parent = None;
        for event in events {
            let object = mk_sealed(parent, event);
            let name = seal_hash(&object);
            prints.push((name.clone(), Ok(canonical_envelope(&object).into_bytes())));
            parent = Some(name);
        }
        let dag = Dag::from_prints(&TodoVocabulary::default(), prints, Sender::Stranger);
        let nodes = dag.nodes().expect("nodes");
        (dag, nodes)
    }

    fn answer(select: &Select, day: u32) -> Value {
        let (dag, nodes) = a_store();
        let rows = entries(&nodes, at(day), &Untrusted::none()).expect("rows");
        json_entries(&dag, &nodes, at(day), &rows, select)
    }

    fn ids(answer: &Value, key: &str) -> Vec<String> {
        answer[key]
            .as_array()
            .expect("an array")
            .iter()
            .map(|item| {
                item["todo"]
                    .as_str()
                    .or(item.as_str())
                    .expect("an id")
                    .to_owned()
            })
            .collect()
    }

    /// The answer has five keys for every selection, and `Every` holds every
    /// todo the store mentions, the future's included. No todo has a price,
    /// so `order` is by id.
    #[test]
    fn every_selection_has_the_same_five_keys() {
        for select in [Select::Every, Select::Open, Select::One(todo("alpha"))] {
            let keys: Vec<String> = answer(&select, 4)
                .as_object()
                .expect("an object")
                .keys()
                .cloned()
                .collect();
            assert_eq!(keys, ["at", "created", "entries", "order", "records"]);
        }
        assert_eq!(
            ids(&answer(&Select::Every, 4), "order"),
            ["alpha", "beta", "gamma"]
        );
    }

    fn todo(id: &str) -> TodoId {
        TodoId::new(id).expect("valid")
    }

    /// `Open` keeps the rows that exist at the instant and have no outcome
    /// there: `alpha` is completed, and `gamma` does not exist on day 4.
    #[test]
    fn open_keeps_what_exists_and_has_no_outcome() {
        let open = answer(&Select::Open, 4);
        assert_eq!(ids(&open, "entries"), ["beta"]);
        assert_eq!(ids(&open, "order"), ["beta"]);
        assert_eq!(open["created"].as_object().expect("an object").len(), 1);
        assert_eq!(open["created"]["beta"]["text"], "second");
    }

    /// `One` keeps the row of the todo, whatever its state, and nothing else.
    #[test]
    fn one_keeps_the_row_of_that_todo() {
        let one = answer(&Select::One(todo("alpha")), 4);
        assert_eq!(ids(&one, "entries"), ["alpha"]);
        assert_eq!(one["entries"][0]["state"], "completed");
        assert_eq!(one["created"]["alpha"]["at"], "2026-09-01T12:00:00");
        assert_eq!(
            ids(&answer(&Select::One(todo("nope")), 4), "entries"),
            Vec::<String>::new()
        );
    }
}
