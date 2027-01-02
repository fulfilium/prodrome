//! The answer that lists rows (§6.7), as JSON.

use std::borrow::Borrow;
use std::collections::BTreeSet;
use std::fmt;

use prodrome_dag::dag::Dag;
use prodrome_data::event::Hash;
use prodrome_data::literal::Datetime;
use prodrome_fpl::fpl::{self, instant_of};
use prodrome_reading::sides::Sided;
use prodrome_reading::view::{list_order, Entry};
use prodrome_todo::event::{Envelope, EventKind, TodoEvent, TodoId};
use prodrome_todo::payload::Payload;
use prodrome_todo::todo::Kind;
use serde_json::{json, Map, Value};

use crate::entry::{json_definitions, json_entry};
use crate::record::json_record;
use crate::rows::Rows;

/// Which rows an answer holds. Every selection is a filter of the rows of a
/// [`Rows`], and the answer has the same shape for each.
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

/// Two selected rows have one todo id, because two prodromes of the DAG
/// each hold a todo with that id. The answer names a row by its todo id and
/// has no key for the genesis, so it cannot tell the two rows apart, and
/// [`json_entries`] prints no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ambiguous(pub TodoId);

impl fmt::Display for Ambiguous {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            out,
            "the todo {:?} is in more than one prodrome of this store, and the JSON answer cannot tell the rows apart",
            self.0.as_str()
        )
    }
}

impl std::error::Error for Ambiguous {}

/// The answer, as a JSON object with six keys:
///
/// - `at`: the instant of the reading, as ISO text.
/// - `entries`: the selected rows, each in the shape of [`json_entry`], in
///   the order of [`Rows::entries`].
/// - `order`: the ids of those rows in the order of §6.7: most urgent first,
///   then each row with no number, by id. A program lists in this order and
///   does not sort for itself.
/// - `records`: the content records that the rows name, by object name, each
///   in the shape of [`json_record`].
/// - `created`: for each selected todo that has a `Created` event, the
///   instant of its first one and the text of its last one. A reader uses
///   this as the body of a todo that has no record. Every `Created` event of
///   the todo counts, whether it is dated before the instant of the reading
///   or after. Where the row's content conflict names `Created` events, the
///   text is instead their texts, in the order of their names, joined by
///   `" | "` (SPEC §6).
/// - `definitions`: for each prodrome of the DAG that holds a `Defined`,
///   each of its words, with the hash of each body that its register reads
///   under the policy of the reading ([`crate::json_definitions`]).
///
/// # Errors
///
/// Returns [`Ambiguous`] where two selected rows have one todo id.
pub fn json_entries<D, E, P>(rows: &Rows<D, E>, select: &Select) -> Result<Value, Ambiguous>
where
    D: Borrow<Dag<E>>,
    E: Sided<Side = TodoEvent<P>>,
    P: Payload,
{
    let kept: Vec<&Entry<TodoEvent<P>>> = rows
        .entries()
        .iter()
        .filter(|entry| select.keeps(entry, rows.at()))
        .collect();
    let mut listed = kept.clone();
    listed.sort_by(|a, b| list_order(a, b));
    // `listed` is ordered by price, so two rows with one id need not be
    // neighbours.
    let mut seen = BTreeSet::new();
    if let Some(twice) = listed.iter().find(|entry| !seen.insert(&entry.key)) {
        return Err(Ambiguous(twice.key.clone()));
    }

    let dag = rows.dag();
    let records: Map<String, Value> = kept
        .iter()
        .flat_map(|entry| entry.content())
        .filter_map(|name| {
            let event = event_of(dag, name)?;
            Some((name.to_hex(), json_record(&event.header, authored(event)?)))
        })
        .collect();
    let created: Map<String, Value> = kept
        .iter()
        .filter_map(|entry| {
            let mut all =
                events(dag, entry).filter_map(|event| Some((event.header.at, created(event)?)));
            let (at, first) = all.next()?;
            // An empty text states no text, so it replaces none.
            let last = std::iter::once(first)
                .chain(all.map(|(_, text)| text))
                .filter(|text| !text.is_empty())
                .last();
            let conflicting = conflicting_texts(dag, entry);
            let text = if conflicting.is_empty() {
                last.unwrap_or_default().to_owned()
            } else {
                conflicting.join(" | ")
            };
            Some((
                entry.key.as_str().to_owned(),
                json!({ "at": fpl::iso(instant_of(at)), "text": text }),
            ))
        })
        .collect();

    Ok(json!({
        "at": fpl::iso(instant_of(rows.at())),
        "entries": kept.iter().map(|entry| json_entry(entry, &rows.words(entry), instant_of(rows.at()))).collect::<Vec<_>>(),
        "order": listed.iter().map(|entry| entry.key.as_str()).collect::<Vec<_>>(),
        "records": records,
        "created": created,
        "definitions": json_definitions(rows.names()),
    }))
}

