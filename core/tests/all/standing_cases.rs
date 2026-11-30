//! The named inputs of `docs/design-loops-heal.md`, read with the definition
//! of a standing at one instant: the examples of sections 1 and 2, the named
//! cases of law 94 (section 3), and the seven cases of section 4, which are
//! built from event logs and read through `fold::flatten`, as a reading
//! builds its functions. Each test gives the standing and, for a loop, the
//! path that the note gives.

use crate::common;

use std::collections::{BTreeMap, BTreeSet};

use chrono::{Duration, NaiveDate};
use prodrome::dag::Dag;
use prodrome::event::{
    mk_completed, mk_created, mk_reopened, mk_sealed, mk_spec_revised, seal_hash, Actor, Hash,
    TodoEvent,
};
use prodrome::fold::{env, flatten, link_specs};
use prodrome::fpl::{self, loop_path, Env, Instant, Member, Node, Outcome, Prodrome, Read, Stores};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::registers::fold;
use prodrome::schedule::Schedule;
use prodrome::term::{Bodies, Term};
use prodrome_fpl::standing::Standing;

type Event = TodoEvent<Todo>;

// --- Instants: `dN` is day `N` of September 2026 at noon --------------------

/// `dN`.
fn day(n: u32) -> Instant {
    NaiveDate::from_ymd_opt(2026, 9, n)
        .and_then(|d| d.and_hms_opt(12, 0, 0))
        .expect("a day of September 2026")
}

/// `dN.5`: twelve hours after `dN`.
fn half_past(n: u32) -> Instant {
    day(n) + Duration::hours(12)
}

fn days(n: i64) -> Duration {
    Duration::days(n)
}

// --- Terms ------------------------------------------------------------------

fn ok(term: Result<Term, fpl::FplError>) -> Term {
    term.expect("the case is a valid term")
}

fn r(key: &str) -> Term {
    ok(fpl::mk_ref(key.to_owned()))
}

fn ref_in(store: &str, key: &str) -> Term {
    ok(fpl::mk_ref_in(store.to_owned(), key.to_owned()))
}

fn flat(value: f64) -> Term {
    ok(fpl::mk_flat(value))
}

fn shift(by: Duration, term: Term) -> Term {
    ok(fpl::mk_shift(by, term))
}

fn conj(terms: Vec<Term>, p: f64) -> Term {
    ok(fpl::mk_conj(terms, p))
}

fn pieces(head: Term, knots: Vec<(Instant, Term)>) -> Term {
    fpl::piecewise(Schedule::of(head, knots.into_iter().collect()))
}

fn checklist(spec: Term, items: usize) -> Term {
    fpl::checklist(Some(spec), items)
        .expect("a checklist admits a spec")
        .expect("a checklist with items is a term")
}

// --- Sets of stores ---------------------------------------------------------

/// A member with the functions `specs` and the environment `env`.
fn member(specs: &[(&str, Term)], env: Env) -> Member {
    Member {
        specs: specs
            .iter()
            .map(|(key, term)| ((*key).to_owned(), term.clone()))
            .collect(),
        env,
    }
}

fn legacy(key: &str) -> Node {
    Node {
        prodrome: Prodrome::Legacy,
        key: key.to_owned(),
    }
}

fn genesis(n: u8) -> Hash {
    Hash::new(format!("{n:x}").repeat(64)).expect("64 hex digits")
}

fn in_store(n: u8, key: &str) -> Node {
    Node {
        prodrome: Prodrome::Genesis(genesis(n)),
        key: key.to_owned(),
    }
}

/// The set of `stores`, with `legacy` as the member of the legacy chain
/// where it is given.
fn set_of(stores: &Stores, legacy: Option<&Member>) -> Stores {
    match legacy {
        Some(member) => stores.clone().with(Prodrome::Legacy, member.clone()),
        None => stores.clone(),
    }
}

/// The standing, which the definition proves is no contradiction. Law 94:
/// the link of the node reads the same standing there, so each named case
/// of this file is a case of law 94.
fn read(set: &Stores, node: &Node, at: Instant) -> Standing {
    common::standing::law_94(set, node, at).unwrap_or_else(|e| panic!("law 94: {e}"))
}

fn value(v: f64) -> Standing {
    Standing::Value(Some(v))
}

fn unknown(nodes: &[Node]) -> Standing {
    Standing::Unknown(fpl::Unknown {
        nodes: nodes.iter().cloned().collect::<BTreeSet<_>>(),
        ..fpl::Unknown::default()
    })
}

/// The path from `node` at `at`, as `(node, kind)` for each step.
fn path(set: &Stores, node: &Node, at: Instant) -> Vec<(Node, Read)> {
    loop_path(set, node, at)
        .expect("the node is on a loop")
        .steps
        .into_iter()
        .map(|step| (step.to, step.read))
        .collect()
}

/// `value` to 1e-9.
fn assert_value(standing: &Standing, expected: f64) {
    match standing {
        Standing::Value(Some(v)) => assert!((v - expected).abs() <= 1e-9, "{v} != {expected}"),
        other => panic!("{other:?} is not the value {expected}"),
    }
}

use Read::{Moved, SameInstant as Same};

// --- Section 1 ----------------------------------------------------------------

