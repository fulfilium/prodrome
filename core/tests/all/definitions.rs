//! Definitions as events, and the readings that call them (SPEC §4, "The
//! schema of definitions"; §7.5, "The bodies of a prodrome"; laws 2, 108,
//! 110 and 118).
//!
//! A store of todos is opened at `Composed<Todo>`, the todo schema composed
//! with the schema of definitions. Each `Defined` gives a name a body. A
//! reading collects the body of every `Defined` of a prodrome, of every name
//! and every writer, and each call of a todo's price in that prodrome calls
//! those bodies.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use prodrome::change::mk_change;
use prodrome::composed::{self, Composed, ComposedVocabulary};
use prodrome::dag::{Dag, Unread};
use prodrome::definitions::{mk_defined, Definitions, DefinitionsVocabulary};
use prodrome::event::{
    canonical, canonical_envelope, mk_spec_revised, parse_event, seal_hash, Actor, Envelope, Hash,
    TodoEvent,
};
use prodrome::fold::sole::Only;
use prodrome::fold::{read, Product};
use prodrome::fpl::{self, instant_of, Instant, Library, Node as Key, Standing};
use prodrome::genesis::mk_genesis;
use prodrome::laws::script::{self, a_script, Script, Who};
use prodrome::laws::Broken;
use prodrome::literal::{Datetime, ProdromeError};
use prodrome::policy::{Everything, Policy, Standing as Stands, Untrusted};
use prodrome::reference::Todo;
use prodrome::registers::{fold, Node};
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::schema::Schema;
use prodrome::sides::Sided;
use prodrome::store::{sync, EventStore, Held, MemoryStore, Replica, Sender};
use prodrome::term::{Body, Term, Unexpanded};
use prodrome::view::{self, Entry};
use prodrome::word::Word;
use proptest::prelude::*;

use crate::common::calls::{a_call, call, library, term};
use crate::common::{self, a_draft_with, a_spec_with_absence, moment, Draft};
use crate::schema_laws::failed;

type Kept = Composed<Todo>;
type Row = Entry<TodoEvent<Todo>>;

fn kept() -> ComposedVocabulary<Todo> {
    composed::vocabulary().expect("the reference payload composes with definitions")
}

fn actor(name: &str) -> Actor {
    Actor::new(name).expect("an actor")
}

fn name(text: &str) -> Word {
    prodrome::word::Word::new("name", text).expect("a name")
}

fn defined(called: &str, at: Datetime, by: &str, body: &Body) -> Kept {
    Both::of(Side::Right(mk_defined(
        name(called),
        at,
        actor(by),
        body.clone(),
        "",
    )))
}

fn todo(event: TodoEvent<Todo>) -> Kept {
    Both::of(Side::Left(event))
}

fn priced(todo_id: &str, at: Datetime, by: &str, spec: Term) -> Kept {
    todo(mk_spec_revised(todo_id, at, by, spec, "").expect("an event"))
}

fn flat(value: f64) -> Term {
    fpl::mk_flat(value).expect("a fulfillment")
}

/// The roster of the reference policy: `triage` writes claims.
fn roster() -> Untrusted {
    Untrusted::of([actor("triage")])
}

/// The rows of a set of composed nodes at `at` under `policy`.
fn rows(nodes: Vec<Node<Kept>>, at: Datetime, policy: &impl Policy<TodoEvent<Todo>>) -> Vec<Row> {
    let (todos, bodies) = Kept::sides(nodes);
    view::entries(&todos, &bodies, at, policy).expect("folds")
}

fn row<'r>(rows: &'r [Row], key: &str) -> &'r Row {
    rows.iter()
        .find(|row| row.key.as_str() == key)
        .unwrap_or_else(|| panic!("no row {key}"))
}

/// The calls that keep a row from linking, where it does not link.
fn calls(row: &Row) -> BTreeSet<Unexpanded> {
    row.unlinked()
        .map(|unlinked| unlinked.nodes.calls.clone())
        .unwrap_or_default()
}

fn dag_of(objects: &[Envelope<Kept>]) -> Dag<Kept> {
    let prints = objects
        .iter()
        .map(|object| {
            (
                seal_hash(object),
                Ok(canonical_envelope(object).into_bytes()),
            )
        })
        .collect::<Vec<_>>();
    Dag::from_prints(&kept(), prints, Sender::Stranger)
}