/// The text of each `Created` event that the row's content conflict names.
pub fn conflicting_texts<'a, E, P>(dag: &'a Dag<E>, entry: &Entry<TodoEvent<P>>) -> Vec<&'a str>
where
    E: Sided<Side = TodoEvent<P>>,
    P: Payload,
{
    entry
        .conflicts
        .get(&Kind::Content)
        .into_iter()
        .flatten()
        .filter_map(|name| created(event_of(dag, name)?))
        .collect()
}

/// The events of a row's todo, in causal order.
fn events<'a, E, P>(
    dag: &'a Dag<E>,
    entry: &'a Entry<TodoEvent<P>>,
) -> impl Iterator<Item = &'a TodoEvent<P>>
where
    E: Sided<Side = TodoEvent<P>>,
    P: Payload,
{
    entry.stream.iter().filter_map(|name| event_of(dag, name))
}

/// The todo event of the object `name`, where the DAG holds one.
fn event_of<'a, E, P>(dag: &'a Dag<E>, name: &Hash) -> Option<&'a TodoEvent<P>>
where
    E: Sided<Side = TodoEvent<P>>,
    P: Payload,
{
    dag.get(name).and_then(Envelope::event).and_then(E::on_side)
}

fn authored<P>(event: &TodoEvent<P>) -> Option<&P> {
    match &event.kind {
        EventKind::Authored(record) => Some(record),
        EventKind::Created { .. }
        | EventKind::Completed { .. }
        | EventKind::Cancelled { .. }
        | EventKind::Reopened { .. }
        | EventKind::Tended { .. }
        | EventKind::SpecRevised { .. }
        | EventKind::CostRevised(_)
        | EventKind::GoalRead(_)
        | EventKind::EntryRevised(_) => None,
    }
}