/// Section 1.2, "What a todo on a loop reads is not its reader's business",
/// and the law 94 case "a same-instant read of a todo on a loop whose own
/// piece names an unknown todo": `z₁` and `z₂` read `∅`, and a moved read
/// of `y₁` meets `u`, so its reader does not link.
#[test]
fn a_reader_of_a_todo_on_a_loop_reads_absent() {
    let home = member(
        &[
            ("y1", conj(vec![r("y1"), r("u")], -4.0)),
            ("y2", r("y2")),
            ("z1", r("y1")),
            ("z2", r("y2")),
            ("w", shift(days(1), r("y1"))),
        ],
        Env::new(),
    );
    let stores = Stores::new();
    let set = set_of(&stores, Some(&home));
    let at = day(4);
    assert_eq!(read(&set, &legacy("y1"), at), Standing::OnLoop);
    assert_eq!(read(&set, &legacy("y2"), at), Standing::OnLoop);
    assert_eq!(read(&set, &legacy("z1"), at), Standing::Value(None));
    assert_eq!(read(&set, &legacy("z2"), at), Standing::Value(None));
    assert_eq!(read(&set, &legacy("w"), at), unknown(&[legacy("u")]));
    assert_eq!(read(&set, &legacy("u"), at), unknown(&[legacy("u")]));
}

/// Section 1.3, the two inputs of the third review's first finding, which
/// are also the law 94 case "a `Piecewise` beneath a `Shift` whose branch
/// not in force holds a reference back to the todo, or to an unknown todo".
#[test]
fn a_branch_not_in_force_beneath_a_shift_counts() {
    let back = shift(
        days(1),
        pieces(flat(0.5), vec![(day(5), shift(days(-1), r("a")))]),
    );
    let away = shift(days(1), pieces(flat(0.5), vec![(day(5), r("u"))]));
    let home = member(&[("a", back), ("b", away)], Env::new());
    let stores = Stores::new();
    let set = set_of(&stores, Some(&home));
    assert_eq!(read(&set, &legacy("a"), half_past(4)), Standing::OnLoop);
    assert_eq!(
        read(&set, &legacy("b"), half_past(4)),
        unknown(&[legacy("u")])
    );
}

/// Section 1.4: the walk enters `c` and leaves it, so the path is
/// `a → b → a`, both steps same-instant. The law 94 case "a walk that enters
/// and leaves a branch under a moved read before it returns" is the second
/// set: `c` and `d` are entered and left beneath the `Shift`, and the path is
/// `a → b → a`, both steps moved.
#[test]
fn a_loop_path_is_the_active_chain_of_the_walk() {
    let home = member(
        &[
            ("a", conj(vec![shift(days(-1), r("c")), r("b")], -4.0)),
            ("c", flat(0.5)),
            ("b", r("a")),
        ],
        Env::new(),
    );
    let stores = Stores::new();
    let set = set_of(&stores, Some(&home));
    assert_eq!(
        path(&set, &legacy("a"), day(4)),
        vec![(legacy("b"), Same), (legacy("a"), Same)]
    );

    let home = member(
        &[
            ("a", shift(days(-1), conj(vec![r("c"), r("b")], -4.0))),
            ("c", r("d")),
            ("d", flat(0.2)),
            ("b", r("a")),
        ],
        Env::new(),
    );
    let set = set_of(&stores, Some(&home));
    assert_eq!(
        path(&set, &legacy("a"), day(4)),
        vec![(legacy("b"), Moved), (legacy("a"), Moved)]
    );
    assert_eq!(read(&set, &legacy("a"), day(4)), Standing::OnLoop);
    assert_eq!(read(&set, &legacy("b"), day(4)), Standing::OnLoop);
}

/// Section 1.5: each constructor reads a reference to a todo on a loop as an
/// absent child, as its table gives. `x` is on a loop of one.
#[test]
fn a_todo_that_reaches_a_loop_reads_it_as_an_absent_child() {
    let e_cancelled = Env {
        outcomes: BTreeMap::from([(
            "e".to_owned(),
            BTreeSet::from([Some(Outcome::Cancelled(day(1)))]),
        )]),
        ..Env::new()
    };
    let x = || r("x");
    let cases: Vec<(&str, Term, Option<f64>)> = vec![
        ("least", ok(fpl::mk_least(vec![x(), flat(0.3)])), Some(0.3)),
        ("conj", conj(vec![x(), flat(0.3)], -4.0), Some(0.3)),
        ("conj of one", conj(vec![x()], -4.0), None),
        ("offset", ok(fpl::mk_offset(0.5, x())), None),
        ("shift", shift(days(1), x()), None),
        ("importance", ok(fpl::mk_importance(2.0, x())), None),
        ("periodic", ok(fpl::mk_periodic(days(7), day(1), x())), None),
        ("within", ok(fpl::mk_within(days(1), -1.0, x())), None),
        ("gate", ok(fpl::mk_gate(x(), flat(0.4))), Some(0.4)),
        ("gate body", ok(fpl::mk_gate(flat(0.4), x())), None),
        // The checklist alone: `offset(Conj([0.5, 0.5]), ∅)`.
        ("checklist", checklist(x(), 2), Some(0.5)),
        (
            "offset_by term",
            ok(fpl::mk_offset_by(flat(0.2), x())),
            None,
        ),
        (
            "after cancelled",
            ok(fpl::mk_after("e".to_owned(), day(1), x(), x(), None)),
            Some(1.0),
        ),
        (
            "after pending",
            ok(fpl::mk_after("f".to_owned(), day(1), flat(0.2), x(), None)),
            None,
        ),
        ("piecewise", pieces(flat(0.3), vec![(day(3), x())]), None),
    ];
    for (name, term, expected) in cases {
        let home = member(&[("x", x()), ("z", term)], e_cancelled.clone());
        let stores = Stores::new();
        let set = set_of(&stores, Some(&home));
        assert_eq!(read(&set, &legacy("x"), day(4)), Standing::OnLoop, "{name}");
        match (read(&set, &legacy("z"), day(4)), expected) {
            (Standing::Value(Some(v)), Some(e)) => assert!((v - e).abs() <= 1e-9, "{name}: {v}"),
            (got, expected) => assert_eq!(got, Standing::Value(expected), "{name}"),
        }
    }
}

