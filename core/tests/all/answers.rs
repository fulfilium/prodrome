//! Laws 242 and 243: answers of named pure functions, kept by the heads they
//! read (SPEC §6, "Answers kept by heads").
//!
//! The history is a random DAG of todo objects. A pure function reads the
//! objects below some heads and nothing else. Here the function is the
//! set of the objects that it read, so a wrong key shows at once.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::answers::{Answer, Answers, Asked, Question};
use prodrome::dag::Dag;
use prodrome::event::{
    mk_created, mk_sealed, mk_woven, parents_of, seal_hash, Envelope, Hash, TodoEvent,
};
use prodrome::literal::Datetime;
use prodrome::memo::{name, Lookup};
use prodrome::reference::Todo;
use proptest::prelude::*;
use proptest::sample::Index;

use crate::common;

type Object = Envelope<TodoEvent<Todo>>;
type Objects = BTreeMap<Hash, Object>;

/// A DAG as drawn: for each object in turn, raw picks among the objects before it.
fn a_dag() -> impl Strategy<Value = Vec<Vec<usize>>> {
    prop::collection::vec(prop::collection::vec(0usize..1024, 0..4), 1..20)
}

/// The drawn DAG as objects, each with its own event so no two share a name.
fn realise(drawn: &[Vec<usize>]) -> (Vec<Hash>, Objects) {
    let at = Datetime::new(2026, 9, 27, 12, 0, 0, 0).expect("an instant");
    let mut names: Vec<Hash> = Vec::new();
    let mut objects = Objects::new();
    for (i, picks) in drawn.iter().enumerate() {
        let parents: BTreeSet<Hash> = if i == 0 {
            BTreeSet::new()
        } else {
            picks.iter().map(|pick| names[pick % i]).collect()
        };
        let event = mk_created(&format!("t{i}"), at, "ada", "", "").expect("valid");
        let object = if parents.len() > 1 {
            mk_woven(parents.into_iter().collect(), Some(event)).expect("distinct parents")
        } else {
            mk_sealed(parents.into_iter().next(), event)
        };
        let name = seal_hash(&object);
        names.push(name);
        objects.insert(name, object);
    }
    (names, objects)
}

/// Everything `seeds` rest on, and the seeds, read from the objects alone.
fn below(objects: &Objects, seeds: impl IntoIterator<Item = Hash>) -> BTreeSet<Hash> {
    let mut out = BTreeSet::new();
    let mut pending: Vec<Hash> = seeds.into_iter().collect();
    while let Some(name) = pending.pop() {
        if out.insert(name) {
            pending.extend(parents_of(&objects[&name]));
        }
    }
    out
}

fn dag_of(objects: &Objects) -> Dag<TodoEvent<Todo>> {
    objects
        .iter()
        .map(|(name, object)| (*name, object.clone()))
        .collect()
}

/// The tips of a history that holds the objects below `seeds`.
fn heads_of(objects: &Objects, seeds: &[Hash]) -> BTreeSet<Hash> {
    let held: Objects = below(objects, seeds.iter().copied())
        .into_iter()
        .map(|name| (name, objects[&name].clone()))
        .collect();
    dag_of(&held).tips()
}

fn some_seeds(names: &[Hash], picks: &[Index]) -> Vec<Hash> {
    picks
        .iter()
        .map(|pick| names[pick.index(names.len())])
        .collect()
}

fn a_question(which: u8) -> Question {
    Question {
        function: name(b"objects below", []),
        arguments: name(&[which], []),
    }
}

/// Puts `order` of the items into a table, each item `copies` times.
fn arrive<'a, V: Clone + Eq + 'a>(
    items: impl IntoIterator<Item = &'a (Asked, V)>,
    order: &[Index],
    copies: usize,
) -> Answers<V> {
    let mut items: Vec<&(Asked, V)> = items.into_iter().collect();
    let mut table = Answers::new();
    let mut taken = Vec::new();
    for pick in order {
        if !items.is_empty() {
            taken.push(items.remove(pick.index(items.len())));
        }
    }
    for item in taken.into_iter().chain(items) {
        for _ in 0..copies {
            table
                .insert(&item.0, item.1.clone())
                .expect("a pure function");
        }
    }
    table
}

proptest! {
    #![proptest_config(common::cases::cases(256))]

    /// Law 242: (a) the heads of a history determine its objects: the tips
    /// of the objects below some heads are those heads, and the objects
    /// below the tips of a history that is closed under parents are that
    /// history, so a key by heads and a key by the objects read are one key;
    /// (b) the answer that a table holds at fixed heads is the value of the
    /// function at those heads, whatever the order of arrival and however
    /// often an answer arrives; (c) a key that holds no answer is a miss.
    #[test]
    fn law_242_an_answer_at_heads_is_the_function_at_heads(
        drawn in a_dag(),
        picks in prop::collection::vec(prop::collection::vec(any::<Index>(), 1..4), 1..8),
        order in prop::collection::vec(any::<Index>(), 0..8),
        copies in 1usize..3,
    ) {
        let (names, objects) = realise(&drawn);
        let dag = dag_of(&objects);
        let question = a_question(0);
        let mut asked = Vec::new();
        for picks in &picks {
            let seeds = some_seeds(&names, picks);
            let heads = heads_of(&objects, &seeds);
            let read = below(&objects, seeds);
            prop_assert_eq!(&below(&objects, heads.iter().copied()), &read);
            prop_assert_eq!(dag.closure(heads.iter().copied()), read.clone());
            asked.push((Asked { question, heads }, read));
        }
        let mut table = arrive(&asked, &order, copies);
        for (key, value) in &asked {
            prop_assert_eq!(table.get(key), Lookup::Hit(value.clone()));
        }
        let other = Asked { question: a_question(1), heads: asked[0].0.heads.clone() };
        prop_assert_eq!(table.get(&other), Lookup::Miss);
    }

    /// Law 243: the newest answers to a question are the kept answers whose
    /// heads no other kept answer's history contains strictly. Answers at
    /// incomparable heads are all newest. The newest answers do not depend
    /// on the order of arrival, and each other answer lies below one of them.
    #[test]
    fn law_243_the_newest_answers_do_not_depend_on_arrival(
        drawn in a_dag(),
        picks in prop::collection::vec(prop::collection::vec(any::<Index>(), 1..4), 1..8),
        order in prop::collection::vec(any::<Index>(), 0..8),
        again in prop::collection::vec(any::<Index>(), 0..8),
    ) {
        let (names, objects) = realise(&drawn);
        let dag = dag_of(&objects);
        let question = a_question(0);
        let mut asked = Vec::new();
        let mut all: BTreeMap<BTreeSet<Hash>, BTreeSet<Hash>> = BTreeMap::new();
        for picks in &picks {
            let seeds = some_seeds(&names, picks);
            let heads = heads_of(&objects, &seeds);
            let read = below(&objects, seeds);
            all.insert(heads.clone(), read.clone());
            asked.push((Asked { question, heads }, read));
        }
        let expected: Vec<Answer<BTreeSet<Hash>>> = all
            .iter()
            .filter(|(heads, _)| {
                !all.iter().any(|(later, read)| later != *heads && heads.is_subset(read))
            })
            .map(|(heads, read)| Answer { heads: heads.clone(), value: read.clone() })
            .collect();
        prop_assert_eq!(arrive(&asked, &order, 1).newest(&dag, &question), expected.clone());
        prop_assert_eq!(arrive(&asked, &again, 1).newest(&dag, &question), expected);
        prop_assert!(Answers::<u8>::new().newest(&dag, &question).is_empty());
    }
}
