//! SPEC §6.6, on `conformance/dag.py` and `conformance/folds.py`:
//! each DAG's conflicts, named by the exact objects that wrote them, and its
//! environment at a far moment, a state conflict read as its candidates; and
//! the structure the registers stand on — the monoid action, frontiers,
//! agreeing twins, and deps that never leave a todo.
//!
//! The DAGs are rebuilt from their object files: nothing about a frontier may
//! depend on this side having been the writer.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::effects::an_effects;
use common::vectors::{
    each, field, integer, maybe_text, moment, moment_at, strings, text, text_at, vectors,
};
use prodrome::change::mk_change;
use prodrome::dag::{Dag, Finding};
use prodrome::event::{
    canonical_envelope, mk_cancelled, mk_completed, mk_created, mk_effects_revised, mk_reopened,
    mk_sealed, parse_envelope, seal_hash, Actor, Bound, Effects, Envelope, Hash, TodoEvent, TodoId,
};
use prodrome::event::{Level, Likelihood, Move, Word};
use prodrome::fold::{Kind, Product};
use prodrome::fpl::{instant_of, iso, Env};
use prodrome::genesis::mk_genesis;
use prodrome::literal::codec::Literal;
use prodrome::literal::{Datetime, Value};

use prodrome::policy::{Everything, Untrusted};
use prodrome::reference::Todo;
use prodrome::registers::{deps_for, extend, fold, since, Folded, Node};
use prodrome::sign::Secret;
use prodrome::store::EventStore;
use prodrome::view;
use proptest::prelude::*;

type Chain = Node<TodoEvent<Todo>>;
type Store = EventStore<TodoEvent<Todo>, Untrusted>;

/// An environment as the vectors hold it: `(todo, kind, instant)` per
/// candidate, `("open", "")` for an open one.
type Outcomes = BTreeSet<(String, String, String)>;

fn dags() -> Vec<Value> {
    each(&vectors("dag.py"), "dags").to_vec()
}

fn logs() -> Vec<Value> {
    each(&vectors("folds.py"), "logs").to_vec()
}