/// Section 1.6: the rule is compositional, so both todos of the loop read
/// `∅`, where a rule that cuts the reference that closes the cycle gives `y`
/// two values.
#[test]
fn both_todos_of_a_loop_read_absent() {
    let home = member(
        &[
            ("x", conj(vec![r("y"), flat(0.5)], -1.0)),
            ("y", ok(fpl::mk_offset(0.5, r("x")))),
        ],
        Env::new(),
    );
    let stores = Stores::new();
    let set = set_of(&stores, Some(&home));
    assert_eq!(read(&set, &legacy("x"), day(4)), Standing::OnLoop);
    assert_eq!(read(&set, &legacy("y"), day(4)), Standing::OnLoop);
}

// --- Section 2 ----------------------------------------------------------------

/// Section 2, "What the rule costs": a moved read reaches an earlier piece,
/// and a loop through the `term` branch of an `After` stands before the
/// upstream completes.
#[test]
fn a_loop_through_a_moved_read_is_conservative() {
    let home = member(
        &[
            ("a", shift(days(-1), r("b"))),
            ("b", pieces(r("a"), vec![(day(4), flat(0.5))])),
        ],
        Env::new(),
    );
    let stores = Stores::new();
    let set = set_of(&stores, Some(&home));
    assert_eq!(read(&set, &legacy("a"), day(10)), Standing::OnLoop);
    assert_value(&read(&set, &legacy("b"), day(10)), 0.5);

    let home = member(
        &[
            (
                "a",
                ok(fpl::mk_after(
                    "e".to_owned(),
                    day(1),
                    r("b"),
                    flat(0.3),
                    None,
                )),
            ),
            ("b", r("a")),
        ],
        Env::new(),
    );
    let set = set_of(&stores, Some(&home));
    assert_eq!(read(&set, &legacy("a"), day(4)), Standing::OnLoop);
    assert_eq!(read(&set, &legacy("b"), day(4)), Standing::OnLoop);
}

// --- The named cases of law 94 (section 3) ------------------------------------

/// A `Within` whose samples miss another node's stretch: `y` is on a loop of
/// one on `[d5, d6)`, and each sample of `x` inside that stretch reads `∅`,
/// so the mean is over the other samples.
#[test]
fn a_window_reads_absent_where_its_samples_meet_a_loop() {
    let y = pieces(flat(0.4), vec![(day(5), r("y")), (day(6), flat(0.6))]);
    let home = member(
        &[
            ("x", ok(fpl::mk_within(days(1), 0.0, r("y")))),
            ("short", ok(fpl::mk_within(Duration::hours(6), 0.0, r("y")))),
            ("y", y),
        ],
        Env::new(),
    );
    let stores = Stores::new();
    let set = set_of(&stores, Some(&home));
    assert_eq!(read(&set, &legacy("y"), half_past(5)), Standing::OnLoop);
    assert_value(&read(&set, &legacy("x"), day(3)), 0.4);
    // The samples from d4.5 to d5.5: those before d5 read 0.4.
    assert_value(&read(&set, &legacy("x"), half_past(4)), 0.4);
    // The samples from d5.5 to d6.5: those from d6 read 0.6.
    assert_value(&read(&set, &legacy("x"), half_past(5)), 0.6);
    // Every sample from d5 to d5.25 is on the loop.
    assert_eq!(read(&set, &legacy("short"), day(5)), Standing::Value(None));
}

/// A loop across two stores that returns to its home node: a node is its
/// prodrome and its key, so `RefIn(P, x)` from `C` names `x` itself.
#[test]
fn a_loop_across_two_stores_returns_to_its_home_node() {
    let stores = Stores::new()
        .with(
            Prodrome::Genesis(genesis(1)),
            member(&[("x", ref_in("cstore", "c"))], Env::new()),
        )
        .with(
            Prodrome::Genesis(genesis(2)),
            member(&[("c", ref_in("pstore", "x"))], Env::new()),
        )
        .named("pstore", genesis(1))
        .named("cstore", genesis(2));
    let set = set_of(&stores, None);
    let x = in_store(1, "x");
    assert_eq!(read(&set, &x, day(4)), Standing::OnLoop);
    assert_eq!(read(&set, &in_store(2, "c"), day(4)), Standing::OnLoop);
    assert_eq!(
        path(&set, &x, day(4)),
        vec![(in_store(2, "c"), Same), (x.clone(), Same)]
    );
}

/// A checklist or a conflict whose nested `Piecewise` holds the moved read in
/// a branch that is not in force: at `d4` the walk at the instant takes only
/// the branch in force, and from `d8` each todo is on a loop through its own
/// moved read.
#[test]
fn a_nested_branch_not_in_force_decides_nothing() {
    let later = |key: &str| pieces(flat(0.5), vec![(day(8), shift(days(-1), r(key)))]);
    let home = member(
        &[
            ("x", checklist(later("x"), 2)),
            (
                "conflict",
                ok(fpl::mk_least(vec![flat(0.3), later("conflict")])),
            ),
        ],
        Env::new(),
    );
    let stores = Stores::new();
    let set = set_of(&stores, Some(&home));
    // `offset(Conj([0.5, 0.5]), 0.5) = 0.5 · 0.5 + 0.5`.
    assert_value(&read(&set, &legacy("x"), day(4)), 0.75);
    assert_eq!(read(&set, &legacy("x"), day(9)), Standing::OnLoop);
    assert_value(&read(&set, &legacy("conflict"), day(4)), 0.3);
    assert_eq!(read(&set, &legacy("conflict"), day(9)), Standing::OnLoop);
}

