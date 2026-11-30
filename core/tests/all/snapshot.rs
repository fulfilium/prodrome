//! A snapshot (SPEC §7.2, "A snapshot"; law 104): the function of one todo
//! over all of time, as one reading links it, written as a plain term with
//! no reference and no call.
//!
//! Two stores, `claims` and `items`. The store `claims` defines bodies and
//! prices its todos with references among them and with calls. The store
//! `items` prices its todos with qualified references into `claims`. A
//! snapshot of a todo of either store is taken at a drawn instant, through
//! both stores, and written in `items` as the price of the todo `snap`.
//! More writes follow, to both stores, in any order, with `Defined` events
//! and syncs between two replicas of `claims`.

use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::Duration;
use prodrome::composed::{self, Composed, ComposedVocabulary};
use prodrome::definitions::mk_defined;
use prodrome::event::{
    canonical, canonical_envelope, mk_completed, mk_created, mk_spec_revised, mk_tended,
    parse_event, seal_hash, Actor, Envelope, Hash, TodoEvent,
};
use prodrome::fold;
use prodrome::fpl::{
    self, instant_of, Closed, Env, Instant, Lack, Links, Node, Prodrome, Standing, Stores,
    Unsnapped,
};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::registers::{self, Node as Object};
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::sides::Sided;
use prodrome::store::{sync, MemoryStore, Replica, Sender};
use prodrome::term::{Body, KernelF, Term};
use prodrome::view;
use prodrome::word::Word;
use proptest::prelude::*;

use crate::common::calls::{a_call, library};
use crate::common::terms::a_spec_onto;
use crate::common::{a_draft_with, moment, Draft, ACTORS, TODOS, WINDOW};

type Kept = Composed<Todo>;

fn kept() -> ComposedVocabulary<Todo> {
    composed::vocabulary().expect("the reference payload composes with definitions")
}

