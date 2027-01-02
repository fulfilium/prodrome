//! Laws 258 to 261 (SPEC §9): a pull can send what a replica shows first,
//! with `Lacking::wanted_first`.
//!
//! Laws 258, 259 and 261 run over the DAGs of `pieces.rs`: the events of
//! different entities overlap in time, objects merge, and an object rests on
//! objects of other entities. Law 260 runs over histories that are signed and
//! whose terms name other todos.

use crate::common;
use crate::pieces::{a_dag, a_schedule_of_sizes, a_start, schedule, since, STORE};
use crate::signatures::{a_step, build, root, roster};

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Dag;
use prodrome::event::{canonical_envelope, parents_of, Envelope, EventKind, Hash};
use prodrome::payload::Payload;
use prodrome::policy::Proven;
use prodrome::schema::Schema;
use prodrome::store::frontier::{Frontiers, Lacking, Reached, Since, KEPT};
use prodrome::store::pieces::cut;
use prodrome::term::{KernelF, Term, TermF};
use prodrome::view::Entry;
use proptest::prelude::*;
use proptest::sample::Index;

use common::Event;

const UNKNOWN: [char; 2] = ['0', 'f'];

/// The wanted names of a pull: names of the store, some of which the replica
/// may hold, and names that the store does not have. A name can come twice.
fn a_wanted() -> impl Strategy<Value = Vec<Index>> {
    prop::collection::vec(any::<Index>(), 0..10)
}

fn wanted_of(dag: &Dag<Event>, picks: &[Index]) -> Vec<Hash> {
    let mut names: Vec<Hash> = dag.objects().keys().copied().collect();
    names.extend(UNKNOWN.map(|digit| Hash::new(digit.to_string().repeat(64)).expect("a name")));
    picks
        .iter()
        .map(|pick| names[pick.index(names.len())])
        .collect()
}

/// `name` and what it rests on, read from the parents of the objects: the
/// meaning of a closure, apart from the library's sets.
fn closure(dag: &Dag<Event>, name: Hash) -> BTreeSet<Hash> {
    let mut found = BTreeSet::new();
    let mut pending = vec![name];
    while let Some(name) = pending.pop() {
        if let Some(object) = dag.objects().get(&name) {
            if found.insert(name) {
                pending.extend(parents_of(object));
            }
        }
    }
    found
}

fn reached(dag: &Dag<Event>, lacking: &Lacking<'_, Event>) -> BTreeSet<Hash> {
    match lacking.reached() {
        Reached::Known(reach) => reach.iter().copied().collect(),
        Reached::Everything => dag.objects().keys().copied().collect(),
        Reached::Unknown => BTreeSet::new(),
    }
}

fn names(listed: &[(&Hash, &Envelope<Event>)]) -> Vec<Hash> {
    listed.iter().map(|(name, _)| **name).collect()
}

/// The todos that the terms of `event` name: by a reference, or by a
/// recurrence on a todo.
fn named_by(event: &Event) -> BTreeSet<String> {
    let term: Option<&Term> = match &event.kind {
        EventKind::SpecRevised { spec, .. } => Some(spec),
        EventKind::GoalRead(read) => Some(&read.spec),
        EventKind::Authored(payload) => payload.spec(),
        EventKind::Created { .. }
        | EventKind::Completed { .. }
        | EventKind::Cancelled { .. }
        | EventKind::Reopened { .. }
        | EventKind::Tended { .. }
        | EventKind::CostRevised(_)
        | EventKind::EntryRevised(_) => None,
    };
    let mut named = BTreeSet::new();
    if let Some(term) = term {
        term.cata(|layer: TermF<()>| {
            if let TermF::Ref { entity, .. } = &layer {
                named.insert(entity.clone());
            }
            if let TermF::Kernel(KernelF::Recur { todo, .. }) = &layer {
                named.insert(todo.to_string());
            }
        });
    }
    named
}

