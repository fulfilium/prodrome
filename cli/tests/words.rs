//! Law 122: a later definition of a name changes no reading of a call, and
//! the names change only the words (SPEC §4, "A call by name", and §6,
//! "The registers of a name").
//!
//! Two writers, each with a replica of one store of todos with definitions
//! (the prodrome `G`), and a third replica of another prodrome `H` that
//! defines the same words with other bodies, run a script of steps: a
//! `Defined` of a word, read by `define`'s own reader of a body
//! ([`body_of`]), so that a body can call a word; a write of a todo's price
//! as a call by word, built by `--call`'s own function ([`Stated::call`])
//! under the writer's policy; and a sync of one replica into another. The
//! first writer trusts every writer but `triage`, the second trusts every
//! writer. Only `triage` defines words untrusted, and nobody but `ada` and
//! `ben` writes a todo, so the two policies differ in the words alone.

use std::collections::BTreeMap;

use prodrome::composed::{self, Composed};
use prodrome::definitions::mk_defined;
use prodrome::event::{canonical_envelope, mk_spec_revised, seal_hash, Actor, Envelope, Hash};
use prodrome::fold::sole::Only;
use prodrome::fold::{prodrome_of, read, specs, Product};
use prodrome::fpl::{self, Prodrome, Stores};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::names::{Head, Names, Reads};
use prodrome::policy::{Policy, Untrusted};
use prodrome::reference::Todo;
use prodrome::registers::{fold, Node};
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::sides::Sided;
use prodrome::store::{sync, MemoryStore, Replica, Sender};
use prodrome::term::{Sort, TermF};
use prodrome::view;
use prodrome::word::Word;
use prodrome::words::{calls, Words};
use prodrome_cli::define::body_of;
use prodrome_cli::price::{Named, Stated, Target};
use proptest::prelude::*;

#[path = "../../core/tests/common/cases.rs"]
mod cases;

type Kept = Composed<Todo>;

/// The words that the writers define. The last is 64 lowercase hex
/// characters that start with a letter: an identifier that reads as a hash,
/// which is no word.
const WORDS: [&str; 3] = [
    "p",
    "q",
    "f3132cef89edd0dd0bc5886b908fc49c055e31fa5849162aa4abef3878eca23f",
];
/// The todos whose price a writer writes.
const TODOS: [&str; 3] = ["a", "b", "c"];
/// The actors of a `Defined`. `triage` is untrusted under the first policy.
const DEFINERS: [&str; 3] = ["ada", "ben", "triage"];
/// The actors of a todo write, one for each writer.
const WRITERS: [&str; 2] = ["ada", "ben"];
/// The days of January 2027 at which every reading is compared.
const DAYS: [u32; 4] = [3, 11, 19, 29];

/// The bodies that a writer defines: one of each sort, and calls of the
/// words `p` and `q`, which `define` resolves when it reads the body.
const BODIES: [&str; 7] = [
    "Arg(index=0, sort='term')",
    "Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))",
    "Shift(delta=Arg(index=0, sort='span'), term=Arg(index=1, sort='term'))",
    "Ref(todo=Arg(index=0, sort='entity'))",
    "Least(terms=(Flat(value=Arg(index=0, sort='unit')), After(event=Arg(index=1, sort='entity'), anchor=Arg(index=2, sort='instant'), term=Flat(value=0.5), pending=Flat(value=0.25), needs=None)))",
    "Call(definition='p', args=(Arg(index=0, sort='term'),))",
    "Call(definition='q', args=(Call(definition='q', args=(Arg(index=0, sort='term'),)),))",
];

/// The two policies of the readings: the first writer's and the second's.
fn policies() -> [Untrusted; 2] {
    [
        Untrusted::of([Actor::new("triage").expect("an actor")]),
        Untrusted::none(),
    ]
}

/// One step of a script.
#[derive(Debug, Clone)]
enum Step {
    /// The replica `who` (0 and 1 write `G`, 2 writes `H`) defines
    /// `WORDS[word]` as `BODIES[body]`, as `DEFINERS[actor]`, dated
    /// `back` days before the step.
    Define {
        who: usize,
        actor: usize,
        word: usize,
        body: usize,
        back: i64,
    },
    /// The writer `who` prices `TODOS[todo]` as a call of `WORDS[word]`,
    /// with arguments drawn from `seed`.
    Call {
        who: usize,
        todo: usize,
        word: usize,
        seed: u8,
    },
    /// Every object of the replica `from` is sent to the replica `to`.
    Sync { from: usize, to: usize },
}

