//! `prodrome` — a command line over a Prodrome store.
//!
//! THE HOST IS HERE AND NOWHERE ELSE. The core is generic over what a record
//! holds (§4) and over whose word binds (§5); this crate answers both, with
//! the reference payload ([`prodrome::reference::Todo`]) and the reference
//! policy ([`prodrome::policy::Untrusted`]). It also owns the one thing the
//! core refuses to have: a clock. An event's `at` is data, and a fold is a
//! query at an instant the caller names — so `--at` is how a caller names one
//! and the machine's clock is only the default.
//!
//! Every verb answers with an [`Outcome`]: the text to print and whether the
//! store was found healthy. Nothing here writes to a stream, so a test drives
//! a verb and reads what it said.

#![forbid(unsafe_code)]

pub mod command;
pub mod define;
pub mod exit;
pub mod findings;
pub mod json;
pub mod link;
pub mod migrate;
pub mod others;
pub mod price;
pub mod render;
pub mod waits;

/// The one rule of the number of cases of a law (`core/tests/common/cases.rs`).
#[cfg(test)]
#[path = "../../core/tests/common/cases.rs"]
mod cases;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use prodrome::composed::{self, Composed};
use prodrome::dag::{Absent, Dag, Finding};
use prodrome::definitions::Definitions;
use prodrome::event::{
    mk_cancelled, mk_completed, mk_created, mk_effects_revised, mk_reopened, mk_spec_revised,
    Actor, Effects, Hash, TodoEvent, TodoId,
};
use prodrome::fpl::{FplError, Lack, Prodrome, Stores, Unsnapped, TERM_NESTING};
use prodrome::group::Group;
use prodrome::groups::{in_force, Groups, Moved, Moves, Plan, Root};
use prodrome::literal::codec::Literal;
use prodrome::literal::{parse_literal, Datetime, ProdromeError};
use prodrome::names::Names;
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo};
use prodrome::registers;
use prodrome::registers::Genesis;
use prodrome::schema::both::Both;
use prodrome::schema::side::Side;
use prodrome::sides::Sided;
use prodrome::store::{EventStore, Overlay, Replica};
use prodrome::term::DEPTH;
use prodrome::todo::{Kind, TodoVocabulary};
use prodrome::view::Entry;
use prodrome::view::Unlinked;
use prodrome::words::Words;
use prodrome_wire::{Ambiguous, Rows};

use command::{Cli, Command, Price, Stamp};
use findings::Findings;
use others::{short, Others};
use price::{Later, Named, Stated, Taken, Target};
use waits::Waits;

/// The store this binary reads and writes: the todo schema of the reference
/// payload composed with the schema of definitions, under the reference
/// policy.
///
/// The binary opens every directory at this schema, the directories of
/// `--with` and `--as` included, so it reads a `Defined` that another
/// program wrote, and each call of a todo's price calls the body of that
/// `Defined`. A directory that holds no `Defined` reads as it reads at the
/// todo schema alone. `define` writes a `Defined`, and it writes the first
/// one of a store only when the person asks for it ([`define::define`]).
pub type Store = EventStore<Composed<Todo>, Untrusted>;

/// The store at `root`, opened at [`Store`]'s schema under `policy`.
///
/// # Errors
///
/// The two schemas do not compose ([`prodrome::composed::vocabulary`]).
pub fn open(root: impl Into<PathBuf>, policy: Untrusted) -> Result<Store, Error> {
    let vocabulary = composed::vocabulary::<Todo>()
        .map_err(|collision| ProdromeError::invalid(collision.to_string()))?;
    Ok(EventStore::at(root, policy, vocabulary))
}

/// `event` as an event of [`Store`]'s schema.
fn of_todos(event: TodoEvent<Todo>) -> Composed<Todo> {
    Both::of(Side::Left(event))
}

/// `event` as an event of [`Store`]'s schema.
pub(crate) fn of_definitions(event: Definitions) -> Composed<Todo> {
    Both::of(Side::Right(event))
}

/// A row of the todo schema, as this binary reads one.
pub type Row = Entry<TodoEvent<Todo>>;

/// A refusal, as a value. The three the core has, plus the one a command line
/// adds: an argument that means nothing.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Store(#[from] ProdromeError),
    #[error("{0}")]
    Fpl(#[from] FplError),
    #[error("{0}")]
    Usage(String),
    /// A verb named a todo that the store has never mentioned.
    #[error("no todo {:?} in this store", .0.as_str())]
    NoSuchTodo(TodoId),
    /// `--json` prints an answer only for stores that verify. Each finding
    /// is one that `prodrome verify` reports for the store.
    #[error("{0} does not verify, so --json prints no answer: {1}")]
    Unverified(Of, Findings),
    /// Two prodromes of the store hold a todo with one id, and the JSON
    /// answer cannot tell the two rows apart.
    #[error("{0}")]
    Ambiguous(#[from] Ambiguous),
}

/// The store of a reading that does not verify: the store of `--store`, or
/// the store in a directory of `--with`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Of {
    Store,
    With(PathBuf),
}

impl fmt::Display for Of {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Of::Store => f.write_str("the store"),
            Of::With(dir) => write!(f, "the store at {} (--with)", dir.display()),
        }
    }
}

impl Error {
    /// A refusal of the input, in the words it gives.
    pub fn usage(message: impl Into<String>) -> Error {
        Error::Usage(message.into())
    }
}