fn roster() -> Untrusted {
    Untrusted::of([Actor::new("triage").expect("valid")])
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn materialise(dag: &Value) -> Store {
    let root = std::env::temp_dir().join(format!(
        "prodrome-registers-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("objects")).expect("creates the store");
    let tips = strings(dag, "tips");
    for object in each(dag, "objects") {
        let path = root
            .join("objects")
            .join(format!("{}.py", text_at(object, "name")));
        fs::write(path, text_at(object, "literal")).expect("writes an object");
    }
    if tips.len() > 1 {
        fs::create_dir_all(root.join("refs")).expect("creates refs/");
        for tip in &tips {
            fs::write(root.join("refs").join(tip), tip).expect("writes a ref");
        }
    }
    fs::write(root.join("HEAD"), &tips[0]).expect("writes HEAD");
    Store::new(root, roster())
}

fn nodes(store: &Store) -> Vec<Chain> {
    store
        .dag()
        .and_then(|dag| dag.nodes())
        .expect("the DAG reads")
}

fn outcomes(env: &Env) -> Outcomes {
    env.outcomes
        .iter()
        .flat_map(|(todo, candidates)| {
            candidates.iter().map(move |binding| match binding {
                Some(b) => (todo.clone(), b.kind().to_owned(), iso(b.at())),
                None => (todo.clone(), "open".to_owned(), String::new()),
            })
        })
        .collect()
}

fn frozen_outcomes(dag: &Value) -> Outcomes {
    each(dag, "env")
        .iter()
        .map(|bound| {
            let todo = text_at(bound, "todo").to_owned();
            match bound.as_call().map(|call| call.name.as_str()) {
                Some("Open") => (todo, "open".to_owned(), String::new()),
                _ => (
                    todo,
                    text_at(bound, "kind").to_owned(),
                    iso(instant_of(moment(field(bound, "at")))),
                ),
            }
        })
        .collect()
}

fn frozen_conflicts(dag: &Value) -> BTreeMap<String, BTreeMap<String, Vec<String>>> {
    let mut out: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
    for held in each(dag, "conflicts") {
        out.entry(text_at(held, "todo").to_owned())
            .or_default()
            .insert(text_at(held, "kind").to_owned(), strings(held, "writes"));
    }
    out
}

/// A log as the chain a single writer builds.
fn chain_of(log: &Value) -> Vec<Chain> {
    let seed = integer(field(log, "seed"));
    let mut prev = String::new();
    let mut objects = Vec::new();
    for item in each(log, "events") {
        let object = format!("Sealed(prev='{prev}', event={})", text(item));
        let envelope: Envelope<TodoEvent<Todo>> = parse_envelope(&Default::default(), &object)
            .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        let name = seal_hash(&envelope);
        prev = name.to_hex();
        objects.push((name, envelope));
    }
    objects
        .into_iter()
        .collect::<Dag<TodoEvent<Todo>>>()
        .nodes()
        .unwrap_or_else(|e| panic!("seed {seed}: {e}"))
}

#[test]
fn every_dag_vector_has_the_references_conflicts_and_environment() {
    let mut conflicted = 0;
    for dag in &dags() {
        let seed = integer(field(dag, "seed"));
        let store = materialise(dag);
        let nodes = store
            .dag()
            .and_then(|dag| dag.nodes())
            .unwrap_or_else(|e| panic!("seed {seed}: {e}"));
        let state = fold(&nodes);

        let mut found: BTreeMap<String, BTreeMap<String, Vec<String>>> = BTreeMap::new();
        let mut env = Env::new();
        for (todo, stream) in state.entities() {
            let registers = prodrome::fold::read(stream, None, &roster());
            registers.bind(todo, &mut env);
            for (kind, names) in registers.conflicts() {
                found
                    .entry(todo.as_str().to_owned())
                    .or_default()
                    .insert(kind.to_string(), names.iter().map(|n| n.to_hex()).collect());
            }
        }
        assert_eq!(found, frozen_conflicts(dag), "seed {seed}: conflicts");
        conflicted += found.len();
        assert_eq!(outcomes(&env), frozen_outcomes(dag), "seed {seed}: env");
        let _ = fs::remove_dir_all(store.root());
    }
    assert!(conflicted > 0, "some DAGs hold a conflicted todo");
}

#[test]
fn on_a_chain_nothing_conflicts() {
    let mut written = 0;
    for log in &logs() {
        let seed = integer(field(log, "seed"));
        let state = fold(&chain_of(log));
        for (_, stream) in state.entities() {
            let registers = prodrome::fold::read(stream, None, &Everything);
            assert!(registers.conflicts().is_empty(), "seed {seed}");
            written += registers.state.writes().len() + registers.spec.writes().len();
        }
    }
    assert!(written > 0, "the logs write registers");
}

/// §6.6's monoid action, on the real DAGs.
#[test]
fn the_fold_is_a_monoid_action_on_every_dag() {
    for dag in &dags() {
        let seed = integer(field(dag, "seed"));
        let store = materialise(dag);
        let nodes = nodes(&store);
        let whole = fold(&nodes);
        for split in 0..=nodes.len() {
            let prefix = fold(&nodes[..split]);
            assert_eq!(
                whole,
                extend(&prefix, &nodes[split..]),
                "seed {seed}: {split}"
            );
            assert_eq!(
                since(&prefix, &nodes),
                nodes[split..].iter().collect::<Vec<_>>(),
                "seed {seed}: since at {split}"
            );
        }
        assert_eq!(extend(&whole, &nodes), whole, "seed {seed}: re-extending");
        let _ = fs::remove_dir_all(store.root());
    }
}

/// Every write in a frontier is concurrent with every other, checked against
/// the ancestry the state computed.
#[test]
fn a_frontier_holds_exactly_the_writes_nothing_later_descends_from() {
    let mut pairs = 0;
    for dag in &dags() {
        let seed = integer(field(dag, "seed"));
        let store = materialise(dag);
        let state = fold(&nodes(&store));
        for (_, stream) in state.entities() {
            let registers = prodrome::fold::read(stream, None, &Everything);
            for kind in [Kind::State, Kind::Spec, Kind::Content] {
                let names = registers.frontier(kind).names();
                let mut sorted = names.clone();
                sorted.sort();
                assert_eq!(names, sorted, "seed {seed}: frontier order");
                for a in &names {
                    for b in names.iter().filter(|b| *b != a) {
                        assert!(!state.descends(a, b), "seed {seed}: {a:?} over {b:?}");
                        pairs += 1;
                    }
                }
            }
        }
        let _ = fs::remove_dir_all(store.root());
    }
    assert!(pairs > 0, "the corpus holds a frontier with two writes");
}

#[test]
fn the_empty_state_is_the_unit() {
    let empty = Folded::<TodoEvent<Todo>>::empty();
    assert_eq!(empty.entities().count(), 0);
    assert_eq!(extend(&empty, &[]), empty);
    assert_eq!(fold::<TodoEvent<Todo>>(&[]), empty);
    let unknown = Hash::new("a".repeat(64)).expect("hex");
    assert!(!empty.descends(&unknown, &unknown));
    assert!(!empty.holds(&unknown));
}

pub(crate) fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
}

/// Changes of one genesis, each named by its own print, as a DAG.
pub(crate) struct Prodrome {
    genesis: Hash,
    dag: Dag<TodoEvent<Todo>>,
}

impl Prodrome {
    pub(crate) fn new() -> Prodrome {
        let genesis = Envelope::<TodoEvent<Todo>>::Genesis(
            mk_genesis("test", &"0".repeat(32)).expect("a genesis"),
        );
        let name = seal_hash(&genesis);
        Prodrome {
            dag: [(name, genesis)].into_iter().collect(),
            genesis: name,
        }
    }

    pub(crate) fn write(&mut self, deps: &[&Hash], event: TodoEvent<Todo>) -> Hash {
        let deps = deps.iter().map(|dep| *(*dep)).collect();
        let change = mk_change(self.genesis, deps, event).expect("a change");
        self.hold(Envelope::Change(change))
    }

    pub(crate) fn hold(&mut self, envelope: Envelope<TodoEvent<Todo>>) -> Hash {
        let name = seal_hash(&envelope);
        let mut objects = self.dag.objects().clone();
        objects.insert(name, envelope);
        self.dag = objects.into_iter().collect();
        name
    }

    /// The nodes, as the DAG places them: the only way to have one.
    pub(crate) fn nodes(&self) -> Vec<Chain> {
        self.dag.nodes().expect("closed under deps")
    }
}

/// Law 24: the same event written over two different views is two objects and
/// ONE candidate. The frontier names both, and the reading is one.
#[test]
fn agreeing_twins_are_one_candidate() {
    let mut p = Prodrome::new();
    let done = p.write(&[], mk_completed("alpha", at(1), "bob", "").expect("valid"));
    let dropped = p.write(&[], mk_cancelled("alpha", at(2), "bob", "").expect("valid"));
    let reopened = mk_reopened("alpha", at(3), "bob", "").expect("valid");
    let one = p.write(&[&done], reopened.clone());
    let two = p.write(&[&dropped], reopened.clone());
    assert_ne!(one, two, "twins are two objects");

    let state = fold(&p.nodes());
    let (_, stream) = state.entities().next().expect("alpha");
    let registers = prodrome::fold::read(stream, None, &roster());
    let mut twins = vec![one, two];
    twins.sort();
    assert_eq!(registers.state.names(), twins, "both are in the frontier");
    assert_eq!(registers.state.candidates().len(), 1, "one candidate");
    assert_eq!(registers.outcomes(), [None].into(), "and it reads open");

    let genesis = Some(p.genesis);
    assert_eq!(
        deps_for(&state, &genesis, &reopened).expect("no register here is inflationary"),
        twins
    );
    let rows =
        view::entries(&p.nodes(), &prodrome::fpl::Library::new(), at(9), &roster()).expect("folds");
    let [row] = &rows[..] else { panic!("one todo") };
    assert_eq!(row.genesis, genesis);
    assert!(row.is_open());
    assert_eq!(row.conflicts[&Kind::State], twins);
}

/// Law 21's footing: a change's deps are its own todo's heads, whatever
/// else the prodrome holds.
#[test]
fn deps_name_one_todo() {
    let mut p = Prodrome::new();
    let alpha = p.write(&[], mk_completed("alpha", at(1), "bob", "").expect("valid"));
    let state = fold(&p.nodes());
    let genesis = Some(p.genesis);
    let beta = mk_completed("beta", at(2), "bob", "").expect("valid");
    assert!(deps_for(&state, &genesis, &beta)
        .expect("no register here is inflationary")
        .is_empty());
    let again = mk_reopened("alpha", at(2), "bob", "").expect("valid");
    assert_eq!(
        deps_for(&state, &genesis, &again).expect("no register here is inflationary"),
        std::slice::from_ref(&alpha)
    );
    let tended = prodrome::event::mk_tended("alpha", at(2), "bob", "").expect("valid");
    assert_eq!(
        deps_for(&state, &genesis, &tended).expect("no register here is inflationary"),
        [alpha],
        "a tending supersedes nothing, and rests on what its writer saw"
    );
    assert!(
        deps_for(&state, &None, &again)
            .expect("no register here is inflationary")
            .is_empty(),
        "another prodrome's frontier is not mine"
    );
}

/// SPEC §3 and §6.6: a signature is not a write to the entity, so the
/// entity's ancestry does not pass through it to the write that it signs. A
/// change that names only the signature supersedes nothing, and `verify` reports the dep. A change that rests on `deps_for`
/// supersedes the signed write.
#[test]
fn a_signature_is_no_path_to_the_signed_write() {
    let mut p = Prodrome::new();
    let older = p.write(&[], mk_completed("alpha", at(1), "bob", "").expect("valid"));
    let secret = Secret::new(&"11".repeat(32)).expect("a seed");
    let signature = p.hold(Envelope::Signed(secret.sign(&older)));
    let newer = mk_reopened("alpha", at(2), "bob", "").expect("valid");
    let frontier = |p: &Prodrome| {
        let state = fold(&p.nodes());
        let (_, stream) = state.entities().next().expect("alpha");
        prodrome::fold::read(stream, None, &roster()).state.names()
    };
    let genesis = Some(p.genesis);
    let deps =
        deps_for(&fold(&p.nodes()), &genesis, &newer).expect("no register here is inflationary");
    assert_eq!(deps, std::slice::from_ref(&older));

    let mut beside = Prodrome {
        genesis: p.genesis,
        dag: p.dag.clone(),
    };
    let on_signature = beside.write(&[&signature], newer.clone());
    let mut both = vec![older, on_signature];
    both.sort();
    assert_eq!(frontier(&beside), both);
    assert!(beside.dag.verify(&Everything).contains(&Finding::Foreign {
        change: on_signature,
        dep: signature,
    }));

    let on_write = p.write(&[&older], newer);
    assert_eq!(frontier(&p), [on_write]);
}

/// A MIXED STORE READS ONE TODO AS ONE STREAM. A legacy chain, and a change
/// written into it after 0.9, naming the legacy root as its genesis: the
/// change is in the legacy prodrome, which nothing in its own bytes says, so
/// only the DAG can place it. Folded through the DAG, the todo is one
/// stream of three writes, the change descending from both legacy ones, and
/// there is no second prodrome to split it into.
#[test]
fn a_mixed_store_folds_a_todo_as_one_stream() {
    let root = mk_sealed(
        None,
        mk_created("alpha", at(1), "writer", "", "").expect("valid"),
    );
    let root_name = seal_hash(&root);
    let done = mk_sealed(
        Some(root_name),
        mk_completed("alpha", at(2), "writer", "").expect("valid"),
    );
    let done_name = seal_hash(&done);
    let reopened = Envelope::Change(
        mk_change(
            root_name,
            vec![done_name],
            mk_reopened("alpha", at(3), "writer", "").expect("valid"),
        )
        .expect("a change"),
    );
    let reopened_name = seal_hash(&reopened);
    let dag: Dag<TodoEvent<Todo>> = [
        (root_name, root),
        (done_name, done),
        (reopened_name, reopened),
    ]
    .into_iter()
    .collect();
    let nodes = dag.nodes().expect("closed under parents");
    assert!(nodes.iter().all(|node| node.genesis().is_none()));
    let state = fold(&nodes);
    assert_eq!(state.prodromes().keys().collect::<Vec<_>>(), vec![&None]);
    let todo = TodoId::new("alpha").expect("valid");
    let stream: Vec<&Hash> = state.prodromes()[&None][&todo]
        .iter()
        .map(|stamp| &stamp.name)
        .collect();
    assert_eq!(stream, vec![&root_name, &done_name, &reopened_name]);
    assert!(state.descends(&reopened_name, &root_name));
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 167: an `EffectsRevised` prints and parses back to itself, for both
    /// variants of its effects, the empty map included.
    #[test]
    fn effects_revised_prints_and_parses_back(effects in an_effects()) {
        let event: TodoEvent<Todo> =
            mk_effects_revised("alpha", at(1), "bob", effects, "why").expect("valid");
        let envelope = mk_sealed(None, event);
        let parsed = parse_envelope::<TodoEvent<Todo>>(&Default::default(), &canonical_envelope(&envelope))
            .expect("a canonical print parses");
        prop_assert_eq!(parsed, envelope);
    }
}

/// Law 168: a todo whose effects register has two heads reads both as its
/// candidates, and a todo that no `EffectsRevised` wrote reads the one
/// candidate `Effects::default()`, an empty `Open`.
#[test]
fn concurrent_effects_are_both_candidates() {
    let level = |value| Level::new(value).expect("in [0, 1]");
    let moves = |value| Effects::Open {
        moves: [(
            TodoId::new("beta").expect("valid"),
            Move {
                bound: Bound::AtLeast {
                    level: level(value),
                },
                likelihood: Likelihood::CERTAIN,
            },
        )]
        .into(),
    };
    let mut p = Prodrome::new();
    let written = p.write(
        &[],
        mk_created("alpha", at(1), "bob", "", "").expect("valid"),
    );
    let one = p.write(
        &[&written],
        mk_effects_revised("alpha", at(2), "bob", moves(0.5), "").expect("valid"),
    );
    let two = p.write(
        &[&written],
        mk_effects_revised("alpha", at(3), "bob", moves(1.0), "").expect("valid"),
    );
    let mut heads = vec![one, two];
    heads.sort();

    let state = fold(&p.nodes());
    let (_, stream) = state.entities().next().expect("alpha");
    let registers = prodrome::fold::read(stream, None, &Everything);
    assert_eq!(registers.effects.names(), heads);
    let candidates = registers.effects_in_force();
    assert_eq!(candidates.len(), 2);
    assert!(candidates.contains(&moves(0.5)) && candidates.contains(&moves(1.0)));
    let rows = view::entries(
        &p.nodes(),
        &prodrome::fpl::Library::new(),
        at(9),
        &Everything,
    )
    .expect("folds");
    let [row] = &rows[..] else { panic!("one todo") };
    assert_eq!(row.conflicts[&Kind::Effects], heads);
    assert_eq!(
        row.reading.effects.len(),
        2,
        "the row shows both candidates"
    );

    let mut quiet = Prodrome::new();
    quiet.write(
        &[],
        mk_created("alpha", at(1), "bob", "", "").expect("valid"),
    );
    let state = fold(&quiet.nodes());
    let (_, stream) = state.entities().next().expect("alpha");
    let registers = prodrome::fold::read(stream, None, &Everything);
    assert_eq!(registers.effects_in_force(), [Effects::default()]);
}

/// The registers whose vectors a file holds: the closed set of the files that
/// `read_vectors` reads.
#[derive(Clone, Copy)]
pub(crate) enum Vectors {
    Effects,
    Entries,
}

impl Vectors {
    fn file(self) -> &'static str {
        match self {
            Vectors::Effects => "effects.py",
            Vectors::Entries => "entries.py",
        }
    }

    /// The prints of the candidates that `registers` reads for the register,
    /// sorted.
    fn candidates(self, registers: &prodrome::fold::Registers<'_, Todo>) -> Vec<String> {
        let mut printed: Vec<String> = match self {
            Vectors::Effects => registers
                .effects_in_force()
                .iter()
                .map(|effects| prodrome::literal::print_literal(&effects.to_value()))
                .collect(),
            Vectors::Entries => registers
                .entries_in_force()
                .iter()
                .map(|entry| {
                    prodrome::literal::print_literal(&Value::call(
                        "Entry",
                        vec![
                            prodrome::event::field("id", Value::str(entry.id.to_hex())),
                            prodrome::event::field("kind", Value::str(entry.kind.as_str())),
                            prodrome::event::field("words", Value::str(entry.words.as_str())),
                        ],
                    ))
                })
                .collect(),
        };
        printed.sort();
        printed
    }
}

/// The rows of a vector file: each print row parses to its canonical print,
/// or is refused in a word of the file; each fold row reads, at its moment,
/// the candidates of the file for the register of the file.
pub(crate) fn read_vectors(which: Vectors) {
    let data = vectors(which.file());
    let vocabulary = prodrome::todo::TodoVocabulary::default();
    for row in each(&data, "prints") {
        let why = text_at(row, "why");
        let parsed =
            prodrome::event::parse_event::<TodoEvent<Todo>>(&vocabulary, text_at(row, "text"));
        match (maybe_text(field(row, "canonical")), parsed) {
            (Some(canonical), Ok(event)) => {
                assert_eq!(prodrome::event::canonical(&event), canonical, "{why}");
                assert_eq!(maybe_text(field(row, "says")), None, "{why}");
            }
            (None, Err(refusal)) => {
                if let Some(word) = maybe_text(field(row, "says")) {
                    assert!(refusal.to_string().contains(word), "{why}: {refusal}");
                }
            }
            (Some(_), Err(refusal)) => panic!("{why}: refused: {refusal}"),
            (None, Ok(_)) => panic!("{why}: parsed, and the file expects a refusal"),
        }
    }
    for row in each(&data, "folds") {
        let why = text_at(row, "why");
        let mut p = Prodrome::new();
        let mut names = Vec::new();
        for write in each(row, "events") {
            let event = prodrome::event::parse_event::<TodoEvent<Todo>>(
                &vocabulary,
                text_at(write, "event"),
            )
            .unwrap_or_else(|refusal| panic!("{why}: {refusal}"));
            let deps: Vec<&Hash> = each(write, "deps")
                .iter()
                .map(|index| &names[usize::try_from(integer(index)).expect("an index")])
                .collect();
            let name = p.write(&deps, event);
            names.push(name);
        }
        let state = fold(&p.nodes());
        let (_, stream) = state.entities().next().expect("alpha");
        let at = instant_of(moment_at(row, "at"));
        let registers = prodrome::fold::read(stream, Some(at), &Everything);
        assert_eq!(
            which.candidates(&registers),
            strings(row, "candidates"),
            "{why}"
        );
    }
}

/// Laws 167 and 168, on `conformance/effects.py`.
#[test]
fn the_effects_vectors_read_as_frozen() {
    read_vectors(Vectors::Effects);
}