/// A replica of the store `label`, which holds its genesis and nothing
/// else. Two replicas of one label hold one genesis.
fn replica(label: &str) -> (Hash, MemoryStore<Kept>) {
    let genesis: Envelope<Kept> =
        Envelope::Genesis(mk_genesis(label, &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let print = canonical_envelope(&genesis).into_bytes();
    let memory = MemoryStore::at(kept());
    memory
        .receive(
            [name.clone()].into(),
            &|held| (*held == name).then(|| print.clone()),
            Sender::Stranger,
        )
        .expect("receives its genesis");
    (name, memory)
}

/// The todos of `items`.
const ITEMS: [&str; 2] = ["item", "other"];

/// One member of the price of a todo of `items`: a number; a todo of
/// `claims`, read where it stands, a day earlier, after the completion of a
/// todo of `items`, from the last tending of a todo of `items`, or beneath
/// `n` offsets, so that the price nests as deep as a stored event holds and
/// some snapshots nest deeper once the link puts the claim's function in
/// place of the reference; or a todo of `items`. A store refuses a price
/// that nests deeper than it holds (law 126), so `n` is at most 123: the
/// offsets, the reference and a `Least` around them nest 126 levels.
#[derive(Debug, Clone)]
enum Member {
    Flat(f64),
    In(&'static str),
    Moved(&'static str),
    After(&'static str, &'static str),
    Recur(&'static str, &'static str),
    Deep(usize, &'static str),
    Here(&'static str),
}

fn a_member() -> impl Strategy<Value = Member> {
    let claim = || prop::sample::select(TODOS.to_vec());
    let item = || prop::sample::select(ITEMS.to_vec());
    prop_oneof![
        2 => (0.02f64..0.98).prop_map(Member::Flat),
        3 => claim().prop_map(Member::In),
        1 => claim().prop_map(Member::Moved),
        1 => (item(), claim()).prop_map(|(event, todo)| Member::After(event, todo)),
        1 => (item(), claim()).prop_map(|(tended, todo)| Member::Recur(tended, todo)),
        1 => (118usize..=123, claim()).prop_map(|(n, todo)| Member::Deep(n, todo)),
        1 => item().prop_map(Member::Here),
    ]
}

/// The price of a todo of `items`: one member, or the least of several.
fn an_item_price() -> impl Strategy<Value = Vec<Member>> {
    prop::collection::vec(a_member(), 1..4)
}

fn item_term(members: &[Member], claims: &Hash) -> Term {
    let claim = |todo: &str| {
        fpl::mk_ref_in(claims.as_str().to_owned(), todo.to_owned()).expect("a reference")
    };
    let pending = || fpl::mk_flat(0.4).expect("a fulfillment");
    let anchor = instant_of(moment(86_400));
    let term = |member: &Member| match member {
        Member::Flat(value) => fpl::mk_flat(*value).expect("a fulfillment"),
        Member::In(todo) => claim(todo),
        Member::Moved(todo) => fpl::mk_shift(Duration::days(-1), claim(todo)).expect("a shift"),
        Member::After(event, todo) => {
            fpl::mk_after((*event).to_owned(), anchor, claim(todo), pending(), None)
                .expect("an after")
        }
        Member::Recur(tended, todo) => {
            fpl::mk_recur((*tended).to_owned(), anchor, claim(todo), pending()).expect("a recur")
        }
        Member::Deep(n, todo) => (0..*n).fold(claim(todo), |inner, _| {
            fpl::mk_offset(0.0, inner).expect("within the bound")
        }),
        Member::Here(todo) => fpl::mk_ref((*todo).to_owned()).expect("a reference"),
    };
    match members {
        [one] => term(one),
        many => fpl::mk_least(many.iter().map(term).collect()).expect("a member"),
    }
}

/// The price of a todo of `claims`: a term whose references name todos of
/// `claims`, or a call over one, of any shape of [`a_call`].
fn a_claim_price() -> impl Strategy<Value = Term> {
    prop_oneof![
        3 => a_spec_onto(TODOS.to_vec()),
        1 => a_call(a_spec_onto(TODOS.to_vec()), TODOS.to_vec()),
    ]
}

/// The bodies that `claims` can define, by name.
fn bodies() -> Vec<(&'static str, Body)> {
    let lib = library();
    vec![
        ("identity", lib.identity.clone()),
        ("not", lib.not.clone()),
        ("shift", lib.shift.clone()),
        ("refer", lib.refer.clone()),
        ("unit", lib.unit.clone()),
    ]
}

fn defined(which: usize, at: Datetime) -> Kept {
    let (name, body) = bodies().swap_remove(which % 5);
    Both::of(Side::Right(mk_defined(
        Word::new("name", name).expect("a word"),
        at,
        Actor::new("ada").expect("an actor"),
        body,
        "",
    )))
}

fn todo(event: TodoEvent<Todo>) -> Kept {
    Both::of(Side::Left(event))
}

/// A write of `items`, to a todo that is not `snap`: a price, a
/// completion, or a tending, by `ada` or by the untrusted `triage`.
#[derive(Debug, Clone)]
enum ItemWrite {
    Price(&'static str, Vec<Member>),
    Done(&'static str),
    Tended(&'static str),
}

fn an_item_write() -> impl Strategy<Value = (ItemWrite, &'static str)> {
    (
        prop_oneof![
            4 => (prop::sample::select(ITEMS.to_vec()), an_item_price())
                .prop_map(|(todo, members)| ItemWrite::Price(todo, members)),
            1 => prop::sample::select(ITEMS.to_vec()).prop_map(ItemWrite::Done),
            1 => prop::sample::select(ITEMS.to_vec()).prop_map(ItemWrite::Tended),
        ],
        prop::sample::select(ACTORS.to_vec()),
    )
}

fn item_event((write, actor): &(ItemWrite, &str), at: Datetime, claims: &Hash) -> Kept {
    todo(match write {
        ItemWrite::Price(key, members) => {
            mk_spec_revised(key, at, actor, item_term(members, claims), "").expect("an event")
        }
        ItemWrite::Done(key) => mk_completed(key, at, actor, "").expect("an event"),
        ItemWrite::Tended(key) => mk_tended(key, at, actor, "").expect("an event"),
    })
}

/// One step after the snapshot.
#[derive(Debug, Clone)]
enum Step {
    /// The replica `0` or `1` of `claims` appends a write of a todo.
    Claim(usize, Draft, i64),
    /// The replica `0` or `1` of `claims` appends a `Defined`.
    Define(usize, usize, i64),
    /// `items` appends a write to a todo that is not `snap`.
    Item((ItemWrite, &'static str), i64),
    /// The replica `0` or `1` of `claims` syncs into the other.
    Sync(usize),
}

fn a_step() -> impl Strategy<Value = Step> {
    let at = 0i64..WINDOW;
    prop_oneof![
        4 => (0usize..2, a_draft_with(a_claim_price()), at.clone())
            .prop_map(|(who, draft, at)| Step::Claim(who, draft, at)),
        1 => (0usize..2, 0usize..5, at.clone()).prop_map(|(who, which, at)| Step::Define(who, which, at)),
        3 => (an_item_write(), at).prop_map(|(write, at)| Step::Item(write, at)),
        2 => (0usize..2).prop_map(Step::Sync),
    ]
}

/// A history: the writes of `claims` before the snapshot, with the bodies
/// that it defines first, the writes of `items`, the instant of the
/// snapshot, its source, whether the snapshot reads `claims` (`false` takes
/// it with `claims` absent), whether the policy trusts `triage`, and the
/// steps after it.
#[derive(Debug, Clone)]
struct History {
    defines: Vec<(usize, i64)>,
    claims: Vec<(Draft, i64)>,
    items: Vec<((ItemWrite, &'static str), i64)>,
    taken: i64,
    source: (bool, &'static str),
    through: bool,
    trusting: bool,
    steps: Vec<Step>,
}

fn a_history(steps: usize) -> impl Strategy<Value = History> {
    let at = 0i64..WINDOW;
    (
        prop::collection::vec((0usize..5, at.clone()), 0..4),
        prop::collection::vec((a_draft_with(a_claim_price()), at.clone()), 0..12),
        prop::collection::vec((an_item_write(), at.clone()), 0..6),
        at,
        prop_oneof![
            (Just(true), prop::sample::select(TODOS.to_vec())),
            (Just(false), prop::sample::select(ITEMS.to_vec())),
        ],
        prop::bool::weighted(0.8),
        any::<bool>(),
        prop::collection::vec(a_step(), 0..=steps),
    )
        .prop_map(
            |(defines, claims, items, taken, source, through, trusting, steps)| History {
                defines,
                claims,
                items,
                taken,
                source,
                through,
                trusting,
                steps,
            },
        )
}

/// The instants at which the readings are compared: a grid over the
/// window, and instants before and after it.
fn probes() -> Vec<Instant> {
    (-2..=62)
        .step_by(3)
        .map(|day| instant_of(moment(day * 86_400 + 3_600)))
        .collect()
}

fn nodes(store: &MemoryStore<Kept>) -> Vec<Object<Kept>> {
    store
        .held()
        .expect("held")
        .dag
        .nodes()
        .expect("a whole history")
}

/// The replicas `others` of `claims`, their objects joined, as the set of
/// stores that a reading at `at` reads beside `items` (none for a reading of
/// `items` alone).
fn others_at(others: &[&MemoryStore<Kept>], at: Datetime, policy: &Untrusted) -> Stores {
    let union: Vec<Object<Kept>> = others.iter().flat_map(|store| nodes(store)).collect();
    let (theirs, bodies) = Kept::sides(union);
    fold::stores(&registers::fold(&theirs), &bodies, instant_of(at), policy).expect("functions")
}

/// The set of stores that `items` reads at `at`, through `others`.
fn set(
    items: &MemoryStore<Kept>,
    others: &[&MemoryStore<Kept>],
    at: Datetime,
    policy: &Untrusted,
) -> Stores {
    let (mine, bodies) = Kept::sides(nodes(items));
    view::stores_with(&mine, &bodies, at, policy, &others_at(others, at, policy))
        .expect("functions")
}

/// The value of the row `snap` of `items` at the moment `at`, through
/// `others`.
fn snap_reads(
    items: &MemoryStore<Kept>,
    others: &[&MemoryStore<Kept>],
    at: Instant,
    policy: &Untrusted,
) -> Option<f64> {
    let at = fpl::datetime_of(at).expect("inside the years");
    let (mine, bodies) = Kept::sides(nodes(items));
    let rows = view::entries_with(&mine, &bodies, at, policy, &others_at(others, at, policy))
        .expect("folds");
    let row = rows
        .iter()
        .find(|row| row.key.as_str() == "snap")
        .expect("the row of the snapshot");
    row.value().expect("a snapshot always links")
}

fn close(one: Option<f64>, other: Option<f64>) -> bool {
    match (one, other) {
        (Some(x), Some(y)) => (x - y).abs() <= 1e-9,
        (x, y) => x == y,
    }
}

/// How many histories took a snapshot, and how many refused it.
static TAKEN: AtomicUsize = AtomicUsize::new(0);
/// The refusals by kind: on a loop, does not link, too deep, does not print,
/// nests deeper than a stored event holds.
static REFUSED: [AtomicUsize; 5] = [const { AtomicUsize::new(0) }; 5];
/// The snapshots taken with `claims` absent that report a lack.
static LACKED: AtomicUsize = AtomicUsize::new(0);

/// Law 104 over one history.
fn holds(history: &History) -> Result<(), TestCaseError> {
    let (claims, one) = replica("claims");
    let (_, two) = replica("claims");
    let (items_genesis, items) = replica("items");
    sync(&one, &two, Sender::Stranger).expect("syncs");
    let policy = if history.trusting {
        Untrusted::none()
    } else {
        Untrusted::of([Actor::new("triage").expect("an actor")])
    };
    // Every todo that a reference of the generator names is held, so that a
    // reference reads the todo and not `∅`.
    for key in TODOS {
        one.append(todo(
            mk_created(key, moment(0), "ada", key, "").expect("an event"),
        ))
        .expect("appends");
    }
    for (which, at) in &history.defines {
        one.append(defined(*which, moment(*at))).expect("appends");
    }
    for (draft, at) in &history.claims {
        one.append(todo(draft.at(moment(*at)))).expect("appends");
    }
    for (write, at) in &history.items {
        items
            .append(item_event(write, moment(*at), &claims))
            .expect("appends");
    }
    sync(&one, &two, Sender::Stranger).expect("syncs");

    // The snapshot, through both stores or through `items` alone, at the
    // moment `w`.
    let w = moment(history.taken);
    let through: &[&MemoryStore<Kept>] = if history.through { &[&one] } else { &[] };
    let read = set(&items, through, w, &policy);
    let node = match history.source {
        (true, key) => Node::new(Prodrome::Genesis(claims.clone()), key),
        (false, key) => Node::new(Prodrome::Genesis(items_genesis.clone()), key),
    };
    let mut links = Links::new(&read);
    let linked = links.link(&node);
    let env = read
        .member(&node.prodrome)
        .map_or_else(Env::new, |member| member.env.clone());
    let taken = match fpl::snapshot(&mut links, &node) {
        Ok(taken) => taken,
        Err(why) => {
            let kind = match &why {
                Unsnapped::OnLoop(_) => 0,
                Unsnapped::Unlinked(..) => 1,
                Unsnapped::TooDeep(_) => 2,
                Unsnapped::Unprintable(_) => 3,
                Unsnapped::Nests(_) => 4,
            };
            REFUSED[kind].fetch_add(1, Ordering::Relaxed);
            // A refusal names a stretch that has no closed term, or a term
            // that a smart constructor refuses.
            match &why {
                Unsnapped::OnLoop(stretch) => {
                    prop_assert!(matches!(linked.at(stretch.from), Standing::OnLoop));
                }
                Unsnapped::Unlinked(stretch, unknown) => {
                    prop_assert_eq!(linked.at(stretch.from), &Standing::Unknown(unknown.clone()));
                }
                Unsnapped::TooDeep(depth) => prop_assert!(*depth > prodrome::term::DEPTH),
                Unsnapped::Unprintable(_) => {}
                Unsnapped::Nests(nests) => prop_assert!(*nests > fpl::TERM_NESTING),
            }
            return Ok(());
        }
    };
    TAKEN.fetch_add(1, Ordering::Relaxed);
    // Each lack names `claims`, where the snapshot does not read it, and
    // there is none where it does: every todo that a reference names is
    // held.
    for (_, lack) in taken.lacks() {
        let named = matches!(lack, Lack::Store { store, .. } if *store == claims.as_str());
        prop_assert!(!history.through && named, "{:?}", lack);
    }
    if !taken.lacks().is_empty() {
        LACKED.fetch_add(1, Ordering::Relaxed);
    }
    prop_assert!(taken.reads().contains(&node));
    let term = taken.into_term();
    // The snapshot holds no reference and no call, prints, parses back to
    // the same term, and nests no deeper than a stored event holds.
    let closed = Closed::of(&term).expect("no reference and no call");
    prop_assert_eq!(fpl::parse_term(&fpl::print_term(&term)), Ok(term.clone()));
    prop_assert!(fpl::nesting(&term) <= fpl::TERM_NESTING);
    // It reads, against no environment, what the source read at `w`, at the
    // grid, at each knot of the term and one second before each.
    let mut instants: Vec<Instant> = probes();
    closed.cata(|layer: KernelF<()>| {
        if let KernelF::Piecewise(schedule) = &layer {
            for (knot, _) in schedule.knots() {
                instants.push(*knot);
                instants.push(*knot - Duration::seconds(1));
            }
        }
    });
    instants.sort();
    instants.dedup();
    let expected: Vec<Option<f64>> = instants
        .iter()
        .map(|t| fpl::fulfillment(&closed, *t, &Env::new()))
        .collect();
    for (t, snapshot) in instants.iter().copied().zip(&expected) {
        if let Standing::Term(source) = linked.at(t) {
            let source = fpl::fulfillment(source, t, &env);
            prop_assert!(
                close(*snapshot, source),
                "at {}: the snapshot reads {:?}, the source read {:?}: {}",
                fpl::iso(t),
                snapshot,
                source,
                fpl::print_term(&term)
            );
        }
    }

    // The snapshot is written in `items`, as the price of `snap` from `w`.
    let written = todo(mk_spec_revised("snap", w, "ada", term.clone(), "").expect("an event"));
    let print = canonical(&written);
    prop_assert_eq!(parse_event::<Kept>(&kept(), &print), Ok(written.clone()));
    items.append(written).expect("appends");

    let after: Vec<(Instant, Option<f64>)> = instants
        .into_iter()
        .zip(expected)
        .filter(|(t, _)| *t >= instant_of(w))
        .collect();
    let check = |items: &MemoryStore<Kept>,
                 one: &MemoryStore<Kept>,
                 two: &MemoryStore<Kept>,
                 step: usize|
     -> Result<(), TestCaseError> {
        let readers: [&[&MemoryStore<Kept>]; 4] = [&[one], &[two], &[one, two], &[]];
        for others in readers {
            for (t, value) in &after {
                let read = snap_reads(items, others, *t, &policy);
                prop_assert_eq!(
                    read,
                    *value,
                    "after step {}, through {} replicas of claims, at {}",
                    step,
                    others.len(),
                    fpl::iso(*t)
                );
            }
        }
        Ok(())
    };
    check(&items, &one, &two, 0)?;
    for (index, step) in history.steps.iter().enumerate() {
        let replicas = [&one, &two];
        match step {
            Step::Claim(who, draft, at) => {
                replicas[*who]
                    .append(todo(draft.at(moment(*at))))
                    .expect("appends");
            }
            Step::Define(who, which, at) => {
                replicas[*who]
                    .append(defined(*which, moment(*at)))
                    .expect("appends");
            }
            Step::Item(write, at) => {
                items
                    .append(item_event(write, moment(*at), &claims))
                    .expect("appends");
            }
            Step::Sync(from) => {
                sync(replicas[*from], replicas[1 - *from], Sender::Stranger).expect("syncs");
            }
        }
        check(&items, &one, &two, index + 1)?;
    }
    Ok(())
}

/// The steps after a snapshot of the histories of law 104.
const STEPS: usize = 8;

proptest! {
    #![proptest_config(crate::common::cases::cases(64))]

    /// Law 104 — A SNAPSHOT DOES NOT FOLLOW. Over two stores, `claims` with
    /// definitions, references among its todos and calls, and `items` with
    /// qualified references into `claims`: the snapshot of a todo of either
    /// store at a drawn instant `w`, through both stores, holds no
    /// reference and no call, prints, and parses back to the same term; it
    /// reads at every probed instant, against no environment, what the
    /// source read in the reading at `w` (law 13); written in `items` as the
    /// price of the todo `snap` from `w`, it reads that value at every
    /// probed instant from `w` on, after each later write to `claims` or to
    /// `items`, each `Defined` and each sync between two replicas of
    /// `claims`, in any order, through either replica, through both, and
    /// with no other store. A refusal names a stretch of the link on which
    /// the source is on a loop or does not link, or a term that a smart
    /// constructor refuses.
    #[test]
    fn a_snapshot_does_not_follow(history in a_history(STEPS)) {
        holds(&history)?;
    }
}

/// Law 104 over 20,000 histories, run once before a change to snapshots is
/// ready: `cargo test --release -p prodrome-core --test all
/// snapshot::a_long_run -- --ignored --nocapture`. It prints how many
/// histories took a snapshot and how many refused one.
#[test]
#[ignore = "run once before a change to snapshots is ready"]
fn a_long_run_of_snapshots() {
    // The file of this test, so that a failing seed is kept in its
    // regressions file, as `proptest!` keeps one.
    let config = proptest::test_runner::Config {
        source_file: Some(file!()),
        ..crate::common::cases::cases(20_000)
    };
    let mut runner = proptest::test_runner::TestRunner::new(config);
    let started = std::time::Instant::now();
    let result = runner.run(&a_history(STEPS), |history| holds(&history));
    if let Err(failure) = result {
        panic!("{failure}");
    }
    let refused = REFUSED
        .each_ref()
        .map(|count| count.load(Ordering::Relaxed));
    println!(
        "{} taken, {} of them with claims absent and a lack reported; refused: {} on a loop, {} that do not link, {} too deep, {} that do not print, {} that nest too deep; in {:.1} s",
        TAKEN.load(Ordering::Relaxed),
        LACKED.load(Ordering::Relaxed),
        refused[0],
        refused[1],
        refused[2],
        refused[3],
        refused[4],
        started.elapsed().as_secs_f64()
    );
}

// --- the three refusals that a term of the link can meet -----------------------

/// The smallest term whose compiled form does not print: a `Shift` of one
/// day back over a `Piecewise` whose knot is in the last day of the year
/// 9999. It prints, and `chain::compile` normalises its result, which moves
/// the knot one day later, into the year 10000. The snapshot compiles
/// without that normal form, so it is the term itself.
const LATE: &str = "Shift(delta=timedelta(days=-1), term=Piecewise(head=Flat(value=0.3), pieces=(Piece(at=datetime(9999, 12, 31, 12, 0, 0), term=Flat(value=0.7)),)))";

fn member(specs: &[(&str, Term)], env: Env) -> fpl::Member {
    fpl::Member {
        specs: specs
            .iter()
            .map(|(key, term)| ((*key).to_owned(), term.clone()))
            .collect(),
        env,
    }
}

fn genesis(n: u8) -> Hash {
    Hash::new(format!("{n:02x}").repeat(32)).expect("64 hex characters")
}

/// Law 104, the choice of the writer: the final normal form of
/// `chain::compile` can move an instant outside the years that the grammar
/// prints, so the snapshot compiles without it, and the term reads the
/// same at every instant. A node of another member is compiled with the
/// normal form when the link reads it (SPEC §7.2), so a snapshot of a todo
/// that reads it is refused, with the instant.
#[test]
fn a_snapshot_compiles_without_the_final_normal_form() {
    let late = fpl::parse_term(LATE).expect("a term");
    let compiled = prodrome::chain::compile(&Closed::of(&late).expect("closed"), &Env::new());
    assert_eq!(
        compiled.term().printable().map_err(|why| why.to_string()),
        Err("Piecewise instant must be a year in 1..=9999, got +10000-01-01T12:00:00".to_owned()),
        "the normal form moves the knot into the year 10000"
    );

    let claims = Prodrome::Genesis(genesis(1));
    let items = Prodrome::Genesis(genesis(2));
    let follows =
        fpl::mk_ref_in(genesis(1).as_str().to_owned(), "late".to_owned()).expect("a reference");
    let stores = Stores::new()
        .with(
            claims.clone(),
            member(&[("late", late.clone())], Env::new()),
        )
        .with(items.clone(), member(&[("follows", follows)], Env::new()));
    let mut links = Links::new(&stores);
    let taken = fpl::snapshot(&mut links, &Node::new(claims, "late")).expect("a snapshot");
    assert_eq!(
        fpl::print_term(taken.term()),
        LATE,
        "the snapshot is the term itself"
    );
    assert_eq!(
        fpl::snapshot(&mut links, &Node::new(items, "follows")),
        Err(Unsnapped::Unprintable(fpl::FplError(
            "Piecewise instant must be a year in 1..=9999, got +10000-01-01T12:00:00".to_owned()
        )))
    );
}

/// A compiled term can be deeper than the term that the link gives: an
/// `After` whose event has two candidates compiles to a `Least` of two
/// schedules, one level more. At the bound, the snapshot is refused with its
/// depth.
#[test]
fn a_snapshot_deeper_than_the_bound_is_refused_with_its_depth() {
    let at = |day: i64| crate::common::terms::moment(day * 24);
    let after = fpl::mk_after(
        "alpha".to_owned(),
        at(0),
        fpl::mk_flat(0.5).expect("a value"),
        fpl::mk_flat(0.2).expect("a value"),
        None,
    )
    .expect("an after");
    let deep = (0..prodrome::term::DEPTH - 1).fold(after, |term, _| {
        fpl::mk_offset(0.0, term).expect("within the bound")
    });
    assert_eq!(deep.depth(), prodrome::term::DEPTH);
    let mut env = Env::new();
    env.outcomes.insert(
        "alpha".to_owned(),
        [
            Some(fpl::Outcome::Completed(at(1))),
            Some(fpl::Outcome::Completed(at(2))),
        ]
        .into(),
    );
    let home = Prodrome::Genesis(genesis(3));
    let stores = Stores::new().with(home.clone(), member(&[("deep", deep)], env));
    assert_eq!(
        fpl::snapshot(&mut Links::new(&stores), &Node::new(home, "deep")),
        Err(Unsnapped::TooDeep(prodrome::term::DEPTH + 1))
    );
}