/// What a verb answers: what to print, whether it found what it looked at
/// to be in order, and the lines for the standard error. `ok` is false only
/// where a verb makes a JUDGEMENT that failed — `verify` with findings — and
/// never for a refusal, which is an [`Error`].
///
/// A reading of the store is total (SPEC law 45): a file that is no object
/// is left out with everything resting on it, so a todo whose completion
/// rests on it reads as open. It is never left out silently: `warnings`
/// says what, one line each. A write of a reference that the command line
/// could not check says so in `warnings` too.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub text: String,
    pub ok: bool,
    pub warnings: Vec<String>,
}

impl Outcome {
    /// An answer: `text`, and a verdict that passed.
    pub fn said(text: impl Into<String>) -> Outcome {
        Outcome {
            text: text.into(),
            ok: true,
            warnings: Vec::new(),
        }
    }

    /// This answer, read from `reading`, with what the reading of each of
    /// its stores left out.
    fn reading(self, reading: &Reading) -> Outcome {
        let mut warnings = left_out(reading.rows.dag());
        warnings.extend(reading.others.left_out());
        Outcome { warnings, ..self }
    }

    /// This answer, with the lines `warnings` for the standard error.
    fn warning(self, warnings: Vec<String>) -> Outcome {
        Outcome { warnings, ..self }
    }
}

/// What a reading of `dag` leaves out ([`prodrome::dag::Dag::excluded`]),
/// one line each: the name, why, and how many objects rest on it.
pub(crate) fn left_out(dag: &Dag<Composed<Todo>>) -> Vec<String> {
    dag.excluded()
        .into_iter()
        .map(|out| {
            let what = match out.why {
                Absent::Unread(why) => Finding::Unread {
                    name: out.name,
                    why,
                }
                .to_string(),
                Absent::NotHeld => format!("object {} is not in the store", out.name),
                Absent::Refused(words) => {
                    format!("object {} was refused by the remote: {words}", out.name)
                }
            };
            let resting = out.resting.len();
            format!(
                "left out {what}, and the {resting} object{} resting on it (`prodrome verify`)",
                if resting == 1 { "" } else { "s" }
            )
        })
        .collect()
}

/// Succeeds when the store and every store of `--with` verify, and refuses
/// with the findings of `prodrome verify` otherwise. The JSON of a reading
/// has no place for what the reading leaves out, and a reading that omits a
/// completion would print a todo as open without saying so. A completion
/// that `prodrome fsck` set aside is such an omission, and `verify` reports
/// it.
///
/// The store is checked after it is read, so that a store that is damaged
/// after the check cannot give an answer. If the check finds nothing and the
/// DAG of the reading has findings, another process changed the store between
/// the two looks, and the reading is the one that the answer would print, so
/// its findings are the ones to report.
fn verified(store: &Store, reading: &Reading) -> Result<(), Error> {
    let mut found = store.verify();
    if found.is_empty() {
        found = reading.rows.dag().verify(store.policy());
    }
    match Findings::of(found) {
        None => reading.others.verified(),
        Some(found) => Err(Error::Unverified(Of::Store, found)),
    }
}

/// Where the store is.
///
/// `./roadmap` before `.`, because a repository that keeps its todos in a
/// subdirectory is the case this binary was written for and typing `--store`
/// at every invocation would be the tax for it. Nothing is created here: a
/// path that is not a store is a store with no objects, and `verify` says so.
pub fn store_root(named: Option<&Path>) -> PathBuf {
    match named {
        Some(path) => path.to_path_buf(),
        None => {
            let roadmap = PathBuf::from("roadmap");
            if roadmap.is_dir() {
                roadmap
            } else {
                PathBuf::from(".")
            }
        }
    }
}

/// The reader's policy: the roster named on the command line or in
/// `PRODROME_UNTRUSTED`, and `Untrusted::none()` — standing behind every
/// writer — when neither named one.
fn policy_of(untrusted: &[String]) -> Result<Untrusted, Error> {
    let mut actors = Vec::with_capacity(untrusted.len());
    for name in untrusted {
        actors.push(Actor::new(name.clone())?);
    }
    Ok(Untrusted::of(actors))
}

/// Who is writing: `--actor`, then `$PRODROME_ACTOR` (clap reads it into the
/// same field), then `$USER`. There is no fourth fallback: an event without an
/// actor is not an event this format can hold, so a machine with no `$USER`
/// gets a refusal rather than a name this program invented.
pub(crate) fn actor_of(stamp: &Stamp) -> Result<String, Error> {
    stamp
        .actor
        .clone()
        .or_else(|| std::env::var("USER").ok().filter(|name| !name.is_empty()))
        .ok_or_else(|| Error::usage("no actor: pass --actor, or set PRODROME_ACTOR or USER"))
}

/// One store, folded at one instant, with prices that read the other stores
/// of `--with`, and with the one thing a §6.7 row does not carry and a reader
/// wants: what each todo says.
///
/// The rows, the bodies and the details are of the store of `--store`
/// alone. The other stores give only prices.
pub struct Reading {
    pub rows: Rows<Arc<Dag<Composed<Todo>>>, Composed<Todo>>,
    pub untrusted: Vec<String>,
    /// The other stores of the reading.
    pub others: Others,
    bodies: BTreeMap<TodoId, String>,
    details: BTreeMap<TodoId, String>,
}

impl Reading {
    /// What the todo asks for: the winning record's body, and the `Created`
    /// event's text for a todo with no record.
    pub fn body(&self, todo: &TodoId) -> &str {
        self.bodies.get(todo).map_or("", String::as_str)
    }