fn created<P>(event: &TodoEvent<P>) -> Option<&str> {
    match &event.kind {
        EventKind::Created { text, .. } => Some(text),
        EventKind::Completed { .. }
        | EventKind::Cancelled { .. }
        | EventKind::Reopened { .. }
        | EventKind::Tended { .. }
        | EventKind::SpecRevised { .. }
        | EventKind::CostRevised(_)
        | EventKind::GoalRead(_)
        | EventKind::EntryRevised(_)
        | EventKind::Authored(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use prodrome_dag::policy::Untrusted;
    use prodrome_data::change::mk_change;
    use prodrome_data::genesis::mk_genesis;
    use prodrome_data::husk::Sender;
    use prodrome_fpl::fpl::mk_flat;
    use prodrome_reading::todo::TodoVocabulary;
    use prodrome_todo::event::{
        canonical_envelope, mk_completed, mk_created, mk_sealed, mk_spec_revised, seal_hash, Hash,
    };
    use prodrome_todo::reference::Todo;

    type Event = TodoEvent<Todo>;

    fn at(day: u32) -> Datetime {
        Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
    }

    fn dag_of(objects: &[Envelope<Event>]) -> Dag<Event> {
        let prints = objects
            .iter()
            .map(|object| {
                (
                    seal_hash(object),
                    Ok(canonical_envelope(object).into_bytes()),
                )
            })
            .collect::<Vec<_>>();
        Dag::from_prints(&TodoVocabulary::default(), prints, Sender::Stranger)
    }

    /// `alpha` is created on day 1 and completed on day 2, `beta` is created
    /// on day 3 and `gamma` on day 5.
    fn a_store() -> Dag<Event> {
        let events: Vec<Event> = vec![
            mk_created("alpha", at(1), "ada", "first", "").expect("an event"),
            mk_completed("alpha", at(2), "ada", "").expect("an event"),
            mk_created("beta", at(3), "ada", "second", "").expect("an event"),
            mk_created("gamma", at(5), "ada", "third", "").expect("an event"),
        ];
        let mut objects = Vec::new();
        let mut parent: Option<Hash> = None;
        for event in events {
            let object = mk_sealed(parent, event);
            parent = Some(seal_hash(&object));
            objects.push(object);
        }
        dag_of(&objects)
    }

    /// Two prodromes, `one` and `two`. Each holds a todo `ship`, created with
    /// its own text.
    fn two_prodromes() -> Dag<Event> {
        let mut objects = Vec::new();
        for (label, text, day) in [("one", "ship v1", 1), ("two", "ship v2", 5)] {
            let genesis: Envelope<Event> =
                Envelope::Genesis(mk_genesis(label, &"0".repeat(32)).expect("a genesis"));
            let name = seal_hash(&genesis);
            let created = mk_created("ship", at(day), "ada", text, "").expect("an event");
            objects.push(Envelope::Change(
                mk_change(name, vec![], created).expect("a change"),
            ));
            objects.push(genesis);
        }
        dag_of(&objects)
    }

    /// Two prodromes with `ship` priced 0.2 in the first and 0.8 in the
    /// second, and `mid` priced 0.5 in the first. §6.7's order puts `mid`
    /// between the two rows of `ship`.
    fn ship_around_mid() -> Dag<Event> {
        let mut objects = Vec::new();
        for (label, todos) in [
            ("one", vec![("ship", 0.2), ("mid", 0.5)]),
            ("two", vec![("ship", 0.8)]),
        ] {
            let genesis: Envelope<Event> =
                Envelope::Genesis(mk_genesis(label, &"0".repeat(32)).expect("a genesis"));
            let name = seal_hash(&genesis);
            for (todo, value) in todos {
                for event in [
                    mk_created(todo, at(1), "ada", todo, "").expect("an event"),
                    mk_spec_revised(todo, at(1), "ada", mk_flat(value).expect("a price"), "")
                        .expect("an event"),
                ] {
                    objects.push(Envelope::Change(
                        mk_change(name, vec![], event).expect("a change"),
                    ));
                }
            }
            objects.push(genesis);
        }
        dag_of(&objects)
    }

    fn answer(select: &Select, day: u32) -> Value {
        let dag = a_store();
        let rows = Rows::of(&dag, at(day), &Untrusted::none()).expect("rows");
        json_entries(&rows, select).expect("an answer")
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

    fn todo(id: &str) -> TodoId {
        TodoId::new(id).expect("valid")
    }

    /// The answer has six keys for every selection, and `Every` holds every
    /// todo the store mentions, the future's included. No todo has a price,
    /// so `order` is by id.
    #[test]
    fn every_selection_has_the_same_six_keys() {
        for select in [Select::Every, Select::Open, Select::One(todo("alpha"))] {
            let keys: Vec<String> = answer(&select, 4)
                .as_object()
                .expect("an object")
                .keys()
                .cloned()
                .collect();
            assert_eq!(
                keys,
                [
                    "at",
                    "created",
                    "definitions",
                    "entries",
                    "order",
                    "records"
                ]
            );
        }
        assert_eq!(
            ids(&answer(&Select::Every, 4), "order"),
            ["alpha", "beta", "gamma"]
        );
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

    /// Two prodromes that each hold a todo `ship`: no answer can tell the two
    /// rows apart, and mixing the instant of one `Created` with the text of
    /// the other would be false, so the answer is refused. A selection that
    /// holds one of the rows is not ambiguous.
    #[test]
    fn a_todo_in_two_prodromes_is_refused_and_not_mixed() {
        let dag = two_prodromes();
        let rows = Rows::of(&dag, at(6), &Untrusted::none()).expect("rows");
        assert_eq!(rows.entries().len(), 2);
        for select in [Select::Every, Select::Open, Select::One(todo("ship"))] {
            assert_eq!(
                json_entries(&rows, &select),
                Err(Ambiguous(todo("ship"))),
                "{select:?}"
            );
        }
        // On day 3 only the first prodrome's `ship` exists.
        let rows = Rows::of(&dag, at(3), &Untrusted::none()).expect("rows");
        let open = json_entries(&rows, &Select::Open).expect("one row is open");
        assert_eq!(ids(&open, "entries"), ["ship"]);
        assert_eq!(open["created"]["ship"]["text"], "ship v1");
    }

    /// The two rows of `ship` are not neighbours in the order of the answer,
    /// and the answer is refused all the same.
    #[test]
    fn a_repeated_id_is_refused_where_the_rows_are_not_neighbours() {
        let dag = ship_around_mid();
        let rows = Rows::of(&dag, at(2), &Untrusted::none()).expect("rows");
        let order: Vec<&str> = {
            let mut listed: Vec<_> = rows.entries().iter().collect();
            listed.sort_by(|a, b| list_order(a, b));
            listed.iter().map(|entry| entry.key.as_str()).collect()
        };
        assert_eq!(order, ["ship", "mid", "ship"]);
        assert_eq!(
            json_entries(&rows, &Select::Open),
            Err(Ambiguous(todo("ship")))
        );
    }
}
