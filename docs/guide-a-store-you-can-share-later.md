# A store you can share later

This guide is for a person, or the coding agent that works for them, who
builds their own assistant and keeps its items in a Prodrome store. Today
the person uses the store alone. Later, the person may want to share some
of the items with another person's program. This guide describes how to set
up the store today so that the later sharing needs no migration.

A store holds OBJECTS. An object is one file, and the name of the file is
the SHA-256 hash of its bytes (SPEC §3). A program adds objects and never
changes or deletes them. Each object also names the first object of its
store, so an object cannot move to another store. For these reasons, some
choices that you make on the first day cannot be changed later. This guide
names those choices, states what to choose, and gives the SPEC section or the
law that makes each one fixed. [`SPEC.md`](../SPEC.md) is the
specification. If this guide and the SPEC disagree, the SPEC is correct.
For the model itself, read [the guide](guide.md) first.

The test `cli/tests/guide.rs` runs every command in this guide, in order,
and compares each output that the guide shows. `cargo test` also runs
every Rust sample in this guide, as a documentation test of `prodrome-core`.
The samples use the paths of the facade crate (`prodrome::…`). A program
that depends on the smaller crates names the same items under their own
crates, as the README's section "Installation" describes.

## 1. What "the same store" means

A store on disk is a directory. Its directory `objects/` holds one file for
each object, and the file holds the canonical print of the object (SPEC
§2). No other file in the directory affects a reading. The tips, the record
of heads (`.heads`) and the mark of the last hold (`.writes`) are derived
from `objects/` or are local to one machine (SPEC §3, "Tips are derived").

Two programs that implement the same SPEC read the same objects alike:

- Each print parses back to the same object, and the hash of the print is
  the object's name (law 1).
- A reading is a function of the set of objects. The order in which the
  objects arrived, duplicates, and a split into two replicas that are merged
  later do not change it (law 33). A replica is any copy of a set of
  objects that can be read, written and synced (SPEC §3, "A replica").
- A store on disk and a replica in memory that hold the same bytes read the
  same, and name the same objects that they leave out (laws 44 and 45).
- Every fulfillment is within 1e-9 of the vectors in `conformance/`, and
  hashes, prints and orders are exact (law 8).

Today, three programs read a store, and all three run the same Rust core:

- **The Rust crates.** The README's section "Installation" lists the
  crates that a program needs.
- **The WebAssembly module `prodrome-wasm`.** It is the core compiled to
  WebAssembly. `nix build .#prodrome-wasm` writes two builds:
  `result/web/`, for a page, and `result/nodejs/`, for a Node script. The
  module exports the class `Todos` for the todo schema and the class
  `Declared` for a declared schema (section 4). The viewer reads stores with this module
  ([`viewer.md`](viewer.md)).
- **The command-line tool `prodrome`**, in the crate `prodrome-cli`.

No implementation in another language exists yet. The vectors in
`conformance/` and the laws in SPEC section 9 are the test that a second
implementation must pass.

**Check a store that you did not write.** `verify` reads a store and
changes nothing. It reports each object whose bytes do not hash to its
name, each missing parent, each cycle, each object that names a genesis
the store does not hold, each signature that does not verify, and the
other findings that SPEC §3, "`verify`", lists. Run it on every store that
you receive:

```console
$ prodrome init shared
$ prodrome add --store shared --actor ada plan-the-picnic \
    --body "plan the picnic" --priority 60 --at 2026-09-08T09:00:00
$ prodrome verify --store shared
ok: 3 objects, 1 head
```

Each command that writes prints the names of the objects that it adds. The
listings in this guide do not show these names, because each new store has
a new genesis, so the names differ at each run.

In Rust, `EventStore::verify` gives the same findings as values. In
WebAssembly, the method `verify` of `Todos` and `Declared` answers the
findings for a set of objects that a page holds.

`verify` proves that the objects are whole and closed under their parents.
It does not prove who wrote an object (section 5), and it cannot prove
that a copy holds every object that its writer wrote. A pin of the genesis
in the viewer has the same limit ([`design-viewer-stores.md`](design-viewer-stores.md),
section 3).

## 2. Identity that cannot change later

### The genesis names the store

`init` writes one object, `Genesis(label, nonce)`. Its name is the
identity of the store, which the SPEC calls a PRODROME: the set of objects
that rest on one genesis (SPEC §3). Every later object names the genesis.
So the genesis cannot change, and a store cannot be renamed.

- The `nonce` is 32 random hex characters. So two stores that have the
  same label are two different stores.
- The `label` is clear text, and every reader of the store can read it.
  The command-line tool uses the last part of the directory's path as the
  label: `prodrome init shared` writes the label `shared`. Choose a
  directory name, or a label in Rust (`EventStore::init(label)`), that you
  can publish.
- Another store refers to an item of this store by the genesis's name
  (`RefIn`, section 3). So a reference that another program writes depends
  on this name for good.

Begin every store with `init`. An older store can be a LEGACY chain of `Sealed` objects with no genesis. No qualified reference
can name an item in such a store, and the viewer shows at most one legacy
chain in a list.

### The actor of an event names its writer

Every event has a field `actor`, and the writer of the event sets it. An
actor name matches `^[a-z][a-z0-9_-]*$`. The store does not check who
wrote an event. It stores the name that the writer gave.

A reader decides whom to trust with a POLICY: a function that answers, for
each event, whether the event BINDS (takes effect) or only CLAIMS (is shown
as a suggestion) (SPEC §5). The reference policy is a set of untrusted
actor names. Under the todo schema, a lifecycle event (`Completed`,
`Cancelled`, `Reopened`), a `Tended` or a `SpecRevised` by an untrusted
actor claims. A content record binds, whoever wrote it. A claim never
changes the confirmed reading (law 11), and a claim settles no conflict
(law 27).

A policy reads nothing but the event, its object and the proof of
signatures. It cannot tell apart two writers who used one name. So:

- **Give each writer its own actor name from the first event.** If two
  people may one day write to one store, each needs a distinct name.
- **Give your assistant a name apart from yours.** Then a reader can trust
  your own events and read the assistant's events as claims. If the
  assistant writes as you, no reader can ever separate its events from
  yours, because the stored events cannot change.

In this example, the assistant `ada-assistant` completes a todo of `ada`:

```console
$ prodrome done --store shared --actor ada-assistant plan-the-picnic \
    --at 2026-09-09T10:00:00
$ prodrome list --store shared --at 2026-09-10
0 open at 2026-09-10T00:00:00 — standing behind every writer
$ prodrome list --store shared --at 2026-09-10 --untrusted ada-assistant
1 open at 2026-09-10T00:00:00 — untrusted: ada-assistant
0.600  plan-the-picnic  plan the picnic  [claimed completed]
```

