//! SPEC §6, "The text of a todo": where the content register reports a
//! conflict, on generated DAGs and on `conformance/content.py`.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Dag;
use prodrome::event::{
    mk_completed, mk_created, parse_envelope, seal_hash, Envelope, Hash, TodoEvent,
};
use prodrome::fold::{Kind, Product};
use prodrome::policy::Everything;
use prodrome::reference::{mk_authored, Todo};
use prodrome::registers::fold;
use proptest::prelude::*;

use crate::common::cases::cases;
use crate::common::vectors::{each, strings, text_at, vectors};
use crate::registers::{at, Prodrome};

/// One generated write to the todo `alpha`.
#[derive(Debug, Clone)]
enum Wrote {
    /// A `Created` with this text, which may be empty.
    Created(&'static str),
    /// A record with this body, which is never empty.
    Record(&'static str),
    /// A write that states no text.
    Completed,
}

impl Wrote {
    fn text(&self) -> Option<&'static str> {
        match self {
            Wrote::Created(text) => Some(*text).filter(|text| !text.is_empty()),
            Wrote::Record(body) => Some(*body),
            Wrote::Completed => None,
        }
    }

    fn event(&self, day: u32) -> TodoEvent<Todo> {
        let made = match self {
            Wrote::Created(text) => mk_created("alpha", at(day), "ada", text, ""),
            Wrote::Record(body) => mk_authored(
                "alpha",
                at(day),
                "ada",
                "todo",
                at(1),
                body,
                None,
                vec![],
                "",
                "",
                "",
                None,
                vec![],
                vec![],
                "",
            ),
            Wrote::Completed => mk_completed("alpha", at(day), "ada", ""),
        };
        made.expect("valid")
    }
}

fn wrote() -> impl Strategy<Value = Wrote> {
    let text = prop_oneof![Just("milk"), Just("oat milk"), Just("bread")];
    prop_oneof![
        3 => prop_oneof![3 => text.clone(), 1 => Just("")].prop_map(Wrote::Created),
        2 => text.prop_map(Wrote::Record),
        1 => Just(Wrote::Completed),
    ]
}

/// A script: each write, and which of the earlier writes it names as deps.
fn script() -> impl Strategy<Value = Vec<(Wrote, u8)>> {
    prop::collection::vec((wrote(), any::<u8>()), 1..=8)
}

/// The writes of a script as a DAG: their names, and the writes that each
/// one descends from.
fn build(script: &[(Wrote, u8)]) -> (Prodrome, Vec<Hash>, Vec<BTreeSet<usize>>) {
    let mut prodrome = Prodrome::new();
    let mut names: Vec<Hash> = Vec::new();
    let mut ancestors: Vec<BTreeSet<usize>> = Vec::new();
    for (day, (wrote, mask)) in (1..).zip(script) {
        let deps: Vec<usize> = (0..names.len()).filter(|i| mask & (1 << i) != 0).collect();
        let held: Vec<&Hash> = deps.iter().map(|&i| &names[i]).collect();
        let name = prodrome.write(&held, wrote.event(day));
        ancestors.push(
            deps.iter()
                .flat_map(|&i| ancestors[i].iter().copied().chain([i]))
                .collect(),
        );
        names.push(name);
    }
    (prodrome, names, ancestors)
}

fn content_conflict(prodrome: &Prodrome) -> Vec<Hash> {
    conflict_of(&fold(&prodrome.nodes()))
}

fn conflict_of(state: &prodrome::registers::Folded<TodoEvent<Todo>>) -> Vec<Hash> {
    let (_, stream) = state.entities().next().expect("alpha");
    prodrome::fold::read(stream, None, &Everything)
        .conflict(Kind::Content)
        .unwrap_or_default()
}

/// The definition of SPEC §6, computed from the script alone.
fn stated_conflict(
    script: &[(Wrote, u8)],
    names: &[Hash],
    ancestors: &[BTreeSet<usize>],
) -> Vec<Hash> {
    let latest = |of: &dyn Fn(&Wrote) -> bool| -> Vec<usize> {
        let held: Vec<usize> = (0..script.len()).filter(|&i| of(&script[i].0)).collect();
        held.iter()
            .copied()
            .filter(|i| !held.iter().any(|&j| ancestors[j].contains(i)))
            .collect()
    };
    let records = latest(&|wrote| matches!(wrote, Wrote::Record(_)));
    let stating = latest(&|wrote| wrote.text().is_some());
    let mut first: BTreeMap<&str, Hash> = BTreeMap::new();
    for &i in &stating {
        let text = script[i].0.text().expect("a stating write");
        let name = first.entry(text).or_insert(names[i]);
        *name = (*name).min(names[i]);
    }
    if records.len() < 2 && first.len() < 2 {
        return Vec::new();
    }
    for &i in &records {
        first.remove(script[i].0.text().expect("a record states its body"));
    }
    let mut conflict: Vec<Hash> = records
        .iter()
        .map(|&i| names[i])
        .chain(first.into_values())
        .collect();
    conflict.sort_unstable();
    conflict
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 279: the content conflict is the one that SPEC §6 defines, over
    /// writes that state a text and records, joined and apart. A record
    /// written over every write settles it.
    #[test]
    fn law_279_two_texts_for_one_todo_are_a_conflict(script in script()) {
        let (mut prodrome, names, ancestors) = build(&script);
        prop_assert_eq!(content_conflict(&prodrome), stated_conflict(&script, &names, &ancestors));

        let all: Vec<&Hash> = names.iter().collect();
        prodrome.write(&all, Wrote::Record("milk and bread").event(28));
        prop_assert_eq!(content_conflict(&prodrome), Vec::<Hash>::new());
    }
}

/// Law 279 on the hand-written DAGs of `conformance/content.py`.
#[test]
fn every_content_vector_reads_the_conflict_it_states() {
    for case in each(&vectors("content.py"), "cases") {
        let why = text_at(case, "why");
        let dag: Dag<TodoEvent<Todo>> = each(case, "objects")
            .iter()
            .map(|object| {
                let envelope: Envelope<TodoEvent<Todo>> =
                    parse_envelope(&Default::default(), text_at(object, "literal"))
                        .expect("an object");
                let name = seal_hash(&envelope);
                assert_eq!(name.to_hex(), text_at(object, "name"), "{why}");
                (name, envelope)
            })
            .collect();
        let state = fold(&dag.nodes().expect("closed under deps"));
        let names: Vec<String> = conflict_of(&state)
            .iter()
            .map(|name| name.to_hex())
            .collect();
        assert_eq!(names, strings(case, "writes"), "{why}");
    }
}