/// A `Periodic` over a todo whose earlier piece names an unknown todo, and a
/// node whose only reference to an unknown todo is in an earlier piece: the
/// moved read reaches every piece of `y`, so `x` does not link at any
/// instant, and `y` links from the piece that holds no reference.
#[test]
fn an_earlier_piece_counts_only_behind_a_moved_read() {
    let home = member(
        &[
            ("x", ok(fpl::mk_periodic(days(7), day(1), r("y")))),
            ("y", pieces(r("u"), vec![(day(3), flat(0.4))])),
        ],
        Env::new(),
    );
    let stores = Stores::new();
    let set = set_of(&stores, Some(&home));
    assert_eq!(read(&set, &legacy("x"), day(10)), unknown(&[legacy("u")]));
    assert_eq!(read(&set, &legacy("x"), day(2)), unknown(&[legacy("u")]));
    assert_value(&read(&set, &legacy("y"), day(10)), 0.4);
    assert_eq!(read(&set, &legacy("y"), day(2)), unknown(&[legacy("u")]));
}

/// A reference from another store to a home node that holds an `After`: `q`
/// reads the environment of its own store, in which `e` completed at `d3`,
/// and not the environment of the store that reads it.
#[test]
fn a_node_reads_the_environment_of_its_own_store() {
    let completed = Env {
        outcomes: BTreeMap::from([(
            "e".to_owned(),
            BTreeSet::from([Some(Outcome::Completed(day(3)))]),
        )]),
        ..Env::new()
    };
    let q = ok(fpl::mk_after(
        "e".to_owned(),
        day(3),
        flat(0.9),
        flat(0.2),
        None,
    ));
    let stores = Stores::new()
        .with(
            Prodrome::Genesis(genesis(1)),
            member(&[("q", q)], completed),
        )
        .with(
            Prodrome::Genesis(genesis(2)),
            member(&[("c", ref_in("pstore", "q"))], Env::new()),
        )
        .named("pstore", genesis(1));
    let set = set_of(&stores, None);
    assert_value(&read(&set, &in_store(2, "c"), day(5)), 0.9);
    assert_value(&read(&set, &in_store(2, "c"), day(2)), 0.2);
    assert_value(&read(&set, &in_store(1, "q"), day(5)), 0.9);
}

/// The note's fourth "known gap": a home node that a node of another store
/// reads. `x` of `P` reads `c` of `C`, which reads `q` of `P` back through a
/// qualified reference. The link of `x` compiles `q` against the environment
/// of `P` before `c` holds it, and `c` against the environment of `C`, so `q`
/// reads that `e` completed at `d3`, which only `P` knows. Read in the
/// environment of `P`, `x` reads `0.9` from `d3` on; with `q` compiled in the
/// environment of `C`, it would read `0.2` for ever.
#[test]
fn a_home_node_read_through_another_store_reads_its_own_environment() {
    let completed = Env {
        outcomes: BTreeMap::from([(
            "e".to_owned(),
            BTreeSet::from([Some(Outcome::Completed(day(3)))]),
        )]),
        ..Env::new()
    };
    let q = ok(fpl::mk_after(
        "e".to_owned(),
        day(3),
        flat(0.9),
        flat(0.2),
        None,
    ));
    let stores = Stores::new()
        .with(
            Prodrome::Genesis(genesis(1)),
            member(&[("q", q), ("x", ref_in("cstore", "c"))], completed),
        )
        .with(
            Prodrome::Genesis(genesis(2)),
            member(&[("c", ref_in("pstore", "q"))], Env::new()),
        )
        .named("pstore", genesis(1))
        .named("cstore", genesis(2));
    let set = set_of(&stores, None);
    assert_value(&read(&set, &in_store(1, "x"), day(5)), 0.9);
    assert_value(&read(&set, &in_store(1, "x"), day(2)), 0.2);
    // The link holds no `After` left to read an environment: the empty one
    // reads the same.
    let linked = fpl::link(&in_store(1, "x"), &set);
    assert_eq!(
        linked.fulfillment(day(5), &Env::new()),
        fpl::Standing::Term(Some(0.9))
    );
}

/// `x = Conj([Ref(y), Shift(−1 day, Ref(y))])` with `y = Ref(x)`, revised at
/// `y` on `d5` (section 3, "What a reader can show"): before the revise the
/// path from `x` is `x → y → x`, both steps same-instant; after it, `y`
/// links, and `x` stays on the loop through the moved read, which still
/// reaches `y`'s earlier piece. The path then shows that loop.
#[test]
fn a_revise_can_remove_one_loop_and_leave_another() {
    let home = member(
        &[
            ("x", conj(vec![r("y"), shift(days(-1), r("y"))], -4.0)),
            ("y", pieces(r("x"), vec![(day(5), flat(0.5))])),
        ],
        Env::new(),
    );
    let stores = Stores::new();
    let set = set_of(&stores, Some(&home));
    let (x, y) = (legacy("x"), legacy("y"));
    assert_eq!(read(&set, &x, day(4)), Standing::OnLoop);
    assert_eq!(read(&set, &y, day(4)), Standing::OnLoop);
    assert_eq!(
        path(&set, &x, day(4)),
        vec![(y.clone(), Same), (x.clone(), Same)]
    );
    assert_eq!(read(&set, &x, day(6)), Standing::OnLoop);
    assert_value(&read(&set, &y, day(6)), 0.5);
    assert_eq!(
        path(&set, &x, day(6)),
        vec![(y.clone(), Moved), (x.clone(), Moved)]
    );
}