/// The rows of `dag` by entity, under the policy that requires signatures.
fn rows(dag: &Dag<Event>) -> BTreeMap<String, Entry<Event>> {
    let policy = Proven::new(roster(), [root().public()], dag);
    prodrome::view::entries(
        &dag.nodes()
            .expect("a set closed under parents has an order"),
        &prodrome::fpl::Library::new(),
        common::far(),
        &policy,
    )
    .expect("the history reads")
    .into_iter()
    .map(|row| (row.key.as_ref().to_owned(), row))
    .collect()
}

proptest! {
    #![proptest_config(common::cases::cases(256))]

    /// Law 258: the list is a permutation of the lacking objects, and each
    /// prefix, joined to what the pull reaches, is closed under parents.
    #[test]
    fn law_258_a_wanted_order_is_a_causal_order_of_the_lacking_objects(
        objects in a_dag(),
        start in a_start(),
        picks in a_wanted(),
    ) {
        let dag: Dag<Event> = objects.into_iter().collect();
        let frontiers = Frontiers::remembered(KEPT);
        let since = since(&frontiers, &dag, &start);
        let lacking = frontiers.answer(STORE, &since, &dag).expect("an order");
        let ordered = lacking.wanted_first(wanted_of(&dag, &picks));

        let mut sorted = names(&ordered);
        sorted.sort_unstable();
        let mut lacked = names(lacking.lacking());
        lacked.sort_unstable();
        prop_assert_eq!(sorted, lacked, "a permutation of the lacking objects");

        let mut held = reached(&dag, &lacking);
        for (name, envelope) in ordered {
            for parent in parents_of(envelope) {
                prop_assert!(held.contains(&parent), "an object comes before its parent");
            }
            held.insert(*name);
        }
    }

    /// Law 259: for each `k`, a prefix of the list is what the first `k`
    /// wanted names rest on, less what the pull reaches. Each name adds its
    /// block in the linear order, and the objects that no name reaches come
    /// last, in the linear order.
    #[test]
    fn law_259_each_wanted_name_adds_what_it_rests_on(
        objects in a_dag(),
        start in a_start(),
        picks in a_wanted(),
    ) {
        let dag: Dag<Event> = objects.into_iter().collect();
        let frontiers = Frontiers::remembered(KEPT);
        let since = since(&frontiers, &dag, &start);
        let lacking = frontiers.answer(STORE, &since, &dag).expect("an order");
        let wanted = wanted_of(&dag, &picks);
        let ordered = names(&lacking.wanted_first(wanted.iter().copied()));
        let linear = names(lacking.lacking());

        let mut listed = reached(&dag, &lacking);
        let mut expected: Vec<Hash> = Vec::new();
        for name in &wanted {
            let rests = closure(&dag, *name);
            let block: Vec<Hash> = linear
                .iter()
                .copied()
                .filter(|object| rests.contains(object) && !listed.contains(object))
                .collect();
            listed.extend(block.iter().copied());
            expected.extend(block);
            prop_assert_eq!(ordered.get(..expected.len()), Some(expected.as_slice()));
        }
        expected.extend(linear.iter().copied().filter(|object| !listed.contains(object)));
        prop_assert_eq!(ordered, expected);
    }

    /// Law 261: a pull that stops after any piece and continues with the
    /// recorded token takes the rest of the first order, so it ends with
    /// the objects of a pull that did not stop.
    #[test]
    fn law_261_a_pull_that_stops_continues_the_wanted_order(
        objects in a_dag(),
        start in a_start(),
        picks in a_wanted(),
        (first, growth, ceiling) in a_schedule_of_sizes(),
        stop in any::<Index>(),
    ) {
        let dag: Dag<Event> = objects.into_iter().collect();
        let frontiers = Frontiers::remembered(KEPT);
        let since = since(&frontiers, &dag, &start);
        let lacking = frontiers.answer(STORE, &since, &dag).expect("an order");
        let wanted = wanted_of(&dag, &picks);
        let ordered = lacking.wanted_first(wanted.iter().copied());
        let pieces = cut(
            &ordered,
            &schedule(first, growth, ceiling),
            |(_, envelope)| canonical_envelope(*envelope).len(),
            |(_, envelope)| envelope.event().map(|event| event.key().as_str().to_owned()),
        );
        let taken: usize = pieces.iter().take(stop.index(pieces.len() + 1)).map(|piece| piece.len()).sum();
        let ordered = names(&ordered);
        let mut held = reached(&dag, &lacking);
        held.extend(&ordered[..taken]);

        let token = lacking.record_with(ordered[..taken].iter().copied()).expect("memory keeps").token;
        let rest = frontiers.answer(STORE, &Since::Frontier(token), &dag).expect("an order");
        let next = names(&rest.wanted_first(wanted));
        prop_assert_eq!(&next[..], &ordered[taken..], "the rest of the first order");
        held.extend(next);
        prop_assert_eq!(held.len(), dag.objects().len(), "the replica holds every object");
    }
}

