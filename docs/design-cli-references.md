# Design: the command line prices a todo by another todo

This note was written before any of its code. It answers issue
[#114](https://github.com/fulfilium/prodrome/issues/114). For what was
implemented, see `SPEC.md` and `CHANGELOG.md`.

## Status

**This design is not ready to build.** The command line cannot promise at
write time that a store holds no loop of references. Under the linking of
the core today, a loop is permanent: no later write makes the todos on it
link again. So the feature would let an ordinary command damage a store
beyond repair.

The section "The result" gives the five sequences that show this. Before
any stage of the command line is built, the core must make a loop
repairable. That is stage 0 (section 8), and it needs its own design note.
The rest of this note records the words, the reading flag and the changes
to the wire, for use after stage 0.

Stage 0 has its design note:
[`design-loops-heal.md`](design-loops-heal.md). For what the stages of
this note become after stage 0, see section 9 of that note.

## The result

Linking walks every piece of a todo's function, and `flatten` keeps the
earlier specs of a todo as pieces (section 1, "A loop is permanent"). So a
loop that any reading meets stays for ever. A check at write time could
keep loops out only if it saw every reference that any later reading can
meet. The panel review of this note found five ways in which a reference
is hidden from the check and is revealed later:

| What hides the reference from the check | What reveals it, or writes the loop |
|---|---|
| A closed todo's piece is `Flat(1.0)`, so its spec is not in its function: `done p`, then `revise p --as p` passes the check | `reopen p` restores the spec, and `reopen` writes no reference, so no check runs |
| The references of a function do not only grow with the instant: the head is the causally first spec, and a nested schedule's knot can be cut. A fold at one instant `T` misses a loop at an earlier instant | the reading at the candidate's own `at` (`add`, `done --at` an earlier day, then `revise b --as a` and `revise a --as b`) |
| A policy that binds more writes can hide a reference: under `Everything`, an untrusted `done x` closes `x`, and `revise x --as p` passes | `list --untrusted <that writer>` keeps `x` open, and `x` and `p` loop |
| Two processes on one store each check without the other's write, before either appends | both appends land, one after the other, under the store's lock |
| A check opens only the stores that the command's own words name: `revise p --as a` in store `P` does not open `C`, which `a` refers to | `list --store P --with C`: `C/c → P/p → P/a → C/c`, written with checked forms only |

Each row can be patched: a check in `reopen`, a fold at every instant, a
check under several policies, a check inside the store's decision, a check
that opens every store. A patch of one row does not close the others, and
two replicas that write offline cannot be checked against each other at
all. So the conclusion is not a better check. The conclusion is that a loop
must be repairable, and that the check at write time is a courtesy: it
refuses each loop that it can see, and it promises nothing more.

## The problem

The command line states a todo's price in two forms: a constant
(`--priority`) and a decay onto a date (`--deadline`). The core can also
price a todo by the price of another todo:

- `Ref(todo)` reads the price of a todo of the same prodrome (SPEC §7.2).
- `RefIn(store, entity)` reads the price of an entity of another prodrome
  (SPEC §7.2, "A qualified reference").
- `Least(terms)` reads the most urgent of its members (SPEC §7).

No command writes these terms. A program that keeps two stores that price
each other computes each dependent price itself, writes it as a constant,
and writes a `revise` for each dependent todo when a source price moves.
With a reference, the core reads the source price at every instant, and no
`revise` is necessary.

## 0. Words in this note

- A **prodrome** is the set of objects that rest on one `Genesis` object
  (SPEC §3). A **genesis** is the first object of a store. Its name, 64
  lowercase hex characters, names the prodrome for good. A **legacy chain**
  is a store of `Sealed` objects with no genesis.
- A **store** is a directory with `objects/` in it. A store usually holds
  one prodrome. A store can hold several, for example after a person copies
  the objects of two stores into one directory.
- A todo's **function** is its price as a function of time, built from its
  whole history (SPEC §6, item 4, `flatten`). The function is a schedule:
  a head, and a **piece** at each instant at which a write changed the
  todo's spec or state. The **piece in force** at `t` is the last piece
  whose instant is at or before `t`, or the head when there is none. While
  the todo is completed or cancelled, the piece is `Flat(1.0)`. A todo that
  never had a spec or a checklist has **no function**.
- **Linking** replaces each reference in a term with the function of the
  todo that it names (SPEC §7.2, `link` and `link_in`). Linking walks the
  whole term: every piece of every function that it reaches, and not only
  the pieces in force. A term with no reference is **closed**, and only a
  closed term has a value.
- **`∅`** is "no value". The command line prints it as `absent` in `show`,
  as `∅` in `list`, and as `"absent"` in JSON. `∅` is not a number, and
  `Least` and `Conj` pass over it (law 18, law 26).
- A term **does not link** when `link` refuses it with a `LinkError`: a
  `Ref` to a todo that the prodrome does not hold, or references that loop.
  The command line prints `does not link: <why>` in `show`, `—` in `list`,
  and `"value": null` with the reason in `"unlinked"` in JSON.
- A **reader** is a program that reads one or more stores at an instant
  under a policy (SPEC §5). The **set of stores** of a reading is the
  prodromes that the reading holds (law 41).

In the examples, `G` is the genesis of a store `claims`:

```
G = 5e0c9b1d07a4f2c86e3b9d10a5c7e2f4b8d6013c9e7a5f2d4b1c8e6a3f0d9b72
```

## 1. The meaning

Let the todo `p` have the spec `Ref(x)`. At every instant `t`, `p`'s value
at `t` is `x`'s value at `t`, when `p`'s function links. Both values are
read from the same objects, under the same policy, with `x`'s function as
of `t`. In symbols: `⟦p⟧(t) = ⟦f_x⟧(t)`, where `f_x` is `x`'s whole
function, and not one spec of `x`. Law 14 states this: `link(Ref(x),
specs)` reads as `link(specs[x], specs)` at every instant. Law 18 (c)
states that `specs[x]` is `x`'s function from `flatten`, and `Absent` for a
known todo with no function.

So `p` follows `x` through `x`'s whole history, and nobody writes to `p`.
The table gives each case. The column "`p` reads" holds while `p` itself is
open and its piece in force is `Ref(x)`.

| The case at `t` | `p` reads | The rule |
|---|---|---|
| `x` is open, priced 0.3 | 0.3 | law 14 |
| `x` was revised to 0.6 at `s ≤ t` | 0.6 from `s` on, with no write to `p` | §6 item 4, law 14 |
| `x` was completed or cancelled at `s ≤ t`, and `x` has a function | 1.0 from `s` on | §6 item 4: a flat 1.0 while resolved |
| `x` was completed or cancelled, and `x` never had a spec or a checklist | `∅` | §6 item 4: no function; law 18 (c) |
| `x` was reopened after a completion | `x`'s spec in force again | §6 item 4 |
| `x`'s spec or state is in conflict | the least of `x`'s worlds | law 24, law 34 |
| `x` is known and has no price | `∅` | law 18 (c) |
| every write to `x` is dated after `t` | `∅`: at `t`, `x` has no function | §6 item 4 |
| the prodrome holds no event of `x` | does not link: `Ref("x") names no known todo` | §7.2, `LinkError::Unknown` |
| any piece of `p`'s or `x`'s function, of any instant, reaches a loop | does not link: `the references loop: p → x → p` | §7.2, `LinkError::Cycle` |
| any piece of `p`'s or `x`'s function, of any instant, reaches an unknown todo | does not link | §7.2, `LinkError::Unknown` |

`p` itself follows the same rules. When `p` is completed or cancelled, `p`
reads 1.0 if its function links. It reads "does not link" if any piece of
its function does not link. The frozen vector
`conformance/absent/view.py`, case `seed=13`, holds such a row: at the
instant `2029-12-14`, the todo `alpha` is completed and its piece in force
is `Flat(value=1.0)`, but an earlier piece is `Ref(todo='alpha')`, and the
row reads `value=None`.

A completion and a cancellation of `x` give `p` the same value. The price
of `p` cannot tell the two apart. `show x` tells them apart. The compiler's
`moot` note (§7.1) is for `After`, and not for a `Ref`.

A todo stays in its prodrome for good: no object is ever removed (law 87).
So in a store that holds all of its objects, a `Ref` to a known todo never
becomes unknown. A replica that holds only part of a store can hold `p`'s
spec and not `x`'s `Created`, because a change's deps never leave its own
todo (law 21). That replica prints "does not link" for `p` until a sync
brings `x`.

### A loop is permanent

Linking walks every piece of a function, and `flatten` keeps every earlier
spec as a piece. So a reference that a todo held at any earlier instant
still decides whether the todo links today. Two consequences follow, with
the code as it is:

1. **A loop once written cannot be repaired by a `revise`.** Replica 1
   writes `revise p --as x`, and replica 2 writes `revise x --as p`, at
   `t1`. After a sync, `p`'s function is `Ref(x)` from `t1`, and `x`'s is
   `Ref(p)`. A later `revise p --priority 40` adds the piece `Flat(0.4)`,
   but the piece `Ref(x)` stays, and the link of `p` still reaches `x`,
   whose piece `Ref(p)` reaches `p`. Both todos do not link, at every later
   instant. So does every todo whose function, in any piece, refers to one
   of them.
2. **An earlier reference blocks a later one.** At `t0`, `add b --as a`.
   At `t1`, `revise b --priority 40`. At `t2`, `revise a --as b` makes a
   loop, although `b` follows `a` only before `t1`.

An earlier version of this note answered this with a check at write time
that keeps loops out. The section "The result" shows that no such check
can work. Stage 0 (section 8) makes a loop repairable in the core.

**A store that holds a loop today.** A program can write a loop with the
Rust API today, and two replicas can make one by a sync. No write of the
existing kinds removes a piece from a function. The repair available with
the existing kinds is to replace the todos:

1. `prodrome show p` names the loop: `does not link: the references loop:
   p → x → p`.
2. Cancel each todo on the loop, and each todo whose function refers to one
   of them, in any piece. A cancelled todo leaves `list`.
3. Add each of them again under a new id, with `--as` pointing at the new
   ids, in an order that makes no loop.

`show` of a todo that does not link through a piece that is not in force
says so, and points to this repair:
`does not link: the references loop: p → x → p (through an earlier piece;
a revise cannot repair it)`.

Stage 0 (section 8) names the two candidates for a repair by a write or
by a reading.

### A reference to another prodrome

Let `p` have the spec `RefIn(G, x)`. If the reading holds the prodrome `G`,
and `G` holds `x`, `p` reads `x`'s value in `G`, at every instant, under the
environment of `G` (law 41: "a qualified reference reads, through the set,
what it reads through its member alone"). Each case of the table above
holds, read in `G`. Two cases differ from `Ref`:

| The case | `p` reads | The rule |
|---|---|---|
| the reading does not hold `G` | `∅` | law 41: "one to a store or an entity the set lacks reads `∅`" |
| the reading holds `G`, and `G` holds no event of `x` | `∅` | the same |

So a reference to another store never "does not link" because something is
missing. Issue #114 says that a reader can "say `unlinked`" for such a
reference. That is not what the core does: the reader says `absent`. The
key `unlinked` in JSON is for a loop, and for a `Ref` to a todo that its
own prodrome does not hold.

What a reader sees depends only on which objects of `G` it holds (law 33:
"a reading is a function of the object set"). It does not depend on when
or from where the objects came:

- **The reader does not hold `G`.** `p` reads `∅`. `∅` is the identity of
  `Least` and `Conj`, so `p` has no claim on attention, and it does not
  change a term that holds it.
- **The reader holds an older copy of `G`.** `p` reads `x`'s price as that
  copy records it. When a sync brings the newer objects, `p` reads the
  newer price. A sync can bring a write that is dated before `t`. Then
  the reading of `p` at the past instant `t` changes, as it changes when a
  writer back-dates a write within one store.
- **The reader holds two forked copies of `G`.** The two copies share the
  genesis, so they are one prodrome, and the reading holds the union of
  their objects (law 35, law 41). Two revisions of `x` that do not see each
  other are a conflict, and `p` reads the more urgent one (law 24).
- **The references loop across two stores.** `p` in one store refers to
  `x` in `G`, and `x` refers back to `p`. A reader that holds both stores
  refuses both terms as a loop (§7.2: "a cycle is refused across members as
  within one"). A reader that holds one store reads `∅` for the reference,
  and finds no loop. Under today's linking, the loop is permanent for each
  reader that holds both.

### The most urgent of several

Let `p` have the spec `Least([r₁, …, rₙ])`, where each `rᵢ` is a `Ref` or
a `RefIn`. Then:

- `p` reads the least of the members that have a value (law 26).
- A member that reads `∅`, for example a reference to a store that the
  reader does not hold, is passed over. `p` reads `∅` only when every
  member reads `∅` (law 18, law 26).
- If one member does not link, `p` does not link. `link` refuses the whole
  term, and it gives no partial value.

## 2. The words on the command line

**The proposal.** The price group gains one repeatable option, `--as`:

```
--as <todo>               priced as the todo <todo> of this store
--as <store>/<todo>       priced as the todo <todo> of the store <store>
--as A --as B …           priced as the most urgent of A, B, …
```

`<todo>` obeys the rule for a todo id, `^[a-z0-9_-]+$`. A todo id holds no
`/`, so the command line splits each value at its last `/`. The part before
it names a store (section 3). The part after it is the todo.

Each form writes one term. In the table, the store `../claims` is a
directory whose one prodrome has the genesis `G`:

| The words | The term that `add` and `revise` write |
|---|---|
| `--as predict-1` | `Ref(todo='predict-1')` |
| `--as ../claims/claim-9` | `RefIn(store='5e0c9b1d07a4f2c86e3b9d10a5c7e2f4b8d6013c9e7a5f2d4b1c8e6a3f0d9b72', entity='claim-9')` |
| `--as G/claim-9`, with `G` typed in full | the same term as the line above |
| `--as predict-1 --as predict-2` | `Least(terms=(Ref(todo='predict-1'), Ref(todo='predict-2')))` |
| `--as ../claims/claim-9 --as predict-1` | `Least(terms=(Ref(todo='predict-1'), RefIn(store='G', entity='claim-9')))`, with `G` in full |

Three rules make the words and the bytes one to one:

1. **One `--as` writes the reference itself, and not a `Least` of one.**
   `Least([t])` reads as `t` (law 26), and `fpl::least_of` already writes
   the one term.
2. **The members of a `Least` are sorted.** The command line sorts the
   members by `(store, todo)`, and a reference to this store sorts first.
   So `--as a --as b` and `--as b --as a` write the same bytes, and thus
   the same object name.
3. **A reference named twice is refused.** `--as a --as a` is a mistake,
   because `Least` is idempotent and the second `--as` changes nothing.

**The group.** `--as` joins the group `price`, so clap refuses `--as`
together with `--priority` or `--deadline`. This keeps one way to state one
price. A price such as "as urgent as `a`, but never less urgent than 40",
`Least([Ref(a), Flat(0.4)])`, has no words in this design. A later change
can add it, if a user needs it.

**The alternatives.**

- **`--spec '<term>'`, a term in the literal grammar.** One option would
  write every term. It is the most general, and a program could drive it.
  But a person cannot guess the grammar. The option would also give a second
  way to write `Flat(value=0.4)`, beside `--priority 40`. A program that
  needs any term can use the Rust API. This alternative loses.
- **`--as <todo> --in <store>`.** The store and the todo are two options.
  With a repeated `--as`, the reader of a command cannot see which `--in`
  belongs to which `--as`. Clap gives each option's values as a separate
  list, so the program must pair them by their positions, and a missing
  `--in` moves every later pair. This alternative loses.
- **`--as` for one reference and `--least-of a,b` for several.** This gives
  two ways to state one reference: `--as a` and `--least-of a`. A repeated
  `--as` is one way. This alternative loses.
- **`<store>:<todo>` with a colon.** A path on Windows holds a colon
  (`C:\stores\claims`). The `/` agrees with three spellings that exist:
  a `LinkError` names an entity of another prodrome `genesis/entity`, a nest
  path uses `/`, and the viewer's route is `#/todo/<label>/<id>`. The `/`
  wins.

**The name `--as`.** "Priced as" is the plain meaning. The word is short, and
it reads correctly when repeated: "as a, as b". `--like` and `--ref` were
weighed. `--ref` names the mechanism, and not what the user means.

## 3. Naming a store, and the checks at write time

A `RefIn` stores a genesis, 64 lowercase hex characters. The stored term
must hold the whole genesis. A reader in this repository declares no other
name for a store: `fold::stores`, `view::entries` and the viewer key the set
of stores by genesis only. So a stored label, or a stored prefix, reads `∅`
in every such reader, for good. The command line writes the whole genesis,
always.

**The parse rule for `<store>`.** There is one rule:

- If the text is exactly 64 lowercase hex characters, it is a genesis.
- Any other text is the path of a store directory. This includes a hex
  text of 1 to 63 characters, such as `cafe` or `5e0c9b1d`.

To name a directory whose name is 64 hex characters, type `./` before it.
A prefix of a genesis is not a form. If a text of 1 to 63 hex characters
names no store directory, the command line refuses it as a path, and its
message adds: `to name a store by its genesis, type all 64 characters`.
The message is a help, and not a second rule.

Two other forms were weighed and are not offered:

- **A prefix of a genesis.** The command line could resolve a prefix only
  against the stores that it reads. A hostile writer can also make a genesis
  with a chosen prefix of 8 characters with little work (see
  [`design-viewer-stores.md`](design-viewer-stores.md), section 1, "A pin").
- **A label.** A genesis holds a label, but two stores can have one label,
  because the genesis also holds a random nonce (the sharing guide, section
  2). A label is not a name.

**What each form checks.**

| The form | What the command line does |
|---|---|
| `--as x` | It refuses `x` if the prodrome that the write goes to holds no event of `x`. |
| `--as <dir>/x` | It opens `<dir>`. It refuses a directory that has no `objects/`, and a store that leaves objects out (as a write refuses today). It refuses a legacy chain, because a chain with no genesis cannot be named (the sharing guide, section 2). Of the store's prodromes, exactly one must hold an event of `x`. With none, it refuses `x`. With two, it refuses, names both geneses, and asks for the genesis form. |
| `--as G/x` | It writes `RefIn(G, x)` without a check of `x`. It writes one line on the standard error: `not checked: no store with the genesis 5e0c9b1d… was read; a reader that does not hold it reads absent, and a loop through that store cannot be found`. The exit status is 0. |
| any form whose store is this store | It refuses, and says `this is the store you write to; write --as x`. Within one store, a `Ref` is the one way to say it. |

**The loop check is a courtesy.** The command line refuses each loop
that it can see, and it promises nothing more (see "The result"). The check
builds the event that it would write, with the event's own `at`: the `--at`
of the command, or else the one read of the clock in `cli/src/price.rs` that
stamps the event. It reads no other clock. It runs inside the store's
decision (`EventStore::decide`, SPEC §3), so that a second process on the
same store cannot append between the check and the write. It folds the
store with the candidate, and the stores that the words opened, at the
candidate's `at` and at the instant of every later event that they hold,
under the reader's policy. It links the referring todo's whole function at
each of those instants, and it refuses a `LinkError` with its path. The
check cannot see a store that the words do not open, a write on another
replica, a reference that a closed todo hides, or a reading under another
policy. Stage 0 makes each loop that the check misses repairable.

Each refusal has the exit status 2, "a bad argument". The status 3 keeps
its meaning: the store holds no todo with the id that the verb itself
names. A refusal writes nothing.

**The writer who does not hold the store yet.** A person can learn a
genesis from another person, or from a viewer link with a pin. That person
can write the reference with the genesis form before a copy of the store
arrives. Until a reader holds `G`, `p` reads `∅`. When a sync brings `G`,
`p` reads `x` (law 41). No object changes. A typo in a genesis cannot be
found at write time, and a reader that holds the right store still reads
`∅`. `show` names the genesis that it did not find (section 4), and that is
how a person finds the typo. A `revise` corrects the price from its instant
on. The wrong genesis stays in an earlier piece, and it reads `∅` there, so
it breaks no link.

**A path is never stored.** The directory is a local fact about one
machine. The command line reads it once, at the edge, and writes the
genesis. A reader on another machine gives its own directory (section 4).

## 4. Reading

### The flag

`list` and `show` gain a repeatable option `--with <dir>`. Each directory
is a store whose prodromes give prices to the references of the store of
`--store`. `list` and `show` still list and show only the store of
`--store`.

**What is refused.** The command line refuses, with the exit status 2:

- a `--with` directory that has no `objects/`. Without this check, a typo
  in the path reads as a store not given, and every reference to it reads
  `∅` with no warning;
- a `--with` store that holds a legacy chain. A `RefIn` cannot name a
  legacy chain: `fold::stores` gives no member for a prodrome with no
  genesis. If `--store` is also a legacy chain, a union would merge the two
  chains into one prodrome, and the rows of `--store` would change;
- a `--with` store that holds a genesis that `--store` holds. Two copies of
  one prodrome are one prodrome, and their union changes the rows of
  `--store` itself. Law 41's "whatever the other members hold" holds only
  across distinct geneses. To read two copies of a store together, merge
  them first (the sharing guide, section 7).

Two `--with` stores that hold one genesis are two copies of one other
store. The command line reads them as one member, from the union of their
objects, as the viewer does with "one store at two addresses". No row of
`--store` reads a member except through a `RefIn`, so this changes only the
prices of the references to that store.

`--untrusted` applies to every store of the reading. A policy belongs to
the reader, and one reading is taken under one policy. A `--with` store
that leaves objects out is named on the standard error with its directory,
as `--store` is today. With `--json`, each store of the reading must
verify, or the exit status is 4, and the findings name the directory.

### What the library must gain

The command line must not fold the union of `--store` and the `--with`
stores into one `Rows`. The rows, the content records and the `Created`
texts of `prodrome-wire` and of `cli::Reading` are keyed by todo id and not
by genesis. A union of two stores that each hold a todo `ship` gives
`Ambiguous("ship")`, or gives one store's text to the other's row. A union
also puts the other stores' todos into `Select::Open`.

So the rows stay the rows of the store of `--store`, and only their prices
read the other stores. Two public functions are added, and nothing is
changed:

- In `prodrome-reading`: `view::entries_with(nodes, t, policy, others:
  &fpl::Stores)`. It is `view::entries`, with the set of stores that the
  prices read made of the nodes' own prodromes and the members of `others`.
  A member of `others` whose genesis the nodes' prodromes hold is not used:
  the nodes' own reading of that prodrome is. `view::entries(nodes, t,
  policy)` is `entries_with(nodes, t, policy, &Stores::new())`, so the two
  functions are one fold.
- In `prodrome-wire`: `Rows::with_stores(dag, at, policy, others:
  &fpl::Stores)`, which folds with `entries_with`. `Rows::of` is
  `with_stores` with no others.

The command line unites the objects of every `--with` store into one
`Dag`, and calls `fold::stores` once over it, at the reading's instant and
under the reading's policy. `fpl::Stores` has no public merge, and a merge
of two members of one genesis would replace one copy with the other, so
the union of objects is the one way to read two copies as one member.
`fold::stores` gives no member for a prodrome that holds only its
`Genesis` and no event, because `Folded::push` adds a prodrome only for an
event. So the line `waits on` takes the set of geneses that the reading
holds from the `Dag`, and not from the members. A reference to such an
empty store then says `the store 5e0c9b1d… holds no todo x`, and not `no
store … was read`. Its value is `∅` in both cases, so no price depends on
the difference. For the same reason, `entries_with` takes the geneses of
`nodes` from the nodes' `Genesis` objects, so that an empty prodrome of
`nodes` also shadows a member of `others`.
`json_entries`, `Select`, `Ambiguous` and `cli::Reading` do not change,
because every row, record and text is of one store. Both additions are new
public items, and no existing item changes, so the change is a new minor
version of each crate (`CHANGELOG.md`).

The alternative is to add the genesis to every key of the wire: to `Select`,
to the maps of records and `Created` texts, and to `order`. That changes
the shape of `list --json` for every reader, and it changes the published
API of `prodrome-wire`. Nothing in this design needs a row of another store
in the answer, so this alternative loses.

**The alternative for `list`.** `list --with` could list the rows of every
store, as the viewer's list of several stores does. That changes what
`list` means: one option would list another store's todos. A person who
wants the other store's list types `list --store ../claims`. This
alternative loses.

### The text

The lines below read the **references in force** of a todo at the reading's
instant `t`: the references in the piece in force of the todo's function
at `t`. When the todo's spec register is in conflict, that piece is the
`Least` of the worlds, so it holds the references of every candidate. When
the todo is completed or cancelled, that piece is `Flat(1.0)`, and it holds
no reference. A reference that a `revise` replaced is in an earlier piece,
and it is not in force.

`show p` gains two lines:

- `stated`: the words that state the one candidate of `p`'s spec register,
  as `add` and `revise` take them. It is the spec that a `reopen` restores,
  so it is printed for a completed todo too. The line is omitted when the
  register holds two candidates (the `conflict:spec` line names them), and
  when the spec is a term that the words cannot state.
- `waits on`: one line for each reference in force, sorted as `Least`'s
  members are sorted. A reference to this store is named `x`, and a
  reference to another store `5e0c9b1d…/x`, with the first 8 characters of
  the genesis. Each line gives what the target reads at `t`:
  - a number;
  - `absent: x has no price`;
  - `absent: no store with the genesis 5e0c9b1d… was read (--with)`;
  - `absent: the store 5e0c9b1d… holds no todo x`;
  - `absent: waits on a store not read: 5e0c9b1d…/y`, for a target that
    reads `∅` because a reference in force of the target, at any depth,
    names a store that the reading does not hold. The line names the first
    such reference that a walk finds, in the sorted order, depth first;
  - `does not link: <why>`.

  Under a conflict, each line ends with `(from one of 2 specs in conflict)`
  when the reference is in the term of only some candidates. A completed or
  cancelled todo has no `waits on` line.

`show x` gains one line:

- `waited on by`: each todo of the reading, in the store of `--store` or in
  a `--with` store, that holds a reference to `x` among its references in
  force at `t`. A todo of this store is named `q`, and a todo of another
  store `5e0c9b1d…/q`. A completed or cancelled todo is not named. A todo
  whose reference to `x` was revised away is not named. The line ends with
  `(of the stores read)`, because a todo in a store that the reading does
  not hold cannot be named.

`list` gains one mark after the body, in the form of the mark for a claim:
`[waits on a store not read]`. A row has the mark when a walk from its
references in force, through the references in force of each target that
the reading holds, reaches a `RefIn` to a genesis that the reading does
not hold. The mark does not depend on the row's value. A row whose value
is a number can have it, for example a `Least` with another member that has
a value. A completed todo and a reference revised away give no mark. The
mark matters most for a row that reads `∅`. Such a row sorts after every
number, and without the mark a person cannot tell it from a todo that has
no price.

```
todo       predict-3
read at    2026-09-10T09:00:00
state      open
price      0.300
spec       Least(terms=(Ref(todo='predict-1'), RefIn(store='5e0c9b1d…', entity='claim-9')))
stated     --as predict-1 --as 5e0c9b1d…/claim-9
waits on   predict-1  0.300
           5e0c9b1d…/claim-9  absent: no store with the genesis 5e0c9b1d… was read (--with)
```

In this example, the line `spec` and the line `stated` print the genesis
in full. The note shortens it to fit the page.

### The JSON

The shape of `list --json` and `show --json` does not change. A referring
row has the keys of every row. Its `value` is a number, `"absent"`, or
`null` with `unlinked`. Its `spec` is the print of its function, which holds
each reference and its genesis. JSON carries none of the lines `stated`,
`waits on` and `waited on by`, and no mark.

This is the shape of the viewer. For each store, the viewer reads one
answer of this shape, and it takes each row's `value` and `unlinked` from
the core's reading of the union of the loaded stores
([`design-viewer-stores.md`](design-viewer-stores.md), section 4). The
command line computes the same prices with `entries_with`: one store's
rows, priced through the other stores. Law 41 makes the two agree: a
member reads in a set as it reads alone. So `list --json --store P --with
C` gives, for each row of `P`, the `value` and the `unlinked` that the
viewer gives when it loads `P` and `C`. The viewer's key `<label>/<id>`
belongs to the page and is not in the answer.

## 5. `revise`

**Repricing a referring todo.** `revise p --as x` writes one `SpecRevised`
whose spec is `Ref(x)`. From the event's `at` on, `p` reads `x`. Before
it, `p` reads its earlier spec. `revise p --priority 40` writes a constant
again, and from its `at` on, `p` reads 0.4. The reference stays in `p`'s
function, in the earlier piece. Two things follow from that piece:

- A reading of `p` at an earlier instant still reads `x`, and still needs
  `--with` if `x` is in another store.
- Under today's linking, `p` still links only while `x` links. If `x`
  later reaches a loop or an unknown todo, `p` does not link either, at
  every instant. Stage 0 decides how such a loop is repaired.

Two writers that reprice `p` on two replicas, one with `--as x` and one with
`--priority 40`, make a conflict in `p`'s spec. `p` reads
`Least([Ref(x), Flat(0.4)])` until a write that has seen both settles it
(law 24, law 37). The command line has no words for that term, and only a
conflict makes it.

**The other direction.** A `revise`, `done`, `cancel` or `reopen` of `x`
writes to `x` only. Each todo that refers to `x` moves at the event's
instant, and nobody writes to it. Nothing is stored at `x` about the todos
that refer to it. The reference is in the referring todo's spec, in the
referring todo's store. The writer of `x` can complete, cancel or reprice
`x`. The one write of `x` that the command line refuses because of a todo
that refers to it is a `revise x --as …` that makes a loop (section 3).

The writer of `x` cannot learn of a todo that refers to `x` from a store
that the writer does not hold. This is intended: the sharing guide tells a
person to let references point from a private store to a shared one, so
that the shared store holds no trace of the private one (the sharing guide,
section 3). A reader can compute who refers to `x` among the stores that it
reads, and `show x` prints it as `waited on by` (section 4).

## 6. What this design does not do

- **It sends no objects between two owners' stores.** `--with` reads a
  directory that the person already has. How a copy of another owner's
  store reaches that directory is outside this design.
- **It gives no policy for a store with two owners.** A reading takes one
  reader's `--untrusted` for every store.

Both are open questions in the sharing guide
([`guide-a-store-you-can-share-later.md`](guide-a-store-you-can-share-later.md),
section 7, "What does not exist yet"). This note proposes no design for
them.

- **It does not change the core.** A loop must be repairable before this
  design is built, and that is stage 0, with its own design note
  (section 8).
- **It stores no path and no file of local names.** A file beside the
  store that maps names to directories, as `.heads` is local, would save a
  person from typing `--with`. Nothing in this design needs it, and this
  note does not propose it.

## 7. Laws and tests

**A new law in SPEC §9.**

93. **A todo priced as another reads it at every instant.** In any store,
    at every instant `t` at which a todo `p`'s function links:
    (a) where the piece in force of `p`'s function at `t` is `Ref(x)`,
    `p`'s value at `t` is `x`'s value at `t`: the same number, or `absent`
    where `x` reads `absent`; and (b) where that piece is `Least` of
    references, `p`'s value is the least of the members' values that are
    numbers, and `absent` where every member reads `absent`. (c) `p`'s
    function as of `t` does not link exactly when its link, through every
    piece of it and of every function that the link reaches (a knot after
    `t` inside a spec's own schedule included), meets a loop, or meets a
    `Ref` to a todo that the prodrome holding that `Ref` does not hold.
    Stage 0 changes part (c), and its design note states the new part.
    The generator draws histories of `x` and
    `p` with revisions, completions, cancellations, reopenings, conflicts,
    and earlier pieces that loop or name an unknown todo. Tests:
    `fold_laws.rs::a_todo_priced_as_another_reads_its_row`,
    `fold_laws.rs::an_earlier_piece_that_does_not_link_breaks_the_link`.

Parts (a) and (b) follow from laws 14, 18 and 26: when `p`'s function links,
the link of `x`'s function is a part of it, so `x`'s function links too.
Part (c) states, as a law, the cost of section 1 under today's linking.
Law 93 is stated separately because the
existing tests check `link` against given specs, and not the rows of a
store's history.

**A new clause in law 41,** in the stage that adds `entries_with`: for
prodromes of distinct geneses, `entries_with(nodes, t, policy, others)`
gives each row of `nodes` the value and the refusal that `entries` gives
it over the union of `nodes` and the objects of `others`. Test:
`sets.rs::entries_with_reads_each_row_as_the_union_does`.

**Tests of the command line,** in `cli/src/price.rs` and `cli/tests/verbs.rs`:

- **The round trip of the words.** For every value of the price group that
  `term_of` accepts, including `--priority`, `--deadline` and `--as`,
  `words(term_of(p))` is some words `w`, and `term_of(w)` is the same term,
  with the same print. `words` is the function behind the line `stated`. A
  property test draws the group's values
  (`price.rs::the_words_write_the_term_that_they_state`). End to end:
  after `add p --as …`, `show p` prints a line `stated`, and `revise p`
  with those words writes a `SpecRevised` whose spec prints as the first
  one (`verbs.rs::show_states_words_that_write_the_same_spec`).
- **The order.** `--as a --as b` and `--as b --as a` write the same object
  (`verbs.rs::the_order_of_as_changes_no_byte`).
- **The refusals.** An unknown todo, a duplicate, this store named as a
  directory or a genesis, a legacy chain, a store whose two prodromes hold
  the todo, and a short hex text that names no directory are each refused
  with the status 2, and nothing is written
  (`verbs.rs::as_refuses_what_it_can_prove_wrong_and_writes_nothing`).
- **The loop check, as a courtesy.** A loop that the check can see is
  refused, and nothing is written: `revise p --as x` where `x` refers to
  `p`, `revise p --as p` on an open todo, and a reference through a `--as
  <dir>/c` whose todo refers back
  (`verbs.rs::as_refuses_a_loop_that_it_can_see`). The check reads no
  clock: the same command with the same `--at` gives the same answer at any
  time. The five sequences of "The result" are tests of stage 0, and not of
  the check: after each, a write of stage 0 repairs the loop.
- **The reading across two stores.** Law 41: for stores `P` and `C`,
  `list --store P --with C` gives each row of `P` the value that
  `view::entries` gives it over the union of `P` and `C`; a row of `P` with
  no `RefIn` reads as without `--with`; a todo id that both stores hold
  gives one row, of `P`; and without `--with C`, each reference to `C`
  reads `absent` and the row has the mark
  (`verbs.rs::a_reading_with_another_store_is_the_reading_of_the_union`,
  `verbs.rs::a_store_not_given_reads_absent_and_the_row_says_so`).
- **The refusals of `--with`.** A directory with no `objects/`, a legacy
  chain, and a copy of the genesis of `--store` are refused with the status
  2 (`verbs.rs::with_refuses_a_store_that_would_change_the_rows_of_store`).
- **A store that arrives later.** A reference written with the genesis form
  before `C` is given reads `absent`. After `C` is given with `--with`, it
  reads `C`'s todo, and no object of `P` changed
  (`verbs.rs::a_reference_to_a_store_given_later_reads_it_then`).
- **The lines and the mark.** A transitive wait on a store not read gives
  the mark and the reason `waits on a store not read`; a completed todo, and
  a reference revised away, give no `waits on` line, no mark, and no
  `waited on by` entry; a conflict of two specs lists the references of
  both; a todo of a `--with` store is named with its genesis in `waited on
  by` (`verbs.rs::the_waits_are_the_references_in_force`).
- **The other direction.** `revise x` moves `p`'s value at its instant, and
  writes no object of `p`
  (`verbs.rs::a_revision_of_the_source_moves_the_todo_that_refers_to_it`).

## 8. Stages

**Stage 0, in the core, with its own design note: a loop must be
repairable.** Stage 0 is not a change of the command line. Its design note
chooses between two candidates, states a SPEC law, and says what each
reading of a store with a loop gives. This note names the candidates and
does not choose:

- **A new stored event that retires an earlier piece of a todo's
  function.** For example, an event that starts the todo's function again
  from its instant, so that `flatten` keeps no piece before it. It is a new
  constructor, so no stored byte changes (SPEC §1), and a store that does
  not hold it reads as before. The frozen vector `conformance/absent/view.py`,
  case `seed=13`, holds no such event, so this candidate keeps every row of
  it, `alpha` at `2029-12-14` reading `value=None` included. The repair is
  a write: a person writes the event for one todo on the loop. A reading at
  an instant before that event still meets the loop.
- **Linking that reads a loop as `unlinked` only at the instants where the
  pieces in force form it.** No write is needed: a `revise` that removes
  the reference from the piece in force repairs the loop from its instant
  on. This changes the reading of rows that do not link today. In
  `conformance/absent/view.py`, case `seed=13`, the todo `alpha` at
  `2029-12-14` is completed, its piece in force is `Flat(value=1.0)`, and
  an earlier piece is `Ref(todo='alpha')`. The vector pins `value=None`.
  Under this candidate the row reads `1.0`. So the frozen vector does not
  allow this candidate as a change of the §6.7 row, and AGENTS.md forbids a
  change of the vector. The candidate is possible only as a reading beside
  the row that the vector pins, which the stage 0 note would have to
  justify against style rule 7 (one combinator, no copies).

**Stages 1 to 4 wait for stage 0.** After stage 0, the check at write time
is a courtesy that refuses the loops that it can see, and a loop that it
misses is repairable. Each stage is one pull request, and each changes
`CHANGELOG.md` and the help text of each verb that it changes.

1. **One reference in one store.** `--as <todo>`, one only, writes
   `Ref(todo)`, with the checks of section 3 for this form. `show` gains
   `stated`, `waits on` and `waited on by` for this store. Law 93 goes into
   SPEC §9 with its tests, with part (c) as stage 0 states it. The round
   trip covers `--priority`, `--deadline` and `--as`.
2. **The most urgent of several.** A repeated `--as` writes `Least`, with
   its members sorted and a duplicate refused.
3. **The library reads one store's rows through other stores.**
   `view::entries_with` in `prodrome-reading` and `Rows::with_stores` in
   `prodrome-wire`, with the clause of law 41 and its test. No change to
   the command line.
4. **Another store, and the reading flag.** `--as <store>/<todo>` with the
   directory form and the genesis form writes `RefIn`. `list` and `show`
   gain `--with <dir>` and its refusals, the mark, and the lines across the
   stores of the reading. The sharing guide, section 3, replaces its
   sentence "The command-line tool cannot write a `Ref` or a `RefIn` yet"
   with the commands.

Stage 4 completes the roadmap item `gh-114`.