fn a_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        3 => (0..3usize, 0..DEFINERS.len(), 0..WORDS.len(), 0..BODIES.len(), prop_oneof![Just(0i64), 1i64..12])
            .prop_map(|(who, actor, word, body, back)| Step::Define { who, actor, word, body, back }),
        5 => (0..2usize, 0..TODOS.len(), 0..WORDS.len(), any::<u8>())
            .prop_map(|(who, todo, word, seed)| Step::Call { who, todo, word, seed }),
        2 => (0..3usize, 0..3usize)
            .prop_filter("two replicas", |(from, to)| from != to)
            .prop_map(|(from, to)| Step::Sync { from, to }),
    ]
}

/// The instant of a step: noon of the 14th of January 2027 and one day
/// for each step, less `back` days.
fn day(n: usize, back: i64) -> Datetime {
    let base = fpl::parse_iso("2027-01-14T12:00:00").expect("an instant");
    let n = i64::try_from(n).expect("a short script");
    fpl::datetime_of(base + fpl::Delta::days(n - back)).expect("a day of the years 1 to 9999")
}

/// A replica that writes into the prodrome of `genesis`, and holds it.
fn replica(genesis: &Envelope<Kept>) -> MemoryStore<Kept> {
    let name = seal_hash(genesis);
    let print = canonical_envelope(genesis).into_bytes();
    let memory = MemoryStore::at(composed::vocabulary().expect("the schemas compose"))
        .in_genesis(name.clone());
    memory
        .receive(
            [name.clone()].into(),
            &|held| (*held == name).then(|| print.clone()),
            Sender::Stranger,
        )
        .expect("receives its genesis");
    memory
}

fn nodes(replica: &MemoryStore<Kept>) -> Vec<Node<Kept>> {
    replica
        .held()
        .expect("reads")
        .dag
        .nodes()
        .expect("a history")
}

/// The words of the prodrome `home` of `replica` under `policy`, as a
/// write reads them: the names, and a set of stores with its bodies.
fn reading(replica: &MemoryStore<Kept>, home: &Prodrome, policy: &Untrusted) -> (Names, Stores) {
    let all = nodes(replica);
    let names = Kept::names(&all, policy);
    let (_, library) = Kept::sides(all);
    let stores = Stores::new()
        .limited(Policy::<Kept>::limit(policy))
        .defining(home.clone(), library.get(home).cloned().unwrap_or_default());
    (names, stores)
}

/// The words of an argument of the sort `sort`, drawn from `seed`, as
/// `--arg` takes them.
fn argument(sort: Sort, seed: u8) -> String {
    let unit = f64::from(seed % 11) / 10.0;
    let todo = TODOS[usize::from(seed) % TODOS.len()];
    match sort {
        Sort::Term if seed % 3 == 0 => todo.to_owned(),
        Sort::Term => format!("{unit:?}"),
        Sort::Unit | Sort::Real => format!("{unit:?}"),
        Sort::Instant => fpl::iso(fpl::instant_of(day(usize::from(seed % 20), 0))),
        Sort::Span => format!("{}h", i64::from(seed % 48) - 24),
        Sort::Entity => todo.to_owned(),
    }
}

/// What each row of a replica reads at each day of [`DAYS`]: a value, or
/// `None` where it does not link; and its stream.
type Rows = BTreeMap<Row, (Vec<Option<Option<f64>>>, Vec<Hash>)>;

/// A row by its prodrome's genesis and its todo.
type Row = (Option<Hash>, String);

fn rows(replica: &MemoryStore<Kept>, policy: &Untrusted) -> Rows {
    let (todos, bodies) = Kept::sides(nodes(replica));
    let mut out: Rows = BTreeMap::new();
    for (index, at) in DAYS.iter().enumerate() {
        let at = Datetime::new(2027, 1, *at, 12, 0, 0, 0).expect("a day");
        for row in view::entries(&todos, &bodies, at, policy).expect("folds") {
            let entry = out
                .entry((row.genesis.clone(), row.key.as_str().to_owned()))
                .or_insert_with(|| (vec![None; DAYS.len()], row.stream.clone()));
            entry.0[index] = row.value().ok();
        }
    }
    out
}

fn streams(rows: &Rows) -> Vec<(&Row, &Vec<Hash>)> {
    rows.iter()
        .map(|(key, (_, stream))| (key, stream))
        .collect()
}