    pub fn detail(&self, todo: &TodoId) -> &str {
        self.details.get(todo).map_or("", String::as_str)
    }

    /// The prodrome of the store of the reading, the one that a write to it
    /// goes to.
    pub fn home(&self) -> Prodrome {
        others::home(self.rows.dag())
    }

    /// The geneses of every store of the reading: of `--store` and of each
    /// `--with`. A prodrome that holds only its `Genesis` is held too.
    pub fn held(&self) -> BTreeSet<Hash> {
        let mut held = others::geneses(self.rows.dag()).0;
        held.extend(self.others.geneses());
        held
    }
}

/// The groups of the reading, its root and its prices under that root, read
/// against the set of stores of the reading, with the situations that
/// [`Moves::of`] gives.
pub fn plan_of(reading: &Reading) -> Result<Plan, Error> {
    let entries = reading.rows.entries();
    let stores = reading.rows.stores();
    let now = prodrome::fpl::instant_of(reading.rows.at());
    let moves = Moves::of(entries);
    let home = reading.home();
    Ok(match Groups::read(entries, now, stores).root(&home) {
        Root::One(root) => Plan::read_with(entries, &(home, root), now, &moves, stores)?,
        Root::Several(_) | Root::Missing => Plan::read_unpriced(entries, now, &moves, stores)?,
    })
}

/// Each goal that the effects of the todo `todo` move, with its levels, for
/// the first candidate of the effects.
fn moved_by(reading: &Reading, todo: &TodoId) -> Result<BTreeMap<TodoId, Moved>, Error> {
    let entries = reading.rows.entries();
    let now = prodrome::fpl::instant_of(reading.rows.at());
    let (moves, stores) = (Moves::of(entries), reading.rows.stores());
    Ok(match entries.iter().find(|entry| entry.key == *todo) {
        Some(entry) => Plan::moved_with(entries, [entry], now, &moves, stores)?
            .into_values()
            .flatten()
            .next()
            .unwrap_or_default(),
        None => BTreeMap::new(),
    })
}

/// The lines for the standard error where a reader of the groups cannot find
/// the one root: the store holds several groups that no group names, or,
/// for `list --groups`, no root at all.
fn roots_unclear(reading: &Reading, plan: &Plan, asked: bool) -> Vec<String> {
    match plan.root(&reading.home()) {
        Root::One(_) => Vec::new(),
        Root::Several(roots) => {
            let names: Vec<&str> = roots.iter().map(TodoId::as_str).collect();
            vec![format!(
                "the groups {} are each named by no group, so the store has no root and no todo has a price against one; name all but one of them in a group, with `prodrome revise GROUP --all-of TODO,…`",
                names.join(", ")
            )]
        }
        Root::Missing if asked => vec![
            "the store has no root, so --groups lists the todos as `list` does; make a group with `prodrome add GROUP --body TEXT --all-of TODO,…`"
                .to_owned(),
        ],
        Root::Missing => Vec::new(),
    }
}

/// Fold the store at `at` under its own policy, with prices that read
/// `others`, and gather what the renderers read.
///
/// The roster comes off the STORE's policy rather than off the command line
/// again: one reading is taken under one policy, and a summary line that
/// quoted its own copy of the argument could say something the fold did not
/// do. The same policy reads every other store.
pub fn read(store: &Store, at: Datetime, others: Others) -> Result<Reading, Error> {
    let rows = Rows::with_stores(
        store.dag()?,
        at,
        store.policy(),
        &others.stores(at, store.policy())?,
    )?;
    let nodes = rows.nodes();
    let events: Vec<TodoEvent<Todo>> = nodes
        .iter()
        .filter_map(|node| node.event().cloned())
        .collect();

    let mut bodies = BTreeMap::new();
    for event in &events {
        if let TodoEvent::Created(e) = event {
            bodies.insert(e.todo.clone(), e.text.clone());
        }
    }
    let mut details = BTreeMap::new();
    let mut recorded = BTreeMap::new();
    let named: BTreeMap<Hash, TodoEvent<Todo>> = nodes
        .iter()
        .filter_map(|node| Some((node.name().clone(), node.event()?.clone())))
        .collect();
    let state = registers::fold(nodes);
    for prodrome in state.prodromes().values() {
        for (todo, records) in prodrome::fold::content(prodrome, prodrome::fpl::instant_of(at)) {
            let joined = |field: fn(&Todo) -> &str| {
                let texts: Vec<&str> = records.iter().map(|r| field(&r.payload)).collect();
                texts.join(" | ")
            };
            let body = joined(|todo| todo.body.as_str());
            if !body.is_empty() {
                recorded.insert(todo.clone(), body);
            }
            details.insert(todo, joined(|todo| todo.detail.as_str()));
        }
    }
    bodies.extend(recorded.clone());
    // A content conflict also names each `Created` event whose text no record
    // states. The body shows those texts beside the bodies of the records.
    for entry in rows.entries() {
        let Some(conflicting) = entry.conflicts.get(&Kind::Content) else {
            continue;
        };
        let unrecorded: Vec<&str> = conflicting
            .iter()
            .filter(|name| !entry.content().contains(name))
            .filter_map(|name| named.get(name)?.text())
            .collect();
        if !unrecorded.is_empty() {
            let texts: Vec<&str> = recorded
                .get(&entry.key)
                .map(String::as_str)
                .into_iter()
                .chain(unrecorded)
                .collect();
            bodies.insert(entry.key.clone(), texts.join(" | "));
        }
    }

    Ok(Reading {
        untrusted: store
            .policy()
            .actors()
            .iter()
            .map(|actor| actor.as_str().to_owned())
            .collect(),
        rows,
        others,
        bodies,
        details,
    })
}