// --- Section 4: the cases that showed the problem -------------------------------

/// `dN`, as an event's `at`.
fn on(n: u32) -> Datetime {
    Datetime::new(2026, 9, n, 12, 0, 0, 0).expect("a day of September 2026")
}

/// `add id --priority n`, as the command line writes it: a `Created` and a
/// `SpecRevised`. A spec is given as a term, so that `--as x` is `Ref(x)`.
fn add(id: &str, n: u32, actor: &str, spec: Term) -> Vec<Event> {
    vec![
        mk_created(id, on(n), actor, id, "").expect("valid"),
        revise(id, n, actor, spec),
    ]
}

fn revise(id: &str, n: u32, actor: &str, spec: Term) -> Event {
    mk_spec_revised(id, on(n), actor, spec, "").expect("valid")
}

fn priority(n: u8) -> Term {
    flat(f64::from(n) / 100.0)
}

/// A log of events, each sealed on the event before it in the log, or on
/// the event that `parents` names, so that two writers can write at once.
struct Log {
    events: Vec<(Event, Option<usize>)>,
}

impl Log {
    fn new() -> Log {
        Log { events: Vec::new() }
    }

    /// `events`, each sealed on the one before it.
    fn then(mut self, events: Vec<Event>) -> Log {
        for event in events {
            let parent = self.events.len().checked_sub(1);
            self.events.push((event, parent));
        }
        self
    }

    /// `event`, sealed on the event at `parent`.
    fn on(mut self, parent: usize, event: Event) -> Log {
        self.events.push((event, Some(parent)));
        self
    }

    /// The index of the last event.
    fn last(&self) -> usize {
        self.events.len() - 1
    }

    /// The member that a reading at `t` under `policy` gives: the functions
    /// of `fold::flatten` with `Absent` for a known todo with none, and the
    /// environment.
    fn member(&self, t: Instant, policy: &Untrusted) -> Member {
        let mut names: Vec<Hash> = Vec::new();
        let mut objects = Vec::new();
        for (event, parent) in &self.events {
            let envelope = mk_sealed(parent.map(|i| names[i].clone()), event.clone());
            let name = seal_hash(&envelope);
            names.push(name.clone());
            objects.push((name, envelope));
        }
        let dag: Dag<Event> = objects.into_iter().collect();
        let folded = fold(&dag.nodes().expect("a DAG"));
        let prodrome = &folded.prodromes()[&None];
        Member {
            specs: link_specs(
                &flatten(prodrome, t, policy).expect("the functions build"),
                prodrome.keys(),
            ),
            env: env(prodrome, t, policy),
        }
    }
}

fn everything() -> Untrusted {
    Untrusted::none()
}

fn untrusted(actor: &str) -> Untrusted {
    Untrusted::of([Actor::new(actor).expect("valid")])
}

/// A todo's reading in release 0.10, by its `link_in` over the home
/// `member` and `stores`: `None` where it does not link.
fn today(member: &Member, stores: &Stores, key: &str, t: Instant) -> Option<Option<f64>> {
    let linked = common::standing::link_010(&member.specs[key], &member.specs, stores)?;
    Some(fpl::fulfillment(&linked, t, &member.env))
}

/// The row of `key` at `t` in the legacy chain `log` under `policy`, today
/// and by the definition.
fn row(log: &Log, t: Instant, policy: &Untrusted, key: &str) -> (Option<Option<f64>>, Standing) {
    let home = log.member(t, policy);
    let stores = Stores::new();
    let set = set_of(&stores, Some(&home));
    (today(&home, &stores, key, t), read(&set, &legacy(key), t))
}

/// The path from `key` at `t` in the legacy chain `log` under `policy`.
fn row_path(log: &Log, t: Instant, policy: &Untrusted, key: &str) -> Vec<(Node, Read)> {
    let home = log.member(t, policy);
    let stores = Stores::new();
    path(&set_of(&stores, Some(&home)), &legacy(key), t)
}

/// Today's value `v`.
fn links(v: f64) -> Option<Option<f64>> {
    Some(Some(v))
}

/// Assert that a row reads `expected` today (`None` for "does not link")
/// and `standing` by the definition, the values to 1e-9.
fn assert_row(
    row: (Option<Option<f64>>, Standing),
    expected: Option<Option<f64>>,
    standing: Standing,
) {
    let (today, read) = row;
    match (today, expected) {
        (Some(Some(a)), Some(Some(b))) => assert!((a - b).abs() <= 1e-9, "today {a} != {b}"),
        (today, expected) => assert_eq!(today, expected, "today"),
    }
    match (&read, &standing) {
        (Standing::Value(Some(a)), Standing::Value(Some(b))) => {
            assert!((a - b).abs() <= 1e-9, "{a} != {b}");
        }
        (read, standing) => assert_eq!(read, standing),
    }
}

