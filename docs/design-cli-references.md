# Design: the command line prices a todo by another todo

This note was written before any of its code. It answers issue
[#114](https://github.com/fulfilium/prodrome/issues/114). For what was
implemented, see `SPEC.md` and `CHANGELOG.md`.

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
  lowercase hex characters, names the prodrome for good.
- A **store** is a directory with `objects/` in it. A store usually holds
  one prodrome. A store can hold several, for example after a person copies
  the objects of two stores into one directory.
- A todo's **function** is its price as a function of time, built from its
  whole history (SPEC §6, item 4, `flatten`). The function has a piece at
  each instant at which a write changed its spec or its state. While the
  todo is completed or cancelled, the piece is `Flat(1.0)`.
- **Linking** replaces each reference in a term with the function of the
  todo that it names (SPEC §7.2, `link` and `link_in`). A term with no
  reference is **closed**, and only a closed term has a value.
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
at `t` is `x`'s value at `t`. Both values are read from the same objects,
under the same policy, with `x`'s function as of `t`. In symbols:
`⟦p⟧(t) = ⟦f_x⟧(t)`, where `f_x` is `x`'s whole function, and not one spec
of `x`. Law 14 states this: `link(Ref(x), specs)` reads as
`link(specs[x], specs)` at every instant. Law 18 (c) states that `specs[x]`
is `x`'s function from `flatten`.

So `p` follows `x` through `x`'s whole history, and nobody writes to `p`.
The table gives each case. The column "`p` reads" holds only while `p`
itself is open and its spec in force is `Ref(x)`. When `p` is completed or
cancelled, `p` reads `1.0`, as every resolved todo does.

| The case at `t` | `p` reads | The rule |
|---|---|---|
| `x` is open, priced 0.3 | 0.3 | law 14 |
| `x` was revised to 0.6 at `s ≤ t` | 0.6 from `s` on, with no write to `p` | §6 item 4, law 14 |
| `x` was completed at `s ≤ t` | 1.0 from `s` on | §6 item 4: a flat 1.0 while resolved |
| `x` was cancelled at `s ≤ t` | 1.0 from `s` on | the same rule |
| `x` was reopened after a completion | `x`'s spec in force again | §6 item 4 |
| `x`'s spec or state is in conflict | the least of `x`'s worlds | law 24, law 34 |
| `x` is known and has no price | `∅` | law 18 (c) |
| every write to `x` is dated after `t` | `∅`: at `t`, `x` has no function | §6 item 4 |
| the prodrome holds no event of `x` | does not link: `Ref("x") names no known todo` | §7.2, `LinkError::Unknown` |
| the references loop, `x → … → p` | does not link: `the references loop: p → x → p` | §7.2, `LinkError::Cycle` |

A completion and a cancellation of `x` give `p` the same value, 1.0. The
price of `p` cannot tell the two apart. `show x` tells them apart. The
compiler's `moot` note (§7.1) is for `After`, and not for a `Ref`.

A todo that is completed stays in its prodrome for good: no object is ever
removed (law 87). So in a store that holds all of its objects, a `Ref` to a
known todo always links. A replica that holds only part of a store can hold
`p`'s spec and not `x`'s `Created`, because a change's deps never leave
its own todo (law 21). That replica prints "does not link" for `p` until a
sync brings `x`.

**A reference to another prodrome.** Let `p` have the spec
`RefIn(G, x)`. If the reading holds the prodrome `G`, and `G` holds `x`,
`p` reads `x`'s value in `G`, at every instant, under the environment of
`G` (law 41: "a qualified reference reads, through the set, what it reads
through its member alone"). Each case of the table above holds, read in
`G`. Two cases differ from `Ref`:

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
  and finds no loop.

**The most urgent of several.** Let `p` have the spec
`Least([r₁, …, rₙ])`, where each `rᵢ` is a `Ref` or a `RefIn`. Then:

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

## 3. Naming a store

A `RefIn` stores a genesis, 64 lowercase hex characters. The stored term
must hold the whole genesis. A reader in this repository declares no other
name for a store: `fold::stores`, `view::entries` and the viewer key the set
of stores by genesis only. So a stored label, or a stored prefix, reads `∅`
in every such reader, for good. The command line writes the whole genesis,
always.

**What a person types for `<store>`.** There are two forms:

1. **A genesis, all 64 lowercase hex characters.** The command line always
   reads such a text as a genesis. To name a directory with such a name,
   type `./` before it.
2. **Any other text is the path of a store directory.** The command line
   opens the store and reads its geneses.

Two other forms were weighed and are refused:

- **A prefix of a genesis.** The command line could resolve a prefix only
  against the stores that it reads. A prefix of 8 characters can also be
  found by a hostile writer with little work (see
  [`design-viewer-stores.md`](design-viewer-stores.md), section 1, "A pin").
  The command line refuses a prefix and says that it needs all 64
  characters or a directory.
- **A label.** A genesis holds a label, but two stores can have one label,
  because the genesis also holds a random nonce (the sharing guide, section
  2). A label is not a name.

**The checks at write time.** The command line checks what it can read. It
refuses what it can prove wrong. It writes, and says so on the standard
error, what it cannot check.

| The form | What the command line does |
|---|---|
| `--as x` | It refuses `x` if the prodrome that the write goes to holds no event of `x`. A reader would print "does not link" (section 1). |
| `--as <dir>/x` | It opens `<dir>`. It refuses a directory that has no `objects/`, and a store that leaves objects out (as a write refuses today). It refuses a legacy chain, because a chain with no genesis cannot be named (the sharing guide, section 2). Of the store's prodromes, exactly one must hold an event of `x`. With none, it refuses `x`. With two, it refuses, names both geneses, and asks for the genesis form. |
| `--as G/x` | It writes `RefIn(G, x)` without a check. It writes one line on the standard error: `not checked: no store with the genesis 5e0c9b1d… was read; a reader that does not hold it reads absent`. The exit status is 0. |
| any form whose store is this store | It refuses, and says `this is the store you write to; write --as x`. Within one store, a `Ref` is the one way to say it. |
| any form | It links the new spec against this store and every store that the words opened. It refuses a loop, and names the path. |

Each refusal has the exit status 2, "a bad argument". The status 3 keeps
its meaning: the store holds no todo with the id that the verb itself
names.

**The writer who does not hold the store yet.** A person can learn a
genesis from another person, or from a viewer link with a pin. That person
can write the reference with the genesis form before a copy of the store
arrives. Until a reader holds `G`, `p` reads `∅`. When a sync brings `G`,
`p` reads `x` (law 41). No object changes. A typo in a genesis cannot be
found at write time, and a reader that holds the right store still reads
`∅`. `show` names the genesis that it did not find (section 4), and that is
how a person finds the typo. A `revise` corrects it.

**The checks are a help, and not a guarantee.** Two writers on two
replicas can each write a reference that is valid alone and that loops with
the other's. A sync then gives a store with a loop, and each todo on the
loop does not link. The fix is a `revise` of one of the todos. A reference
never stops finding its todo, because no object is ever removed. Only a
store can be missing from a reading.

**A path is never stored.** The directory is a local fact about one
machine. The command line reads it once, at the edge, and writes the
genesis. A reader on another machine gives its own directory (section 4).

## 4. Reading

**The flag.** `list` and `show` gain a repeatable option `--with <dir>`.
Each directory is a store that the reading holds beside the store of
`--store`. The command line reads the union of the objects of `--store` and
of every `--with` store, and folds it once. The core prices each `RefIn`
through the set of prodromes of the union (`view::entries`, law 41). The
command line selects the rows whose genesis the store of `--store` holds.
So `list` lists the store of `--store`, and the other stores only give
prices.

- A `--with` directory that has no `objects/` is refused with the exit
  status 2. Without the check, a typo in the path reads as a store not
  given, and every reference to it reads `∅` with no warning.
- A `--with` store that holds the same genesis as another store of the
  reading joins it. The reading holds the union, as the viewer does with
  "one store at two addresses".
- `--untrusted` applies to every store of the reading. A policy belongs to
  the reader, and one reading is taken under one policy.
- A `--with` store that leaves objects out is named on the standard error,
  as `--store` is today, with its directory. With `--json`, each store of
  the reading must verify, or the exit status is 4 and the findings name
  the directory.
- By law 41, a todo whose term holds no `RefIn` reads the same with and
  without `--with`. A `--with` store changes only the rows that refer to it.

**The alternative.** `list --with` could list the rows of every store, as
the viewer's list of several stores does. That changes what `list` means
with the options that are given: one option would list another store's
todos. It also needs a key for a row that holds the genesis, because two
stores can hold one todo id. A person who wants the other store's list
types `list --store ../claims`. This alternative loses.

**The text.** `show` gains two lines:

- `stated`: the words that state the spec in force, as `add` and `revise`
  take them. The line is omitted when the spec register holds two
  candidates (the `conflict:spec` line names them), and when the spec is a
  term that the words cannot state.
- `waits on`: one line for each reference in the spec in force, with what
  it reads at the instant: a number, `absent`, or `does not link`. For an
  absent reference, the line says why: `x has no price`, `no store with
  the genesis 5e0c9b1d… was read (--with)`, or `the store 5e0c9b1d… holds
  no todo x`.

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
in full. The note shortens it to fit the page. The line `waits on` prints
the first 8 characters of a genesis, followed by `…`.

`list` gains a mark after the body, in the form of the mark for a claim: a
row that has a reference to a store that the reading does not hold ends
with `[waits on a store not read]`. The mark matters most for a row that
reads `∅`. Such a row sorts after every number, and without the mark a
person cannot tell it from a todo that has no price.

**The JSON.** The shape of `list --json` and `show --json` does not change.
A referring row has the keys of every row. Its `value` is a number,
`"absent"`, or `null` with `unlinked`. Its `spec` is the print of its
function, which holds each reference and its genesis. A program that passed
the `--with` directories knows which stores it gave.

This is the shape of the viewer. For each store, the viewer reads one
answer of this shape, and it takes each row's `value` and `unlinked` from
the core's reading of the union of the loaded stores
([`design-viewer-stores.md`](design-viewer-stores.md), section 4). The
command line computes the same thing: one store's rows, priced through the
union. So `list --json --store P --with C` gives, for each row of `P`, the
`value` and the `unlinked` that the viewer gives when it loads `P` and `C`.
The viewer's key `<label>/<id>` belongs to the page and is not in the
answer. A later change can add the key `genesis` to each row, as the
generic export `entries` of `prodrome-wasm-exports` has it. That change
would be for the viewer and the command line together, and this design
does not need it.

## 5. `revise`

**Repricing a referring todo.** `revise p --as x` writes one `SpecRevised`
whose spec is `Ref(x)`. From the event's `at` on, `p` reads `x`. Before
it, `p` reads its earlier spec. `revise p --priority 40` writes a constant
again, and from its `at` on, `p` no longer follows `x`. The reference stays
in `p`'s function, in the earlier piece. So a reading of `p` at an earlier
instant still reads `x`, and still needs `--with` if `x` is in another
store.

Two writers that reprice `p` on two replicas, one with `--as x` and one with
`--priority 40`, make a conflict in `p`'s spec. `p` reads
`Least([Ref(x), Flat(0.4)])` until a write that has seen both settles it
(law 24, law 37). The command line has no words for that term, and only
a conflict makes it.

**The other direction.** A `revise`, `done`, `cancel` or `reopen` of `x`
writes to `x` only. Each todo that refers to `x` moves at the event's
instant, and nobody writes to it. Nothing is stored at `x` about the todos
that refer to it. The reference is in the referring todo's spec, in the
referring todo's store. The writer of `x` can complete, cancel or reprice
`x`, and no command refuses or warns because of a todo that refers to it.

The writer of `x` cannot learn of a todo that refers to `x` from a store
that the writer does not hold. This is intended: the sharing guide tells a
person to let references point from a private store to a shared one, so
that the shared store holds no trace of the private one (the sharing guide,
section 3). A reader can compute who refers to `x` among the stores that
it reads. `show x` gains the line `waited on by`, which names each todo of
the reading whose spec in force refers to `x`. The line says that it counts
only the stores that the reading holds. JSON does not carry it, because the
viewer computes the same list itself from each row's function.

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

- **It stores no path and no file of local names.** A file beside the
  store that maps names to directories, as `.heads` is local, would save a
  person from typing `--with`. Nothing in this design needs it, and this
  note does not propose it.

## 7. Laws and tests

**A new law in SPEC §9.**

93. **A todo priced as another reads it at every instant.** In any store,
    at every instant at which a todo `p` is open and has no checklist
    items, and the one candidate of its spec register is `Ref(x)`, `p`'s
    row has the value of `x`'s row: the same number, `absent` where `x`'s
    row is absent, and "does not link" where `x`'s row does not link or
    where the prodrome holds no event of `x`. Where the spec is
    `Least` of references, the value is the least of the members' values
    that are numbers, `absent` where every member is absent, and "does not
    link" where any member does not link. The generator draws histories of
    `x` with revisions, completions, cancellations, reopenings and
    conflicts. Test: `fold_laws.rs::a_todo_priced_as_another_reads_its_row`.

Law 93 follows from laws 14, 18 and 26. It is stated separately because it
is the law that a user of `--as` relies on, and because the existing tests
check `link` against specs and not the rows of a store's history.

Across stores, law 41 already states what the command line reads. The
command line adds no new semantics, so it adds no SPEC law for `RefIn`. Its
tests cite law 41.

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
- **The refusals.** An unknown todo, a loop, a duplicate, this store named
  as a directory or a genesis, a legacy chain, a store whose two prodromes
  hold the todo, and a prefix of a genesis are each refused with the status
  2, and nothing is written
  (`verbs.rs::as_refuses_what_it_can_prove_wrong_and_writes_nothing`).
- **The reading across two stores.** Law 41: for stores `P` and `C`,
  `list --store P --with C` gives each row of `P` the value that
  `view::entries` gives it over the union of `P` and `C`; a row of `P` with
  no `RefIn` reads as without `--with`; and without `--with C`, each
  reference to `C` reads `absent` and the row has the mark
  (`verbs.rs::a_reading_with_another_store_is_the_reading_of_the_union`,
  `verbs.rs::a_store_not_given_reads_absent_and_the_row_says_so`).
- **A store that arrives later.** A reference written with the genesis form
  before `C` is given reads `absent`. After `C` is given with `--with`, it
  reads `C`'s todo, and no object of `P` changed
  (`verbs.rs::a_reference_to_a_store_given_later_reads_it_then`).
- **The other direction.** `revise x` moves `p`'s value at its instant, and
  writes no object of `p`. `show x` names `p` in `waited on by`
  (`verbs.rs::a_revision_of_the_source_moves_the_todo_that_refers_to_it`).

## 8. Stages

Each stage is one pull request. Each changes `CHANGELOG.md`, and the help
text of each verb that it changes.

1. **One reference in one store.** `--as <todo>`, one only, writes
   `Ref(todo)`. The checks of section 3 for this form: an unknown todo and
   a loop. `show` gains `stated`, `waits on` and `waited on by` for this
   store. Law 93 goes into SPEC §9 with its test. The round trip covers
   `--priority`, `--deadline` and `--as`.
2. **The most urgent of several.** A repeated `--as` writes `Least`, with
   its members sorted and a duplicate refused. Law 93's test draws `Least`
   of references.
3. **Another store, and the reading flag.** `--as <store>/<todo>` with the
   directory form and the genesis form writes `RefIn`. `list` and `show`
   gain `--with <dir>`. `list` gains the mark, and `show`'s lines `waits on`
   and `waited on by` cover the stores of the reading. The sharing guide,
   section 3, replaces its Rust example's sentence "The command-line tool
   cannot write a `Ref` or a `RefIn` yet" with the commands.

Stage 3 completes the roadmap item `gh-114`.