/// What a write reads of its store before it writes: the todos that the
/// chain has ever named, which an id is checked against so that a typo
/// appends nothing, and the names and the bodies of the prodrome that the
/// write goes to, which `--call` and `define` read.
///
/// A store that leaves objects out cannot say what it holds: a file that no
/// longer hashes may be the `Created` of this todo, or a `Defined`. So the
/// check refuses such a store first, as `--json` does, and an unreadable
/// store is never reported as a todo that does not exist.
pub(crate) struct Writable {
    known: Vec<TodoId>,
    names: Names,
    /// The set of stores that the write's prodrome reads at the write's
    /// instant, with its bodies and the policy's limit of gas
    /// ([`prodrome::view::stores_with`]).
    stores: Stores,
    home: Prodrome,
}

impl Writable {
    /// The names and the bodies of the prodrome of the write.
    pub(crate) fn words(&self) -> Words<'_> {
        Words::of(&self.stores, self.home.clone(), self.names.of(&self.home))
    }

    /// Whether the store holds no `Defined`, in any prodrome.
    pub(crate) fn defines_nothing(&self) -> bool {
        self.names.iter().next().is_none()
    }
}

/// What a write at `at` to `store` reads of the store first.
pub(crate) fn writable(store: &Store, at: Datetime) -> Result<Writable, Error> {
    let dag = store.dag()?;
    let left = left_out(&dag);
    if !left.is_empty() {
        return Err(Error::Store(ProdromeError::Store(format!(
            "a write refuses while the store leaves objects out: {}; `prodrome fsck` sets a damaged file aside, so that the store writes again",
            left.join("; ")
        ))));
    }
    let home = others::home(&dag);
    let nodes = dag.nodes()?;
    let names = Composed::names(&nodes, store.policy());
    // The todos that the reading reads: the events of the todo side.
    let (nodes, bodies) = Composed::sides(nodes);
    // The set gives no member to a prodrome that holds no todo yet, so the
    // bodies of the write's prodrome are set on it here: a write can call a
    // body before the store holds a todo.
    let stores = prodrome::view::stores_with(&nodes, &bodies, at, store.policy(), &Stores::new())?
        .defining(home.clone(), bodies.get(&home).cloned().unwrap_or_default());
    // The todos that `show` reads: each key that an event of the todo side writes.
    let known = nodes
        .iter()
        .filter_map(|node| node.event().map(|event| event.todo().clone()))
        .collect();
    Ok(Writable {
        known,
        names,
        stores,
        home,
    })
}

fn require_known(store: &Store, id: &TodoId, at: Datetime) -> Result<Writable, Error> {
    let writable = writable(store, at)?;
    if writable.known.contains(id) {
        Ok(writable)
    } else {
        Err(Error::NoSuchTodo(id.clone()))
    }
}

/// The price that the group `price` states for a write to `store` at `at`,
/// and the other stores that `--with` and the words of `--as` and
/// `--snapshot-of` opened.
///
/// Each value of `--as` is resolved here, once, at the edge
/// (`docs/design-cli-references.md`, section 3). A todo of this store is
/// checked by [`admit`]. The directory form opens the directory, and the
/// todo must be in exactly one of its prodromes. The genesis form names the
/// genesis, and nothing is opened. Both forms refuse the store that the
/// write goes to, because a `Ref` is the one way to name a todo of it.
///
/// A value of `--snapshot-of` is resolved as a value of `--as` is, except
/// that the genesis form is refused, because a snapshot reads the price of
/// the todo now and the command opens no store by its genesis. The
/// snapshot is taken by [`taken`], at the write's instant `at`.
fn stated(
    store: &Store,
    todo: &TodoId,
    price: &Price,
    removed: &[String],
    writable: &Writable,
    at: Datetime,
    with: &[PathBuf],
) -> Result<(Option<Stated>, Others), Error> {
    let home = others::geneses(&*store.dag()?).0;
    let others = std::cell::RefCell::new(with_stores(store, with)?);
    let resolve = |flag: &'static str, text: &str, named: Named| match named {
        Named::Here(id) => Ok(Target::Here(id)),
        Named::Genesis(genesis, id) if home.contains(&genesis) => Err(Error::usage(format!(
            "{flag} {text}: this is the store you write to; write {flag} {id}"
        ))),
        Named::Genesis(_, id) if flag == "--snapshot-of" => Err(by_genesis(text, &id)),
        Named::Genesis(genesis, id) => Ok(Target::There(genesis, id)),
        Named::Dir(dir, id) => {
            let mut opened = others.borrow_mut();
            let genesis = opened.priced_as(flag, text, dir, &id, &home, store.policy())?;
            Ok(Target::There(genesis, id))
        }
    };
    let take = |text: &str, target| taken(store, writable, &others.borrow(), text, target, at);
    let base = if price.all_of.is_empty() && removed.is_empty() && price.priority.is_none() {
        None
    } else {
        group_of(store, todo, at)?
    };
    let stated = Stated::of(price, &writable.words(), base.as_ref(), resolve, take)?;
    let stated = if removed.is_empty() {
        stated
    } else {
        Some(Stated::without(removed, base.as_ref())?)
    };
    Ok((stated, others.into_inner()))
}