/// Case 1: a closed todo hides its spec, and `reopen` reveals it.
#[test]
fn case_1_a_reopened_todo_that_reads_itself() {
    let log = Log::new().then(
        [
            add("p", 1, "ada", priority(30)),
            vec![
                mk_completed("p", on(2), "ada", "").expect("valid"),
                revise("p", 3, "ada", r("p")),
                mk_reopened("p", on(4), "ada", "").expect("valid"),
                revise("p", 6, "ada", priority(40)),
            ],
        ]
        .concat(),
    );
    let all = everything();
    assert_row(row(&log, day(5), &all, "p"), None, Standing::OnLoop);
    assert_eq!(row_path(&log, day(5), &all, "p"), vec![(legacy("p"), Same)]);
    assert_row(row(&log, day(7), &all, "p"), None, value(0.4));
    // A reading at `d7` reads `p` at `d2.5` as 1.0.
    let home = log.member(day(7), &all);
    let stores = Stores::new();
    let set = set_of(&stores, Some(&home));
    assert_value(&read(&set, &legacy("p"), half_past(2)), 1.0);
}

/// Case 2: dates out of order. The loop stands on `[d3, d4)`.
#[test]
fn case_2_dates_out_of_order() {
    let log = Log::new().then(
        [
            add("a", 1, "ada", priority(20)),
            add("b", 1, "ada", priority(50)),
            vec![
                revise("b", 2, "ada", r("a")),
                revise("b", 4, "ada", priority(50)),
                revise("a", 3, "ada", r("b")),
            ],
        ]
        .concat(),
    );
    let all = everything();
    assert_row(row(&log, half_past(2), &all, "a"), links(0.2), value(0.2));
    assert_row(row(&log, half_past(2), &all, "b"), links(0.2), value(0.2));
    assert_row(row(&log, half_past(3), &all, "a"), None, Standing::OnLoop);
    assert_row(row(&log, half_past(3), &all, "b"), None, Standing::OnLoop);
    assert_eq!(
        row_path(&log, half_past(3), &all, "a"),
        vec![(legacy("b"), Same), (legacy("a"), Same)]
    );
    assert_row(row(&log, day(5), &all, "a"), None, value(0.5));
    assert_row(row(&log, day(5), &all, "b"), None, value(0.5));
}

/// Case 3: a policy that binds more writes.
#[test]
fn case_3_a_policy_that_binds_more_writes() {
    let log = Log::new().then(
        [
            add("x", 1, "ada", priority(30)),
            add("p", 1, "ada", r("x")),
            vec![
                mk_completed("x", on(2), "bo", "").expect("valid"),
                revise("x", 3, "ada", r("p")),
                revise("p", 5, "ada", priority(40)),
            ],
        ]
        .concat(),
    );
    let (all, not_bo) = (everything(), untrusted("bo"));
    assert_row(row(&log, day(4), &all, "x"), links(1.0), value(1.0));
    assert_row(row(&log, day(4), &all, "p"), links(1.0), value(1.0));
    assert_row(row(&log, day(4), &not_bo, "x"), None, Standing::OnLoop);
    assert_row(row(&log, day(4), &not_bo, "p"), None, Standing::OnLoop);
    assert_eq!(
        row_path(&log, day(4), &not_bo, "p"),
        vec![(legacy("x"), Same), (legacy("p"), Same)]
    );
    assert_row(row(&log, day(6), &all, "x"), links(1.0), value(1.0));
    assert_row(row(&log, day(6), &all, "p"), links(0.4), value(0.4));
    assert_row(row(&log, day(6), &not_bo, "p"), None, value(0.4));
    assert_row(row(&log, day(6), &not_bo, "x"), None, value(0.4));
}

/// Case 4: two processes on one store, whose appends both land.
#[test]
fn case_4_two_processes_on_one_store() {
    let log = Log::new().then(
        [
            add("p", 1, "ada", priority(30)),
            add("x", 1, "ada", priority(60)),
            vec![
                revise("p", 2, "ada", r("x")),
                revise("x", 2, "ada", r("p")),
                revise("x", 4, "ada", priority(60)),
            ],
        ]
        .concat(),
    );
    let all = everything();
    assert_row(row(&log, day(3), &all, "p"), None, Standing::OnLoop);
    assert_row(row(&log, day(3), &all, "x"), None, Standing::OnLoop);
    assert_eq!(
        row_path(&log, day(3), &all, "p"),
        vec![(legacy("x"), Same), (legacy("p"), Same)]
    );
    assert_row(row(&log, day(5), &all, "x"), None, value(0.6));
    assert_row(row(&log, day(5), &all, "p"), None, value(0.6));
}

