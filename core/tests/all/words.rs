//! Law 122: a later `define` of a name changes no reading of a call that
//! exists (SPEC §6, "The registers of a name"; `docs/design-kernel-definitions.md`,
//! section 4).
//!
//! Two writers, each with a replica of one store of todos with
//! definitions, run a script of three kinds of step: a `Defined` of a name,
//! a write of a todo's price as a call by name, and a sync of one replica
//! into the other. A write by name resolves the name as the command line's
//! `--call NAME` does: through the names of the writer's replica under the
//! reader's policy ([`Names::read`]), and it writes the call only where the
//! name reads one body. The call then holds the hash of that body.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use prodrome::composed::{self, Composed};
use prodrome::definitions::mk_defined;
use prodrome::event::{
    canonical_envelope, mk_spec_revised, seal_hash, Actor, Envelope, Hash, Name,
};
use prodrome::fpl::{self, mk_flat};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::names::{Names, Reads};
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::registers::Node;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::sides::Sided;
use prodrome::store::{sync, MemoryStore, Replica, Sender};
use prodrome::term::{mk_call, Argument, Body, Sort, Term, TermF};
use prodrome::view;
use prodrome::words::{calls, Spoken};
use proptest::prelude::*;

use crate::common::calls::library;

type Kept = Composed<Todo>;

/// The names that the writers define.
const NAMES: [&str; 2] = ["p", "q"];
/// The todos whose price a writer writes.
const TODOS: [&str; 3] = ["a", "b", "c"];
/// The writers' actors: `triage` is untrusted under the reading's policy,
/// so its `Defined` is a claim.
const ACTORS: [&str; 3] = ["ada", "ben", "triage"];
/// The days at which every reading is compared.
const DAYS: [u32; 4] = [1, 9, 17, 27];

fn policy() -> Untrusted {
    Untrusted::of([Actor::new("triage").expect("an actor")])
}

/// One step of a script.
#[derive(Debug, Clone)]
enum Step {
    /// The writer `who` defines `NAMES[name]` as the body `body` of
    /// [`bodies`], as the actor `ACTORS[actor]`.
    Define {
        who: usize,
        actor: usize,
        name: usize,
        body: usize,
    },
    /// The writer `who` prices `TODOS[todo]` as a call of `NAMES[name]`,
    /// with arguments drawn from `seed`.
    Call {
        who: usize,
        todo: usize,
        name: usize,
        seed: u8,
    },
    /// Every object of the replica `from` is sent to the other.
    Sync { from: usize },
}

/// The bodies that a writer defines: one of each sort, and calls of `not`.
fn bodies() -> Vec<Body> {
    let lib = library();
    vec![
        lib.identity.clone(),
        lib.not.clone(),
        lib.shift.clone(),
        lib.refer.clone(),
        lib.unit.clone(),
        lib.family[1].clone(),
    ]
}

fn a_step() -> impl Strategy<Value = Step> {
    prop_oneof![
        2 => (0..2usize, 0..ACTORS.len(), 0..NAMES.len(), 0..bodies().len())
            .prop_map(|(who, actor, name, body)| Step::Define { who, actor, name, body }),
        3 => (0..2usize, 0..TODOS.len(), 0..NAMES.len(), any::<u8>())
            .prop_map(|(who, todo, name, seed)| Step::Call { who, todo, name, seed }),
        1 => (0..2usize).prop_map(|from| Step::Sync { from }),
    ]
}

fn day(n: usize) -> Datetime {
    let n = u32::try_from(n).expect("a short script");
    Datetime::new(2027, 1, 1 + n, 9, 0, 0, 0).expect("a day of January")
}