proptest! {
    #![proptest_config(common::cases::cases(128))]

    /// Law 260: for any prefix that holds every object of a todo, of the
    /// todos that its terms name and of the keys, the row of the todo is
    /// its row in the whole store.
    #[test]
    fn law_260_a_todo_that_a_prefix_holds_whole_reads_as_in_the_store(
        log in common::a_log_with_absence(),
        steps in prop::collection::vec(a_step(), 0..24),
        first in prop::sample::select(common::TODOS.to_vec()),
        picks in a_wanted(),
        extra in any::<Index>(),
    ) {
        let dag = build(&log, &steps).dag();

        // What each todo rests its row on: its objects, and those of each
        // todo that it names, and that these name.
        let mut own: BTreeMap<String, BTreeSet<Hash>> = BTreeMap::new();
        let mut names_of: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut keys: Vec<Hash> = Vec::new();
        for (name, object) in dag.objects() {
            if let Some(event) = object.event() {
                let todo = event.key().as_str().to_owned();
                own.entry(todo.clone()).or_default().insert(*name);
                names_of.entry(todo).or_default().extend(named_by(event));
            }
            if matches!(object, Envelope::Signed(_) | Envelope::KeyAdded(_) | Envelope::KeyRevoked(_)) {
                keys.push(*name);
            }
        }
        let needs = |todo: &str| -> BTreeSet<Hash> {
            let mut seen = BTreeSet::new();
            let mut pending = vec![todo.to_owned()];
            let mut needs: BTreeSet<Hash> = keys.iter().copied().collect();
            while let Some(todo) = pending.pop() {
                if seen.insert(todo.clone()) {
                    needs.extend(own.get(&todo).into_iter().flatten());
                    pending.extend(names_of.get(&todo).into_iter().flatten().cloned());
                }
            }
            needs
        };

        // The keys and the first todo's needs, then drawn names.
        let needed = needs(first);
        let mut wanted: Vec<Hash> = needed.iter().copied().collect();
        wanted.extend(wanted_of(&dag, &picks));
        let frontiers = Frontiers::remembered(KEPT);
        let lacking = frontiers.answer(STORE, &Since::Nothing, &dag).expect("an order");
        let ordered = lacking.wanted_first(wanted);
        let least = ordered
            .iter()
            .rposition(|(name, _)| needed.contains(*name))
            .map_or(0, |at| at + 1);
        let taken = least + extra.index(ordered.len() - least + 1);
        let prefix: Dag<Event> = ordered[..taken]
            .iter()
            .map(|(name, envelope)| (**name, (*envelope).clone()))
            .collect();
        let held: BTreeSet<Hash> = prefix.objects().keys().copied().collect();

        let (whole, part) = (rows(&dag), rows(&prefix));
        for (todo, row) in &whole {
            if needs(todo).is_subset(&held) {
                prop_assert_eq!(part.get(todo), Some(row), "the row of {}", todo);
            }
        }
    }
}
