//! The REFERENCE module's exports: the todo schema at the reference payload,
//! every one answering as it did before the exports were generic over a
//! schema (`snapshots/dag-1.txt`). See the crate's header for the surface.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::event::{Envelope, Hash, TodoEvent};
use prodrome::fold::{self, Product};
use prodrome::fpl::{datetime_of, instant_of, iso, print_term, scalars};
use prodrome::policy::Policy;
use prodrome::registers::{self, Node};
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::sides::Sided;
use prodrome_wasm_exports::{self as exports, json, name_of, Composed, Opening, Read, Replica};
use serde_json::{json, Value};
use wasm_bindgen::prelude::*;

use prodrome_wasm_exports::findings::{unknown_keys, unknown_text};
use prodrome_wasm_exports::linked::{linked_json, one_term, standing_json, standings_json};
use prodrome_wasm_exports::wire::{
    json_candidates, json_entries, json_env, json_marker, json_next_change, json_reading,
    json_record, json_tended, json_terms, object, parse_env, parse_instant, parse_linked,
    parse_moment, parse_names, parse_observation, parse_prodrome, parse_specs, parse_stores,
    parse_term, parse_untrusted, strings, History, Refusal, Rows, Select,
};

/// THE RECORD SHAPE THIS MODULE WAS BUILT WITH: `prodrome::reference::Todo`,
/// the shape `conformance/*.py` was taken with. A host with its own payload,
/// or its own schemas, builds its own module with
/// `prodrome_wasm_exports::schema!` (see that crate's header).
type Record = prodrome::reference::Todo;

type Event = TodoEvent<Record>;

/// The schema of every store this module reads: the todo schema composed with
/// the schema of definitions (SPEC §4, "A store of todos with definitions").
/// A store that holds no `Defined` reads at it as at the todo schema alone.
type Kept = Composed<Record>;
type Object = Envelope<Kept>;

// The store of todos through the generic path, beside the free functions
// below that have always answered for it: `new Todos(prints)`.
prodrome_wasm_exports::schema!(Todos = Record, composed);

// Any schema declared as data, given at construction and admitted when its
// laws hold: `new Declared(schemaText, objects)`.
prodrome_wasm_exports::schema!(Declared, declared);

/// A refusal, as the exception a JS caller catches. Every entry point returns
/// one rather than panicking: a browser that aborts inside the Wasm leaves the
/// module poisoned for the rest of the session, and the SubtleCrypto fallback
/// can only run if the failure arrived as a value.
fn refused(reason: Refusal) -> JsError {
    JsError::new(&reason)
}

fn printed(value: &Value) -> Result<String, JsError> {
    exports::printed(value).map_err(refused)
}

/// The crate version, so a page can say WHICH core answered it.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_owned()
}

/// SPEC §2's printable set: its Unicode version and its SHA-256
/// ([`exports::printable`]).
#[wasm_bindgen]
pub fn printable() -> String {
    exports::printable()
}

// --- §3: verify --------------------------------------------------------------

/// §3's `verify`, for the set of objects a browser was handed: the reference
/// schema's [`exports::verify`].
///
/// `objects` is a JSON list of texts, each the print of an object. The core
/// computes each name.
#[wasm_bindgen]
pub fn verify_objects(objects: &str) -> Result<String, JsError> {
    exports::verify(&composed(objects)?).map_err(refused)
}

/// A replica on a stranger's list of texts.
pub(crate) fn composed(objects: &str) -> Result<Replica<Kept>, JsError> {
    Opening::stranger(objects)
        .and_then(Replica::composed)
        .map_err(refused)
}

/// The objects, read at [`Kept`], and the nodes of their todo side.
pub(crate) fn todo_nodes(
    replica: &Replica<Kept>,
) -> Result<(Read<'_, Kept>, Vec<Node<Event>>), JsError> {
    let read = replica.read().and_then(Read::whole).map_err(refused)?;
    let (nodes, _) = Kept::sides(read.nodes.to_vec());
    Ok((read, nodes))
}

/// Per todo, its events in causal order with the object that carries each —
/// `json_entry`'s `stream` and `json_series`'s `markers`, from one pass.
fn streams(nodes: &[Node<Event>]) -> BTreeMap<String, Vec<(Hash, Event)>> {
    let mut out: BTreeMap<String, Vec<(Hash, Event)>> = BTreeMap::new();
    for node in nodes {
        if let Some(event) = node.event() {
            out.entry(event.header.todo.as_str().to_owned())
                .or_default()
                .push((*node.name(), event.clone()));
        }
    }
    out
}

// --- §6: the folds -----------------------------------------------------------