/// The words of the replica under `policy` are true of the names: the
/// stated words of each row's spec write the spec again; a word with `?`
/// is a name whose register reads the body among others; the name of a
/// `was … until` line once gave the body by a write that the policy binds;
/// and each name of a body of `G` is a word that `G` defines.
fn words_hold(
    replica: &MemoryStore<Kept>,
    home: &Prodrome,
    policy: &Untrusted,
) -> Result<(), TestCaseError> {
    let (names, stores) = reading(replica, home, policy);
    let named = names.of(home);
    let words = Words::of(&stores, home.clone(), named);
    let all = nodes(replica);
    let defined = fold(&Node::right(all.clone()));
    let streams = defined
        .prodromes()
        .iter()
        .find(|(genesis, _)| prodrome_of(genesis.as_ref()) == *home)
        .map(|(_, prodrome)| prodrome.clone())
        .unwrap_or_default();
    let (todos, _) = Kept::sides(all);
    let folded = fold(&todos);
    let at = fpl::instant_of(Datetime::new(2027, 1, 29, 12, 0, 0, 0).expect("a day"));
    for (genesis, prodrome) in folded.prodromes() {
        if prodrome_of(genesis.as_ref()) != *home {
            continue;
        }
        for (_, candidates) in specs(prodrome, at, policy) {
            for spec in &candidates {
                if let Some(stated) = Stated::of_term(spec, &words) {
                    let said = stated.to_string();
                    let mut parts = said.split(' ').skip(1);
                    let callee = parts.next().expect("a callee").to_owned();
                    let args: Vec<String> = parts
                        .collect::<Vec<_>>()
                        .chunks(2)
                        .map(|pair| pair[1].to_owned())
                        .collect();
                    let again = Stated::call(&callee, &args, &words, &mut here)
                        .map_err(|why| TestCaseError::fail(format!("{said}: {why}")))?;
                    prop_assert_eq!(&again.term().expect("a term"), spec, "{}", said);
                }
                for hash in calls(spec) {
                    match named.head(hash) {
                        Head::Name(word) => {
                            prop_assert_eq!(named.reads(word), Some(&Reads::One(hash.clone())));
                        }
                        Head::InConflict(word) => match named.reads(word) {
                            Some(Reads::Conflict(hashes)) => prop_assert!(hashes.contains(hash)),
                            other => prop_assert!(false, "{} reads {:?}", word, other),
                        },
                        Head::Unnamed => {}
                    }
                    let naming = named.naming(hash);
                    if let Some((word, _)) = naming.was {
                        let stream = &streams[word];
                        let gave = stream.iter().any(|stamp| {
                            stamp.event.body().body().hash() == hash
                                && Policy::<prodrome::definitions::Definitions>::standing(
                                    policy,
                                    &stamp.name,
                                    &stamp.event,
                                )
                                .binds()
                        });
                        prop_assert!(gave, "{} never gave {}", word, hash);
                    }
                    for word in naming
                        .names
                        .iter()
                        .chain(naming.conflicts.iter().map(|(w, _)| w))
                    {
                        prop_assert!(streams.contains_key(*word), "{} is no word of G", word);
                        prop_assert!(!read(&streams[*word], None, policy).reading(Only).is_empty());
                    }
                }
            }
        }
    }
    Ok(())
}

/// The target of a value of `--arg` with no directory: a todo of the
/// prodrome, or of a store named by its genesis.
fn here(_: &'static str, _: &str, named: Named) -> Result<Target, prodrome_cli::Error> {
    match named {
        Named::Here(id) => Ok(Target::Here(id)),
        Named::Genesis(genesis, id) => Ok(Target::There(genesis, id)),
        Named::Dir(..) => Err(prodrome_cli::Error::usage("no directory")),
    }
}