/// The group that the todo `todo` is at `at`, where its spec in force is one.
/// `--all-of` adds its members to this group, and `--without` takes members
/// out of it.
fn group_of(store: &Store, todo: &TodoId, at: Datetime) -> Result<Option<Group>, Error> {
    let reading = read(store, at, Others::none())?;
    Ok(reading
        .rows
        .entries()
        .iter()
        .find(|entry| &entry.key == todo)
        .and_then(|entry| Group::of_term(in_force(entry.spec(), prodrome::fpl::instant_of(at)))))
}

/// The refusal of the value `text` of `--snapshot-of`, which names the todo
/// `id` of a store by its genesis.
fn by_genesis(text: &str, id: &TodoId) -> Error {
    Error::usage(format!(
        "--snapshot-of {text}: a snapshot reads the price of {id} now, and the command opens no store by its genesis; give the directory of the store: --snapshot-of DIR/{id}"
    ))
}

/// The snapshot of `target` for the value `text` of `--snapshot-of`, read
/// at `at` under the store's policy, through the store and the stores of
/// `others` (SPEC §7.2, "A snapshot"). Each refusal writes nothing, and its
/// exit status is 2.
fn taken(
    store: &Store,
    writable: &Writable,
    others: &Others,
    text: &str,
    target: Target,
    at: Datetime,
) -> Result<Taken, Error> {
    let flag = "--snapshot-of";
    let node = match &target {
        Target::Here(id) if !writable.known.contains(id) => {
            return Err(Error::usage(format!(
                "{flag} {text}: the store holds no todo {id}; give {flag} a todo that `prodrome list` shows"
            )))
        }
        Target::Here(id) => prodrome::fpl::Node::new(writable.home.clone(), id.as_str()),
        Target::There(genesis, id) => {
            prodrome::fpl::Node::new(Prodrome::Genesis(*genesis), id.as_str())
        }
    };
    let todo = match &target {
        Target::Here(id) | Target::There(_, id) => id,
    };
    let rows = Rows::with_stores(
        store.dag()?,
        at,
        store.policy(),
        &others.stores(at, store.policy())?,
    )?;
    let mut links = prodrome::fpl::Links::new(rows.stores());
    let home: Genesis = match &writable.home {
        Prodrome::Genesis(genesis) => Some(*genesis),
        Prodrome::Legacy => None,
    };
    let refused = |why: String| {
        Error::usage(format!(
            "{flag} {text}: nothing was written: {why}; to read {todo} at every instant as it changes, give --as {text}"
        ))
    };
    let taken = prodrome::fpl::snapshot(&mut links, &node).map_err(|why| match why {
        Unsnapped::OnLoop(stretch) => refused(format!(
            "{todo} is on a loop {stretch}, and a snapshot holds a value at every instant"
        )),
        Unsnapped::Unlinked(stretch, unknown) => refused(format!(
            "{todo} does not link {stretch}: {}, and a snapshot holds a value at every instant",
            Unlinked {
                nodes: &unknown,
                home: &home,
                names: prodrome::names::Named::none(),
            }
        )),
        Unsnapped::TooDeep(depth) => refused(format!(
            "the snapshot of {todo} nests {depth} levels deep, and a term nests at most {DEPTH}"
        )),
        Unsnapped::Unprintable(why) => refused(format!(
            "the snapshot of {todo} holds a field that the grammar cannot print: {why}"
        )),
        Unsnapped::Nests(nests) => refused(format!(
            "the print of the snapshot of {todo} nests {nests} levels deep, and a reader of the store parses the term of an event to {TERM_NESTING} levels"
        )),
    })?;
    // A qualified reference that names no node of the set reads `∅` (law
    // 41), so the snapshot would hold `∅` there for good. The library's walk
    // reports each one over all of time, and the command refuses the first.
    if let Some((instant, lack)) = taken.lacks().first() {
        let when = match *instant {
            prodrome::fpl::FIRST => "from the start of time".to_owned(),
            instant => format!("at {}", prodrome::fpl::iso(instant)),
        };
        return Err(refused(match lack {
            Lack::Store { store, entity } => format!(
                "{when}, {todo} reads the todo {entity} of the store {}, which the command did not read, and the snapshot would hold absent there; give the directory of that store with --with DIR",
                waits::store_name(store)
            ),
            Lack::Entity(missing) => format!(
                "{when}, {todo} reads the todo {}, which its store does not hold, and the snapshot would hold absent there; add that todo to its store first",
                waits::name(missing, &writable.home)
            ),
        }));
    }
    // The reading at `at` holds the writes dated at or before `at`, so a
    // write that the stores hold and that is dated after it is no part of
    // the snapshot. The command names the first such write to a todo that
    // the snapshot read.
    let mut held = rows.nodes().to_vec();
    held.extend(others.todos()?);
    let later = held
        .iter()
        .filter_map(|object| {
            let event = object.event()?;
            let read = prodrome::fpl::Node::new(
                prodrome::fold::prodrome_of(object.genesis().as_ref()),
                event.todo().as_str(),
            );
            (event.at() > at && taken.reads().contains(&read)).then_some((event.at(), read))
        })
        .min()
        .map(|(written, read)| Later {
            todo: waits::name(&read, &writable.home),
            at: written,
        });
    Ok(Taken::new(target, at, taken.into_term(), later))
}

