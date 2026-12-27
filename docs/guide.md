# The Prodrome guide

This guide describes Prodrome in the order that a new reader needs it. Part I
describes the model: what a store contains, and how Prodrome computes an
answer from it. Part II describes the Rust API, the files on disk, and
WebAssembly. The book [How much does it matter?](book/README.md) teaches how
to give a todo a price.
[`SPEC.md`](../SPEC.md) is the specification. If this guide and the SPEC
disagree, the SPEC is correct. Each section of this guide names the SPEC
section that it follows.

## Part I. The model

### 1. A store holds a history, and a read computes the state at a time

A store holds a HISTORY. The history is a set of objects. Most objects
record one event, for example "todo X was created" or "todo X was
completed". Each object names the objects that came before it, which are
its parents. A program adds objects to the history. A program never changes
or removes an object. So a history only grows, and you merge two histories
by taking the union of their objects.

To READ a store, you give three inputs, and Prodrome gives one output:

```text
read : History × Time × Policy → State
```

- The history is the set of objects in the store.
- The time `t` is the moment that you ask about. Each event has a field
  `at`, which is the time that its writer stamped on it. A read at `t` uses
  only the events whose `at` is at or before `t`.
- The policy is a rule that your program supplies. For each event, the
  policy answers whether the event takes effect or is only a suggestion.
  Section 4 describes policies.
- The state gives, for each todo, its status (open, completed or
  cancelled), its content, and its spec.

A SPEC is a formula in FPL, a small fuzzy temporal logic. A spec describes a
function from time to a number:

```text
value of a spec : Time → a number from 0 to 1, or ∅
```

This number is the todo's FULFILLMENT. It answers the question "how well do
things go if this todo stays as it is?". One minus the fulfillment is the
todo's urgency. The value `∅` means "no value". A note or a proposal that
needs no attention has the value `∅`.

All other parts of Prodrome are operations on these two functions. The SPEC
lists three consequences of the model as laws, in section 9:

- **A read of the past does not change.** An event that is dated after `t`
  does not change the result of a read at `t` (law 2). So you can ask what
  the store showed last week, and you get the answer that it gave last week.
- **The parents decide the order, not the clock.** If one write descends
  from another write, the later write replaces the earlier one. The `at`
  stamps never decide which write wins (SPEC section 1, law 25).
- **Replicas agree.** A read depends only on the set of objects. So two
  replicas that hold the same objects give the same answers (laws 17 and
  45).

### 2. Objects and the DAG

*SPEC section 3.*

The objects and their parent links form a directed acyclic graph, the DAG.
There are a few kinds of objects:

- A `Genesis(label, nonce)` object starts a prodrome. A prodrome is one
  history, and a store can hold more than one.
- A `Change(genesis, deps, event)` object records one event. Its `deps`
  field lists what the writer saw of the event's todo when the writer wrote
  the event. These are the todo's HEADS: the writes to the todo that no
  other write descends from. So the `deps` of a change always belong to the
  same todo. One writer's writes are ordered by their parent links, never
  by their `at` stamps. A write replaces only the earlier writes to the same
  register (see section 3) that it descends from.
- A `Snapshot(genesis, tips, previous)` object records the state of the
  whole history at one point, so that a reader can later check it.
- Stores that were written before version 0.9 hold `Sealed` and `Woven`
  objects. Prodrome still reads them.

If you append an event that the prodrome already holds, the store writes
nothing.

The name of an object is the hash of its canonical text. So the name of a
change depends only on its genesis, its event, and what its writer saw of
its todo. The name does not depend on the place where the change was
written. The command `verify` reports each object that does not hash to its
name, that names a missing parent, that is part of a cycle, or that links
two different prodromes.

### 3. Registers, conflicts and folds

*SPEC section 6.*

Prodrome reads the DAG separately for each pair of event kind and todo. For
each pair, it keeps a REGISTER. A register is the set of the latest writes
to one field of one todo: the writes that no later write descends from. The
distinct events in a register are its CANDIDATES. If a register has one
candidate, that candidate is the value. If a register has more than one
candidate, there is a CONFLICT. Prodrome shows the conflict to the caller.
The next write that descends from all the candidates settles the conflict.
The command `revise` settles a conflict of the spec. To change the text
of a todo, use the command `restate`. It also settles a conflict of the
content. Each entry of a todo (a note, a
decision or a rule) has its own register. A program settles a conflict of an
entry: it writes an `EntryRevised` that descends from all the candidates. The
command line has no verb that writes an entry.