fn run(script: &[Step]) -> Result<(), TestCaseError> {
    let geneses: [Envelope<Kept>; 2] = ["words", "other"]
        .map(|label| Envelope::Genesis(mk_genesis(label, &"0".repeat(32)).expect("a genesis")));
    let homes = geneses
        .clone()
        .map(|genesis| Prodrome::Genesis(seal_hash(&genesis)));
    let replicas = [
        replica(&geneses[0]),
        replica(&geneses[0]),
        replica(&geneses[1]),
    ];
    let home_of = |who: usize| if who < 2 { &homes[0] } else { &homes[1] };
    let policies = policies();
    for (n, step) in script.iter().enumerate() {
        let before: Vec<Rows> = replicas.iter().map(|r| rows(r, &policies[0])).collect();
        match step {
            Step::Define {
                who,
                actor,
                word,
                body,
                back,
            } => {
                let word = match Word::new("name", WORDS[*word]) {
                    Ok(word) => word,
                    Err(_) => {
                        // A text that reads as a hash is no word.
                        prop_assert!(Hash::new(WORDS[*word]).is_ok());
                        continue;
                    }
                };
                let policy = &policies[(*who).min(1)];
                let (names, stores) = reading(&replicas[*who], home_of(*who), policy);
                let words = Words::of(&stores, home_of(*who).clone(), names.of(home_of(*who)));
                let Ok((body, _)) = body_of(BODIES[*body], &words) else {
                    // `define` refuses a body that calls a word that names
                    // no one body.
                    continue;
                };
                let event = mk_defined(
                    word,
                    day(n, *back),
                    Actor::new(DEFINERS[*actor]).expect("an actor"),
                    body,
                    "",
                );
                replicas[*who]
                    .append(Both::of(Side::Right(event)))
                    .expect("appends");
            }
            Step::Call {
                who,
                todo,
                word,
                seed,
            } => {
                let policy = &policies[*who];
                let (names, stores) = reading(&replicas[*who], &homes[0], policy);
                let words = Words::of(&stores, homes[0].clone(), names.of(&homes[0]));
                let Ok(word) = Word::new("name", WORDS[*word]) else {
                    continue;
                };
                let Ok(hash) = names.of(&homes[0]).resolve(&word) else {
                    continue;
                };
                let Some(body) = words.bodies().get(hash) else {
                    continue;
                };
                let args: Vec<String> = body
                    .sorts()
                    .iter()
                    .enumerate()
                    .map(|(index, sort)| {
                        argument(*sort, seed.wrapping_add(u8::try_from(index).expect("few")))
                    })
                    .collect();
                let Ok(stated) = Stated::call(word.as_str(), &args, &words, &mut here) else {
                    continue;
                };
                let call = stated.term().expect("a term");
                let holds = match call.out() {
                    TermF::Call { definition, .. } => definition == hash,
                    TermF::Kernel(_) | TermF::Ref { .. } => false,
                };
                prop_assert!(holds, "a call by word holds the hash that the word names");
                let event = mk_spec_revised(TODOS[*todo], day(n, 0), WRITERS[*who], call, "")
                    .expect("a revise");
                replicas[*who]
                    .append(Both::of(Side::Left(event)))
                    .expect("appends");
            }
            Step::Sync { from, to } => {
                sync(&replicas[*from], &replicas[*to], Sender::Stranger).expect("syncs");
            }
        }
        for (index, replica) in replicas.iter().enumerate() {
            let under = [rows(replica, &policies[0]), rows(replica, &policies[1])];
            // The policies differ in the words alone: every number is equal.
            for (key, (read, _)) in &under[0] {
                prop_assert_eq!(
                    &under[1][key].0,
                    read,
                    "{:?}: {:?} under two policies",
                    step,
                    key
                );
            }
            // A step that brings no todo event changes no reading that linked.
            if streams(&before[index]) == streams(&under[0]) {
                for (key, (was, _)) in &before[index] {
                    for (day, (then, now)) in DAYS.iter().zip(was.iter().zip(&under[0][key].0)) {
                        if then.is_some() {
                            prop_assert_eq!(then, now, "{:?}: {:?} on day {}", step, key, day);
                        }
                    }
                }
            }
            for policy in &policies {
                words_hold(replica, home_of(index), policy)?;
            }
        }
    }
    Ok(())
}

/// The `Defined` events that the scripts wrote over every run, where a row
/// already linked: each is a step that the law checks.
static REDEFINED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn counted(script: &[Step]) -> Result<(), TestCaseError> {
    REDEFINED.fetch_add(
        script
            .iter()
            .filter(|step| matches!(step, Step::Define { .. }))
            .count(),
        std::sync::atomic::Ordering::Relaxed,
    );
    run(script)
}

proptest! {
    #![proptest_config(cases::cases(256))]

    /// Law 122: after every step of a script of definitions by three
    /// replicas of two prodromes, calls by word and syncs in any order,
    /// every number of every row at every day is the same under the two
    /// policies; each row of a replica that the step brought no todo event
    /// reads, at every day where it linked before the step, the value that
    /// it read before; a call by word holds the hash that the word named at
    /// the write; and the words of each reading are true of its names. The
    /// law is over sequences, so it runs at 20,000 cases before a change to
    /// names is ready.
    #[test]
    fn a_later_define_changes_no_reading_of_a_call(
        script in prop::collection::vec(a_step(), 4..24)
    ) {
        run(&script)?;
    }
}

/// Law 122 over 20,000 scripts, run once before a change to names is
/// ready: `cargo test --release -p prodrome-cli --test words -- --ignored
/// --nocapture`. It prints how many `Defined` steps the scripts held.
#[test]
#[ignore = "run once before a change to names is ready"]
fn a_long_run_of_later_defines() {
    let mut runner = proptest::test_runner::TestRunner::new(cases::cases(20_000));
    let scripts = prop::collection::vec(a_step(), 4..24);
    if let Err(failure) = runner.run(&scripts, |script| counted(&script)) {
        panic!("{failure}");
    }
    let defined = REDEFINED.load(std::sync::atomic::Ordering::Relaxed);
    println!("{defined} Defined steps over 20,000 scripts");
    assert!(defined > 0);
}