/// One line for each todo of another store that `stated` reads and that no
/// store of `others` holds: the command line could not check it.
fn unchecked(stated: &Stated, others: &Others) -> Vec<String> {
    let held = others.geneses();
    stated
        .references()
        .into_iter()
        .filter_map(|target| match target {
            Target::There(genesis, _) if !held.contains(genesis) => Some(format!(
                "{} {target}: not checked: no store with the genesis {} was read; a reader that does not hold it reads absent, and a loop through that store cannot be found",
                stated.flag(),
                short(genesis)
            )),
            Target::There(..) | Target::Here(_) => None,
        })
        .collect()
}

/// The checks at write time of a price that reads other todos
/// (`docs/design-cli-references.md`, section 3). Each refusal writes
/// nothing, and its exit status is 2.
///
/// The command refuses a todo priced as itself, and a todo of this store
/// that the prodrome of the write does not hold. It also refuses a price
/// that puts the todo on a loop of references at the write's own instant
/// `at`, under the reader's policy, through the store and the stores of
/// `others`, which the words of `--as` opened. For that check, it appends
/// the events of the write (`before`, then `spec`) to an overlay of the
/// store in memory, and reads the overlay with the library's reading
/// through `others`: the row of the todo is on a loop exactly where
/// `view::Entry::looped` gives the loop. The check is a courtesy, and it
/// runs outside the store's decision. A loop that it does not see, for
/// example one through a store that the words did not open, reads `∅`
/// where it stands, and a revise ends it (`docs/design-loops-heal.md`).
fn admit(
    store: &Store,
    todo: &TodoId,
    stated: &Stated,
    others: &Others,
    before: Vec<TodoEvent<Todo>>,
    spec: TodoEvent<Todo>,
    at: Datetime,
) -> Result<(), Error> {
    let references = stated.references();
    if references.is_empty() && stated.entities().is_empty() {
        return Ok(());
    }
    match stated {
        Stated::As(_) | Stated::MostUrgentOf(_)
            if references.contains(&&Target::Here(todo.clone())) =>
        {
            return Err(Error::usage(format!(
                "--as {todo}: a todo cannot be priced as itself; price {todo} with --priority or --deadline, or give --as another todo"
            )));
        }
        Stated::Priority(_)
        | Stated::Deadline(_)
        | Stated::As(_)
        | Stated::MostUrgentOf(_)
        | Stated::Call(_)
        | Stated::Group(_)
        | Stated::Snapshot(_)
        | Stated::Term(_) => {}
    }
    let overlay = Overlay::new(store);
    for event in before {
        overlay.append(of_todos(event))?;
    }
    let name = overlay.append(of_todos(spec))?;
    let rows = Rows::with_stores(
        overlay.held()?.dag,
        at,
        store.policy(),
        &others.stores(at, store.policy())?,
    )?;
    // The one row whose stream holds the write.
    for entry in rows
        .entries()
        .iter()
        .filter(|entry| entry.stream.contains(&name))
    {
        let here = references
            .iter()
            .filter_map(|target| match target {
                Target::Here(id) => Some(id),
                Target::There(..) => None,
            })
            .chain(stated.entities());
        for id in here {
            let held = rows
                .entries()
                .iter()
                .any(|other| other.genesis == entry.genesis && other.key == *id);
            if !held {
                let flag = stated.flag();
                return Err(Error::usage(format!(
                    "{flag} {id}: the store holds no todo {id}; add it first with `prodrome add {id} --body <text>`, or give {flag} a todo that the store holds"
                )));
            }
        }
        if let Some(looped) = entry.looped() {
            return Err(Error::usage(format!(
                "{stated}: nothing was written, because at {} the new price would put {todo} {looped}",
                price::iso(at)
            )));
        }
    }
    Ok(())
}

/// The shape `mk_completed`, `mk_cancelled` and `mk_reopened` share — §4's
/// three lifecycle kinds are one record type in the core for the same reason.
type MkLifecycle = fn(&str, Datetime, &str, &str) -> Result<TodoEvent<Todo>, ProdromeError>;

/// A lifecycle write — `done`, `cancel`, `reopen` — which differ only in the
/// constructor.
fn lifecycle(store: &Store, id: &str, stamp: &Stamp, make: MkLifecycle) -> Result<Outcome, Error> {
    let todo = TodoId::new(id)?;
    let at = price::instant(stamp.at.as_deref())?;
    require_known(store, &todo, at)?;
    let actor = actor_of(stamp)?;
    let digest = store.append(of_todos(make(id, at, &actor, &stamp.note)?))?;
    Ok(Outcome::said(digest.to_hex()))
}

/// An `EffectsRevised` of the todo `id`, from the literal `text`.
fn effects(store: &Store, id: &str, text: &str, stamp: &Stamp) -> Result<Outcome, Error> {
    let todo = TodoId::new(id)?;
    let at = price::instant(stamp.at.as_deref())?;
    require_known(store, &todo, at)?;
    let effects = parse_literal(text, &TodoVocabulary::<Todo>::default())
        .and_then(Effects::from_value)
        .map_err(|why| Error::usage(format!("the effects are refused: {why}")))?;
    let actor = actor_of(stamp)?;
    let digest = store.append(of_todos(mk_effects_revised(
        id,
        at,
        &actor,
        effects,
        &stamp.note,
    )?))?;
    Ok(Outcome::said(digest.to_hex()))
}