/// Case 5: a loop across two stores. `P` has the genesis 1 and `C` the
/// genesis 2; a todo reads the other store by its declared name.
#[test]
fn case_5_a_loop_across_two_stores() {
    let c = Log::new().then(
        [
            add("c", 1, "ada", priority(50)),
            vec![revise("c", 2, "ada", ref_in("pstore", "p"))],
        ]
        .concat(),
    );
    let p = Log::new().then(
        [
            add("a", 1, "ada", ref_in("cstore", "c")),
            add("p", 1, "ada", priority(30)),
            vec![
                revise("p", 3, "ada", r("a")),
                revise("p", 5, "ada", priority(30)),
            ],
        ]
        .concat(),
    );
    let all = everything();
    let both = |t: Instant| {
        Stores::new()
            .with(Prodrome::Genesis(genesis(1)), p.member(t, &all))
            .with(Prodrome::Genesis(genesis(2)), c.member(t, &all))
            .named("pstore", genesis(1))
            .named("cstore", genesis(2))
    };
    let alone = |log: &Log, n: u8, t: Instant| {
        Stores::new().with(Prodrome::Genesis(genesis(n)), log.member(t, &all))
    };
    // The row of `key` of the store `n`, read in `stores`.
    let row_in = |stores: &Stores, n: u8, key: &str, t: Instant| {
        let home = stores
            .member(&Prodrome::Genesis(genesis(n)))
            .expect("a member");
        (
            today(home, stores, key, t),
            read(&set_of(stores, None), &in_store(n, key), t),
        )
    };

    let stores = both(day(4));
    for (n, key) in [(1, "p"), (1, "a"), (2, "c")] {
        assert_row(row_in(&stores, n, key, day(4)), None, Standing::OnLoop);
    }
    assert_eq!(
        path(&set_of(&stores, None), &in_store(1, "p"), day(4)),
        vec![
            (in_store(1, "a"), Same),
            (in_store(2, "c"), Same),
            (in_store(1, "p"), Same)
        ]
    );
    let stores = alone(&p, 1, day(4));
    assert_row(
        row_in(&stores, 1, "a", day(4)),
        Some(None),
        Standing::Value(None),
    );
    assert_row(
        row_in(&stores, 1, "p", day(4)),
        Some(None),
        Standing::Value(None),
    );
    let stores = alone(&c, 2, day(4));
    assert_row(
        row_in(&stores, 2, "c", day(4)),
        Some(None),
        Standing::Value(None),
    );
    let stores = both(day(6));
    for (n, key) in [(1, "p"), (2, "c"), (1, "a")] {
        assert_row(row_in(&stores, n, key, day(6)), None, value(0.3));
    }
}

/// Case 6: two replicas that write offline, and sync. The events after the
/// first four are written on two branches.
#[test]
fn case_6_two_replicas_that_write_offline() {
    let shared = Log::new().then(
        [
            add("p", 1, "ada", priority(30)),
            add("x", 1, "ada", priority(60)),
        ]
        .concat(),
    );
    let base = shared.last();
    let r1 = || Log::new().then(shared.events.iter().map(|(e, _)| e.clone()).collect());
    let all = everything();

    let one = r1().on(base, revise("p", 2, "ada", r("x")));
    assert_row(row(&one, half_past(2), &all, "p"), links(0.6), value(0.6));
    assert_row(row(&one, half_past(2), &all, "x"), links(0.6), value(0.6));
    let two = r1().on(base, revise("x", 2, "bo", r("p")));
    assert_row(row(&two, half_past(2), &all, "x"), links(0.3), value(0.3));
    assert_row(row(&two, half_past(2), &all, "p"), links(0.3), value(0.3));

    let synced = r1()
        .on(base, revise("p", 2, "ada", r("x")))
        .on(base, revise("x", 2, "bo", r("p")));
    let (p_write, x_write) = (base + 1, base + 2);
    assert_row(
        row(&synced, half_past(3), &all, "p"),
        None,
        Standing::OnLoop,
    );
    assert_row(
        row(&synced, half_past(3), &all, "x"),
        None,
        Standing::OnLoop,
    );
    assert_eq!(
        row_path(&synced, half_past(3), &all, "p"),
        vec![(legacy("x"), Same), (legacy("p"), Same)]
    );

    let repaired = r1()
        .on(base, revise("p", 2, "ada", r("x")))
        .on(base, revise("x", 2, "bo", r("p")))
        .on(p_write, revise("p", 4, "ada", priority(40)));
    assert_row(row(&repaired, day(5), &all, "p"), None, value(0.4));
    assert_row(row(&repaired, day(5), &all, "x"), None, value(0.4));

    // A write of `R2` at `d4` that has not seen `R1`'s repair is a conflict
    // in `p`'s spec, whose piece still reads `x`.
    let conflict = r1()
        .on(base, revise("p", 2, "ada", r("x")))
        .on(base, revise("x", 2, "bo", r("p")))
        .on(p_write, revise("p", 4, "ada", priority(40)))
        .on(x_write, revise("p", 4, "bo", r("x")));
    assert_row(row(&conflict, day(5), &all, "p"), None, Standing::OnLoop);
    assert_row(row(&conflict, day(5), &all, "x"), None, Standing::OnLoop);
}

/// Case 7: a loop through a moved read. A program writes `a`'s spec as
/// `Shift(−1 day, Ref(b))` on `d3`.
#[test]
fn case_7_a_loop_through_a_moved_read() {
    let log = Log::new().then(
        [
            add("b", 1, "ada", priority(50)),
            add("a", 1, "ada", priority(20)),
            vec![
                revise("b", 2, "ada", r("a")),
                revise("a", 3, "ada", shift(days(-1), r("b"))),
                revise("b", 5, "ada", priority(50)),
                revise("a", 7, "ada", r("b")),
            ],
        ]
        .concat(),
    );
    let all = everything();
    assert_row(row(&log, day(4), &all, "a"), None, Standing::OnLoop);
    assert_row(row(&log, day(4), &all, "b"), None, Standing::OnLoop);
    assert_eq!(
        row_path(&log, day(4), &all, "a"),
        vec![(legacy("b"), Moved), (legacy("a"), Moved)]
    );
    assert_eq!(
        row_path(&log, day(4), &all, "b"),
        vec![(legacy("a"), Same), (legacy("b"), Moved)]
    );
    assert_row(row(&log, day(6), &all, "b"), None, value(0.5));
    assert_row(row(&log, day(6), &all, "a"), None, Standing::OnLoop);
    assert_eq!(
        row_path(&log, day(6), &all, "a"),
        vec![(legacy("b"), Moved), (legacy("a"), Moved)]
    );
    assert_row(row(&log, day(8), &all, "a"), None, value(0.5));
    assert_row(row(&log, day(8), &all, "b"), None, value(0.5));
}