A FOLD is a function that walks the history and computes one part of the
state at a time `t`. Each fold reads the registers at `t`:

- `env` gives each todo's candidate outcomes (completed, cancelled or
  open). It also gives each time that the todo was tended. The tended times
  form a set that only grows, and Prodrome merges two such sets by union.
- `specs` gives each todo's candidate specs.
- `content` gives each todo's candidate records.
- `flatten` gives each todo's whole history as one function of time. If the
  spec register has a conflict, `flatten` uses the most urgent candidate,
  through the term `Least`.

### 4. Policies: an event binds or claims

*SPEC section 5.*

Prodrome does not decide whom to trust. Your program gives Prodrome a
POLICY. For each event, the policy answers one question: does this event
BIND (take effect), or does it only CLAIM (make a suggestion)? Prodrome
computes two states:

- The CONFIRMED state uses your policy. A claim does not change it.
- The CLAIMED state treats every event as binding.

Prodrome stores and shows each claim, but a claim never changes the
confirmed state.

The crate has two ready-made policies:

- `Untrusted` takes a list of actors, as in
  `Untrusted::of([Actor::new("cy")?])`. The events of these actors only
  claim, except the events for which the schema's method `asks` returns
  `false`. In the todo schema, it returns `false` for a record and for a
  `Created`. In a schema of your own, it returns `true` for every event unless
  you write `asks`.
- `Proven` lets an event bind only when a signature proves who wrote it.