The first reader trusts every writer, so the todo is closed. The second
reader does not trust the assistant, so the todo stays open, and the row
shows the assistant's claim. Both readers read the same objects. The
policy belongs to the reader and not to the store: no object holds a
policy.

A signature can later prove which events an actor wrote (section 5). A key
is registered for one actor name in one store (`KeyAdded(genesis, actor,
key)`). This is one more reason to give each writer its own name: a
signature cannot separate two writers who share a name.

## 3. One store for each audience

A reader receives a store as a set of objects: a directory, a git
repository, or the objects that a program sends. So the unit of sharing is
the store. An item cannot move to another store later:

- Every object names its genesis, and no edge between objects crosses two
  geneses (law 23).
- A change's `deps` name only earlier writes to the same entity (law 21).
  An ENTITY is the thing that an event is about, such as one todo. A file
  can move only between two copies of the same store (law 29: "Placement
  is not identity").

So put each item in the store of its widest future audience from its first
event. Keep a private store beside each store that you may share later:

```console
$ prodrome init private
$ prodrome add --store private --actor ada buy-the-bread \
    --body "buy the bread" --priority 50 --at 2026-09-08T09:05:00
$ prodrome verify --store private
ok: 3 objects, 1 head
```

In principle, a reader can take a part of a store that is closed under
parents, for example the objects of one entity and the genesis (SPEC §3,
"`accept`"; law 39). No tool in this repository publishes such a part, and
one mistake publishes the rest. So keep one directory for each audience.

### How an item of one store depends on an item of another

A todo's spec can depend on another todo:

- `Ref(todo)` refers to a todo in the same store.
- `RefIn(store, entity)` refers to the item `entity` in the prodrome whose
  genesis is `store` (SPEC §7.2).

The price of the referring todo is computed from the price of the item that
it refers to. Under law 41, each store reads in a set of stores as it
reads alone, and that a qualified reference reads what its item reads in
its own store. A reference to a store that the reader does not hold reads
`∅`, no value, so it does not change the price of anything that it is
composed with. When a sync brings that store, the reference reads its
item.

Let references point from the private store to the shared one, and not
the other way. A reference prints the genesis and the item's key in clear
text. So a shared item that refers to a private item publishes the private
store's genesis and the private item's key.

The command-line tool writes both. `--as x` prices a todo as the todo `x`
of the same store, and writes a `Ref`. `--as DIR/x` prices it as the todo
`x` of the store in the directory `DIR`, and writes a `RefIn` with that
store's genesis. The directory is not stored. A reader on another machine
gives its own copy of the store with `--with`:

```console
$ prodrome add --store private --actor ada bring-the-plates \
    --body "bring the plates" --as shared/plan-the-picnic \
    --at 2026-09-08T09:10:00
$ prodrome list --store private --at 2026-09-08T10:00:00
2 open at 2026-09-08T10:00:00 — standing behind every writer
0.500  buy-the-bread     buy the bread
  ∅    bring-the-plates  bring the plates  [waits on a store not read]
$ prodrome list --store private --with shared --at 2026-09-08T10:00:00
2 open at 2026-09-08T10:00:00 — standing behind every writer
0.500  buy-the-bread     buy the bread
0.600  bring-the-plates  bring the plates
```

Without `--with shared`, the reference reads `∅`, and the row says that it
waits on a store that the reading did not read. `show` names that store by
its genesis. `--as GENESIS/x`, with all 64 characters of the genesis,
writes the same `RefIn` without a copy of the store. The tool cannot check
that form, and it says so on the standard error. `list` and `show` read
two directories of one store as one store, with their objects joined. A
program writes a `RefIn` in Rust. The stores of this guide hold no
`Defined` event (SPEC §4), so each reading gives `entries` the empty set of
bodies, `Library::new()`:

```rust
use prodrome::event::{mk_created, mk_spec_revised, TodoEvent};
use prodrome::fpl::{mk_flat, mk_ref_in, Library};
use prodrome::literal::Datetime;
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::store::{sync, EventStore, MemoryStore, Replica, Sender};
use prodrome::view::{entries, Entry};

type Event = TodoEvent<Todo>;

// A fresh directory for the example's stores.
let dir = std::env::temp_dir().join(format!("prodrome-guide-refs-{}", std::process::id()));
let _ = std::fs::remove_dir_all(&dir);
let shared = EventStore::<Event>::new(dir.join("shared"), Untrusted::none());
let private = EventStore::<Event>::new(dir.join("private"), Untrusted::none());
let shared_genesis = shared.init("shared")?;
private.init("private")?;

let at = Datetime::new(2026, 9, 8, 9, 0, 0, 0)?;
shared.append(mk_created("plan-the-picnic", at, "ada", "plan the picnic", "")?)?;
shared.append(mk_spec_revised("plan-the-picnic", at, "ada", mk_flat(0.3)?, "")?)?;

// The private todo waits on the shared one: its spec is a qualified
// reference to the shared store's genesis and the shared todo's key.
private.append(mk_created("buy-the-bread", at, "ada", "buy the bread", "")?)?;
let waits = mk_ref_in(shared_genesis.to_hex(), "plan-the-picnic".to_owned())?;
private.append(mk_spec_revised("buy-the-bread", at, "ada", waits, "")?)?;

// The owner reads the two stores together in a replica in memory. The
// files of the two stores do not change. A replica that holds more than one
// genesis names the one it writes into.
let both = MemoryStore::<Event>::default().in_genesis(shared_genesis);
sync(&shared, &both, Sender::Stranger)?;
sync(&private, &both, Sender::Stranger)?;

let now = Datetime::new(2026, 9, 9, 9, 0, 0, 0)?;
let price = |rows: &[Entry<Event>]| {
    rows.iter()
        .find(|row| row.key.as_str() == "buy-the-bread")
        .map(|row| row.value().ok().flatten())
};
let together = entries(&both.held()?.dag.nodes()?, &Library::new(), now, &Untrusted::none())?;
assert_eq!(price(&together), Some(Some(0.3)), "it reads the shared todo's price");

// Without the shared store, the reference reads no value.
let alone = entries(&private.dag()?.nodes()?, &Library::new(), now, &Untrusted::none())?;
assert_eq!(price(&alone), Some(None));
let _ = std::fs::remove_dir_all(&dir);
Ok::<(), Box<dyn std::error::Error>>(())
```

The viewer does the same for several public stores in one list. An item
that waits on an item of another loaded store reads that item's price and
links to it ([`design-viewer-stores.md`](design-viewer-stores.md), section
4).

### A word for a price

A store can hold words for prices. A DEFINITION gives a name to a body, a
term of FPL in which some fields hold parameters (SPEC §7.5). A todo's price
can be a CALL of the body: the hash of the body, and an argument for each
parameter. The command line writes a definition with `define`, and a call
with `--call` and `--arg`.

The first definition of a store cannot be undone. After it, a program that
opens the store at the todo schema alone, such as prodrome 0.11.0, reads
the definition as a file that does not parse, and it refuses every write
to the store (SPEC §4). So the first `define` asks for `--start-definitions`.
Give the flag only when every program that writes the store reads
definitions.

The three words below price a claim that is 0.7 strong and 0.4 uncertain.
`not` reads `1 − x`, `or` is `not(Conj([not(a), not(b)]))`, and `claim(s,
u)` is `or(s, not(u))`. In a body, `Call(definition='not', …)` names a word
of the store, and `define` writes the hash that the word names now. Each
`define` prints the hash of its body:

```console
$ prodrome init claims
initialised claims
$ prodrome define --store claims --actor ada --at 2026-09-08T09:00:00 \
    --start-definitions not \
    "Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))"
1767cb11e74c183b6907636b59f23ba42a8015dc292f3a87583930d42fc1ba67
$ prodrome define --store claims --actor ada --at 2026-09-08T09:00:00 or \
    "Call(definition='not', args=(Conj(terms=(Call(definition='not', args=(Arg(index=0, sort='term'),)), Call(definition='not', args=(Arg(index=1, sort='term'),))), p=0.0),))"
607fe2b0fa5fa49bf922273973056a0792d2d575c6554a9eae349a7be024859e
$ prodrome define --store claims --actor ada --at 2026-09-08T09:00:00 claim \
    "Call(definition='or', args=(Flat(value=Arg(index=0, sort='unit')), Call(definition='not', args=(Flat(value=Arg(index=1, sort='unit')),))))"
8d007a77d9c152e23ff64eb28971d739d56618c5e251b4de8fe90265401d7e2a
$ prodrome add --store claims --actor ada --at 2026-09-08T09:10:00 \
    claim-9 --body "the bridge holds" --call claim --arg 0.7 --arg 0.4
```

`list` ends with the words of the store:

```console
$ prodrome list --store claims --at 2026-09-08T10:00:00
1 open at 2026-09-08T10:00:00 — standing behind every writer
0.654  claim-9  the bridge holds
defined: claim, not, or
```

`prodrome show --store claims claim-9` prints the call by its word, and
not the 32 nodes of its expansion. The line `calls` gives the hash of each
body that the price calls, and the line `stated` gives the words that write
the price again:

```text
price      0.654
spec       claim(0.7, 0.4)
calls      claim: 8d007a77…
stated     --call claim --arg 0.7 --arg 0.4
```

The call holds the hash of the body, and never the word. So a later
`define claim` gives the word a new body and changes no price that exists.
`show` then prints the call as `#8d007a77(0.7, 0.4)`, says until when
`claim` named that body, and states the words with the whole hash. To
follow the new body, revise the todo with `--call claim` again.

The store itself refuses no definition and no call: a program can write a
call of a body that the store does not hold, and the row of its todo does
not link. `--call` checks the call against the bodies of the store before
it writes, and refuses a word that the store does not define, a word that
two writers defined without seeing each other (it prints both hashes), a
body that the store does not hold, and arguments that do not fit the body.

### Follow a todo of another store, or take it as it stands

A todo can read the price of a todo of another store in two ways. With
`--as DIR/x`, it FOLLOWS `x`: it reads the price of `x` at every instant,
and a later write to `x` changes it. With `--snapshot-of DIR/x`, it TAKES
the price of `x` as it stands: the command reads the price of `x` over all
of time, at the instant of the write, and stores it as one term with no
reference and no call (SPEC §7.2, "A snapshot"). A later write to `x`, a
later `define` and a reader that does not hold the other store change
nothing that the snapshot reads. The note of the write records where the term
came from:

```console
$ prodrome add --store private --actor ada --at 2026-09-08T11:00:00 \
    follow-the-claim --body "follow the claim" --as claims/claim-9
$ prodrome add --store private --actor ada --at 2026-09-08T11:00:00 \
    take-the-claim --body "take the claim" --snapshot-of claims/claim-9
$ prodrome revise --store claims --actor ada --at 2026-09-09T09:00:00 \
    claim-9 --call claim --arg 0.8 --arg 0.4
$ prodrome list --store private --with claims --with shared \
    --at 2026-09-10T10:00:00
4 open at 2026-09-10T10:00:00 — standing behind every writer
0.500  buy-the-bread     buy the bread
0.654  take-the-claim    take the claim
0.717  follow-the-claim  follow the claim
1.000  bring-the-plates  bring the plates
$ prodrome list --store private --at 2026-09-10T10:00:00
4 open at 2026-09-10T10:00:00 — standing behind every writer
0.500  buy-the-bread     buy the bread
0.654  take-the-claim    take the claim
  ∅    bring-the-plates  bring the plates  [waits on a store not read]
  ∅    follow-the-claim  follow the claim  [waits on a store not read]
```

On 10 September, `follow-the-claim` reads the revised claim, 0.717, and
`take-the-claim` still reads 0.654. Without the other stores, the todo that
follows reads `∅`, and the snapshot reads its value. The store `private`
holds no `Defined`, because the snapshot holds the 32
nodes of the expansion of `claim(0.7, 0.4)` and no call. `show` prints the
term, the words `--term` that write it again, because no other words do,
and the line `priced by`, from the note of the write.

The command refuses a snapshot that it cannot take whole, and says what to
type instead: a todo on a loop or a todo that does not link at some
instant, because a snapshot holds a value at every instant; a todo that
reads, at any instant, a store that the command did not read, which
`--with DIR` gives; and a term that nests deeper than a reader of the store
reads. In each case, `--as` follows the todo instead.

A snapshot reads the stores as they stand at the instant of the write, so
a write dated after that instant is no part of it, even where the store
already holds it. The command names the first such write on the standard
error, with the `--at` that takes it.

## 4. Schemas

A SCHEMA is the type of a store: its events, the entity of each event, and
the REGISTERS that each event writes. A register is one field of an
entity's state, which the reader computes from the events (SPEC §4, §6). A
store is opened at a schema, and no object names its schema. So a reader
must know the schema of a store to read it.

**Use the todo schema as it is** when your items are todos with a price. A
todo's events are `Created`, `Completed`, `Cancelled`, `Reopened`,
`Tended`, `SpecRevised` and a content record (SPEC §4). The content record
of the reference payload is `Authored`. The command-line tool, the viewer
and the class `Todos` of the WebAssembly module read these events at the
reference payload. Do not invent a second record kind for todos. A reader
at the reference payload cannot parse an object that holds another record
kind, so it leaves that object, and every object that rests on it, out of
its reading (SPEC §4; laws 44 and 45).

**Declare a schema as text** when your items are not todos. A declared
schema is text in the grammar of SPEC §2, under its own small vocabulary
(SPEC §6, "A schema may be declared"). It is admitted only in its
canonical print, so its name is the hash of its text. Another program
admits the same text with `Declaration::admit` in Rust or `new
Declared(schema, objects)` in WebAssembly, and reads your store without
your code. Under law 112, "A declared schema is its interpretation", a
declared schema reads every history as its twin in Rust does. A declared
schema has no price. To declare your events as Rust types instead, read
[An event of your own, signed](guide.md#an-event-of-your-own-signed).

The library does not decide where a store keeps its schema's text, because
no object holds a schema. Publish the text beside the store, for example
as a file next to `objects/`, and give its name, so that a reader can
check that it has the right text. An event's fields never change after a
store holds the event (SPEC §1). To store new data, declare a new event in
a new text. That text has a new name, and it still parses every old event
whose constructor it keeps unchanged.

Each field of an event has one of these types:

| Type | The field holds | Example literal |
|---|---|---|
| `Text()` | a string | `'moss'` |
| `Integer()` | a signed 64-bit integer | `3` |
| `Real()` | a finite 64-bit float, never `-0.0` | `0.8` |
| `Instant()` | a `datetime` of SPEC §2 | `datetime(2026, 9, 8, 9, 0, 0)` |
| `Reference()` | the name of any object, also of another store: 64 lowercase hex digits | `'5f88…'` |
| `Reference(to='Shelved')` | the name of a `Shelved` event of this store | `'5f88…'` |
| `Enum(alternatives=(…))` | one of the alternatives | `'reading'` |
| `List(item=…)` | a tuple of values of the item type | `('a', 'b')` |
| `Term()` | a term of SPEC §7, such as a price or a goal | `Least(terms=(Ref(todo='a'), Ref(todo='b')))` |

Neither an append nor `verify` checks a `Reference()`, so use it to name
an object of another store. A `Reference(to='Shelved')` names an event of
this store. An append refuses one that names an object that the store
holds and that is not a `Shelved` event. An append takes one that names an
object that the store does not hold, because the event may arrive later,
and `verify` reports it until the event arrives.

A `Term()` field holds a term of SPEC §7 in its canonical print, not a
string. The parse of the event builds the term with the same smart
constructors and the same bounds as a todo's spec, so a store never holds
a term that does not parse. The parse refuses a term that a constructor
refuses, with the constructor's words, for example `Aimed.term: Flat.value
must be in [0, 1], got 1.5`. A reference in the term names an entity of a
store, not an object, so neither an append nor `verify` checks it, and
the append never evaluates the term. A term that a register holds is the
price of its entity, as a todo's spec is the price of the todo. So a
program that builds a set of stores with `fold::stores` over the store
reads each entity as a node: `fpl::lacks` names the stores and the
entities that the set is missing, `fpl::steps` lists the entities that a
term reads, and `fpl::loop_path` shows a loop through a term. A term field
that no register writes is no part of a price. To read such a term at an
instant, a program gives it to `fpl::link_term`. A register reads a term field only under
`Discrete()`, or a list of terms under `Inclusion()`. Two terms are one
value when their canonical prints are equal, so `Flat(value=0.0)` and
`Flat(value=-0.0)` are two values, and two writers who state them at once
have a conflict. The store refuses to append an event whose object would
nest deeper than a reader parses: a term in a field nests at most 126
levels, and one level less in a list.

Where a field is a term, no event can take the name of one of the 24
constructors of a term: `Absent`, `After`, `Arg`, `Call`, `Conj`, `Curve`,
`CurvePoint`, `Decay`, `Flat`, `Gate`, `Importance`, `Least`, `Mean`,
`Member`, `Offset`, `OffsetBy`, `Periodic`, `Piece`, `Piecewise`, `Recur`,
`Ref`, `RefIn`, `Shift` and `Within`. A program of a version before `Term()` refuses a
schema text that names `Term()`, so publish such a schema only to readers
of this version or later.

If an application already stores the print of a term in a `Text()` field,
do not change that field, because the store holds events with it. Declare
a new event with a `Term()` field in a new text, and keep the old event in
the text. A reader then reads both events: it parses the old text with
`fpl::parse_term`, and it takes the term of the new event as the parse gives
it. To move an entity to the new form, append the new event for it. Its
old events stay in the store unchanged. If an event of the old text takes
one of the 24 names above, the new text cannot keep it beside a term field.
Then keep the old store at its old schema, and write the new events, with
new names, in a new store at the new schema.

Write a real as a float, so write `1.0` and not `1`. The parse refuses an
integer literal in a real field, and it refuses `-0.0`, because the zero
of the reals prints `0.0`.

A register is INFLATIONARY when each write must be at or above the
register's current reading. Such a register must have an order with a
least value, because the register reads that value before any write.
`Total()` has none, so declare a count that only grows with
`Total(least=0)`.

Each register has one of these orders:

| Order | It reads | The reading |
|---|---|---|
| `Discrete()` | a field of any type; two terms are one value when their prints are equal | each value that no later write replaced; two such values are a conflict |
| `Total()` | an `Integer()` or a `Real()` field | the greatest value |
| `Total(least=0)` | an `Integer()` field, or a `Real()` field with a real least value such as `0.0` | the greatest value; the parse refuses a value below the least value |
| `Machine(covers=(…))` | an `Enum()` field | the highest states, where each pair `(lower, upper)` puts `upper` above `lower` |
| `Inclusion()` | a `List()` field, read as a set | the largest sets |

This example declares a reading list. The key of each event is `book`.
The register `stage` is INFLATIONARY: each write must be at or above the
current reading, so a book moves from `unread` to `reading` to `finished`
and never back (SPEC §6; laws 32 and 70). The order of `stage` is a
`Machine`: each pair `(lower, upper)` in `covers` means that `upper` comes
after `lower`.

```rust
use prodrome::declared::{Datum, Declaration, Declared};
use prodrome::event::parse_event;
use prodrome::fold::{read, Product};
use prodrome::policy::Everything;
use prodrome::registers::fold;
use prodrome::store::EventStore;

const READING_LIST: &str = "Schema(key='book', events=(\
    Event(name='Moved', fields=(Field(name='book', type=Text()), \
    Field(name='at', type=Instant()), Field(name='actor', type=Text()), \
    Field(name='stage', type=Enum(alternatives=('finished', 'reading', 'unread'))))), \
    Event(name='Rated', fields=(Field(name='book', type=Text()), \
    Field(name='at', type=Instant()), Field(name='actor', type=Text()), \
    Field(name='stars', type=Integer()))), \
    Event(name='Shelved', fields=(Field(name='book', type=Text()), \
    Field(name='at', type=Instant()), Field(name='actor', type=Text()), \
    Field(name='title', type=Text())))), \
    registers=(\
    Register(name='rating', order=Total(), inflationary=False, \
    writes=(Write(event='Rated', field='stars'),)), \
    Register(name='stage', order=Machine(covers=(('reading', 'finished'), ('unread', 'reading'))), \
    inflationary=True, writes=(Write(event='Moved', field='stage'),)), \
    Register(name='title', order=Discrete(), inflationary=False, \
    writes=(Write(event='Shelved', field='title'),))))";

// A fresh directory for the example's stores.
let dir = std::env::temp_dir().join(format!("prodrome-guide-schema-{}", std::process::id()));
let _ = std::fs::remove_dir_all(&dir);
// Admission checks the schema's laws. The text must be its own canonical
// print, so the schema's name is the SHA-256 of the text.
let schema = Declaration::admit(READING_LIST)?;
assert_eq!(schema.name().to_hex().len(), 64);

let store = EventStore::<Declared, Everything>::at(&dir, Everything, schema.clone());
store.init("reading-list")?;
let event = |text: &str| parse_event::<Declared>(&schema, text);
store.append(event(
    "Shelved(book='b1', at=datetime(2026, 9, 8, 9, 0, 0), actor='ada', title='A field guide to moss')",
)?)?;
store.append(event("Moved(book='b1', at=datetime(2026, 9, 9, 9, 0, 0), actor='ada', stage='reading')")?)?;
store.append(event("Moved(book='b1', at=datetime(2026, 9, 20, 9, 0, 0), actor='ada', stage='finished')")?)?;

// The append refuses a move back, before it writes any object.
let back = event("Moved(book='b1', at=datetime(2026, 9, 21, 9, 0, 0), actor='ada', stage='unread')")?;
assert!(store.append(back).is_err());

// Read the register `stage` of the book: one value, `finished`.
let dag = store.dag()?;
let nodes = dag.nodes()?;
let state = fold(&nodes);
let stage = schema.register("stage").expect("the schema declares it");
let (_, stream) = state.entities().next().expect("one book");
let registers = read(stream, None, &Everything);
let reading: Vec<&Datum> = registers
    .reading(stage)
    .into_iter()
    .filter_map(|stamp| stamp.event.written(stage))
    .collect();
assert_eq!(reading, [&Datum::Alternative("finished".to_owned())]);
assert!(store.verify().is_empty());
let _ = std::fs::remove_dir_all(&dir);
Ok::<(), Box<dyn std::error::Error>>(())
```

## 5. Signatures

**What the library offers.** The module `sign` (crate `prodrome-dag`)
holds detached signatures and the objects that register keys (SPEC §3, §5):

- `Secret` is an Ed25519 signing key. The host draws its 32-byte seed and
  keeps it. No object holds a secret.
- `Secret::sign_whole` signs an object that a DAG holds whole. It refuses
  a name that the DAG does not hold, or holds only as a husk (law 80).
- `Signed(object, key, signature)` is a signature as an object. A program
  can add it to the store at any time, and an object can have signatures
  from any number of keys.
- `KeyAdded(genesis, actor, key)` registers a key for an actor in one
  store. `KeyRevoked` revokes a key, except for the signatures that the
  revocation rests on.
- `Replica::put` writes a key object or a signature into a store, and
  answers its name. `append` writes events only.
- `Proof` reads which objects a history proves. `Proven` is the policy
  that requires signatures: an object binds only where a key registered to
  its actor signed it. The reader chooses the ROOT keys, and a `KeyAdded`
  counts only where a root signed it. The proof is a function of the
  object set (law 42), and no signature proves a husk (law 77).
- In WebAssembly, `Todos` and `Declared` have the methods `sign`,
  `proven` and `public_key`.

The command-line tool cannot sign yet.

**What a store without signatures can prove later.** The hash of each
object proves its bytes, and each object's parents prove what its writer
held when it wrote (law 36). Nothing proves who wrote an object: its field
`actor` holds the name that the writer chose. A signature added later proves that the holder
of the key stood behind the object. It does not prove when the key's
holder signed, because a signature holds no time.

**If you will sign, register the keys on the first day.** When an actor
has a key in a store, `verify` reports each object of that actor that no
key of the actor proves (`Finding::Unsigned`). This includes the objects
that the actor wrote before the key was registered. So a key registered
later makes the actor's earlier writes findings, until the actor signs each
of them. This example shows the finding, and how a signature removes it:

```rust
use prodrome::dag::Finding;
use prodrome::event::{mk_completed, mk_created, Actor, Envelope, TodoEvent};
use prodrome::literal::Datetime;
use prodrome::policy::{Proven, Untrusted};
use prodrome::reference::Todo;
use prodrome::sign::{KeyAdded, Secret};
use prodrome::store::{EventStore, Replica};
use prodrome::fpl::Library;
use prodrome::view::entries;

type Event = TodoEvent<Todo>;

// A fresh directory for the example's store.
let dir = std::env::temp_dir().join(format!("prodrome-guide-sign-{}", std::process::id()));
let _ = std::fs::remove_dir_all(&dir);
let store = EventStore::<Event>::new(&dir, Untrusted::none());
let genesis = store.init("shared")?;
let at = Datetime::new(2026, 9, 8, 9, 0, 0, 0)?;
let created = store.append(mk_created("plan-the-picnic", at, "ada", "plan the picnic", "")?)?;

// A real program draws each seed from the system's source of random bits.
// The seeds of this example are fixed. `root` is the key that a reader
// trusts to register keys for `ada`; `laptop` is the key of one device.
let root = Secret::new(&"1".repeat(64))?;
let laptop = Secret::new(&"2".repeat(64))?;
let added = store.put(Envelope::KeyAdded(KeyAdded {
    genesis: genesis.clone(),
    actor: Actor::new("ada")?,
    key: laptop.public(),
}))?;
store.put(Envelope::Signed(root.sign_whole(&*store.dag()?, &added)?))?;

// `ada` now has a key, and her earlier write has no signature.
let unsigned = |findings: Vec<Finding>| {
    findings.iter().filter(|finding| matches!(finding, Finding::Unsigned { .. })).count()
};
assert_eq!(unsigned(store.verify()), 1);
store.put(Envelope::Signed(laptop.sign_whole(&*store.dag()?, &created)?))?;
assert_eq!(unsigned(store.verify()), 0);

// `lin` has no key and completes the todo. A reader that requires
// signatures reads that completion as a claim; a reader that trusts every
// writer reads the todo as completed.
let done = Datetime::new(2026, 9, 9, 9, 0, 0, 0)?;
store.append(mk_completed("plan-the-picnic", done, "lin", "")?)?;
let dag = store.dag()?;
let now = Datetime::new(2026, 9, 10, 9, 0, 0, 0)?;
let required = Proven::new(Untrusted::none(), [root.public()], &dag);
let signed = entries(&dag.nodes()?, &Library::new(), now, &required)?;
assert_eq!(signed[0].state(), "open");
assert!(signed[0].claim.is_some(), "the row shows the claim");
let trusting = entries(&dag.nodes()?, &Library::new(), now, &Untrusted::none())?;
assert_eq!(trusting[0].state(), "completed");
let _ = std::fs::remove_dir_all(&dir);
Ok::<(), Box<dyn std::error::Error>>(())
```

**What a public store in a git repository relies on instead.** Without
signatures, a reader of a public repository relies on things outside
Prodrome: who can push to the repository, the repository's own history,
and any signed commits. `verify` adds what the objects prove: no object
was changed, and each object rests on parents that the store holds. A
`Snapshot` adds one more check. Its name commits to every object of the
store when it was written (law 28), so a snapshot name that you publish in
another place lets a reader find out later whether a copy lacks an object.
`prodrome snapshot` writes one.

## 6. What must never go into a store that you may share

An object is never changed or deleted, so a store has no erasure:

- A file deleted from `objects/` leaves the history, and so does every
  object that rests on it (law 40, "A store reads the largest down-set it
  holds"). Every other replica keeps its copy, and a git repository keeps
  the file in its history.
- `fsck` moves a damaged file to `quarantine/`. It deletes no bytes.
- The keys, ids, actor names, labels and instants of events are clear
  text. A todo id, for example, stays readable for as long as the store
  exists.

The library has one mechanism for erasure: the HUSK (SPEC §3, "A husk"). A
schema written in Rust can implement the trait `Husking`. Its events then
hold SEALED PARTS, each under a named key, and `EventStore::husk` replaces
an object's file with its husk, which drops the sealed parts. Destroy the
key, and no holder can read those parts again. The limits are these:

- The todo schema and declared schemas have no sealed parts. Only a schema
  that you write in Rust can have them.
- The library has no cipher. The schema seals and opens its parts itself.
- A husk keeps every clear field: the key, the instant, the actor and the
  registers that the event writes.
- A husk changes only the files of the replica that husks them. A copy
  that another person already holds keeps the whole object.

So never put these into a store that you may share: secrets and
credentials, another person's private data, and any text that you may be
asked to delete. Keep such data in the private store, or outside Prodrome,
and refer to it by a key that carries no information.

## 7. Following and merging today

**Reading another person's store.** A program reads a store from one of
these places:

- **A directory.** `prodrome … --store DIR`, or, in Rust,
  `EventStore::at(DIR, policy, vocabulary)` at the schema of the store:
  for a store of todos, the composed schema `composed::Composed` with
  `composed::vocabulary()`.
- **A git repository of objects.** Clone the repository, and read the
  store's directory. The store writes `.gitattributes` with `objects/**
  -text -diff`, so that git does not change the bytes of an object, and
  `.gitignore` with `/.heads` and `/.writes`, the two files that are local
  to one machine (SPEC §3).
- **The viewer.** The viewer's address names each store after `#/?`, as a
  base URL with `objects/` and an `index.json` under it, or as
  `gh:owner/repository[@ref][/dir]`. An optional pin `!genesis` makes the
  page refuse an address that does not hold that store
  ([`design-viewer-stores.md`](design-viewer-stores.md), section 1).
- **Prints that arrive by another way.** In Rust, `EventStore::adopt`,
  `adopt_objects`, `sync` and `Replica::receive` take objects in. Each checks
  first that the schema reads every object, and that the parents of each object
  are in the store or arrive with it. From a `Sender::Stranger`, it checks also
  that each print hashes to its name. If one object fails, the store takes
  none. A store refuses a second genesis, unless you opened it with
  `in_genesis` (SPEC §3, "One history or several"). `sync` sends only what the
  other store can read (see [An event of your own,
  signed](guide.md#an-event-of-your-own-signed)). These calls do not check all
  that `verify` checks, such as the writes that a change rests on.
  `EventStore::admit` checks these also, so use it for the objects of a program
  that you do not control.

**Merging two replicas of one store.** A merge is the union of the two sets of
objects (law 35, "Sync is the join"). A union of two directories, or a
`git merge` of two clones, is this union, and it cannot conflict (SPEC §3, "Tips are
derived"). It does not refuse a second genesis, so merge only the files of
stores that began as one: otherwise the next write is refused. Two writes to
one register that do not see each other are a CONFLICT. A reader shows both
writes and prices the todo as its most urgent candidate (law 24). The next
write that has seen both settles the conflict (SPEC §6, item 6; law 37).

In this example, a copy of the shared store and the store itself each
reprice the same todo. Then the copy's objects are united with the store's:

```console
$ cp -R shared copy
$ prodrome revise --store shared --actor ada plan-the-picnic \
    --priority 30 --at 2026-09-09T11:00:00
$ prodrome revise --store copy --actor lin plan-the-picnic \
    --priority 50 --at 2026-09-09T11:30:00
$ cp copy/objects/*.py shared/objects/
$ prodrome verify --store shared
.heads records (objects: 5, tips: 1), and the store derives (objects: 6, tips: 2): a program changed objects/ without the store (SPEC §3); call `record_heads`, or delete .heads
```

The copy of files is a door that the store does not own, so `verify`
reports that the record of heads is old. The next write of the store
records the heads again (SPEC §3, "The record of heads"). A `git pull` into
a clone is the same kind of door.

The assistant completed the todo in section 2, so `ada` reopens it first.
The reopen writes the register of the todo's state, and it leaves the
conflict in the register of its spec (law 37). So the list shows the more
urgent of the two prices, 0.3. Then `ada` reprices the todo. Her write has
seen both repricings, so it settles the conflict:

```console
$ prodrome reopen --store shared --actor ada plan-the-picnic \
    --at 2026-09-10T08:00:00
$ prodrome list --store shared --at 2026-09-10T09:00:00
1 open at 2026-09-10T09:00:00 — standing behind every writer
0.300  plan-the-picnic  plan the picnic
$ prodrome revise --store shared --actor ada plan-the-picnic \
    --priority 40 --at 2026-09-10T09:00:00
$ prodrome list --store shared --at 2026-09-11
1 open at 2026-09-11T00:00:00 — standing behind every writer
0.400  plan-the-picnic  plan the picnic
$ prodrome verify --store shared
ok: 8 objects, 1 head
```

To change the text of a todo, use the command `restate`. It writes a content
record that has seen every content record that the store holds, with the body
that the writer chooses. The record replaces the whole content, so a detail
that the writer does not give is empty.

A content conflict arises in the same way as the conflict of the spec, when
two copies each add a todo under one id with different bodies, and the copies
are united. If only one of the two copies gave a `--detail`, its record
replaces the other body, and no conflict is reported. `restate` settles a
content conflict:

```console
$ prodrome restate --store shared --actor ada plan-the-picnic \
    --body "plan the picnic for Saturday" --detail "bring bread" \
    --note "settles the two bodies"
```

### Exchange a store with another program

Two programs that each hold a copy of one store can send each other what the
other lacks. The module `exchange` says what to send. Your application carries
it, over any transport: the letters can be lost, repeated and reordered, and
the library uses no clock.

- A `Letter` is a report of what its writer holds, and the prints of objects
  that its reader lacks. The report states whether the letter *begins*, because
  its writer had a reason of its own to send it, or *answers* a letter of its
  reader.
- A `Peer` is what you know of one other holder. `Peer::new(run, [])` starts
  with nothing known. `run` is a name for this start of your program, and no
  earlier start had it: take
  `Hash::of_digest` of 32 random bytes, and do not store it.
  From it the other holder knows that you started again and can have lost
  something. If you stored the `names` of an earlier run, give it those, and the
  first letter leaves out what the other reported before. If your own program
  loses its store and goes on, make a new `Peer` with a new name. `hear` takes a
  report from the other. `begin` gives a letter that begins. `answer` gives the
  answer to the run of the other that you heard, or none: pass
  `report.place().run`. `owes` answers whether the other can still lack
  something, or not know something. `names` gives every name that a report of it
  stated.
- `Dag::from_texts` reads the prints of a letter. It computes the name of each
  text, so a letter states none.
- `Dag::grow` adds the objects to yours. Its answer is the names that joined,
  and `Proof::grow` takes them, so you do not make the proof again.
  `Proof::grow` also takes a `sign::Checks`, a table of signature checks. Give
  the same table to each proof over these objects, so that they check a
  signature once while the table holds it.
- A program that has nothing yet opens its store on an empty directory. The
  genesis arrives with the first letter that carries prints. Do not call `init`
  there: a store that began a history of its own refuses the letter.
- For a store on disk, give `&*store.dag()?` and `|name| store.kept(name)` to
  `begin` and `answer`. (`kept` is a method of the trait `Replica`.)
- To take the prints of a letter into a store on disk, compute the name of each
  with `dag::read_text`. Then call `EventStore::admit` for each print in the
  order of the letter, with a map of that one name to its print,
  `Unit::One(name)` and `Sender::Stranger`. The answer is `Admission::Taken`, or
  `Admission::Refused` with the reason. If your schema refuses the event, the
  reason is `Why::Unread`, and it holds the text of your `Refusal`.

Your application decides when a letter goes:

- When the transport connects, send what `begin` gives.
- After you write, send what `begin` gives.
- After you hear a letter, send what `answer` gives, if it gives one. It always
  answers a letter that begins, one time. It gives no answer twice in one
  exchange, so two programs that each refuse an object of the other do not answer
  each other for ever.
- The writer of a letter cannot know that it arrived. If no answer arrives in
  the time that you chose, call `owes`. If it returns `true`, send what `begin`
  gives. The other program answers a letter that begins, also with an answer
  that it sent before. So a lost letter needs no new connection.
- If the other program refuses an object, `owes` stays `true`, and each letter
  that begins carries that object again. So wait longer after each letter that
  changes nothing.

Rest each change that you write on what `registers::deps_for` gives, as a
store's `append` does. These are the newest writes to its entity that you hold.
Do not add `Dag::tips` to them, and do not add a signature. A signature is not a
write to the entity. A change that names only a signature therefore does not
replace the signed write, and `verify` reports the dep as `foreign` (SPEC.md,
section 3).

A report has one name for each tip. No change rests on a signature, so each
signature stays a tip, and the report grows by 68 bytes with each one. A
snapshot rests on every tip of its prodrome, signatures included.
`prodrome::snapshot::attest` gives one, and you add it to your objects. When the
other program holds it and has sent a new report, the reports are short again,
until you sign more changes. The limit that you give to `begin` and `answer`
counts the prints and not the report.

If another program can write to your transport, sign the report. The objects
need no trust in the transport, because each name is the hash of its text. A
false report does harm: you would not send what the other lacks. `open` gives a
signed report only to the reader that it was written for, and names the key
that signed it. Compare that key with the one that you hold for the other
person. A program that knows no reader yet signs the report for its own key.
Another program then takes the objects of the letter, and gives the report to
no `Peer`.

The example below signs its reports and not its objects. A program that also
signs each change adds a `Signed` object for it, rests the next change on the
same deps as before, and sends one more name in its report for each signature.

```rust
use std::collections::BTreeSet;

use prodrome::change::mk_change;
use prodrome::dag::Dag;
use prodrome::event::{canonical_envelope, mk_created, seal_hash, Envelope, Hash, TodoEvent};
use prodrome::exchange::{Letter, Peer, SignedReport};
use prodrome::genesis::mk_genesis;
use prodrome::literal::{Datetime, ProdromeError};
use prodrome::reference::Todo;
use prodrome::sign::{PublicKey, Secret};

type Event = TodoEvent<Todo>;

/// One program: its objects, its key, what it knows of the other, and the
/// names that its storage holds.
struct Side {
    held: Dag<Event>,
    secret: Secret,
    other: PublicKey,
    peer: Peer,
    stored: BTreeSet<Hash>,
}

/// A letter carries up to 64 KiB of prints, and always at least one that the
/// other lacks.
const LIMIT: usize = 64 << 10;

impl Side {
    /// The text to send when the transport connects.
    fn connect(&mut self) -> Result<String, ProdromeError> {
        let letter = self.peer.begin(&self.held, |name| self.held.print(name), LIMIT)?;
        Ok(letter.sign(&self.secret, &self.other).print())
    }

    /// The text to send to the run `to` after a letter of it was heard, or
    /// none.
    fn answer(&mut self, to: Hash) -> Result<Option<String>, ProdromeError> {
        let letter = self.peer.answer(to, &self.held, |name| self.held.print(name), LIMIT)?;
        Ok(letter.map(|letter| letter.sign(&self.secret, &self.other).print()))
    }

    /// Takes a text that the transport delivered, and gives the answer.
    fn hear(&mut self, text: &str) -> Result<Option<String>, ProdromeError> {
        let letter = Letter::<SignedReport>::parse(text)?;
        let arrived = Dag::<Event>::from_texts(&Default::default(), letter.prints);
        self.held.grow(arrived.objects().clone());
        let (writer, report) = letter.report.open(&self.secret.public())?;
        if writer == self.other {
            let run = report.place().run;
            self.peer.hear(report);
            // Write the names that the storage does not hold yet. When the
            // program starts again, it passes the stored names to
            // `Peer::new`.
            let unwritten: Vec<Hash> =
                self.peer.names().difference(&self.stored).copied().collect();
            self.stored.extend(unwritten);
            return self.answer(run);
        }
        Ok(None)
    }
}

// Two copies of one store. Each person adds a todo while they are apart.
let at = Datetime::new(2026, 9, 8, 9, 0, 0, 0)?;
let genesis = Envelope::<Event>::Genesis(mk_genesis("shared", &"ef".repeat(16))?);
let copy_with = |event: Event| -> Result<Dag<Event>, ProdromeError> {
    // The first write to a todo has no deps. A change names its genesis
    // apart from its deps.
    let change = mk_change(seal_hash(&genesis), vec![], event)?;
    let prints = [genesis.clone(), Envelope::Change(change)].map(|it| canonical_envelope(&it));
    Ok(Dag::from_texts(&Default::default(), prints))
};
let picnic = mk_created("plan-the-picnic", at, "ada", "plan the picnic", "")?;
let bread = mk_created("bake-the-bread", at, "bo", "bake the bread", "")?;
let [ada, bo] = [Secret::new(&"1".repeat(64))?, Secret::new(&"2".repeat(64))?];
// A program gives 32 random bytes here.
let run = |byte: u8| Hash::of_digest([byte; 32]);
let mut sides = [
    Side {
        held: copy_with(picnic)?,
        other: bo.public(),
        secret: ada.clone(),
        peer: Peer::new(run(1), []),
        stored: BTreeSet::new(),
    },
    Side {
        held: copy_with(bread)?,
        other: ada.public(),
        secret: bo,
        peer: Peer::new(run(2), []),
        stored: BTreeSet::new(),
    },
];

// The transport of `ada` connects, and each side answers.
let (mut next, mut to) = (Some(sides[0].connect()?), 1);
while let Some(text) = next {
    next = sides[to].hear(&text)?;
    to = 1 - to;
}
assert_eq!(sides[0].held.objects(), sides[1].held.objects());
assert_eq!(sides[0].held.objects().len(), 3);
assert_eq!(&sides[0].stored, sides[0].peer.names());
Ok::<(), Box<dyn std::error::Error>>(())
```

A schema whose reader keeps less than a print holds cannot make that print
again, and `Dag::print` then gives none. Such a program passes a function that
reads its store, as `kept` does, in place of `Dag::print`.

A letter is clear text. If your transport is a relay that another person runs,
put each letter in a sealed envelope, so that the relay stores bytes that it
cannot read. [`design-two-owners.md`](design-two-owners.md), section 4,
describes such an envelope and what the relay still learns.

[`design-exchange.md`](design-exchange.md) describes what each letter means and
what the exchange does not do.

**What does not exist yet.** The library does not carry a letter: your
application chooses the transport. The methods of a page have no `Peer`. A page
answers with `since`, and the program around it keeps the names that the other
side listed. One more part of sharing between two owners is open.
[`design-two-owners.md`](design-two-owners.md) describes it:

- **A policy for a store with two owners.** The reference policy is one
  reader's set of untrusted names, and `Proven` uses one reader's root
  keys. No object of a store records who owns it, or whose word binds for
  each owner. The design needs no new policy: a program reads the same
  objects once for each person, each time with that person's root key
  alone. Do not put the root keys of two people in one `Proven`. Each root
  key can register and revoke the keys of every actor, so each person could
  then write in the other's name.

## 8. Stability

- **The stored bytes never change.** A stored constructor's fields never
  change in any release (SPEC §1; `CHANGELOG.md`). Law 22, "No stored byte
  moves", checks that every store of the conformance vectors reads as
  before, and the files in `conformance/` are never regenerated. A new
  kind of data is a new constructor, and a store without it reads as
  before.
- **The Rust API follows Semantic Versioning, and the version is below
  1.0.** Below 1.0, a new minor version (for example 0.10 after 0.9) may
  change the API. `CHANGELOG.md` lists each change, and names the changes that
  affect the stored format.
- **Pin one version.** The crates are on crates.io from version 0.10.1 (`prodrome-wire` from 0.10.2).
  Depend on each crate at one exact version, and give every crate the same
  version, as the README's section "Installation" shows. Build the
  command-line tool at the same version (`cargo install prodrome-cli
  --version 0.14.0 --locked`), so that the tool and your program read alike.

## Checklist for the first day

1. Begin each store with `init`, and choose a label that you can publish.
2. Make one store for each audience: a private store, and a store for each
   group that you may share with later. Put each item in its final store
   from its first event.
3. Give each writer its own actor name: you, your assistant, and each
   other person.
4. Point references from the private store to the shared store, never the
   other way.
5. Use the todo schema for todos. For other items, declare a schema as
   text, and publish the text and its name beside the store.
6. Decide now whether to sign. If you will, register a key for each actor
   before the actor's first write, and sign each write.
7. Put no secret, no private data of another person, and no text that you
   may have to delete into a store that you may share.
8. Run `prodrome verify` on each store that you receive, and after each
   merge.
9. Pin every crate and the command-line tool to one commit.