/// §6.1–6.5 at `at` (ISO, or `null` for everything the chain holds), under
/// `untrusted` — a list of actor names, read as the REFERENCE policy (§5),
/// which arrives from the server because WHICH actors a host stands behind is
/// instance knowledge and a core that guessed it would fold a different chain
/// while claiming to fold the same one. The wire is what it always was; since
/// 0.3 the core takes a `policy::Policy` and this array becomes one.
///
/// The answer is the five folds, each keyed by todo id and shaped the way
/// `view.py` already puts it on the wire:
///
/// - `env`      — §6.1, as `{outcomes, tended}` — §7's environment shape, so
///                it is also a legal argument to [`fulfillment`] and [`explain`]
/// - `specs`    — §6.2, each a [`json::to_json`] term
/// - `content`  — §6.3, each the reference's `json_authored` MINUS `rich`
/// - `flatten`  — §6.4, each a [`json::to_json`] term: the todo's fulfillment
///                FUNCTION, which is what a `value` and a series are read off
/// - `functions`— every todo the objects mention, each its `flatten` function
///                or `absent` where it has none: what a `ref` links against
///                (§7.2), and so [`link`]'s `specs` for a chain
/// - `history`  — §6.5, as `{bindings, tended}`, and the argument
///                [`series_knots`] wants, so that a knot in the past is
///                evaluated against the environment as of that past instant
///
/// `stream` rides beside them — per todo, its events in causal order with the
/// object carrying each — because an `Entry` on the wire has one, and a locally
/// folded list that dropped it would be a DIFFERENT list rather than the same
/// one computed here.
#[wasm_bindgen]
pub fn fold(objects: &str, at: Option<String>, untrusted: &str) -> Result<String, JsError> {
    let replica = composed(objects)?;
    let (read, nodes) = todo_nodes(&replica)?;
    let policy = parse_untrusted(untrusted).map_err(refused)?;
    let moment = read
        .moment(parse_moment("at", at).map_err(refused)?)
        .map_err(refused)?;
    let state = registers::fold(&nodes);
    let now = instant_of(moment);
    let mut env = prodrome::fpl::Env::new();
    let (mut specs, mut content, mut flat) = (BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
    for prodrome in state.prodromes().values() {
        let one = fold::env(prodrome, now, &policy);
        env.outcomes.extend(one.outcomes);
        env.tended.extend(one.tended);
        specs.extend(fold::specs(prodrome, now, &policy));
        content.extend(fold::content(prodrome, now));
        flat.extend(fold::flatten(prodrome, now, &policy).map_err(|e| refused(e.0))?);
    }
    let functions = Value::Object(
        fold::link_specs(&flat, state.entities().map(|(todo, _)| todo))
            .into_iter()
            .map(|(todo, term)| (todo, json::to_json(&term)))
            .collect(),
    );

    // Each todo's candidate bindings as a step function of time: its
    // readings mapped to their outcomes, a knot where they change; and every
    // binding tending. What `series_knots` reads back.
    let mut bindings = serde_json::Map::new();
    let mut tended = BTreeMap::new();
    for (todo, stream) in state.entities() {
        for stamp in stream
            .iter()
            .filter(|s| policy.standing(&s.name, &*s.event).binds())
        {
            for write in fold::Write::of(&stamp.event) {
                if let fold::Write::Tend(at) = write {
                    tended
                        .entry(todo.as_str().to_owned())
                        .or_insert_with(BTreeSet::new)
                        .insert(at);
                }
            }
        }
        let outcomes = fold::readings(stream, None, &policy)
            .map(|registers| registers.outcomes())
            .normal();
        let timeline: Vec<Value> = outcomes
            .knots()
            .iter()
            .map(|(at, reading)| json!({ "at": iso(*at), "binding": json_reading(reading) }))
            .collect();
        if !timeline.is_empty() {
            bindings.insert(todo.as_str().to_owned(), Value::Array(timeline));
        }
    }
    let history = json!({ "bindings": bindings, "tended": json_tended(&tended) });
    let stream = Value::Object(
        streams(&nodes)
            .iter()
            .map(|(todo, events)| {
                (
                    todo.clone(),
                    Value::Array(
                        events
                            .iter()
                            .map(|(name, event)| json_marker(name, event))
                            .collect(),
                    ),
                )
            })
            .collect(),
    );

    printed(&object(vec![
        ("at", Value::String(iso(instant_of(moment)))),
        ("env", json_env(&env)),
        ("specs", json_candidates(&specs, json::to_json)),
        (
            "content",
            json_candidates(&content, |record| {
                json_record(&record.header, &record.payload)
            }),
        ),
        ("flatten", json_terms(&flat)),
        ("functions", functions),
        ("history", history),
        ("stream", stream),
    ]))
}

/// §6.6 — the registers that are in conflict: a DAG's concurrent writes that
/// no later write has settled, by todo and by register name, each write named
/// by the object that made it.
///
/// `{}` on a chain, which is why this is a separate call and not a sixth key
/// on [`fold()`]: the answer is empty on today's store, and an ancestry bitset
/// per object is not a cost to pay on every fold to learn that again.
#[wasm_bindgen]
pub fn registers(objects: &str, at: Option<String>, untrusted: &str) -> Result<String, JsError> {
    let replica = composed(objects)?;
    let (_, nodes) = todo_nodes(&replica)?;
    let policy = parse_untrusted(untrusted).map_err(refused)?;
    let moment = parse_moment("at", at)
        .map_err(refused)?
        .map(datetime_of)
        .transpose()
        .map_err(|e| refused(format!("at: {e}")))?;
    let state = registers::fold(&nodes);
    let conflicts = Value::Object(
        state
            .entities()
            .filter_map(|(todo, stream)| {
                let found = fold::read(stream, moment.map(instant_of), &policy).conflicts();
                (!found.is_empty()).then(|| {
                    let by_kind = found
                        .into_iter()
                        .map(|(kind, names)| {
                            let names = names.iter().map(|name| name.to_hex());
                            (kind.to_string(), strings(names))
                        })
                        .collect();
                    (todo.as_str().to_owned(), Value::Object(by_kind))
                })
            })
            .collect(),
    );
    printed(&object(vec![("conflicts", conflicts)]))
}

/// §6.7 — every todo the chain has ever mentioned, as the folds see it at `at`
/// (ISO, or `null` for everything the chain holds), under `untrusted`.
///
/// THE COMPOSITION IS THE CORE'S. Until this existed the tab performed it
/// itself — two [`fold()`]s, a [`registers()`] call, and the page's TypeScript deciding
/// what a claim is, when an entry is provisional, and which environment prices
/// it. That was a second reading of §6.7 in a second language,
/// which is exactly what this crate exists to prevent, and it is gone.
///
/// `records` is the lookup an entry's `content` NAME implies: an entry carries
/// the name of the winning content object and never the record, and a browser
/// holding those objects as TEXT cannot open one without the §2 parser — which
/// is here. So the answer carries the records the rows actually name, and
/// nothing else: it is the caller's own lookup done on the caller's behalf,
/// not the Prodrome deciding what a body is for. The shape is
/// [`json_record`] — `todo`, `at`, `actor` and the payload's own fields
/// under the names it stores them by.
///
/// `order` is the rows' todo ids in §6.7's list order ([`prodrome::view::list_order`]):
/// most urgent first, then every row with no number — `absent`, or not
/// linking — by id. A page lists in it and does not sort for itself.
///
/// `created` is the other half of that lookup, for a todo with NO record: per
/// todo, the instant of its first `Created` and the text of its last — what
/// `prodrome list` shows as the body when there is no record to read one
/// from. Every `Created` in the chain counts, before `at` or after, exactly
/// as the command line gathers them; the rows say what `at` believes. Whether
/// a todo exists at `at` is each row's `begun`, and not `created`: an item
/// that content records alone make has no `Created` (law 87). Where a row's
/// `conflicts.content` names `Created` events, `created` holds the texts of
/// those events, joined by `" | "`. Such a todo has no record, and a page
/// shows these texts as its body.
#[wasm_bindgen]
pub fn entries(objects: &str, at: Option<String>, untrusted: &str) -> Result<String, JsError> {
    let replica = composed(objects)?;
    let read = replica.read().and_then(Read::whole).map_err(refused)?;
    let policy = parse_untrusted(untrusted).map_err(refused)?;
    let moment = read
        .moment(parse_moment("at", at).map_err(refused)?)
        .map_err(refused)?;
    let rows = Rows::of(read.dag, moment, &policy).map_err(|e| refused(e.to_string()))?;
    printed(&json_entries(&rows, &Select::Every).map_err(|e| refused(e.to_string()))?)
}

// --- §3 and §4: SEALING, so a replica can append ------------------------------

/// A lifecycle event, as its CANONICAL PRINT — §4's five same-shaped kinds
/// (`Created`, `Completed`, `Cancelled`, `Reopened`, `Tended`), through the very `mk_*`
/// constructors that are their parse boundary.
///
/// This exists because a replica has to be able to append WITH NO NETWORK, and
/// the only alternative was a printer written in TypeScript — a second
/// implementation of §2's grammar, which is exactly what this crate exists to
/// prevent. The caller supplies four strings; the core decides whether they are
/// a value, spells it, and refuses if they are not.
///
/// The answer is a print rather than JSON because the print IS the value's
/// identity (§3): it is what [`seal`] hashes, what the file holds, and what
/// crosses every other boundary in this system.
///
/// ⚠️ `at` IS THE CALLER'S CLAIM AND NOTHING CLAMPS IT (§1). A device with a
/// wrong clock produces an event dated in the future; `verify` reports what it
/// must and no layer here rewrites it.
#[wasm_bindgen]
pub fn lifecycle(
    kind: &str,
    todo: &str,
    at: &str,
    actor: &str,
    note: &str,
) -> Result<String, JsError> {
    let at = parse_instant("at", at).map_err(refused)?;
    let at = datetime_of(at).map_err(|e| refused(format!("at: {e}")))?;
    let event: Event = match kind {
        "Created" => prodrome::event::mk_created(todo, at, actor, "", note),
        "Completed" => prodrome::event::mk_completed(todo, at, actor, note),
        "Cancelled" => prodrome::event::mk_cancelled(todo, at, actor, note),
        "Reopened" => prodrome::event::mk_reopened(todo, at, actor, note),
        "Tended" => prodrome::event::mk_tended(todo, at, actor, note),
        other => {
            return Err(refused(format!(
                "kind must be one of Created, Completed, Cancelled, Reopened, Tended, got {other:?}"
            )));
        }
    }
    .map_err(|e| refused(e.to_string()))?;
    Ok(prodrome::event::canonical(&event))
}

/// One object's name and its bytes, the way `/api/objects` carries them.
fn object_of(envelope: &Object) -> Result<String, JsError> {
    let literal = prodrome::event::canonical_envelope(envelope);
    printed(&object(vec![
        ("name", Value::String(name_of(&literal))),
        ("literal", Value::String(literal)),
    ]))
}

/// The event a sealing call was given, or `None` — a print, read back through
/// the closed vocabulary of the todo schema and every `mk_*` rule, so a
/// caller cannot seal a record the constructors would have refused. The event
/// is a todo event of [`Kept`], as the command line writes one.
fn event_of(event: Option<String>) -> Result<Option<Kept>, JsError> {
    event
        .map(|print| {
            prodrome::event::parse_event::<Event>(&Default::default(), &print)
                .map(|event| Both::of(Side::Left(event)))
                .map_err(|e| refused(format!("event: {e}")))
        })
        .transpose()
}

/// §3 — SEAL AN EVENT ONTO THE HEADS A REPLICA HOLDS, and answer with the name
/// and the bytes.
///
/// `prev` is a JSON array of head names: none is genesis (`Sealed(prev='')`),
/// one is an ordinary `Sealed`, and two or more is a `Woven` that writes and
/// joins at once. `event` is a lifecycle print from [`lifecycle`] or an
/// `Authored` print the box authored (`POST /api/author`), and `null` is only
/// legal with two parents or more, where it is a plain merge — see
/// [`merge_object`], which is the door that says so in its name.
///
/// THIS IS THE WHOLE OF WHAT A PHONE NEEDS TO WRITE. Print through the core's
/// printer, hash the print: the name is `sha256(utf8(print))`, which is what
/// the store's filename is and what the box rehashes on receipt. So a replica
/// and a box independently agree on what an object is CALLED, with nothing in
/// between them but bytes.
#[wasm_bindgen]
pub fn seal(prev: &str, event: Option<String>) -> Result<String, JsError> {
    let parents = parse_names("prev", prev).map_err(refused)?;
    let event = event_of(event)?;
    let envelope = match (parents.len(), event) {
        (0, Some(event)) => prodrome::event::mk_sealed(None, event),
        (1, Some(event)) => prodrome::event::mk_sealed(parents.into_iter().next(), event),
        (_, event) => {
            prodrome::event::mk_woven(parents, event).map_err(|e| refused(e.to_string()))?
        }
    };
    object_of(&envelope)
}

/// §3 — A MERGE: `Woven(parents, event)` over two heads or more.
///
/// `event` is `null` for the ordinary case, and that is the design rather than
/// an omission: a merge asserts STRUCTURE, not a fact about a todo, so it
/// carries no author, no instant and no id. Two replicas joining the same
/// heads therefore produce the same bytes — `mk_woven` sorts the parents — and
/// the union of two histories stays a union however many times it is taken.
///
/// A caller that wants the join ATTRIBUTED passes an ordinary event print, and
/// the object is a write and a join at once.
#[wasm_bindgen]
pub fn merge_object(parents: &str, event: Option<String>) -> Result<String, JsError> {
    let parents = parse_names("parents", parents).map_err(refused)?;
    let event = event_of(event)?;
    let envelope = prodrome::event::mk_woven(parents, event).map_err(|e| refused(e.to_string()))?;
    object_of(&envelope)
}

// --- §7: the evaluator -------------------------------------------------------

/// §7 — what a term is worth at an instant, under an environment.
///
/// `term` is a closed term or the JSON of a link ([`link`]). A link reads its
/// standing at `now`: the value of its term, `undefined` on a loop, which
/// reads `∅` (SPEC §7.2), and the thrown refusal where it does not link,
/// with the unknown nodes. A caller tells a loop from a term that reads `∅`
/// by the link's own JSON.
///
/// A `f64` and not a printed number: this is the one answer a caller does
/// arithmetic on (the graph page compares it with the server's knot to 1e-9),
/// and a decimal string in between would be a rounding nobody asked for.
/// `undefined` is `∅`: the term has no value there, which is not a number.
#[wasm_bindgen]
pub fn fulfillment(term: &str, now: &str, env: &str) -> Result<Option<f64>, JsError> {
    let linked = parse_linked("term", term).map_err(refused)?;
    let now = parse_instant("now", now).map_err(refused)?;
    let env = parse_env(env).map_err(refused)?;
    match linked.fulfillment(now, &env) {
        prodrome::fpl::Standing::Term(value) => Ok(value),
        prodrome::fpl::Standing::OnLoop => Ok(None),
        prodrome::fpl::Standing::Unknown(unknown) => Err(refused(format!(
            "does not link: {}",
            unknown_text(&unknown)
        ))),
    }
}

/// §7 — when `term`'s value, read through `observation` (`{levels,
/// rounding}`, a whole percent being `{"levels": 100, "rounding":
/// "nearest"}`), next changes after `now` under `env`: `{at, exact}`, `at`
/// an ISO instant or `null` for never, and `exact` where it is the observed
/// value's next step rather than a bound never later than it. A page
/// schedules its next redraw at `at` instead of on a ticking clock.
///
/// `term` is a closed term or the JSON of a link. A link changes where the
/// value of its term changes, and at a knot of its schedule where what the
/// observation sees changes: a loop is seen as `∅`, and a stretch that does
/// not link as itself (law 38).
///
/// # Errors
///
/// A term that is not closed, an instant, environment or observation that
/// does not parse: the thrown refusal.
#[wasm_bindgen]
pub fn next_change(term: &str, now: &str, env: &str, observation: &str) -> Result<String, JsError> {
    let linked = parse_linked("term", term).map_err(refused)?;
    let now = parse_instant("now", now).map_err(refused)?;
    let env = parse_env(env).map_err(refused)?;
    let observation = parse_observation(observation).map_err(refused)?;
    printed(&json_next_change(prodrome::observe::linked_next_change(
        &linked,
        now,
        &env,
        observation,
    )))
}

/// §2 → §7: a term as the CHAIN stores it — its canonical print, the text
/// inside a `SpecRevised` or an `Authored` — read back as the JSON shape
/// everything else here speaks.
///
/// The one place the literal grammar is reachable from JavaScript, and it
/// exists because the grammar is the STORED form: `conformance/series.py`
/// gives each term as a print, an object's literal carries its spec as a
/// print, and without this the two would have to be re-parsed on the JS side —
/// which is the second implementation of §2 that this crate exists to prevent.
#[wasm_bindgen]
pub fn term_json(literal: &str) -> Result<String, JsError> {
    let term = prodrome::fpl::parse_term(literal).map_err(|e| refused(format!("term: {}", e.0)))?;
    printed(&json::to_json(&term))
}

/// §7's explain tree — `Cofree TermF Annotation` as [`json::explain`] writes it: the
/// term's own shape, each node carrying the value it had at the moment its
/// parent used it. A DECORATION, never a second reading.
///
/// `term` is a closed term or the JSON of a link. A link explains its
/// standing at `now`: the tree of its term, `{"standing": "loop", "value":
/// null}` on a loop, and `{"standing": "unknown", "nodes": [...], "value":
/// null}` where it does not link.
#[wasm_bindgen]
pub fn explain(term: &str, now: &str, env: &str) -> Result<String, JsError> {
    let linked = parse_linked("term", term).map_err(refused)?;
    let now = parse_instant("now", now).map_err(refused)?;
    let env = parse_env(env).map_err(refused)?;
    printed(&match linked.at(now) {
        prodrome::fpl::Standing::Term(closed) => json::explain(closed, now, &env),
        standing => {
            let mut tree = standing_json(standing, |_| Value::Null);
            tree["value"] = Value::Null;
            tree
        }
    })
}

/// §7.1 — a term with every `After` resolved against a snapshot, so a page
/// that redraws a curve stops paying for a lookup per node per sample.
///
/// The compiled term comes back as its canonical PRINT and not as the JSON
/// shape, because a compiled term is a term and [`term_json`] already reads
/// one — and because the print is what a caller would cache. Evaluate it with
/// `fulfillment(compiled, now, "{}")`: the empty environment, which is the
/// whole claim, since nothing is left in it that could read one.
///
/// `links` is not decoration. A cancelled upstream compiles to a 1.0 that no
/// reader could otherwise tell from a demand met (§7), and this is where the
/// boundary is told which is which.
///
/// `term` is a closed term or the JSON of a link. A link of one `Term`
/// stretch compiles as its term. Any other link compiles stretch by stretch
/// ([`prodrome::chain::compile_linked`]), and the answer is the JSON of the
/// link with `{"term": <print>, "links": [...]}` on each `Term` stretch, so
/// that each stretch keeps its own links.
#[wasm_bindgen]
pub fn compile(term: &str, env: &str) -> Result<String, JsError> {
    let linked = parse_linked("term", term).map_err(refused)?;
    let env = parse_env(env).map_err(refused)?;
    let compiled = prodrome::chain::compile_linked(&linked, &env);
    let print = |compiled: &prodrome::chain::Compiled| {
        object(vec![
            ("term", Value::String(print_term(&compiled.term().term()))),
            (
                "links",
                Value::Array(
                    compiled
                        .links()
                        .iter()
                        .map(|link| json::scalars_json(&scalars(&link.fields())))
                        .collect(),
                ),
            ),
        ])
    };
    printed(&match one_term(&compiled) {
        Some(one) => print(one),
        None => standings_json(&compiled, print),
    })
}

/// §7.2 — every `ref` in `term` bound to the todo it names, recursively:
/// [`link_in`] with `specs` as the legacy home member, whose environment is
/// empty, and no other store.
#[wasm_bindgen]
pub fn link(term: &str, specs: &str) -> Result<String, JsError> {
    let term = parse_term("term", term).map_err(refused)?;
    let specs = parse_specs(specs).map_err(refused)?;
    let stores = prodrome::fpl::Stores::new().with(
        prodrome::fpl::Prodrome::Legacy,
        prodrome::fpl::Member {
            specs,
            env: prodrome::fpl::Env::new(),
        },
    );
    printed(&linked_json(&prodrome::fpl::link_term(
        &term,
        &prodrome::fpl::Prodrome::Legacy,
        &stores,
    )))
}

/// §7.2's `link_term`: `term`, a term that is no todo's function, linked as
/// a function of the member `home` of `stores` (a genesis, or `null` for the
/// legacy chain). `stores` is the set of prodromes that a link reads, home
/// member included, as the `prices` answer of the stores' objects puts them
/// (`[{genesis, env, functions}]`, see [`parse_stores`]).
///
/// The answer is the JSON of a link ([`prodrome_wasm_exports::linked`]): a
/// closed term where the link is one `Term` stretch, and otherwise the
/// schedule of its standings — a closed term, a loop, or the nodes that the
/// set does not hold. It goes straight back into [`fulfillment`],
/// [`explain`], [`compile`], [`next_change`] and [`series_knots`].
#[wasm_bindgen]
pub fn link_in(term: &str, home: Option<String>, stores: &str) -> Result<String, JsError> {
    let term = parse_term("term", term).map_err(refused)?;
    let home = parse_prodrome("home", home).map_err(refused)?;
    let stores = parse_stores(stores).map_err(refused)?;
    printed(&linked_json(&prodrome::fpl::link_term(
        &term, &home, &stores,
    )))
}

/// §7.2's `link`: the function of the todo `key` of the member `genesis`
/// (`null` for the legacy chain) of `stores`, linked, as the JSON of
/// [`link_in`]. A todo on a loop reads `{"standing": "loop"}` where it is on
/// the loop, and a todo that `stores` does not hold does not link.
#[wasm_bindgen]
pub fn link_node(genesis: Option<String>, key: &str, stores: &str) -> Result<String, JsError> {
    let home = parse_prodrome("genesis", genesis).map_err(refused)?;
    let stores = parse_stores(stores).map_err(refused)?;
    let node = prodrome::fpl::Node::new(home, key);
    printed(&linked_json(&prodrome::fpl::link(&node, &stores)))
}

/// §7.2's `link` of every todo of the member `genesis` (`null` for the
/// legacy chain) of `stores`, through one `fpl::Links`: `{<key>: link}`,
/// each link the JSON that [`link_node`] answers for the key. The value
/// builds each function and each component once for all the todos, so a
/// page that shows every todo of a store pays the graph once and not once
/// for each todo. A member that `stores` does not hold has no todo, and the
/// answer is `{}`.
#[wasm_bindgen]
pub fn link_nodes(genesis: Option<String>, stores: &str) -> Result<String, JsError> {
    let home = parse_prodrome("genesis", genesis).map_err(refused)?;
    let stores = parse_stores(stores).map_err(refused)?;
    let mut links = prodrome::fpl::Links::new(&stores);
    let keys = stores
        .member(&home)
        .map(|member| member.specs.keys())
        .into_iter()
        .flatten();
    let answer = keys
        .map(|key| {
            let node = prodrome::fpl::Node::new(home.clone(), key);
            (key.clone(), linked_json(&links.link(&node)))
        })
        .collect();
    printed(&Value::Object(answer))
}

/// §7's knots — the curve a graph draws over `[from, to]`, and whether the
/// knots ARE the curve. A knot's value is `null` where the term reads `∅`.
///
/// `history` is the environment as a function of time ([`fold()`]'s key of that
/// name), because every knot is evaluated against the environment AS OF its own
/// instant: a dependency an `After` reads is unbound before it completed and
/// bound from then, exactly as `view.series_of` does it.
///
/// `term` is a closed term or the JSON of a link. A link draws each stretch:
/// a loop as knots `∅`, and a stretch that does not link as a span of
/// `unlinked` (`[{from, to, nodes}]`), over which a page draws no line.
#[wasm_bindgen]
pub fn series_knots(term: &str, from: &str, to: &str, history: &str) -> Result<String, JsError> {
    let linked = parse_linked("term", term).map_err(refused)?;
    let from = parse_instant("from", from).map_err(refused)?;
    let to = parse_instant("to", to).map_err(refused)?;
    let past = History::parse(history).map_err(refused)?;
    let series = prodrome::breaks::linked_series_knots(&linked, from, to, |at| past.at(at));
    let mut answer = vec![
        (
            "knots",
            Value::Array(
                series
                    .knots
                    .iter()
                    .map(|knot| {
                        Value::Array(vec![Value::String(iso(knot.at)), Value::from(knot.value)])
                    })
                    .collect(),
            ),
        ),
        ("exact", Value::Bool(series.exact)),
    ];
    // A link that links over the whole window answers as a closed term does,
    // with no key `unlinked`.
    if !series.unlinked.is_empty() {
        answer.push((
            "unlinked",
            Value::Array(
                series
                    .unlinked
                    .iter()
                    .map(|span| {
                        let mut out = serde_json::Map::new();
                        out.insert("from".into(), Value::String(iso(span.from)));
                        out.insert("to".into(), Value::String(iso(span.to)));
                        out.extend(unknown_keys(&span.nodes));
                        Value::Object(out)
                    })
                    .collect(),
            ),
        ));
    }
    printed(&object(answer))
}

#[cfg(test)]
mod tests {
    use prodrome::change::mk_change;
    use prodrome::event::{canonical_envelope, mk_created, seal_hash, Envelope};
    use prodrome::genesis::mk_genesis;
    use prodrome::literal::Datetime;
    use prodrome::schema::both::Both;
    use prodrome::schema::side::Side;
    use serde_json::{json, Value};

    /// A decay read in whole percents steps where its line crosses one, and
    /// an observation is refused, never guessed, where it is malformed.
    #[test]
    fn a_term_answers_its_next_observed_change() {
        let decay = r#"{"kind": "decay", "start": 0.9, "end": 0.1,
            "endDate": "2026-10-01T00:00:00", "leadUpHours": 100.0}"#;
        let percent = r#"{"levels": 100, "rounding": "nearest"}"#;
        let answer = |now: &str, observation: &str| {
            super::next_change(decay, now, "{}", observation)
                .map(|text| serde_json::from_str::<Value>(&text).expect("JSON"))
        };
        let before = answer("2026-09-20T00:00:00", percent).unwrap_or_else(|_| panic!("answers"));
        assert_eq!(
            before,
            json!({"at": "2026-09-26T20:00:00", "exact": true}),
            "0.98 until the window opens"
        );
        let after = answer("2026-10-02T00:00:00", percent).unwrap_or_else(|_| panic!("answers"));
        assert_eq!(after, json!({"at": null, "exact": true}));
        for malformed in [
            r#"{"levels": 0, "rounding": "nearest"}"#,
            r#"{"levels": 100, "rounding": "half"}"#,
            r#"{"levels": 100}"#,
            r#"{"levels": 100, "rounding": "up", "step": 0.01}"#,
        ] {
            // The refusal itself: a `JsError` is built only on a wasm target.
            assert!(super::parse_observation(malformed).is_err(), "{malformed}");
        }
    }

    /// Law 41 through the export: a qualified reference linked against a
    /// set of prodromes in `prices`'s shape reads the entity's function in
    /// its member, and a store or an entity the set lacks reads `∅`. The
    /// legacy member, whose genesis is `null`, is the home of the term here,
    /// and a prodrome named twice is refused.
    #[test]
    fn a_qualified_ref_links_through_the_stores_it_is_given() {
        let genesis = "ab".repeat(32);
        let other = "cd".repeat(32);
        let stores = json!([
            {"genesis": genesis, "env": {}, "functions": {"a": {"kind": "flat", "value": 0.4}}},
            {"genesis": null, "env": {}, "functions": {"a": {"kind": "flat", "value": 0.9}}},
        ])
        .to_string();
        let read = |store: &str, entity: &str| {
            let term = json!({"kind": "refIn", "store": store, "entity": entity}).to_string();
            let closed = super::link_in(&term, None, &stores).unwrap_or_else(|_| panic!("links"));
            super::fulfillment(&closed, "2026-11-01T00:00:00", "{}")
                .unwrap_or_else(|_| panic!("reads"))
        };
        assert_eq!(read(&genesis, "a"), Some(0.4), "the member's own function");
        assert_eq!(
            read(&genesis, "b"),
            None,
            "an entity the member lacks is absent"
        );
        assert_eq!(read(&other, "a"), None, "a store the set lacks is absent");
        let twice = json!([
            {"genesis": genesis, "env": {}, "functions": {}},
            {"genesis": genesis, "env": {}, "functions": {}},
        ]);
        assert!(
            super::parse_stores(&twice.to_string()).is_err(),
            "a genesis named twice"
        );
        assert!(super::parse_stores(r#"[{"genesis": "x", "env": {}, "functions": {}}]"#).is_err());
        let legacy_twice = json!([
            {"genesis": null, "env": {}, "functions": {}},
            {"genesis": null, "env": {}, "functions": {}},
        ]);
        assert!(super::parse_stores(&legacy_twice.to_string()).is_err());
    }

    /// The four points of the note's "Known gaps" that the exports settle: a
    /// node links in the set that holds its home member, a loop links to
    /// `{"standing": "loop"}`, which `fulfillment` reads as `∅` and `explain`
    /// names, and an unknown todo is a refusal of `fulfillment` and a span
    /// of `series_knots`.
    #[test]
    fn a_node_links_to_the_json_of_its_standings() {
        let stores = json!([{"genesis": null, "env": {}, "functions": {
            "a": {"kind": "ref", "todo": "a"},
            "b": {"kind": "ref", "todo": "zeta"},
            "c": {"kind": "offset", "delta": 0.5, "term": {"kind": "ref", "todo": "a"}},
        }}])
        .to_string();
        let now = "2026-11-01T00:00:00";
        let link =
            |key: &str| super::link_node(None, key, &stores).unwrap_or_else(|_| panic!("links"));
        let looped: Value = serde_json::from_str(&link("a")).expect("JSON");
        assert_eq!(
            looped,
            json!({"kind": "linked", "head": {"standing": "loop"}, "knots": []})
        );
        assert_eq!(
            super::fulfillment(&link("a"), now, "{}").unwrap_or_else(|_| panic!("reads")),
            None
        );
        let explained: Value = serde_json::from_str(
            &super::explain(&link("a"), now, "{}").unwrap_or_else(|_| panic!("explains")),
        )
        .expect("JSON");
        assert_eq!(explained, json!({"standing": "loop", "value": null}));
        assert!(super::parse_linked("term", &link("b")).is_ok());
        let unlinked: Value = serde_json::from_str(
            &super::explain(&link("b"), now, "{}").unwrap_or_else(|_| panic!("explains")),
        )
        .expect("JSON");
        assert_eq!(
            unlinked,
            json!({"standing": "unknown", "nodes": ["zeta"], "value": null})
        );
        let unknown: Value = serde_json::from_str(&link("b")).expect("JSON");
        assert_eq!(
            unknown["head"],
            json!({"standing": "unknown", "nodes": ["zeta"]})
        );
        let series: Value = serde_json::from_str(
            &super::series_knots(&link("b"), "2026-10-01T00:00:00", now, "{}")
                .unwrap_or_else(|_| panic!("draws")),
        )
        .expect("JSON");
        assert_eq!(series["knots"], json!([]));
        assert_eq!(series["unlinked"][0]["nodes"], json!(["zeta"]));
        // `c` reads `a`, which is on the loop, as `∅`: the offset of `∅`.
        let reader: Value = serde_json::from_str(&link("c")).expect("JSON");
        assert_eq!(
            reader,
            json!({"kind": "offset", "delta": 0.5, "term": {"kind": "absent"}})
        );
    }

    /// `link_nodes` answers, for each todo of the member, the link that
    /// `link_node` answers for it alone, and `{}` for a member that the set
    /// does not hold.
    #[test]
    fn the_links_of_every_todo_are_the_links_of_each_alone() {
        let stores = json!([{"genesis": null, "env": {}, "functions": {
            "a": {"kind": "ref", "todo": "a"},
            "b": {"kind": "ref", "todo": "zeta"},
            "c": {"kind": "offset", "delta": 0.5, "term": {"kind": "ref", "todo": "a"}},
            "d": {"kind": "least", "terms": [{"kind": "ref", "todo": "c"}, {"kind": "flat", "value": 0.4}]},
        }}])
        .to_string();
        let parse = |text: String| -> Value { serde_json::from_str(&text).expect("JSON") };
        let every = parse(super::link_nodes(None, &stores).unwrap_or_else(|_| panic!("links")));
        let alone: serde_json::Map<String, Value> = ["a", "b", "c", "d"]
            .into_iter()
            .map(|key| {
                let linked =
                    super::link_node(None, key, &stores).unwrap_or_else(|_| panic!("links"));
                (key.to_owned(), parse(linked))
            })
            .collect();
        assert_eq!(every, Value::Object(alone));
        let elsewhere =
            super::link_nodes(Some("1".repeat(64)), &stores).unwrap_or_else(|_| panic!("links"));
        assert_eq!(parse(elsewhere), json!({}));
    }

    /// Law 120: `link_nodes` answers for a chain of 3,000 todos, each the
    /// least of a flat and the next, and for a ring of 3,000, each the
    /// reference to the next, on a stack of one MiB, the stack of the wasm
    /// module. The head of the chain does not link, for a term too deep.
    #[test]
    fn the_links_of_a_long_chain_and_a_long_ring_answer_on_one_mib() {
        let n = 3_000;
        let flat = json!({"kind": "flat", "value": 0.5});
        let reference = |i: usize| json!({"kind": "ref", "todo": format!("t{}", i % n)});
        let chain: serde_json::Map<String, Value> = (0..n)
            .map(|i| {
                let spec = if i + 1 == n {
                    flat.clone()
                } else {
                    json!({"kind": "least", "terms": [flat, reference(i + 1)]})
                };
                (format!("t{i}"), spec)
            })
            .collect();
        let ring: serde_json::Map<String, Value> = (0..n)
            .map(|i| (format!("t{i}"), reference(i + 1)))
            .collect();
        for (functions, needle) in [(chain, r#""tooDeep":true"#), (ring, "loop")] {
            let stores = json!([{"genesis": null, "env": {}, "functions": functions}]).to_string();
            let answer = std::thread::scope(|scope| {
                std::thread::Builder::new()
                    .stack_size(1 << 20)
                    .spawn_scoped(scope, || super::link_nodes(None, &stores).map_err(|_| ()))
                    .expect("a thread")
                    .join()
                    .expect("the links answer on a stack of one MiB")
            })
            .expect("the links");
            assert!(answer.contains(needle), "{needle}");
        }
    }

    /// Law 124: a closed term at the bound on the depth of a term crosses
    /// every export that takes a term, on a stack of one MiB, the stack of
    /// the module: `link`, `link_in` and `link_node` link it, and the link
    /// that `link_nodes` answers goes back into `fulfillment`,
    /// `next_change`, `explain`, `compile` and `series_knots`, as the
    /// viewer sends it. Each shape is one layer, or a layer under a
    /// `Piecewise`, for each level, so its JSON nests up to five levels for
    /// each level of the term, deeper than `serde_json` reads.
    #[test]
    fn a_term_at_the_bound_crosses_every_export_on_one_mib() {
        use prodrome::fpl::{self, mk_conj, mk_flat, mk_gate, mk_least, mk_offset, mk_piecewise};
        use prodrome::term::{Term, DEPTH};
        use prodrome_wasm_exports::json::to_json;

        let flat = || mk_flat(0.5).expect("a unit");
        let now = "2026-09-01T12:00:00";
        let at = fpl::parse_iso(now).expect("an instant");
        let level = |shape: usize, inner: Term| -> Term {
            let layer = match shape {
                0 => mk_least(vec![flat(), inner]),
                1 => mk_conj(vec![inner, flat()], -2.0)
                    .and_then(|conj| mk_piecewise(flat(), vec![(at, conj)])),
                _ => mk_offset(0.0, inner)
                    .and_then(|offset| mk_gate(flat(), offset))
                    .and_then(|gate| mk_piecewise(gate, vec![(at, flat())])),
            };
            layer.expect("a layer within the bound")
        };
        for shape in 0..3 {
            let levels = if shape == 2 { DEPTH / 2 } else { DEPTH };
            let term = (0..levels).fold(flat(), |inner, _| level(shape, inner));
            assert_eq!(term.depth(), DEPTH);
            let json = to_json(&term);
            let text = json.to_string();
            assert!(serde_json::from_str::<Value>(&text).is_err());
            let value = fpl::fulfillment(
                &fpl::Closed::of(&term).expect("a closed term"),
                at,
                &fpl::Env::new(),
            );
            let stores =
                json!([{"genesis": null, "env": {}, "functions": {"a": json}}]).to_string();
            std::thread::scope(|scope| {
                std::thread::Builder::new()
                    .stack_size(1 << 20)
                    .spawn_scoped(scope, || {
                        let answer = |result: Result<String, _>| {
                            result.unwrap_or_else(|_| panic!("the export answers"))
                        };
                        for linked in [
                            answer(super::link(&text, "{}")),
                            answer(super::link_in(&text, None, &stores)),
                            answer(super::link_node(None, "a", &stores)),
                        ] {
                            assert!(linked == text, "shape {shape}: the link of a closed term");
                        }
                        let links = answer(super::link_nodes(None, &stores));
                        let links = prodrome_wasm_exports::json_text::read(&links)
                            .unwrap_or_else(|e| panic!("the JSON of the links: {e}"));
                        let linked = links["a"].to_string();
                        assert!(linked == text, "shape {shape}: the link of a closed term");
                        let read = super::fulfillment(&linked, now, "{}")
                            .unwrap_or_else(|_| panic!("the term reads"));
                        assert_eq!(read, value);
                        answer(super::next_change(
                            &linked,
                            now,
                            "{}",
                            r#"{"levels": 100, "rounding": "nearest"}"#,
                        ));
                        answer(super::explain(&linked, now, "{}"));
                        answer(super::compile(&linked, "{}"));
                        answer(super::series_knots(
                            &linked,
                            "2026-08-30T00:00:00",
                            now,
                            "{}",
                        ));
                    })
                    .expect("a thread")
                    .join()
                    .expect("every export answers on a stack of one MiB");
            });
        }
    }

    /// A store of changes begins at its `Genesis`: a change with no deps
    /// names no parents, and is no beginning.
    #[test]
    fn a_store_of_changes_begins_at_its_genesis() {
        let at = Datetime::new(2026, 9, 10, 9, 0, 0, 0).expect("an instant");
        let genesis: super::Object =
            Envelope::Genesis(mk_genesis("roadmap", &"0".repeat(32)).expect("a genesis"));
        let root = seal_hash(&genesis);
        let created = Both::of(Side::Left(
            mk_created("a", at, "ada", "a todo", "").expect("an event"),
        ));
        let created: super::Object =
            Envelope::Change(mk_change(root, vec![], created).expect("a change"));
        let sent: Vec<Value> = [&genesis, &created]
            .into_iter()
            .map(|object| json!(canonical_envelope(object)))
            .collect();
        let answer = super::verify_objects(&Value::from(sent).to_string())
            .unwrap_or_else(|_| panic!("verify answers"));
        let answer: Value = serde_json::from_str(&answer).expect("JSON");
        assert_eq!(answer["genesis"], json!([root.to_hex()]));
        assert_eq!(answer["ok"], json!(true), "{answer}");
    }
}