/// Two replicas that hold one genesis.
fn replicas() -> [MemoryStore<Kept>; 2] {
    let genesis: Envelope<Kept> =
        Envelope::Genesis(mk_genesis("words", &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let print = canonical_envelope(&genesis).into_bytes();
    let one = || {
        let memory = MemoryStore::at(composed::vocabulary().expect("the schemas compose"));
        memory
            .receive(
                [name.clone()].into(),
                &|held| (*held == name).then(|| print.clone()),
                Sender::Stranger,
            )
            .expect("receives its genesis");
        memory
    };
    [one(), one()]
}

fn nodes(replica: &MemoryStore<Kept>) -> Vec<Node<Kept>> {
    replica
        .held()
        .expect("reads")
        .dag
        .nodes()
        .expect("a history")
}

/// One argument of the sort `sort`, drawn from `seed`.
fn argument(sort: Sort, seed: u8) -> Argument<Term> {
    let unit = f64::from(seed % 11) / 10.0;
    match sort {
        Sort::Term if seed % 3 == 0 => {
            Argument::Term(fpl::mk_ref(TODOS[usize::from(seed) % 3].to_owned()).expect("a ref"))
        }
        Sort::Term => Argument::Term(mk_flat(unit).expect("a unit")),
        Sort::Unit | Sort::Real => Argument::Number(unit),
        Sort::Instant => Argument::At(fpl::instant_of(day(usize::from(seed % 20)))),
        Sort::Span => Argument::Span(fpl::Delta::hours(i64::from(seed % 48) - 24)),
        Sort::Entity => Argument::Entity(TODOS[usize::from(seed) % 3].to_owned()),
    }
}

/// What each row of the replica reads at each day of [`DAYS`]: a value, or
/// `None` where it does not link; and each row's stream.
type Reading = BTreeMap<String, (Vec<Option<Option<f64>>>, Vec<Hash>)>;

fn reading(replica: &MemoryStore<Kept>) -> Reading {
    let (todos, bodies) = Kept::sides(nodes(replica));
    let mut out: Reading = BTreeMap::new();
    for (index, at) in DAYS.iter().enumerate() {
        let at = Datetime::new(2027, 1, *at, 12, 0, 0, 0).expect("a day");
        for row in view::entries(&todos, &bodies, at, &policy()).expect("folds") {
            let entry = out
                .entry(row.key.as_str().to_owned())
                .or_insert_with(|| (vec![None; DAYS.len()], row.stream.clone()));
            entry.0[index] = row.value().ok();
        }
    }
    out
}

/// Where the step wrote no todo event that the replica holds, so that each
/// row keeps its stream: each row of `before` reads in `after` what it read
/// in `before`, at each day where it linked in `before`. Where the step
/// brought a todo event, `None`: a row that reads that todo can change.
fn kept(before: &Reading, after: &Reading, step: &Step) -> Option<Result<(), TestCaseError>> {
    let streams = |reading: &Reading| -> Vec<(String, Vec<Hash>)> {
        reading
            .iter()
            .map(|(todo, (_, stream))| (todo.clone(), stream.clone()))
            .collect()
    };
    if streams(before) != streams(after) {
        return None;
    }
    let check = || {
        for (todo, (read, _)) in before {
            let now = &after[todo].0;
            for (day, (was, is)) in DAYS.iter().zip(read.iter().zip(now)) {
                if was.is_some() {
                    prop_assert_eq!(was, is, "{:?}: {} on day {}", step, todo, day);
                }
            }
        }
        Ok(())
    };
    Some(check())
}

/// The word of each call of each row's spec is the name whose register
/// reads the call's body alone, and the hash where no name does.
fn spoken(replica: &MemoryStore<Kept>, names: &Names) -> Result<(), TestCaseError> {
    let (todos, bodies) = Kept::sides(nodes(replica));
    let at = Datetime::new(2027, 1, 27, 12, 0, 0, 0).expect("a day");
    for row in view::entries(&todos, &bodies, at, &policy()).expect("folds") {
        let named = names.of(&prodrome::fold::prodrome_of(row.genesis.as_ref()));
        for hash in calls(row.spec()) {
            let word = Spoken { hash, named }.to_string();
            let alone = NAMES
                .iter()
                .find(|name| {
                    named.reads(&Name::new("name", **name).expect("a name"))
                        == Some(&Reads::One(hash.clone()))
                })
                .map(|name| (*name).to_owned());
            match alone {
                Some(name) => prop_assert_eq!(&word, &name),
                None => prop_assert!(word.starts_with('#') || word.ends_with('?'), "{}", word),
            }
        }
    }
    Ok(())
}

/// The `Defined` events that a script appended to a replica where a row
/// already linked, over every run: each is a step that the law checks.
static REDEFINED: AtomicUsize = AtomicUsize::new(0);

fn run(script: &[Step]) -> Result<(), TestCaseError> {
    let replicas = replicas();
    let all = bodies();
    for (n, step) in script.iter().enumerate() {
        let at = day(n);
        let before = [reading(&replicas[0]), reading(&replicas[1])];
        match step {
            Step::Define {
                who,
                actor,
                name,
                body,
            } => {
                let event = mk_defined(
                    Name::new("name", NAMES[*name]).expect("a name"),
                    at,
                    Actor::new(ACTORS[*actor]).expect("an actor"),
                    all[*body].clone(),
                    "",
                );
                if before[*who]
                    .values()
                    .any(|(read, _)| read.iter().any(Option::is_some))
                {
                    REDEFINED.fetch_add(1, Ordering::Relaxed);
                }
                replicas[*who]
                    .append(Both::of(Side::Right(event)))
                    .expect("appends");
            }
            Step::Call {
                who,
                todo,
                name,
                seed,
            } => {
                let held = nodes(&replicas[*who]);
                let names = Kept::names(&held, &policy());
                let (_, library) = Kept::sides(held);
                let word = Name::new("name", NAMES[*name]).expect("a name");
                let Some((home, named)) = names.iter().next() else {
                    continue;
                };
                let Some(Reads::One(hash)) = named.reads(&word) else {
                    // The command line refuses a name that reads no body,
                    // or two.
                    continue;
                };
                let bodies = &library[home];
                let body = bodies.get(hash).expect("a name reads a held body");
                let args = body
                    .sorts()
                    .iter()
                    .enumerate()
                    .map(|(index, sort)| {
                        argument(*sort, seed.wrapping_add(u8::try_from(index).expect("few")))
                    })
                    .collect();
                let Ok(call) = mk_call(bodies, hash.clone(), args) else {
                    continue;
                };
                let holds = match call.out() {
                    TermF::Call { definition, .. } => definition == hash,
                    TermF::Kernel(_) | TermF::Ref { .. } => false,
                };
                prop_assert!(holds, "a call by name holds the hash that the name reads");
                let event =
                    mk_spec_revised(TODOS[*todo], at, ACTORS[*who], call, "").expect("a revise");
                replicas[*who]
                    .append(Both::of(Side::Left(event)))
                    .expect("appends");
            }
            Step::Sync { from } => {
                sync(&replicas[*from], &replicas[1 - from], Sender::Stranger).expect("syncs");
            }
        }
        for (index, replica) in replicas.iter().enumerate() {
            let after = reading(replica);
            match (step, kept(&before[index], &after, step)) {
                (_, Some(held)) => held?,
                (Step::Define { .. }, None) => {
                    return Err(TestCaseError::fail(format!(
                        "{step:?} changed the stream of a todo"
                    )))
                }
                (Step::Call { .. } | Step::Sync { .. }, None) => {}
            }
            let names = Kept::names(&nodes(replica), &policy());
            spoken(replica, &names)?;
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 122: a later `Defined` of a name changes no reading of a call
    /// that exists. After every step of a script of `Defined` events by two
    /// writers, writes of calls by name and syncs in any order, each row of
    /// each replica whose stream the step did not change reads, at every
    /// day where it linked before the step, the value that it read before
    /// it; a call by name holds the hash that the name read at the write;
    /// and the word of each call is the name that reads its body alone.
    /// The law is over sequences, so it runs at 20,000 cases before a
    /// change to names is ready.
    #[test]
    fn a_later_define_changes_no_reading_of_a_call(
        script in prop::collection::vec(a_step(), 1..16)
    ) {
        run(&script)?;
    }
}

/// Law 122 over 20,000 scripts, run once before a change to names is
/// ready: `cargo test --release -p prodrome-core --test all
/// words::a_long_run -- --ignored --nocapture`. It prints how many
/// `Defined` events arrived where a row already linked.
#[test]
#[ignore = "run once before a change to names is ready"]
fn a_long_run_of_later_defines() {
    let mut runner = proptest::test_runner::TestRunner::new(crate::common::cases::cases(20_000));
    let scripts = prop::collection::vec(a_step(), 1..16);
    if let Err(failure) = runner.run(&scripts, |script| run(&script)) {
        panic!("{failure}");
    }
    let redefined = REDEFINED.load(Ordering::Relaxed);
    println!("{redefined} Defined events arrived where a row linked");
    assert!(redefined > 0, "no Defined arrived after a call linked");
}