/// Run one verb.
///
/// # Errors
///
/// Every refusal is an [`Error`]: an argument that means nothing, a todo the
/// store does not hold, or the store itself refusing.
pub fn run(cli: &Cli) -> Result<Outcome, Error> {
    // Opening a store touches no disk — it is a root and a policy — so `init`
    // sits in the same match as everything else even though its store is the
    // one that does not exist yet.
    let root = store_root(cli.store.as_deref());
    let store = open(&root, policy_of(&cli.untrusted)?)?;

    match &cli.command {
        Command::Init { dir } => init(dir, store.policy().clone()),

        Command::Add {
            id,
            body,
            detail,
            price: spec,
            with,
            stamp,
        } => add(&store, id, body, detail, spec, &with.dirs, stamp),

        Command::Define {
            name,
            body,
            start_definitions,
            stamp,
        } => define::define(&store, name, body, *start_definitions, stamp),

        Command::Restate {
            id,
            body,
            detail,
            stamp,
        } => restate(&store, id, body, detail, stamp),

        Command::Effects {
            id,
            effects: text,
            stamp,
        } => effects(&store, id, text, stamp),

        Command::Link {
            id,
            goal,
            done,
            missed,
            stamp,
        } => link::link(&store, id, goal, *done, *missed, stamp),

        Command::MigrateWork { levels, stamp } => {
            migrate::migrate(&store, levels.as_deref(), stamp)
        }

        Command::Done { id, stamp } => lifecycle(&store, id, stamp, mk_completed),
        Command::Cancel { id, stamp } => lifecycle(&store, id, stamp, mk_cancelled),
        Command::Reopen { id, stamp } => lifecycle(&store, id, stamp, mk_reopened),

        Command::Revise {
            id,
            price,
            removal,
            with,
            stamp,
        } => {
            let todo = TodoId::new(id)?;
            let at = price::instant(stamp.at.as_deref())?;
            let writable = require_known(&store, &todo, at)?;
            let (stated, others) = stated(
                &store,
                &todo,
                price,
                &removal.without,
                &writable,
                at,
                &with.dirs,
            )?;
            let stated = stated.ok_or_else(|| {
                Error::usage(
                    "revise needs a new price: give --priority, --deadline, --as, --call, --all-of, --without, --snapshot-of or --term",
                )
            })?;
            let actor = actor_of(stamp)?;
            let revised =
                mk_spec_revised(id, at, &actor, stated.term()?, &stated.noted(&stamp.note))?;
            admit(
                &store,
                &todo,
                &stated,
                &others,
                Vec::new(),
                revised.clone(),
                at,
            )?;
            let digest = store.append(of_todos(revised))?;
            let mut warnings = stated.resolved();
            warnings.extend(unchecked(&stated, &others));
            Ok(Outcome::said(digest.to_hex()).warning(warnings))
        }

        Command::List {
            at,
            with,
            json,
            groups,
        } => {
            let at = price::instant(at.as_deref())?;
            let reading = read(&store, at, with_stores(&store, &with.dirs)?)?;
            if *json {
                verified(&store, &reading)?;
                let plan = plan_of(&reading)?;
                return Ok(Outcome::said(json::list(&reading, &plan)?));
            }
            let plan = plan_of(&reading)?;
            let mut waits = Waits::of(&reading, store.policy());
            let text = if *groups {
                render::groups(&reading, &plan, &mut waits)
            } else {
                render::list(&reading, &plan, &mut waits)
            };
            let mut outcome = Outcome::said(text).reading(&reading);
            outcome
                .warnings
                .extend(roots_unclear(&reading, &plan, *groups));
            Ok(outcome)
        }

        Command::Show { id, at, with, json } => {
            let todo = TodoId::new(id)?;
            let at = price::instant(at.as_deref())?;
            let reading = read(&store, at, with_stores(&store, &with.dirs)?)?;
            if *json {
                verified(&store, &reading)?;
                let plan = plan_of(&reading)?;
                let waits = Waits::of(&reading, store.policy());
                return json::show(&reading, &plan, &waits, &todo)?
                    .map(Outcome::said)
                    .ok_or(Error::NoSuchTodo(todo));
            }
            let plan = plan_of(&reading)?;
            let mut waits = Waits::of(&reading, store.policy());
            let moved = moved_by(&reading, &todo)?;
            render::show(&reading, &plan, &moved, &mut waits, &todo)
                .map(|text| Outcome::said(text).reading(&reading))
                .ok_or(Error::NoSuchTodo(todo))
        }

        Command::Verify => report(&store, &store.verify()),

        Command::Fsck => report(&store, &store.fsck()),

        Command::Snapshot => Ok(Outcome::said(store.snapshot()?.to_hex())),

        Command::Manifest => {
            let names = store.manifest()?;
            Ok(Outcome::said(format!("index.json: {names} names")))
        }

        Command::Weave => {
            let heads = store.dag()?.tips_in(&None);
            if heads.len() < 2 {
                return Ok(Outcome::said(format!(
                    "{} head: nothing to weave",
                    heads.len()
                )));
            }
            // NO EVENT AND NO ACTOR. A merge asserts structure, not a fact
            // about a todo (§3), so there is nothing here for a `--actor` to
            // be the author of.
            let digest = store.merge(None, None)?;
            Ok(Outcome::said(digest.to_hex()))
        }
    }
}