// --- Calls (`docs/design-kernel-definitions.md`, section 3) -------------------

/// The standing that does not link with the finding of `calls`, and no
/// node.
fn unexpanded(calls: &[prodrome::term::Unexpanded]) -> Standing {
    Standing::Unknown(fpl::Unknown {
        calls: calls.iter().cloned().collect(),
        ..fpl::Unknown::default()
    })
}

/// Law 94, a finding that spreads through a reference. `x` calls a body
/// that the set does not hold from day 5. `y` reads `x` at the same
/// instant, so it does not link where `x`'s piece in force holds the call.
/// `w` reads `x` beneath a `Shift`, a moved read of every piece of `x`, so
/// it does not link at any instant. The finding is the call's, as a
/// reference to an unknown todo gives its node.
#[test]
fn a_finding_spreads_through_a_reference() {
    let library = common::calls::library();
    let unheld = common::calls::call_of(&library.unheld, &[common::calls::term(&flat(0.5))]);
    let home = member(
        &[
            ("x", pieces(flat(0.4), vec![(day(5), unheld)])),
            ("y", r("x")),
            ("w", shift(days(-3), r("x"))),
        ],
        Env::new(),
    );
    let set = set_of(&Stores::new(), Some(&home)).defining(Prodrome::Legacy, library.all());
    let finding = [prodrome::term::Unexpanded::Undefined(
        library.unheld.clone(),
    )];
    assert_value(&read(&set, &legacy("x"), day(4)), 0.4);
    assert_value(&read(&set, &legacy("y"), day(4)), 0.4);
    assert_eq!(read(&set, &legacy("x"), day(6)), unexpanded(&finding));
    assert_eq!(read(&set, &legacy("y"), day(6)), unexpanded(&finding));
    assert_eq!(read(&set, &legacy("w"), day(4)), unexpanded(&finding));
    assert_eq!(read(&set, &legacy("w"), day(9)), unexpanded(&finding));
}

/// Law 94, a call on a loop: the precedence is a loop first. `a` calls
/// `identity` with a reference to itself, so it is on a loop; `b` also
/// holds a call of no body, and it is on a loop all the same, because a
/// loop comes before "does not link". `c` reads `a` and reads `∅` for it.
/// A call of `shift` reads its argument at a moved instant, so `d`, which
/// reads itself through `shift`, is on a loop through a moved read.
#[test]
fn a_call_on_a_loop_reads_as_a_loop() {
    let library = common::calls::library();
    let term = common::calls::term;
    let identity = |inner: Term| common::calls::call(&library.identity, &[term(&inner)]);
    let unheld = common::calls::call_of(&library.unheld, &[term(&flat(0.5))]);
    let moved = common::calls::call(
        &library.shift,
        &["timedelta(days=1)".to_owned(), term(&r("d"))],
    );
    let home = member(
        &[
            ("a", identity(r("a"))),
            ("b", conj(vec![identity(r("b")), unheld], -4.0)),
            ("c", conj(vec![r("a"), flat(0.5)], -4.0)),
            ("d", moved),
        ],
        Env::new(),
    );
    let set = set_of(&Stores::new(), Some(&home)).defining(Prodrome::Legacy, library.all());
    let at = day(4);
    assert_eq!(read(&set, &legacy("a"), at), Standing::OnLoop);
    assert_eq!(path(&set, &legacy("a"), at), vec![(legacy("a"), Same)]);
    assert_eq!(read(&set, &legacy("b"), at), Standing::OnLoop);
    assert_value(&read(&set, &legacy("c"), at), 0.5);
    assert_eq!(read(&set, &legacy("d"), at), Standing::OnLoop);
    assert_eq!(path(&set, &legacy("d"), at), vec![(legacy("d"), Moved)]);
}

/// Law 94, the bodies of another prodrome through a `RefIn`. Only the store
/// `two` holds `not`. Its todo `y` calls `not`, and the todo `x` of the
/// store `one` reads `y` through a `RefIn`: the call expands with the
/// bodies of `two`, so `x` reads `1 − 0.3`. The same call written in `one`
/// names no body there, and `z` does not link.
#[test]
fn a_ref_in_reads_a_call_with_the_bodies_of_its_own_store() {
    let library = common::calls::library();
    let not = common::calls::call(&library.not, &[common::calls::term(&flat(0.3))]);
    let one = member(&[("x", ref_in("two", "y")), ("z", not.clone())], Env::new());
    let two = member(&[("y", not)], Env::new());
    let set = Stores::new()
        .named("one", genesis(1))
        .named("two", genesis(2))
        .with(Prodrome::Genesis(genesis(1)), one)
        .with(Prodrome::Genesis(genesis(2)), two)
        .defining(
            Prodrome::Genesis(genesis(2)),
            Bodies::new().with(library.not.clone()),
        );
    let at = day(4);
    assert_value(&read(&set, &in_store(2, "y"), at), 0.7);
    assert_value(&read(&set, &in_store(1, "x"), at), 0.7);
    assert_eq!(
        read(&set, &in_store(1, "z"), at),
        unexpanded(&[prodrome::term::Unexpanded::Undefined(
            library.not.hash().clone()
        )])
    );
}