If you need a different rule about who may write what, implement the `Policy`
trait. A policy only decides whether an event binds, so `append` stores an
event also when the policy makes it a claim. To refuse an event for what it
says, write a rule in your schema, as [An event of your
own](#an-event-of-your-own-signed) describes.

### 5. Records, payloads and schemas

*SPEC sections 4 and 6.*

A program opens a store with a SCHEMA. The schema lists the event kinds and
the registers that each event kind writes. The todo schema is the
reference schema. Six of its event kinds belong to the database, and their
fields define the database's behaviour:

- `Created` creates a todo.
- `Completed`, `Cancelled` and `Reopened` change its status.
- `Tended` records one pass at a recurring todo. It does not change the
  status.
- `SpecRevised` gives the todo a new spec.

The seventh event kind belongs to your program. A record has the form
`KIND(todo, at, actor, <your fields>)`. Your program implements the
`Payload` trait, which gives:

- the name of the record kind;
- the fields, and how to parse and print them;
- the two things that the folds read from a record: the spec that it
  carries, and the number of checklist items that it has.

After you release a payload, do not change the fields of its stored form.
The same rule applies to the database's own event kinds.

## Part II. Using the library

The numbered sections of this part begin with number 10, because other
documents name them by their numbers. The book [How much does it matter?](book/README.md)
describes the subject of the numbers 6 to 9: how to give a todo a price, and
how the list computes its order.

### An event of your own, signed

Start here if your program stores something that is not a todo. The program
below declares a kind of event, writes it, signs it, joins two copies of a
store, and reads who said each thing. It keeps everything in memory, and it
needs only `prodrome-core`. It is a documentation test, so `cargo test` runs
it.

The event is a line that a person writes on a board: the event `Written` of
[`prosopon-board`](https://github.com/fulfilium/prosopon/blob/master/crates/prosopon-board/src/lib.rs),
with the same fields. Read that page next: it shows the event in a browser,
where two copies send each other letters. It declares the event as text
(SPEC section 6) and not as a Rust type, and both print the same form.

```rust
use std::error::Error;

use prodrome::event::{Actor, Envelope};
use prodrome::fold::sole::{One, Only, Whole};
use prodrome::fold::{self, Product};
use prodrome::genesis::mk_genesis;
use prodrome::literal::codec::Literal;
use prodrome::literal::Datetime;
use prodrome::policy::{Everything, Proven};
use prodrome::schema::headed::{Body, Event};
use prodrome::schema::Schema; // gives an event `actor()`, `at()` and `key()`
use prodrome::sign::{KeyAdded, Secret};
use prodrome::store::{sync, MemoryStore, Replica, Sender};

// 1. The event. The derive gives it a stored form, so that every program that
// reads the bytes reads the same event.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(key = "board")] // the stored name of the field that says which board
enum Words {
    Written { words: String },
}

type Said = Event<Words>; // a `Words`, with its board, time and actor

// 2. The register: one that keeps each whole event, so that two lines written
// apart both stay. Every kind of event writes this one register, so an event
// of any kind replaces the events that its writer held.
impl Body for Words {
    type Key = String; // any type that is `Literal` and `Ord`, such as a `u32`
    type Register = Only;
    type Registers<'a> = One<'a, Whole<Said>>;
    // Why the schema refuses an event: a type with `Display`. This one refuses
    // none.
    type Refusal = std::convert::Infallible;

    fn writes(&self) -> impl Iterator<Item = Only> {
        Some(Only).into_iter()
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    // 3. The keys: the root's key says which key is whose.
    // (A real seed is 32 random bytes, not these.)
    let root = Secret::new(&"9".repeat(64))?;
    let ada = Secret::new(&"1".repeat(64))?;
    let bo = Secret::new(&"2".repeat(64))?;

    // 4. A genesis makes this store different from every other store.
    // (Its second argument is 32 random hex digits.)
    let first = MemoryStore::<Said>::default();
    let genesis = first.put(Envelope::Genesis(mk_genesis("board", &"0".repeat(32))?))?;

    // 5. The root signs each key, so that a reader can trust it.
    for (name, secret) in [("ada", &ada), ("bo", &bo)] {
        let key = KeyAdded {
            genesis,
            actor: Actor::new(name)?,
            key: secret.public(),
        };
        let added = first.put(Envelope::KeyAdded(key))?;
        first.put(Envelope::Signed(root.sign(&added)))?;
    }

    // 6. A second copy, so that each can write without the other. (Only a
    // store in memory is copied by `clone`.)
    let second = first.clone();

    // 7. Sign the name of each write: the name is the hash of the bytes, so the
    // signature covers every field.
    let write = |store: &MemoryStore<Said>, actor: &str, secret: &Secret, words: &str| {
        let event = Event::of(
            "lobby".to_owned(),
            Datetime::new(2026, 12, 1, 9, 0, 0, 0)?,
            Actor::new(actor)?,
            Words::Written {
                words: words.to_owned(),
            },
        );
        let written = store.append(event)?;
        store.put(Envelope::Signed(secret.sign(&written)))
    };
    write(&first, "ada", &ada, "lunch at noon?")?;
    write(&second, "bo", &bo, "bring the chairs")?;
    // bo also writes a line in ada's name, and can only sign it with bo's key.
    write(&second, "ada", &bo, "lunch is off")?;

    // 8. Join: each copy takes what it lacks, so that both hold the same set.
    // (`Stranger`: take only bytes that hash to their name.)
    sync(&second, &first, Sender::Stranger)?;
    sync(&first, &second, Sender::Stranger)?;

    // 9. Read under one root, so that a line counts only if its actor signed it.
    for copy in [&first, &second] {
        let held = copy.held()?;
        let policy = Proven::new(Everything, [root.public()], &held.dag);
        // One board's history: every write, claims included, each one after the
        // writes that it rests on. (`held.folded.entities()` lists every board.)
        let stream = held.folded.stream(&Some(genesis), &"lobby".to_owned());
        // `None` reads every write; a time reads the board as it was then.
        let board = fold::read(stream, None, &policy);

        let mut said: Vec<String> = board
            .reading(Only)
            .into_iter()
            .map(|line| {
                let Words::Written { words } = line.event.body();
                format!("{}: {words}", line.event.actor().as_str())
            })
            .collect();
        said.sort();
        assert_eq!(said, ["ada: lunch at noon?", "bo: bring the chairs"]);
    }
    Ok(())
}
```

A line that a person writes after they saw another one replaces it. Lines
that are written apart stay side by side, as the lines of `ada` and `bo` do
here. Two or more lines are a conflict, and a later line by a person who saw
them all replaces them. The forged line is still in the store, because a store
does not remove an object. The policy makes it a claim: a reading does not
count it.
Put `Everything` in place of `Proven::new(...)`, and the forged line counts: it
replaces the line that `bo` wrote before it.

A program that does not hold the key, because a browser or a card holds it, asks
`Signed::unsigned(name, key)` what to sign. The answer has the text to sign, and
the text of the `Signed` object before and after the signature. `Letter::unsigned`
does the same for a letter. The holder signs with Ed25519, as RFC 8032 says.
Before you put a `Signed` object that has a signature from outside, check
`Signed::verifies`: a store takes an object with a false signature, and does
not remove it.

`append` and the signature are two writes. Until a copy holds the signature,
it reads the line as a claim. `line.event.at().isoformat()` gives the time of
a line as text.

To refuse an event, write the function `admits(key, body)` in your `Body`, and
name the type of its error as `Refusal`. The function gets the key and the
body. It does not get the actor, the time or the other events. Build each event
with `Event::new`, which returns that error. You can call `Event::of` only if
`Refusal` is `Infallible`. The documentation of the module `schema::headed` has
a schema with an `admits`.

A store calls `admits` again for each event that it reads, because another
program can write without your rule. `sync(from, to, sender)` sends only what
`from` can read. It leaves out an event that `admits` refuses, and every write
that rests on it, and it returns no error. To learn the reason, call
`EventStore::verify` on a store on disk that holds the refused event, or take
the object with [`EventStore::admit`](guide-a-store-you-can-share-later.md#exchange-a-store-with-another-program).

Do not make `admits` stricter after a store holds events. A store on disk that
holds one event that `admits` refuses fails every write.

To give each kind of event a register of its own, make `Register` an enum, and
make `Registers` a struct with one field for each register. Derive
`fold::Product` on the struct, and give each field the name and the type of its
register with `#[register(NAME = TYPE)]`. The documentation of the trait
`fold::Product` shows such a struct. Its method `conflicts` lists each register
that has a conflict, with the events in it.

To keep the events on disk, use an `EventStore` in place of the `MemoryStore`:

- `EventStore::<Said, _>::new(directory, Everything)` opens the store in a
  directory.
- `init("board")` writes the genesis. Call it one time in the life of the
  board, for the first copy. A second call on one store is an error.
- To make a second copy, open a store on an empty directory, and `sync` the
  first into it. Do not call `init` there, because the genesis arrives with the
  other objects. `clone` makes a second copy only of a store in memory. The
  clone of an `EventStore` writes into the same directory.

Section 12 describes the files. `sync` needs both stores in one program. Two
programs send each other letters, with `exchange::Peer`: read
[Exchange a store with another program](guide-a-store-you-can-share-later.md#exchange-a-store-with-another-program).

### 10. Your program: a payload and a policy

A program whose items are todos supplies two things. For items of another
kind, read [An event of your own, signed](#an-event-of-your-own-signed)
first. The library has several
crates, and a program depends on the ones that hold what it uses (the table in
`README.md` lists them). The module paths below are the paths of the facade
`prodrome-core`; each crate has the same paths under its own name.

- **A payload**, which implements `payload::Payload` (crate `prodrome-todo`).
  The payload gives the
  name of its record kind, the fields of a record in order, the vocabulary
  of nested values in those fields, a parse function, a print function, and
  the two values that the folds read (the spec of a record and its checklist
  length). The default feature `reference` includes
  `reference::Todo`, which is the payload of the vectors in `conformance/`.
  If your program has its own payload, turn the feature off with
  `default-features = false`.
- **A policy**, which implements `policy::Policy` (crate `prodrome-dag`). A
  policy is one function from an event to `Binds` or `Claims`. This function
  is all of SPEC section 5. `policy::Untrusted` (crate `prodrome-data`) is the
  reference policy. `Untrusted::none()` lets every event bind.

The `prodrome` command-line tool is one such program. It uses the reference
payload, the reference policy, and the system clock. It is the only code in
the workspace that reads the system clock.

To check your schema with the laws that the library checks its own schemas
with, add `prodrome-core` with the `laws` feature to your
`[dev-dependencies]`. The module `prodrome::laws` gives each law of SPEC section 9 that asks
nothing of a schema as a function. `printed` checks that each print parses
and prints back. `free`, `routed` and `valued` check that a reading is a
function of the object set. `synced` checks that a sync is a join. Each
function takes data: drawn histories (`history`, `a_shuffle`) or the
objects that your stores already hold. It answers `Ok`, or the law that it
found broken, with what differs.

### 11. The Rust quick start

The [quick start](../core/src/lib.rs) in the documentation of `prodrome-core`
is a doctest, so `cargo test` runs it. It uses the facade for short paths: the
store steps need `prodrome-store` and the crates below it, and the pricing
steps need `prodrome-reading` and the crates below it (see the root
documentation of `prodrome-core` for the sets). It does these steps:

1. Open a store at the todo schema composed with the schema of
   definitions: `EventStore::<Composed<Todo>, _>::at(&dir,
   Untrusted::none(), composed::vocabulary()?)`. Open every store of todos
   this way, whatever the directory holds. A store that holds no `Defined`
   reads as it reads at the todo schema alone. Call `init` to write the
   genesis. An event of the todo schema is on the left side:
   `Both::of(Side::Left(event))`.
2. Call `append` with a `Created` event, and then with a `SpecRevised` event
   whose spec is a `Decay`. Each event carries its own `at`. The store has
   no clock.
3. Read the DAG with `store.dag()`. The store checks the hash of every
   object as it reads it. `Composed::sides` gives the todo side's nodes,
   and the bodies that the store's `Defined` events give each prodrome.
4. Compute the state at one time: call `registers::fold` on the nodes, and
   then call `env` and `flatten` on the one prodrome.
5. Call `fold::stores` with the bodies to get the set of the store's
   prodromes, call `link`
   on the todo's node in that set, and compute its value with
   `Linked::fulfillment`. The answer is a standing: a value of the type
   `Option<f64>`, where `None` means `∅`, or `OnLoop`, or `Unknown` with
   the todos that the set does not hold.
6. Or call `view::entries` to get one row for each todo.

Run `cargo doc --open` in the crates that your program depends on, to read
the documentation of their modules. The root documentation of `prodrome-core`
lists which crate holds which module, and gives the SPEC section of each
module.

### 12. The store on disk

*SPEC section 3 gives the full rules for this section.*

```text
<root>/
  objects/<sha256>.py     one object, as its canonical text
  groups/<sha256>.py      the record of a group: objects that are read whole
                          or not at all
  .gitattributes          written by the store if the file does not exist
  .gitignore              written by the store if the file does not exist
  .heads                  the record of the heads, derived and local
  .lock                   held while a program appends
  quarantine/<sha256>.py  a file that fsck moved because its hash is wrong
```

The canonical text of an object is an expression in a small grammar that
uses Python literal syntax (SPEC section 2). The parser accepts only that
grammar, and it does not evaluate anything.

Prodrome computes the TIPS of a store: the objects that no other object
names as a parent. So you can keep a store in git and merge it with `git
merge`. Two clones that each appended objects only added files, so the
merge cannot conflict.

The file `.heads` records the heads and the count of objects, so that
`EventStore::heads` can answer without a listing of `objects/`. The store
writes it when a program releases the store's lock, and the store's own
`.gitignore` lists it, so git does not track it. No decision reads it. If you change
`objects/` without the store, for example with `git merge`, `git checkout`
or a copy of files, call `EventStore::record_heads` or delete `.heads`.
Until you do, `heads()` answers the older heads, and `prodrome verify`
reports the record as stale. If your program never calls `heads()`, it
needs nothing else, but `verify` reports the stale record until the next
write. A store from before version
0.9 has a file `HEAD`, and a directory `refs/` if it had several heads.
`prodrome verify` asks you to delete them.

If the program crashes during a write, the store contains at most one
temporary file. `prodrome verify` reports it. If a file does not hash to its
name, or does not parse, every read leaves it out, together with every
object that depends on it. The read reports what it left out. While such a
file exists, every write fails. `prodrome fsck` moves each file that does not
hash to its name to `quarantine/`, and it leaves a file that hashes to its name
but does not parse. When no such file is left, the store accepts writes again.
`prodrome verify` does the same checks and changes nothing.

**If you keep a store in git, its `.gitattributes` must contain
`objects/** -text -diff`.** The first write to a store creates this file if
it does not exist, so commit the file. Without it, git can convert line
endings on checkout, and then the files no longer hash to their names.

### 13. WebAssembly

```console
$ nix build .#prodrome-wasm
```

This command builds `result/web/` for a bundler and `result/nodejs/` for a
script. Each export parses its arguments, calls the core, and returns JSON.
The exports are `verify_objects`, `fold`, `registers`, `entries`,
`fulfillment`, `explain`, `compile`, `link`, `link_in`, `link_node`,
`link_nodes`, `series_knots`,
`next_change`, `term_json`, `lifecycle`, `seal` and `merge_object`.
The exports that read objects take a JSON list of their texts, and compute
each name.

The file `wasm/exports/src/json.rs` defines the JSON form of a term. The
crate needs this separate format because JavaScript reads JSON, and the
core uses its own grammar. A record uses the field names of its payload in
JSON. The module also has `Todos`, which gives the same exports for any
schema. If your program has its own schemas, build one module for all of
them with the macro `prodrome_wasm_exports::schema!`. Each schema becomes
its own class. The header of `wasm/exports/src/lib.rs` describes how.

### 14. Before you upgrade from 0.11.0 to 0.12.0

*The section `[0.12.0]` of `CHANGELOG.md`, and `docs/design-kernel-definitions.md`.*

Release 0.12.0 changes no stored byte of a store that 0.11.0 can read, so a
program migrates nothing. The readings of some rows change, and each row
that changes is a row that 0.11.0 reads as a number and that 0.12.0 does not
link. A term has a bound of 192 levels of depth. The head of a chain of more
than 192 dependent todos, and a todo whose call expands to a term that nests
deeper, read a number in 0.11.0 and do not link in 0.12.0. If no row of your
stores is such a row at the times that your program reads, your program sees
no difference in the rows.

Two other changes are not readings of a row, and the check below does not
list them. Read them in "Before you upgrade" in the section `[0.12.0]` of
the changelog: the first `Defined` event of a store cannot be undone, because
a program that opens the store at the todo schema alone, such as a program
built with 0.11.0, then reads the event as a file that does not parse and
refuses every write; and `show` prints more lines.

To list the rows that change, read each store with both releases at each
time that your program reads, and compare the rows. The times to check are
the present and the times that your screens or reports ask for. If you want
every time, check the instant of each event of the store and the times at
which the specs that the events hold change.

**The check as a program.** Build this program outside your repository. It
depends on both releases under two names:

```toml
[package]
name = "check"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
before = { package = "prodrome-core", version = "=0.11.0" }
after = { package = "prodrome-core", version = "=0.12.0" }
```

The program opens the store with each release, calls `view::entries` with
each release at each instant, and prints each row whose value differs by
more than 1e-9, or that links in one release and does not link in the
other. The calls of `before` are the calls of 0.11.0. The calls of `after`
are the calls of 0.12.0: it opens the store at the composed schema with
`composed::vocabulary`, splits the nodes of the DAG into the todo nodes and
the bodies of the definitions with `Sided::sides`, and passes the bodies to
`view::entries`. For each row that differs, the program prints the path of
the loop where the 0.12.0 row is on a loop. Replace the reference payload
`Todo` and the policy `Untrusted::none()` with your program's payload and
policy.

```rust,ignore
//! Lists each row whose reading differs between release 0.11.0 and
//! release 0.12.0: a value that differs by more than 1e-9, or a row that
//! links in one release and does not link in the other.
//!
//! Usage: check <store> <instant>...
//! An instant is ISO, for example 2026-10-01T09:00:00.

use after::sides::Sided;
use std::collections::BTreeMap;

type Reading = Result<Option<f64>, String>;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let dir = args.next().ok_or("usage: check <store> <instant>...")?;
    let instants: Vec<String> = args.collect();

    let old = before::store::EventStore::<before::event::TodoEvent<before::reference::Todo>>::new(
        &dir,
        before::policy::Untrusted::none(),
    );
    let old_nodes = old.dag().map_err(|e| e.to_string())?.nodes().map_err(|e| e.to_string())?;
    // From 0.12.0, open every store of todos at the composed schema, and read
    // the todo side's nodes with the bodies that the store's definitions give.
    let vocabulary = after::composed::vocabulary::<after::reference::Todo>().map_err(|e| e.to_string())?;
    let new = after::store::EventStore::<after::composed::Composed<after::reference::Todo>, _>::at(
        &dir,
        after::policy::Untrusted::none(),
        vocabulary,
    );
    let (new_nodes, bodies) = after::composed::Composed::<after::reference::Todo>::sides(
        new.dag().map_err(|e| e.to_string())?.nodes().map_err(|e| e.to_string())?,
    );

    let mut differ = 0;
    for text in &instants {
        let (y, mo, d, h, mi, se) = fields(text)?;
        let old_t = before::literal::Datetime::new(y, mo, d, h, mi, se, 0).map_err(|e| e.to_string())?;
        let new_t = after::literal::Datetime::new(y, mo, d, h, mi, se, 0).map_err(|e| e.to_string())?;

        let mut was: BTreeMap<(String, String), Reading> = BTreeMap::new();
        for row in before::view::entries(&old_nodes, old_t, old.policy()).map_err(|e| e.to_string())? {
            let reading = row.value().map_err(|why| why.to_string());
            was.insert((format!("{:?}", row.genesis), row.key.to_string()), reading);
        }
        for row in after::view::entries(&new_nodes, &bodies, new_t, new.policy()).map_err(|e| e.to_string())? {
            let id = (format!("{:?}", row.genesis), row.key.to_string());
            let is: Reading = row.value().map_err(|why| why.to_string());
            let old_reading = was.remove(&id).unwrap_or(Ok(None));
            if same(&old_reading, &is) {
                continue;
            }
            differ += 1;
            let standing = match row.looped() {
                Some(looped) => looped.to_string(),
                None => "on no loop".to_owned(),
            };
            println!(
                "{text}  {}  0.11.0: {}  0.12.0: {}  ({standing})",
                id.1,
                shown(&old_reading),
                shown(&is),
            );
        }
    }
    println!("{differ} row(s) differ");
    Ok(())
}

/// The fields of an instant written `YYYY-MM-DDTHH:MM:SS`.
fn fields(text: &str) -> Result<(i32, u32, u32, u32, u32, u32), String> {
    let n: Vec<u32> = text
        .split(['-', 'T', ':'])
        .map(|part| part.parse::<u32>().map_err(|_| format!("{text} is not YYYY-MM-DDTHH:MM:SS")))
        .collect::<Result<_, _>>()?;
    match n[..] {
        [y, mo, d, h, mi, se] => Ok((y as i32, mo, d, h, mi, se)),
        _ => Err(format!("{text} is not YYYY-MM-DDTHH:MM:SS")),
    }
}

/// Whether two readings agree: both values within 1e-9, both `∅`, or both
/// do not link.
fn same(one: &Reading, other: &Reading) -> bool {
    match (one, other) {
        (Ok(Some(a)), Ok(Some(b))) => (a - b).abs() <= 1e-9,
        (Ok(None), Ok(None)) | (Err(_), Err(_)) => true,
        (Ok(_), Ok(_)) | (Ok(_), Err(_)) | (Err(_), Ok(_)) => false,
    }
}

fn shown(reading: &Reading) -> String {
    match reading {
        Ok(Some(value)) => format!("{value:.3}"),
        Ok(None) => "absent".to_owned(),
        Err(why) => format!("does not link ({why})"),
    }
}
```

For a generated store of 200 todos, `t0` to `t199`, where each todo but the
last has the price `Least(Flat(0.5), Ref(next))` and `t199` has the price
`Flat(0.5)`; of a todo `a` that refers to `b` and a todo `b` that refers to
`a`; of a todo `c` that refers to `a`; and of a todo `g` that refers to a
todo that no event names, the program prints:

```console
$ check store 2026-10-05T12:00:00
2026-10-05T12:00:00  t0  0.11.0: 0.500  0.12.0: does not link (the linked term nests deeper than 192 levels)  (on no loop)
2026-10-05T12:00:00  t1  0.11.0: 0.500  0.12.0: does not link (the linked term nests deeper than 192 levels)  (on no loop)
2026-10-05T12:00:00  t2  0.11.0: 0.500  0.12.0: does not link (the linked term nests deeper than 192 levels)  (on no loop)
2026-10-05T12:00:00  t3  0.11.0: 0.500  0.12.0: does not link (the linked term nests deeper than 192 levels)  (on no loop)
2026-10-05T12:00:00  t4  0.11.0: 0.500  0.12.0: does not link (the linked term nests deeper than 192 levels)  (on no loop)
2026-10-05T12:00:00  t5  0.11.0: 0.500  0.12.0: does not link (the linked term nests deeper than 192 levels)  (on no loop)
2026-10-05T12:00:00  t6  0.11.0: 0.500  0.12.0: does not link (the linked term nests deeper than 192 levels)  (on no loop)
7 row(s) differ
```

The rows `t0` to `t6` are 193 or more references from the end of the chain,
so their links are deeper than 192 levels. The row `t7` is 192 references
from the end and reads 0.500 in both releases. The rows `a`, `b` and `c` read
`absent` in both releases, and the row `g` does not link in both, so none of
them appears.

**The check with the command line.** If your program drives the command
line, run `list --json --at T` with each release and compare the keys
`value` and `unlinked` of each row. This script does that with `jq`. `list`
shows only the open todos. For a closed todo, run `show --json <id> --at T`
with each release.

```sh
#!/bin/sh
# Lists each open todo whose reading differs between two releases of the
# command line.
# Usage: check-cli.sh <prodrome 0.11.0> <prodrome 0.12.0> <store> <instant>...
old=$1 new=$2 store=$3
shift 3
for t in "$@"; do
  jq -rn --arg t "$t" \
    --argjson old "$("$old" list --json --at "$t" --store "$store")" \
    --argjson new "$("$new" list --json --at "$t" --store "$store")" '
    ($old.entries | map({key: .todo, value: .}) | from_entries) as $was
    | $new.entries[]
    | $was[.todo] as $o
    | select((($o.unlinked == null) != (.unlinked == null))
        or (($o.value | type) != (.value | type))
        or (($o.value | type) == "number" and ((($o.value - .value) | fabs) > 1e-9)))
    | "\($t)  \(.todo)  0.11.0: \($o.value) \($o.unlinked // "")  0.12.0: \(.value) \(.loop.text // .unlinked // "")"'
done
```

For the same store, `check-cli.sh prodrome-0.11.0 prodrome-0.12.0 store
2026-10-05T12:00:00` prints the seven rows of `t0` to `t6`:

```console
2026-10-05T12:00:00  t0  0.11.0: 0.5   0.12.0: null the linked term nests deeper than 192 levels
2026-10-05T12:00:00  t1  0.11.0: 0.5   0.12.0: null the linked term nests deeper than 192 levels
2026-10-05T12:00:00  t2  0.11.0: 0.5   0.12.0: null the linked term nests deeper than 192 levels
2026-10-05T12:00:00  t3  0.11.0: 0.5   0.12.0: null the linked term nests deeper than 192 levels
2026-10-05T12:00:00  t4  0.11.0: 0.5   0.12.0: null the linked term nests deeper than 192 levels
2026-10-05T12:00:00  t5  0.11.0: 0.5   0.12.0: null the linked term nests deeper than 192 levels
2026-10-05T12:00:00  t6  0.11.0: 0.5   0.12.0: null the linked term nests deeper than 192 levels
```

Where 0.12.0 does not link a row, the script prints its `value`, `null`, and
its `unlinked`.

## Topics that this guide does not cover yet

- Worked examples of the FPL terms `Within` and `Recur`. The book
  [draws the curves](book/04-shapes-over-time.md) of a deadline, a decay, a
  chore that repeats on the calendar, a wait, and a thing that is good for a
  while.
- The overlay, and a `Decision` (design note section 6.1).
- Revoking a key, and `Vouched` records (SPEC sections 3 and 5). The first
  section of Part II shows how to sign.
- A schema that is written as text (SPEC section 6).
- Nested histories and sets of prodromes (design note section 6.3).
- The digest, a summary tree over a log (design note section 6.5).

Until the guide covers these topics, read [`SPEC.md`](../SPEC.md) and the
design notes in this directory.