/// `init`: an `objects/` directory holding the prodrome's `Genesis`, labelled
/// with the directory's name. The objects are the whole store: its tips are
/// derived from them (§3), so no file names a head.
/// A check's findings as an outcome: `ok:` with the store's size where
/// there are none, and each finding on its own line, failed, where there are.
fn report(store: &Store, findings: &[Finding]) -> Result<Outcome, Error> {
    if findings.is_empty() {
        let objects = store.dag()?.objects().len();
        let heads = store.tips()?.len();
        return Ok(Outcome::said(format!(
            "ok: {objects} objects, {heads} head{}",
            if heads == 1 { "" } else { "s" }
        )));
    }
    Ok(Outcome {
        text: findings
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n"),
        ok: false,
        warnings: Vec::new(),
    })
}

fn init(dir: &Path, policy: Untrusted) -> Result<Outcome, Error> {
    if dir.join("objects").is_dir() {
        return Err(Error::usage(format!(
            "{} is already a store",
            dir.display()
        )));
    }
    std::fs::create_dir_all(dir.join("objects")).map_err(|e| ProdromeError::Io {
        path: dir.display().to_string(),
        message: e.to_string(),
    })?;
    let label = dir
        .file_name()
        .map_or(String::new(), |name| name.to_string_lossy().into_owned());
    open(dir, policy)?.init(&label)?;
    Ok(Outcome::said(format!("initialised {}", dir.display())))
}

/// `add`: the `Created` that names the todo, the `SpecRevised` that prices it
/// when a price was given, and a record when there is a `--detail` to hold.
///
/// THREE OBJECTS AT MOST, AND THE PRICE LIVES IN ONE PLACE. A record can carry
/// a spec too (§6.2 reads one from either), and writing it in both would be
/// two spellings of one price to keep in step.
fn add(
    store: &Store,
    id: &str,
    body: &str,
    detail: &str,
    price_args: &Price,
    with: &[PathBuf],
    stamp: &Stamp,
) -> Result<Outcome, Error> {
    let todo = TodoId::new(id)?;
    let at = price::instant(stamp.at.as_deref())?;
    let writable = writable(store, at)?;
    if writable.known.contains(&todo) {
        return Err(Error::usage(format!(
            "todo {id:?} is already in this store"
        )));
    }
    require_body(body)?;
    let actor = actor_of(stamp)?;

    let created = mk_created(id, at, &actor, body, &stamp.note)?;
    let (stated, others) = stated(store, &todo, price_args, &[], &writable, at, with)?;
    let (priced, warnings) = match stated {
        Some(stated) => {
            let priced = mk_spec_revised(id, at, &actor, stated.term()?, &stated.noted(""))?;
            admit(
                store,
                &todo,
                &stated,
                &others,
                vec![created.clone()],
                priced.clone(),
                at,
            )?;
            let mut warnings = stated.resolved();
            warnings.extend(unchecked(&stated, &others));
            (Some(priced), warnings)
        }
        None => (None, Vec::new()),
    };
    let mut written = vec![store.append(of_todos(created))?];
    if let Some(priced) = priced {
        written.push(store.append(of_todos(priced))?);
    }
    if !detail.is_empty() {
        let record = content_record(id, at, &actor, body, detail, "")?;
        written.push(store.append(of_todos(record))?);
    }
    Ok(Outcome::said(
        written
            .iter()
            .map(|digest| digest.to_hex())
            .collect::<Vec<_>>()
            .join("\n"),
    )
    .warning(warnings))
}

/// `restate`: a content record on a todo that the store holds. The store
/// gives the record the heads of the todo as its deps, as it does for each
/// write (SPEC §3), so the record has seen every content record that the
/// store holds, and it settles a conflict of the content register (SPEC §6,
/// item 6).
fn restate(
    store: &Store,
    id: &str,
    body: &str,
    detail: &str,
    stamp: &Stamp,
) -> Result<Outcome, Error> {
    let todo = TodoId::new(id)?;
    let at = price::instant(stamp.at.as_deref())?;
    require_known(store, &todo, at)?;
    require_body(body)?;
    let actor = actor_of(stamp)?;
    let record = content_record(id, at, &actor, body, detail, &stamp.note)?;
    let digest = store.append(of_todos(record))?;
    Ok(Outcome::said(digest.to_hex()))
}

/// The refusal of a `--body` that holds no text.
fn require_body(body: &str) -> Result<(), Error> {
    if body.trim().is_empty() {
        return Err(Error::usage("--body cannot be empty"));
    }
    Ok(())
}

/// The content record of todo `id`: a body and a detail, and no spec,
/// category, checklist or notes. `add` and `restate` write it.
fn content_record(
    id: &str,
    at: Datetime,
    actor: &str,
    body: &str,
    detail: &str,
    note: &str,
) -> Result<TodoEvent<Todo>, ProdromeError> {
    mk_authored(
        id,
        at,
        actor,
        "todo",
        at,
        body,
        None,
        Vec::new(),
        "",
        "",
        detail,
        None,
        Vec::new(),
        Vec::new(),
        note,
    )
}

/// The stores of `--with`, beside `store`, each opened once
/// ([`Others::with`]).
///
/// # Errors
///
/// A directory that [`Others::with`] refuses.
fn with_stores(store: &Store, dirs: &[PathBuf]) -> Result<Others, Error> {
    let home = others::geneses(&*store.dag()?).0;
    let mut others = Others::none();
    for dir in dirs {
        others.with(dir.clone(), &home, store.policy())?;
    }
    Ok(others)
}