/// A prodrome of `label` whose writes are `events`, each a change with no
/// deps: its genesis, and its objects.
fn prodrome_of(label: &str, events: Vec<Kept>) -> (Hash, Vec<Envelope<Kept>>) {
    let genesis: Envelope<Kept> =
        Envelope::Genesis(mk_genesis(label, &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let mut objects = vec![genesis];
    for event in events {
        objects.push(Envelope::Change(
            mk_change(name.clone(), vec![], event).expect("a change"),
        ));
    }
    (name, objects)
}

// --- the schema ---------------------------------------------------------------

/// A `Defined` prints as SPEC §4 gives it, and the parse at the composed
/// vocabulary reads it back, on the side of definitions. The parse admits
/// the body through `mk_body`, so a print whose body breaks a rule of §7.5
/// is no event, and a store leaves its file out as a print that does not
/// parse (SPEC §3).
#[test]
fn a_defined_prints_and_parses_and_a_refused_body_is_unread() {
    let not = &library().not;
    let event = defined("not", moment(0), "ada", not);
    let print = canonical(&event);
    assert_eq!(
        print,
        format!(
            "Defined(name='not', at=datetime(2026, 9, 1, 0, 0, 0), actor='ada', body={}, note='')",
            fpl::print_body(not)
        )
    );
    assert_eq!(parse_event::<Kept>(&kept(), &print), Ok(event.clone()));
    assert_eq!(
        parse_event::<Definitions>(&DefinitionsVocabulary::default(), &print)
            .map(|alone| Both::of(Side::Right(alone))),
        Ok(event),
        "the print holds no side"
    );

    // Parameter 1 is used and parameter 0 is not: rule 1 refuses the body.
    let broken = "Defined(name='half', at=datetime(2026, 9, 1, 0, 0, 0), actor='ada', body=Flat(value=Arg(index=1, sort='unit')), note='')";
    assert!(parse_event::<Kept>(&kept(), broken).is_err());
    let (genesis, mut objects) = prodrome_of("refused", Vec::new());
    let change = format!("Change(genesis='{genesis}', deps=(), event={broken})");
    let name = Hash::of_bytes(change.as_bytes());
    let mut prints: Vec<(Hash, Result<Vec<u8>, ProdromeError>)> = objects
        .drain(..)
        .map(|object| {
            (
                seal_hash(&object),
                Ok(canonical_envelope(&object).into_bytes()),
            )
        })
        .collect();
    prints.push((name.clone(), Ok(change.into_bytes())));
    let dag: Dag<Kept> = Dag::from_prints(&kept(), prints, Sender::Stranger);
    let excluded = dag.excluded();
    assert_eq!(excluded.len(), 1);
    assert_eq!(excluded[0].name, name);
    assert!(matches!(excluded[0].why, Some(Unread::Unparsed(_))));
}

/// Laws 31 and 37 on the side of definitions: two writers who define one
/// name without seeing each other give its register two candidates, and a
/// later `Defined` that saw both replaces them. A `Defined` by an actor whom
/// the policy does not trust is a claim: the confirmed reading of the name
/// does not take it. The bodies of the prodrome hold every body, the
/// claim's included, because they are read under no policy.
#[test]
fn two_writers_who_define_one_name_unseen_conflict() {
    let lib = library();
    let replicas = two_replicas();
    replicas[0]
        .append(defined("pick", moment(0), "ada", &lib.not))
        .expect("appends");
    replicas[1]
        .append(defined("pick", moment(60), "ben", &lib.identity))
        .expect("appends");
    for from in 0..2 {
        sync(&replicas[from], &replicas[1 - from], Sender::Stranger).expect("syncs");
    }
    let reading = |replica: &MemoryStore<Kept>, policy: &dyn Fn(&Folded) -> usize| {
        policy(&definitions(replica))
    };
    let candidates = |folded: &Folded| -> usize {
        read(&folded[&name("pick")], None, &roster())
            .reading(Only)
            .len()
    };
    assert_eq!(reading(&replicas[0], &candidates), 2, "a conflict");
    assert_eq!(reading(&replicas[1], &candidates), 2, "a conflict");

    replicas[0]
        .append(defined("pick", moment(120), "ada", &lib.unit))
        .expect("appends");
    assert_eq!(
        reading(&replicas[0], &candidates),
        1,
        "a later write settles"
    );

    replicas[0]
        .append(defined("pick", moment(180), "triage", &lib.shift))
        .expect("appends");
    let folded = definitions(&replicas[0]);
    let stream = &folded[&name("pick")];
    let confirmed = read(stream, None, &roster()).reading(Only);
    let claimed = read(stream, None, &Everything).reading(Only);
    assert_eq!(confirmed.len(), 1);
    assert_eq!(claimed.len(), 1);
    assert_ne!(confirmed[0].name, claimed[0].name, "the claim is not bound");
    assert_eq!(
        roster().standing(&claimed[0].name, &*claimed[0].event),
        Stands::Claims
    );

    let held = replicas[0].held().expect("reads");
    let (_, bodies) = Kept::sides(held.dag.nodes().expect("a history"));
    let hashes: BTreeSet<&Hash> = bodies
        .values()
        .flat_map(|b| b.iter())
        .map(Body::hash)
        .collect();
    let expected: BTreeSet<&Hash> = [&lib.not, &lib.identity, &lib.unit, &lib.shift]
        .into_iter()
        .map(Body::hash)
        .collect();
    assert_eq!(
        hashes, expected,
        "every body of every writer, the claim's included"
    );
}

/// The streams of the side of definitions of a replica's one prodrome, by
/// name.
type Folded = BTreeMap<Word, Vec<prodrome::registers::Stamp<Definitions>>>;

fn definitions(replica: &MemoryStore<Kept>) -> Folded {
    let nodes = replica
        .held()
        .expect("reads")
        .dag
        .nodes()
        .expect("a history");
    let folded = fold(&Node::right(nodes));
    folded
        .prodromes()
        .values()
        .next()
        .map(|prodrome| {
            prodrome
                .iter()
                .map(|(key, stream)| (key.clone(), stream.to_vec()))
                .collect()
        })
        .unwrap_or_default()
}

/// Two replicas at the composed schema that hold one genesis and nothing
/// else.
fn two_replicas() -> [MemoryStore<Kept>; 2] {
    let genesis: Envelope<Kept> =
        Envelope::Genesis(mk_genesis("definitions", &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let print = canonical_envelope(&genesis).into_bytes();
    let begun = || {
        let memory = MemoryStore::at(kept());
        memory
            .receive(
                [name.clone()].into(),
                &|held| (*held == name).then(|| print.clone()),
                Sender::Stranger,
            )
            .expect("receives its genesis");
        memory
    };
    [begun(), begun()]
}

// --- the bodies of a prodrome -------------------------------------------------

/// A call in the prodrome `G` calls the bodies of `G`, also where a row of
/// another prodrome `H` reads it through a `RefIn` (SPEC §7.5), through a
/// store that holds both prodromes. `G` defines `not`, and `H` defines
/// `unit`. A call of `not` in `H`, and a call of `unit` in `G`, do not link
/// with `Undefined`, although the other prodrome holds the body.
#[test]
fn a_call_read_through_a_ref_in_calls_the_bodies_of_its_own_prodrome() {
    let lib = library();
    let at = moment(0);
    let (g, mut objects) = prodrome_of(
        "claims",
        vec![
            defined("not", at, "ada", &lib.not),
            priced("claim-9", at, "ada", call(&lib.not, &[term(&flat(0.4))])),
            priced("stray", at, "ada", call(&lib.unit, &["0.5".to_owned()])),
        ],
    );
    let (_, items) = prodrome_of(
        "items",
        vec![
            defined("unit", at, "ada", &lib.unit),
            priced(
                "item-3",
                at,
                "ada",
                fpl::parse_term(&format!("RefIn(store='{g}', entity='claim-9')")).expect("a term"),
            ),
            priced("item-4", at, "ada", call(&lib.not, &[term(&flat(0.4))])),
            priced("item-5", at, "ada", call(&lib.unit, &["0.5".to_owned()])),
        ],
    );
    objects.extend(items);
    let rows = rows(
        dag_of(&objects).nodes().expect("a history"),
        common::far(),
        &roster(),
    );
    let value = |key: &str| row(&rows, key).value().map_err(|e| e.to_string());
    assert_eq!(value("claim-9"), Ok(Some(0.6)));
    assert_eq!(value("item-3"), Ok(Some(0.6)), "the RefIn reads G's body");
    assert_eq!(value("item-5"), Ok(Some(0.5)));
    assert_eq!(
        calls(row(&rows, "item-4")),
        [Unexpanded::Undefined(lib.not.hash().clone())].into(),
        "H holds no body of not"
    );
    assert_eq!(
        calls(row(&rows, "stray")),
        [Unexpanded::Undefined(lib.unit.hash().clone())].into(),
        "G holds no body of unit"
    );
}

/// A policy under which every event binds, and whose limit of the gas of one
/// call is its value.
#[derive(Debug, Clone, Copy)]
struct Limited(u128);

impl<E: Schema> Policy<E> for Limited {
    fn standing(&self, _object: &Hash, _event: &E) -> Stands {
        Stands::Binds
    }

    fn limit(&self) -> u128 {
        self.0
    }
}

/// Law 101 through a store: the limit of the gas of one call is the
/// reading's policy's. `d3` of one node costs 766 nodes. Under the default
/// limit, and under a limit of 766, its row reads its value; under a limit
/// of 765, the row does not link, with `TooLarge`, and no other row changes.
#[test]
fn the_limit_of_a_reading_is_its_policys() {
    let lib = library();
    let at = moment(0);
    let mut events: Vec<Kept> = lib
        .family
        .iter()
        .take(4)
        .enumerate()
        .map(|(k, body)| defined(&format!("d{k}"), at, "ada", body))
        .collect();
    events.push(priced(
        "deep",
        at,
        "ada",
        call(&lib.family[3], &[term(&flat(0.5))]),
    ));
    events.push(priced("plain", at, "ada", flat(0.3)));
    let (_, objects) = prodrome_of("gas", events);
    let nodes = dag_of(&objects).nodes().expect("a history");
    let read_at = |policy: &dyn Fn(Vec<Node<Kept>>) -> Vec<Row>| policy(nodes.clone());
    let default = read_at(&|nodes| rows(nodes, common::far(), &Everything));
    let enough = read_at(&|nodes| rows(nodes, common::far(), &Limited(766)));
    let short = read_at(&|nodes| rows(nodes, common::far(), &Limited(765)));
    assert_eq!(
        Policy::<TodoEvent<Todo>>::limit(&Everything),
        prodrome::term::LIMIT
    );
    for rows in [&default, &enough] {
        assert_eq!(row(rows, "deep").value().map_err(|_| ()), Ok(Some(0.5)));
    }
    assert_eq!(
        calls(row(&short, "deep")),
        [Unexpanded::TooLarge(lib.family[3].hash().clone(), 766)].into()
    );
    assert_eq!(
        row(&short, "plain").value().map_err(|_| ()),
        row(&default, "plain").value().map_err(|_| ())
    );
}

// --- law 118 --------------------------------------------------------------------

/// The names that the writers of a script define.
const NAMES: [&str; 3] = ["pick", "not", "deep"];

/// The bodies that a writer of a script defines: every body of the library
/// of `common::calls` but `d4`, so a call of `d4` stays `Undefined`, and the
/// family's earlier bodies can arrive after a later one.
fn a_body() -> impl Strategy<Value = Body> {
    let lib = library();
    let mut bodies = vec![
        lib.identity.clone(),
        lib.not.clone(),
        lib.shift.clone(),
        lib.refer.clone(),
        lib.unit.clone(),
    ];
    bodies.extend(lib.family.iter().take(4).cloned());
    prop::sample::select(bodies)
}

/// A price of a todo: a term of the todo generator, a call of each shape of
/// `common::calls::a_call` over such a term or over a call, a call of `d1`
/// to `d3`, whose callees a writer can define later than the call's body, or
/// the least of a call and a `Flat`, or a call of `identity` over a schedule
/// whose later piece is a call.
fn a_price() -> BoxedStrategy<Term> {
    let plain = a_spec_with_absence().boxed();
    let keys = common::TODOS.to_vec();
    let inner = prop_oneof![
        3 => plain.clone(),
        1 => a_call(plain.clone(), keys.clone()),
    ]
    .boxed();
    let family = (1..4usize, inner.clone())
        .prop_map(|(k, t)| call(&library().family[k], &[term(&t)]))
        .boxed();
    let call = prop_oneof![
        3 => a_call(inner.clone(), keys),
        2 => family,
    ]
    .boxed();
    // A call of `identity` whose argument holds a call in a piece from the
    // second hour: before that hour the piece is not in force.
    let scheduled = (plain.clone(), call.clone())
        .prop_map(|(head, later)| {
            let schedule = fpl::mk_piecewise(head, vec![(instant_of(moment(7200)), later)])
                .expect("a schedule");
            crate::common::calls::call(&library().identity, &[term(&schedule)])
        })
        .boxed();
    let call = prop_oneof![
        3 => call,
        1 => scheduled,
    ]
    .boxed();
    prop_oneof![
        2 => plain,
        4 => call.clone(),
        1 => (call, 0.0..=1.0f64).prop_map(|(call, value)| {
            fpl::least_of(vec![call, flat(value)]).expect("a least")
        }),
    ]
    .boxed()
}

/// One write of an actor of a script, at one of four instants an hour
/// apart: a `Defined`, or an event of the todo schema whose price may call
/// a body.
fn a_held_write(who: Who) -> impl Strategy<Value = Kept> {
    let at = || (0..4i64).prop_map(|hour| moment(hour * 3600));
    prop_oneof![
        3 => (prop::sample::select(NAMES.to_vec()), a_body(), at())
            .prop_map(move |(called, body, at)| defined(called, at, who.name(), &body)),
        3 => (prop::sample::select(common::TODOS.to_vec()), a_price(), at())
            .prop_map(move |(key, price, at)| priced(key, at, who.name(), price)),
        2 => (a_draft_with(a_price()), at()).prop_map(move |(draft, at)| {
            todo(Draft { actor: who.name(), ..draft }.at(at))
        }),
    ]
}

/// The instants at which law 118 reads each row: before every write of a
/// script, at each of its four instants, and after them.
fn instants() -> Vec<Instant> {
    [-3600, 0, 3600, 7200, 10_800, 86_400]
        .into_iter()
        .map(|seconds| instant_of(moment(seconds)))
        .collect()
}

/// The limits of the gas of one call that the readings of law 118 sweep: the
/// default, and the values on either side of the gas of small calls and of
/// `d3` on one node (766).
const LIMITS: [u128; 11] = [prodrome::term::LIMIT, 1, 2, 3, 4, 10, 11, 46, 47, 766, 767];

/// The reference policy with `cai` on its roster, under the limit `limit`.
#[derive(Debug, Clone)]
struct Reader {
    roster: Untrusted,
    limit: u128,
}

impl Policy<TodoEvent<Todo>> for Reader {
    fn standing(&self, object: &Hash, event: &TodoEvent<Todo>) -> Stands {
        self.roster.standing(object, event)
    }

    fn confirms(&self, object: &Hash, event: &TodoEvent<Todo>) -> bool {
        Policy::<TodoEvent<Todo>>::confirms(&self.roster, object, event)
    }

    fn limit(&self) -> u128 {
        self.limit
    }
}

/// What a row reads at an instant: a value, `∅` on a loop, or the nodes and
/// calls that keep it from linking.
type Readings = BTreeMap<Key, Vec<Standing<Option<f64>>>>;

/// The reading of every row of `todos` at each of [`instants`], as of the
/// end of the script, with the bodies `bodies`, under `policy`.
fn readings(todos: &[Node<TodoEvent<Todo>>], bodies: &Library, policy: &Reader) -> Readings {
    let folded = fold(todos);
    let far = instant_of(common::far());
    // The set that `view::entries` reads.
    let stores = view::stores_with(
        todos,
        bodies,
        common::far(),
        policy,
        &prodrome::fpl::Stores::new(),
    )
    .expect("folds");
    let mut readings = Readings::new();
    for (genesis, prodrome) in folded.prodromes() {
        let home = prodrome::fold::prodrome_of(genesis.as_ref());
        let env = prodrome::fold::env(prodrome, far, policy);
        for key in prodrome.keys() {
            let node = Key::new(home.clone(), key.as_str());
            let linked = fpl::link(&node, &stores);
            let read = instants()
                .into_iter()
                .map(|t| linked.fulfillment(t, &env))
                .collect();
            readings.insert(node, read);
        }
    }
    readings
}

fn broken(what: String) -> Broken {
    Broken { law: 118, what }
}

/// Law 118 at one step, for the replica `who`: `then` and `now` are the
/// readings of its todos with the bodies that it held at the step before and
/// with the bodies that it holds.
fn held_bodies(
    who: Who,
    then: &Readings,
    now: &Readings,
    before: &Library,
    bodies: &Library,
) -> Result<(), Broken> {
    let hashes = |library: &Library| -> BTreeSet<Hash> {
        library
            .values()
            .flat_map(|b| b.iter())
            .map(|body| body.hash().clone())
            .collect()
    };
    let held = hashes(bodies);
    let arrived: BTreeSet<Hash> = held.difference(&hashes(before)).cloned().collect();
    for (node, read) in now {
        let before = &then[node];
        for (at, (was, is)) in instants().iter().zip(before.iter().zip(read)) {
            // A row whose walk reaches a call of a body that the reading does
            // not hold does not link, whoever wrote the call.
            if let Standing::Unknown(unknown) = is {
                for call in &unknown.calls {
                    if let Unexpanded::Undefined(hash) = call {
                        if held.contains(hash) {
                            return Err(broken(format!(
                                "{who:?}: {node:?} at {at}: definition not held: {hash}, which the replica holds"
                            )));
                        }
                    }
                }
            }
            // The bodies that arrived change only rows that did not link for a
            // body that arrived, and never one number into another. A row that
            // did not link for an unknown todo, a call that does not fit, a
            // call too large or a call too deep, and for no body that arrived,
            // reads as before.
            let waited = |unknown: &prodrome::fpl::Unknown| {
                unknown.calls.iter().any(|call| match call {
                    Unexpanded::Undefined(hash) => arrived.contains(hash),
                    Unexpanded::Unfit(..) | Unexpanded::TooLarge(..) | Unexpanded::TooDeep(_) => {
                        false
                    }
                })
            };
            let kept = match (was, is) {
                (Standing::Term(one), Standing::Term(other)) => one == other,
                (Standing::OnLoop, Standing::OnLoop) => true,
                (Standing::Unknown(unknown), _) if waited(unknown) => {
                    if was != is {
                        LATE.fetch_add(1, Ordering::Relaxed);
                    }
                    true
                }
                (Standing::Unknown(_), _) => was == is,
                (Standing::Term(_) | Standing::OnLoop, _) => false,
            };
            if !kept {
                return Err(broken(format!(
                    "{who:?}: {node:?} at {at}: {was:?} became {is:?} when bodies arrived"
                )));
            }
        }
    }
    Ok(())
}

/// The number of readings, over every script run, that a body changed when
/// it arrived later than a call that reaches it.
static LATE: AtomicUsize = AtomicUsize::new(0);

/// The host check of law 118 over a script: the limit of its readings, the
/// bodies of each replica at the step before, and the readings of each set
/// of objects that a replica held.
struct Hold {
    policy: Reader,
    bodies: BTreeMap<Who, Library>,
    sets: BTreeMap<BTreeSet<Hash>, (Who, Readings)>,
}

impl Hold {
    /// The check of a script, whose readings take the limit of [`LIMITS`]
    /// that the number of its steps chooses.
    fn of(script: &Script<Kept>) -> Hold {
        Hold {
            policy: Reader {
                roster: Untrusted::of([actor("cai")]),
                limit: LIMITS[script.steps.len() % LIMITS.len()],
            },
            bodies: BTreeMap::new(),
            sets: BTreeMap::new(),
        }
    }

    fn check(&mut self, who: Who, held: &Held<Kept>) -> Result<(), Broken> {
        let policy = self.policy.clone();
        let nodes = held.dag.nodes().map_err(|e| broken(e.to_string()))?;
        sides_read_what_appends_rest_on(who, &nodes)?;
        let (todos, bodies) = Kept::sides(nodes);
        let before = self.bodies.get(&who).cloned().unwrap_or_default();
        let grown = before.iter().all(|(prodrome, then)| {
            then.iter().all(|body| {
                bodies
                    .get(prodrome)
                    .is_some_and(|now| now.get(body.hash()).is_some())
            })
        });
        if !grown {
            return Err(broken(format!("{who:?}: the bodies of a replica shrank")));
        }
        let now = readings(&todos, &bodies, &policy);
        let then = readings(&todos, &before, &policy);
        held_bodies(who, &then, &now, &before, &bodies)?;
        // Two replicas that hold one object set read every call alike.
        let set: BTreeSet<Hash> = held.dag.objects().keys().cloned().collect();
        match self.sets.get(&set) {
            Some((other, read)) if *read != now => {
                return Err(broken(format!(
                    "{who:?} and {other:?} hold one object set and read apart"
                )))
            }
            Some(_) => {}
            None => {
                self.sets.insert(set, (who, now));
            }
        }
        self.bodies.insert(who, bodies);
        Ok(())
    }
}

/// The steps of the scripts of law 118.
const STEPS: usize = 24;

/// Law 108 at the composed schema, after every step: each entity of the todo
/// side has, in the fold of the todo side's nodes, exactly the writes that it
/// has in the fold of the composed store, on which an append rests its deps.
/// So no object that a peer delivers, with deps on a `Defined` or not, makes
/// a later write unread.
fn sides_read_what_appends_rest_on(who: Who, nodes: &[Node<Kept>]) -> Result<(), Broken> {
    let composed = fold(nodes);
    let side = fold(&Node::left(nodes.to_vec()));
    let mut appended: BTreeMap<_, Vec<Hash>> = BTreeMap::new();
    for (genesis, prodrome) in composed.prodromes() {
        for (key, stream) in prodrome {
            if let Side::Left(key) = key {
                appended.insert(
                    (genesis.clone(), key.clone()),
                    stream.iter().map(|stamp| stamp.name.clone()).collect(),
                );
            }
        }
    }
    let mut read: BTreeMap<_, Vec<Hash>> = BTreeMap::new();
    for (genesis, prodrome) in side.prodromes() {
        for (key, stream) in prodrome {
            read.insert(
                (genesis.clone(), key.clone()),
                stream.iter().map(|stamp| stamp.name.clone()).collect(),
            );
        }
    }
    if appended != read {
        return Err(Broken {
            law: 108,
            what: format!(
                "{who:?}: the todo side reads {read:?}, and an append rests on {appended:?}"
            ),
        });
    }
    Ok(())
}

fn runs_held(script: &Script<Kept>) -> Result<script::Ran, Broken> {
    let mut hold = Hold::of(script);
    script::run_with(
        &kept(),
        script,
        &Untrusted::of([actor("cai")]),
        |who, held| hold.check(who, held),
    )
}

proptest! {
    #![proptest_config(crate::common::cases::cases(32))]

    /// Law 118 — THE BODIES THAT A READING HOLDS. Over the script law's
    /// machine (law 68) at the composed schema, with `Defined` events and
    /// calls among the writes, faults among them, and syncs in any order:
    /// after every step, at every replica, a row whose walk reaches a call
    /// of a body that the replica does not hold does not link, with
    /// `Undefined`, whoever wrote the call; the bodies that arrived since
    /// the step before change, at every instant, only the readings of rows
    /// that did not link, and no number into another number; and two
    /// replicas that hold one object set read every row alike. A row that
    /// did not link for anything but a body that arrived reads as before.
    /// The readings take a limit of [`LIMITS`]. Law 108: the todo side reads
    /// every write that the composed store holds, so every write that an
    /// append rests on, also where a write's deps name a `Defined`. Every
    /// invariant of law 68 holds over the script too.
    #[test]
    fn a_reading_calls_exactly_the_bodies_that_it_holds(script in a_script(a_held_write, STEPS)) {
        runs_held(&script).map_err(failed)?;
    }
}

/// Law 118 over 20,000 scripts, run once before a change is ready:
/// `cargo test --release -p prodrome-core --test all
/// definitions::a_long_run -- --ignored --nocapture`. It prints the rate.
#[test]
#[ignore = "run once before a change to definitions is ready"]
fn a_long_run_of_held_bodies() {
    match script::long_run(
        &a_script(a_held_write, STEPS),
        crate::common::cases::cases(20_000),
        runs_held,
    ) {
        Ok(rate) => {
            let late = LATE.load(Ordering::Relaxed);
            println!("{rate}; {late} readings changed by a body that arrived late");
            assert!(late > 0, "no body ever arrived later than a call of it");
        }
        Err(failure) => panic!("{failure}"),
    }
}

// --- law 108 and law 110 for the store of todos -----------------------------

/// What a writer of the composed log appends: an event of the todo schema,
/// or a `Defined`.
#[derive(Debug, Clone)]
enum Write {
    Todo(Draft),
    Define(&'static str, Body),
}

fn a_write() -> impl Strategy<Value = Write> {
    prop_oneof![
        3 => a_draft_with(a_price()).prop_map(Write::Todo),
        1 => (prop::sample::select(NAMES.to_vec()), a_body())
            .prop_map(|(called, body)| Write::Define(called, body)),
    ]
}

/// Two replicas of one schema that hold one genesis and nothing else.
fn begun<E: Schema>(vocabulary: &E::Vocabulary) -> [MemoryStore<E>; 2] {
    let genesis: Envelope<E> =
        Envelope::Genesis(mk_genesis("definitions", &"0".repeat(32)).expect("a genesis"));
    let name = seal_hash(&genesis);
    let print = canonical_envelope(&genesis).into_bytes();
    let one = || {
        let memory = MemoryStore::at(vocabulary.clone());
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

fn fails(error: ProdromeError) -> TestCaseError {
    TestCaseError::fail(error.to_string())
}

/// Each name's confirmed and claimed readings, by the names of their writes.
fn named(nodes: Vec<Node<Definitions>>) -> BTreeMap<Word, [Vec<Hash>; 2]> {
    let folded = fold(&nodes);
    let mut out = BTreeMap::new();
    for prodrome in folded.prodromes().values() {
        for (key, stream) in prodrome {
            let names = |stamps: Vec<&prodrome::registers::Stamp<Definitions>>| {
                stamps.iter().map(|stamp| stamp.name.clone()).collect()
            };
            out.insert(
                key.clone(),
                [
                    names(read(stream, None, &roster()).reading(Only)),
                    names(read(stream, None, &Everything).reading(Only)),
                ],
            );
        }
    }
    out
}

proptest! {
    #![proptest_config(crate::common::cases::cases(64))]

    /// Law 108 for the store of todos: two writers append todo events and
    /// `Defined` events to two replicas at `Composed<Todo>`, and each event
    /// to two replicas of its schema alone, with syncs halfway and at the
    /// end. An append is taken at the composed replica exactly when the
    /// replica of its schema takes it, under the same name. Once the
    /// replicas have synced, the todo side lists the rows of the store of
    /// todos alone, read with the same bodies, at every instant of the log;
    /// and each name of the side of definitions reads the same writes,
    /// confirmed and claimed, as the store of definitions alone.
    #[test]
    fn each_side_of_a_store_of_todos_reads_as_its_schema_alone(
        log in prop::collection::vec((0usize..2, a_write(), 0..4i64, prop::sample::select(vec!["ada", "triage"])), 1..24),
    ) {
        let composed = begun::<Kept>(&kept());
        let todos = begun::<TodoEvent<Todo>>(&Default::default());
        let alone = begun::<Definitions>(&Default::default());
        let sync_all = || -> Result<(), TestCaseError> {
            for from in 0..2 {
                sync(&composed[from], &composed[1 - from], Sender::Stranger).map_err(fails)?;
                sync(&todos[from], &todos[1 - from], Sender::Stranger).map_err(fails)?;
                sync(&alone[from], &alone[1 - from], Sender::Stranger).map_err(fails)?;
            }
            Ok(())
        };
        let mut instants = vec![common::far()];
        for (index, (writer, write, hour, by)) in log.iter().enumerate() {
            let at = moment(hour * 3600);
            instants.push(at);
            let (ours, theirs) = match write {
                Write::Todo(draft) => {
                    let event = Draft { actor: by, ..draft.clone() }.at(at);
                    (composed[*writer].append(todo(event.clone())), todos[*writer].append(event))
                }
                Write::Define(called, body) => {
                    let event = mk_defined(name(called), at, actor(by), body.clone(), "");
                    (
                        composed[*writer].append(Both::of(Side::Right(event.clone()))),
                        alone[*writer].append(event),
                    )
                }
            };
            prop_assert_eq!(ours.ok(), theirs.ok());
            if index == log.len() / 2 {
                sync_all()?;
            }
        }
        sync_all()?;
        for writer in 0..2 {
            let nodes = composed[writer].held().map_err(fails)?.dag.nodes().map_err(fails)?;
            let (side, bodies) = Kept::sides(nodes.clone());
            let held = todos[writer].held().map_err(fails)?.dag.nodes().map_err(fails)?;
            for at in &instants {
                let ours = view::entries(&side, &bodies, *at, &roster()).map_err(fails)?;
                let theirs = view::entries(&held, &bodies, *at, &roster()).map_err(fails)?;
                prop_assert_eq!(ours, theirs);
            }
            let theirs = alone[writer].held().map_err(fails)?.dag.nodes().map_err(fails)?;
            prop_assert_eq!(named(Node::right(nodes)), named(theirs));
        }
    }
}

/// The store of todos that the command line of release 0.11.0 wrote, before
/// the schema of definitions existed: `init`, five `add`s with a priority, a
/// deadline, `--as` references and a detail, a `revise`, a `done`, and a
/// `done` by `triage` (`core/tests/fixtures/todos-0.11`).
fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/todos-0.11")
}

/// A copy of the fixture's objects in a new scratch directory, so that no
/// read or write touches the fixture.
fn copied() -> crate::memory::Scratch {
    let scratch = crate::memory::Scratch::new("definitions");
    let objects = scratch.0.join("todos/objects");
    std::fs::create_dir_all(&objects).expect("a scratch directory");
    for file in std::fs::read_dir(fixture().join("objects")).expect("the fixture") {
        let file = file.expect("a file").path();
        std::fs::copy(&file, objects.join(file.file_name().expect("a name"))).expect("copies");
    }
    scratch
}

/// Law 110 for a real store of todos on disk, written before this change:
/// opened at `Composed<Todo>`, it reads every object with its own bytes,
/// `verify` finds what it finds at the todo schema alone, which is nothing,
/// and the todo side lists the same rows at every instant of the store. The
/// store holds no body, so a reader at the todo schema alone reads the same
/// rows with no bodies.
///
/// Then a program writes the first `Defined`. The composed store verifies
/// and takes later writes. A program that opens the directory at the todo
/// schema alone reads the `Defined` as a print that does not parse, leaves
/// it out of the history, and refuses every write (SPEC §4, "The
/// composition goes one way").
#[test]
fn a_store_of_todos_written_before_definitions_opens_at_the_composed_schema() {
    let scratch = copied();
    let root = scratch.0.join("todos");
    let alone: EventStore<TodoEvent<Todo>, Untrusted> = EventStore::new(&root, roster());
    let composed: EventStore<Kept, Untrusted> = EventStore::at(&root, roster(), kept());
    for file in std::fs::read_dir(root.join("objects")).expect("the copy") {
        let file = file.expect("a file").path();
        let bytes = std::fs::read(&file).expect("reads");
        let name =
            Hash::new(file.file_stem().and_then(|n| n.to_str()).expect("a name")).expect("a hash");
        let dag = composed.dag().expect("reads");
        let object = dag.get(&name).expect("every object reads");
        assert_eq!(canonical_envelope(object).into_bytes(), bytes);
    }
    assert_eq!(composed.verify(), alone.verify());
    assert_eq!(composed.verify(), vec![]);
    let nodes = composed.dag().expect("reads").nodes().expect("a history");
    let (side, bodies) = Kept::sides(nodes);
    assert!(bodies.is_empty(), "the store holds no body");
    let held = alone.dag().expect("reads").nodes().expect("a history");
    for day in 3..12 {
        let at = Datetime::new(2027, 1, day, 9, 0, 0, 0).expect("an instant");
        for policy in [roster(), Untrusted::none()] {
            assert_eq!(
                view::entries(&side, &bodies, at, &policy).expect("folds"),
                view::entries(&held, &Library::new(), at, &policy).expect("folds"),
            );
        }
    }

    let at = Datetime::new(2027, 1, 12, 9, 0, 0, 0).expect("an instant");
    let first = composed
        .append(defined("not", at, "ada", &library().not))
        .expect("the composed store takes a Defined");
    assert_eq!(composed.verify(), vec![]);
    let excluded = alone.dag().expect("reads").excluded();
    assert_eq!(excluded.len(), 1);
    assert_eq!(excluded[0].name, first);
    assert!(matches!(excluded[0].why, Some(Unread::Unparsed(_))));
    let later = mk_spec_revised("ship", at, "ada", flat(0.4), "").expect("an event");
    assert!(
        alone.append(later.clone()).is_err(),
        "the store alone refuses"
    );
    composed
        .append(todo(later))
        .expect("the composed store takes it");
}

/// Law 118: a body that arrives never takes a number away, under any limit.
/// The bodies held are `identity` and `d0` to `d2`, and the limit is 767. A
/// row is `identity` over a schedule whose piece from the second hour is a
/// call of `d3` on one node. While `d3` is not held, the call of `identity`
/// reaches it, so it does not expand: the row does not link, at every
/// instant, with `definition not held: d3`. Once `d3` arrives, the call costs
/// 768 nodes, more than the limit: the row does not link, `TooLarge`. Under
/// the default limit it then reads 0.3 before the second hour and 0.5 from
/// it.
#[test]
fn a_body_that_arrives_never_takes_a_number_away() {
    let lib = library();
    let at = moment(0);
    let schedule = fpl::mk_piecewise(
        flat(0.3),
        vec![(
            instant_of(moment(7200)),
            call(&lib.family[3], &[term(&flat(0.5))]),
        )],
    )
    .expect("a schedule");
    let x = priced("x", at, "ada", call(&lib.identity, &[term(&schedule)]));
    let mut events = vec![defined("identity", at, "ada", &lib.identity)];
    for (k, body) in lib.family.iter().take(3).enumerate() {
        events.push(defined(&format!("d{k}"), at, "ada", body));
    }
    events.push(x);
    let (_, before) = prodrome_of("late", events.clone());
    events.push(defined("d3", at, "ben", &lib.family[3]));
    let (_, after) = prodrome_of("late", events);
    let read = |objects: &[Envelope<Kept>], limit: u128, seconds: i64| {
        let reader = Reader {
            roster: Untrusted::none(),
            limit,
        };
        let rows = rows(
            dag_of(objects).nodes().expect("a history"),
            moment(seconds),
            &reader,
        );
        let row = row(&rows, "x");
        (row.value().ok(), calls(row))
    };
    for seconds in [3600, 10_800] {
        let (value, findings) = read(&before, 767, seconds);
        assert_eq!(value, None);
        assert_eq!(
            findings,
            [Unexpanded::Undefined(lib.family[3].hash().clone())].into()
        );
        let (value, findings) = read(&after, 767, seconds);
        assert_eq!(value, None);
        assert_eq!(
            findings,
            [Unexpanded::TooLarge(lib.identity.hash().clone(), 768)].into()
        );
    }
    assert_eq!(read(&after, prodrome::term::LIMIT, 3600).0, Some(Some(0.3)));
    assert_eq!(
        read(&after, prodrome::term::LIMIT, 10_800).0,
        Some(Some(0.5))
    );
}
