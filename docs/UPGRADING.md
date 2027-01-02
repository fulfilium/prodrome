# Upgrading

This page tells you how to move a store, and a program, to release 0.14.0
(2026-12-22). It is for a reader who comes from v0.12.0 (2026-11-30), the
last release before 0.13.0, for a reader who comes from v0.13.0
(2026-12-15), and for a reader who comes from a commit of `main` after
v0.12.0. It lists each breaking change, what a store written before the
change reads as, and the steps to move it. Release 0.13.0 holds the pull
requests #170 to #220, and release 0.14.0 adds #223 to #254. Entries 9 to 11
are changes after 0.13.0. Entries 12 to 31 are changes after 0.14.0. Where an
entry says `main`, read 0.14.0 or a later commit.

A *store* is the directory of objects that Prodrome writes. A *reading* is
what a program computes from a store at an instant, such as the price of a
todo.

## In six lines

1. Copy the store directory. A copy is a backup, because a store only grows.
2. Run `prodrome verify` on the store with the new binary. If it reports an
   object that `index.json` does not list, run `prodrome manifest` (entry 2).
3. If the store holds a group that `prodrome add --all-of` wrote, and a
   commit of `main` from #200 (2026-12-10) to #212 (2026-12-12) wrote it,
   each todo now prices by its own course. Follow entry 1.
4. Run `prodrome list` and compare it with the list that you had. In a store
   of 0.13.0 with a group, a todo that printed 1.000 can print its own price,
   and a goal can count finished work (entry 11).
5. If `prodrome list` says that it left out an object with the constructor
   `Closes`, `AtLeast` or `AtMost`, the store holds effects. Follow entry 31.
6. After you write to the store with the new binary, do not read it with
   v0.12.0 any more (entry 3). After the new binary links a todo to a goal, do
   not read the store with a release up to 0.14.0 (entry 31).

## Which entries apply to you

| Your store was written by | Entries that apply |
|---|---|
| v0.12.0 | 2, 3 and 4. Its `list` and `show` print the same text, and `show --json` adds keys. |
| v0.13.0 | 11, and 31 if a todo has effects. |
| A commit of `main` from #200 to #212, with a group | 1 to 4, and 11 |
| A commit of `main` from #213 to 0.13.0 | 2, 3, 4 and 11 |
| A commit of `main` after 0.13.0 | 11. Entry 10 too, if `prodrome migrate-links` or `prodrome effects` wrote a link in the function of a goal. |
| Any of these, with an entry that two copies revised apart | 14 |
| Any version before entry 16, with a group or effects, where a loop of references or an unknown node exists at some instant | 16, beside the entries of its version |
| Any of these, with a todo without a spec whose later record dropped every item | 17 |
| Any version before entry 21, with a todo whose spec was revised and that has a deadline, or with effects that have a deadline | 21 |
| Any version before entry 24, where two copies each added one id with different texts and no `--detail` | 24 |
| Any version before entry 31, where a todo has effects or a link to a goal | 31, after the entries that come before it |

A store that several of these versions wrote takes the entries of each.

A program that links the library also reads these entries:

| Your program links | Entries that apply |
|---|---|
| v0.12.0 | 6, 8, 9 and 11 |
| v0.13.0 | 9 and 11 |
| A commit of `main` before 0.13.0 | 5 to 9, and 11 |
| A commit of `main` after 0.13.0 | 9 and 11, and 10 if it calls `prodrome::link` |
| A commit of `main` that holds `Plan::level_series_with`, before entry 12 | 12 |
| Any version that reads the entries of a todo | 14 |
| Any version before entry 16, and the program prints the prices of a plan | 16, for the stores that entry 16 names |
| Any version that calls `History::moment` | 17 |
| Any version before entry 24, and the program reads content conflicts | 24 |
| Any version before entry 25, and the program implements `Body` | 25 |
| Any version before entry 26, and the program matches on `TodoEvent` or reads its `todo()`, `at()` or `actor()` | 26 |
| Any version before entry 28, and the program receives several histories into one store, or matches on `Why` | 28 |
| Any version before entry 29, and the program implements `fold::sole::Hold` | 29 |
| Any version before entry 19, and the program writes `Sum` or `Record` for a record that derives `Literal` with a field marked `sum` | 19 |
| A commit of `main` with `exchange::Peer`, before entry 20 | 20 |
| A commit of `main` with `exchange::Peer`, before entry 23 | 23 |
| A commit of `main` with `exchange::Peer`, before entry 30 | 30 |
| Any version before entry 31, and the program reads or writes effects | 31 |
| Any version before entry 21, and the program prints the prices or the levels of a plan | 21, for the stores that entry 21 names |

A program that calls the WebAssembly module of 0.14.0 or earlier, or
`prodrome_wasm_exports`, also reads entries 13 and 18.

The claim "the same text" for v0.12.0 comes from a run of both binaries on one
generated store of three open todos and a done todo, where one open todo has a
deadline. `list`, `show` and `list --json` print the same bytes, and
`show --json` differs only by the key `effects`.

## 1. The todo tree is deleted (#213)

**What changed.** From #200 to #212, the command line priced each todo
against the *root*, the one group that no group names. In that form, each
todo that is not a group was a situation and also an action that moves
itself: doing the todo raised its own level to 1, with likelihood 1. A
todo's place in the tree of groups said what it moves.

#213 deletes this form. A plan now has two kinds of todo:

- A *situation* is a todo that the work of another open todo raises. It has a
  level, which its own price gives. This guide also calls it a goal.
- An *action* is a todo that raises situations once it is done. The verb
  `prodrome link` says so. An open todo that no other todo raises is an action
  that raises itself.

The tree form had no links, so a store in that form holds none.

**What the store reads as under `main`.**

- `prodrome verify` prints `ok`. No object is refused, and no message
  appears.
- A todo that no link names moves only itself, so its price comes from
  its own course (entry 11). The earlier `main` printed 1.000 for each todo
  that is not a group.
- A group keeps its reading, and `list` prints it after the todos that are
  not groups. The `waits on` lines of `show` and `list --groups` do not
  change.
- The old prices are not reproduced by any links. The old price divided
  the value with every other todo done by the value with every todo done.
  The new price divides the value of the plan as it is by the expected value
  of the plan with the action done now (law 173).

**Why no verb moves the tree.** A verb that moves the tree without a
decision of the owner of the store does not exist, for three reasons.

- The old form joined two things in one todo, the situation and the action.
  The new form needs two todos, so the move must write new todos, and the
  owner of the store chooses their ids and words.
- The move needs a choice for each todo: is it a situation (a goal such as
  "the tests pass"), or an action (a task such as "make the tests pass")? A
  store does not record this.
- A rule that gives every todo a twin that moves it would write links, and
  the prices would no longer be all 1, but they would not be the prices of
  the old form, and the twin would duplicate each todo.

**The steps.** For each todo that the tree held, decide which kind it is.

1. A todo that states a goal stays as it is. It becomes a situation when an
   action names it. Its price, which the old store gave it, is its level.
2. For a task, add an action with `prodrome add`, and say with `prodrome link
   ACTION SITUATION --done LEVEL` which level the situation has once the action
   is done. Give `--missed LEVEL` too for an action with a deadline.
3. Close the action when you do the task. Close the situation when its goal
   holds.

**A worked example.** The store below has three todos. The todo `release` is
a group of `docs` and `tests`, and a commit of 2026-12-11 wrote it.
`cli/tests/fixtures/tree-form/` holds these objects, and the test
`cli/tests/upgrading.rs` runs the commands of this page on them, so each
printed line is the output of the build that holds this page.

Under `main`, each todo prices by its own course:

```console
$ prodrome verify
ok: 7 objects, 3 heads
$ prodrome list --at 2026-12-12T12:00:00
3 open at 2026-12-12T12:00:00 — standing behind every writer — priced against the root release
0.657  docs     the docs are written
0.962  tests    the tests pass
0.455  release  release 1.0
```

Here the owner decides that `docs` and `tests` are goals, and adds one task
for each. Each task raises its goal to 1:

```console
$ prodrome add write-docs --body "write the docs" --priority 50 --actor ada --at 2026-12-12T09:00:00
$ prodrome add fix-tests --body "make the tests pass" --priority 50 --actor ada --at 2026-12-12T09:00:00
$ prodrome link write-docs docs --done 1 --actor ada --at 2026-12-12T09:00:00
$ prodrome link fix-tests tests --done 1 --actor ada --at 2026-12-12T09:00:00
$ prodrome verify
ok: 15 objects, 5 heads
$ prodrome list --at 2026-12-12T12:00:00
5 open at 2026-12-12T12:00:00 — standing behind every writer — priced against the root release
0.657  write-docs  write the docs
0.962  fix-tests   make the tests pass
0.400  docs        the docs are written
0.455  release     release 1.0
0.600  tests       the tests pass
```

The goals `docs` and `tests` keep their own readings, and each task has the
price of the work that it does for its goal (entry 11).
The old store printed 0.473 for `docs` and 0.692 for `tests`. The new
numbers are not the old numbers, because the price has a new definition
(law 173).

## 2. `verify` checks `index.json` (#189)

**What changed.** `prodrome manifest` is a new verb. It writes `index.json`
in the store directory: the sorted names of the objects. When a store holds
an `index.json`, `verify` reports an object that the file does not list
(`unlisted`), a name that the file lists and `objects/` does not hold
(`unheld`), and a file that is no list of names (`manifest`).

**What the store reads as under `main`.** A store with no `index.json` reads
as before. A store with an `index.json` that is older than its objects
fails: `prodrome verify` exits 1, and it prints one line for each missing
object:

```text
object 12d9bdc5… is not listed in index.json (SPEC §3): write the manifest again with `prodrome manifest`
```

(Each line prints the 64 digits of the name.) A reading with `--json`
refuses the store: `prodrome: the store does not verify, so --json prints no
answer: …`. Readings without `--json` still answer.

**The steps.** Run `prodrome manifest` in the store directory, and commit
the new `index.json` beside `objects/`. Run it again after each write.

## 3. A store that `main` writes is not readable by v0.12.0

**What changed.** `main` adds constructors to the stored format. Objects
that use them are new objects, and no constructor that v0.12.0 holds
changes. The new constructors are:

- `Mean` and `Member`, a term, which `prodrome add --all-of` writes for a
  group (#198, #200).
- `EffectsRevised`, `Open`, `Due`, `Move`, `AtLeast`, `AtMost` and `Outcome`,
  which `prodrome effects` writes (#210, #213).
- `EntryRevised`, the entries of a todo (#212).
- `SealedSlot` and `DroppedSlot`, for a schema that seals content (#190).
- `Term()`, a field type of a declared schema (#171).
- The directory `groups/`, which holds the records of groups of objects that
  a program admits together with `EventStore::admit` (#184). The command line
  writes no such record.

**What a store reads as.** A store that holds none of these objects reads
under `main` as it does under v0.12.0. A store that holds one reads under
v0.12.0 with the object left out. For example, v0.12.0 prints this for a
group:

```text
object d17265c8… failed to parse: parse_literal: unknown constructor "Member"
```

and `list` names the same object as left out, so the group is missing from
the reading.

**The steps.** None for a store that v0.12.0 wrote. After the first write of
one of these objects, read the store only with `main` or a later build.

## 4. An append refuses an object that nests too deep (#171)

**What changed.** An append refuses an event whose object would print with
more than 128 levels of nesting, and it writes nothing (law 126). Release
v0.12.0 wrote such an object, and every reader left it out.

**What a store reads as.** A store that holds such an object keeps it, and
every reading still leaves it out, as before. `verify` still reports it as
an object that does not parse.

**The steps.** None. A store never deletes an object, so nothing removes the
report.

## 5. A done todo in the value of a tree reads 1 (#198)

**What changed.** In `plan::Objective::value`, a reference to a done todo
reads 1 where it read no value before, and a reference to a todo whose
course is missed reads the missed reading of its course.

**What a store reads as.** v0.12.0 has no module `plan`, so no store of
v0.12.0 is affected. A program that called `value` on a commit of #195 to
#197 reads a different number for a tree that holds a done todo.

**The steps.** None. Compare the value before and after.

## 6. Library calls that no longer compile, from v0.12.0

A program that links the crates of v0.12.0 changes these calls. No stored
byte changes with any of them.

To link the crates of 0.14.0, point the `Cargo.toml` of the program at the
git tag `v0.14.0`. Give each Prodrome crate the same tag, and take none from
crates.io, because a release can be on crates.io later than its tag, or not
at all:

```toml
[dependencies]
prodrome-data = { git = "https://github.com/fulfilium/prodrome", tag = "v0.14.0" }
prodrome-store = { git = "https://github.com/fulfilium/prodrome", tag = "v0.14.0" }
```

To link a commit of `main`, write `rev = "<commit>"` in place of
`tag = "v0.14.0"`, in each crate.

| Item | Before | Now |
|---|---|---|
| `Hash` (#194) | `as_str()`, `as_ref()`, `into_string()`, `digest()`; `Token::as_str()` | `to_hex()` gives a `String`, and `to_digest()` gives the 32 bytes; `Token::to_hex()` |
| `Excluded::why` (#217) | `Option<Unread>` | the enum `Absent`: `NotHeld` (was `None`), `Unread(why)` (was `Some(why)`), and `Refused(words)` |
| `Dag::settle` (#186) | gives nothing | gives the names that left the history |
| `Memory::tips` (#186) | gives `&BTreeSet<Hash>` | gives an owned `BTreeSet<Hash>` |
| `lacked_among` of `prodrome-dag` (#186) | a public function | removed |
| `Since` (#199) | `Since::Token` and the other variants | a new variant `Tips`: a `match` with no `_` arm needs an arm |
| `KernelF` and `TermF` (#198) | no `Mean` | a new variant `Mean { members, p }` |
| `declared::Type` and `Datum` (#171) | no term | new variants `Type::Term` and `Datum::Term` |
| `codec::Sum` (#204) | no `position` | a required method `position`, which `#[derive(Literal)]` writes |
| `headed_len`, `headed_names`, `headed_table` (#207) | take no tail | take the tail as a new argument; the functions are hidden |
| `NoteSite::parse` (#212) | `parse(text)` | `parse("Note.on", text)`; `as_str` is the method of the new trait `Word`, and `ALL` is a slice |
| `prodrome_cli::render::{list, show}` (#200) | take the reading | take the reading and the `Plan` (`plan_of` gives it) |
| `todo::Reading { … }` | holds `outcome` and `content` | takes the new field `effects` |

## 7. Library calls of the plan, from a commit of `main`

v0.12.0 has no module `plan`. These changes concern a program that linked a
commit of `main` from #195 to #212.

| Item | Before | Now |
|---|---|---|
| `plan::Todos`, `plan::Todo` (#209) | `Objective` held `todos: &Todos` | `Objective` holds `situations` and `actions` |
| `plan::leaves`, `Leaf`, `Against`, `groups::Moves`, `Shape::leaves` (#213) | the tree form | removed; `Objective::price` and `price_of` take no base |
| `groups::Plan::read` (#214) | read one store | removed; `Plan::read_with(set, objective, now, moves, against)` reads a set of stores, and `Plan::read_unpriced` gives the readings of the groups only |
| `groups::moved` (#214) | gave the situations of one store | `Moves::of` gives the situations of each store of a set |
| `plan::Key` (#214) | a pair of an option and a name | a `Node`, which is a `Prodrome` and a key |
| `Edge::member` (#214) | a todo of the store | a `Referent`: a todo of the store, or of another store |

## 8. The viewer, `typst/` and `typst-wasm/` are removed (#203)

The directories `viewer/`, `typst/` and `typst-wasm/`, the flake packages
that built them, and their exports (`highlight`, `complete`, `hover`,
`typst_version`, `add_font`, `Project`, `Sandbox`, `compile_html`) are
deleted. The GitHub Pages site builds the `prosopon-viewer` package of
another repository instead. The address grammar of a link to the site does
not change. A program that called one of these exports must change its call. The exports
of `wasm/` that read a store, such as `Todos`, stay.

## 9. A read takes a literal by move, and an envelope holds its event in an `Arc`

A program that links a commit of `main` before this change, or v0.13.0,
changes these calls. No stored byte changes, and no store needs a move: each
object reads as the same value as before.

| Item | Before | Now |
|---|---|---|
| `Literal::from_value`, `Schema::from_value`, `Husking::read_dropped`, `Slot::from_value` | take `&Value` | take `Value`; clone the value first where the caller needs it again |
| `Literal::from_field`, `codec::text`, `codec::tuple`, `codec::call`, `codec::call_of` | take `&Value`, and answer a reference into it | take `Value` and answer an owned value |
| `Record::from_call`, `Sum::from_arm`, `Heads::from_call`, `EntryRevised::from_call` | take `&Call` | take `&mut Call`, and remove each field that they read |
| `Fields<'v>`, `Fields::get(&self)`, `Body::parse(&Fields)` | borrow the value, and read a field many times | `Fields` holds the call, `get` takes `&mut self` and removes the field, and `parse` takes `&mut Fields` |
| `payload::required`, `string_field`, `string_or_empty`, `datetime_field`, `bool_field`, `tuple_field`, `tuple_or_empty`, `spec_field`, `strings`, `as_string`, `expect_call` | take `&Call` or `&Value`, and answer references | take `&mut Call` or `Value`, and answer owned values |
| `Envelope::Sealed`, `Envelope::Woven`, `Change::event` | hold `E` and `Option<E>` | hold `Arc<E>` and `Option<Arc<E>>`; `Envelope::event` still gives `&E`, and `Envelope::shared_event` gives the `Arc` |
| `Envelope::into_event`, `Node::into_event` | give `Option<E>` | give `Option<Arc<E>>`; `Arc::unwrap_or_clone` gives the event |

To write a reader of a call by hand, take each field once, in the order of
the smart constructor:

```rust
fn from_call(call: &mut Call) -> Result<Mark, ProdromeError> {
    Mark::new(string_field(call, "item")?, datetime_field(call, "at")?)
}
```

## 10. A link moves from the goal to the effects of its todo

The commands and the output of this entry are those of release 0.14.0. Entry 31
moves the store from there on.

**What changed.** Between 0.13.0 and this change, `main` stored the links of a
goal in the function of the goal: the mean of a judged level J and of one mean
of its links. The verb `prodrome migrate-links` wrote this form, and
`prodrome effects` wrote it in a store with no effects in force. Each
link had an *offset* d, and it stated that the goal reads `J + (1 - d)(1 - J)`
with the todo done. No release wrote this form, and no release holds
`prodrome migrate-links`: only commits of `main` after 0.13.0 did. This form
is deleted, because a new level of the goal removed the links, and because the work on a goal that stood low counted less
than the work on a goal that stood high.

A link is now in the effects of its todo, and the function of a goal holds
only the goal's own reading (SPEC §7.6). `prodrome link TODO GOAL --done LEVEL`
writes a link. `prodrome migrate-work` moves a store that holds the old form.
Run the verb where you do not know whether a store holds it: in a store that
holds none, the verb writes nothing and prints the count 0 on each line.

**What an old store reads as.** The function of a goal in the old form is a
valid term, so no command refuses the store. The plan reads the goal as a todo
that is not a group, and the links in its function are no work that the plan
can choose. So a linked todo changes nothing, and `list` prints 1 for it. In
the store below, `list` prints 1.000 for the todos `cache` and `docs`, 0.640
for the goal `release` and 0.346 for the root `program`.

**The steps.** Copy the store, and run `prodrome migrate-work`. For each goal
in the old form, the verb writes these things:

- **The function of the goal is its own level.** The write is a judgment, so
  the level counts the work that was finished since the last judgment.
- **The effects of each linked todo hold the link.** The link holds the share
  `1 - d` of what is missing from the goal to 1, as the move
  `Closes(share=1 - d)`. The todo so keeps the gain that its offset gave. The
  deadline and the missed level come from the last effects of the todo before
  `migrate-links`. If a later write gave the todo another deadline, the verb
  takes that deadline.
- **A linked todo keeps its function only where the function says more than
  its effects do**, such as a `Recur`.

A goal whose links were removed by a later level keeps that level, and the
verb gives it the links of its latest group back.

Two cases need a decision of the owner of the store.

1. A link with the offset 0 states no gain of the goal. The verb lists
   each such link, writes nothing and exits with the status 2. In the store
   below it prints:

   ```text
   prodrome: 1 links have the offset 0, which states no gain of the goal: nothing was written. Write each one with the level that the goal has with the todo done, as GOAL<TODO LEVEL, on one line of a file, and give the file with --levels:
   release<docs
   ```

   Decide the level of the goal with that todo done and with no other work
   done since the latest judgment of the goal, and write it in the file. The
   verb reads the level against the judged level of the goal, and it refuses
   a level that is not above that one.
2. The verb prints the key of each link that it cannot move, as `GOAL<TODO`,
   under the count `links not decided`. Such a link comes from a group, from a
   todo that the store does not hold, or has a weight that is not 1. The goal
   of such a link stays as it is. Give the goal a level with `prodrome revise
   GOAL --priority N`, and write its links with `prodrome link`.

A link with the offset 1 says that the todo closes nothing, and a share of 0
is no link. The verb does not write such a link, and it asks for no level. It
prints the count of these links, and the key of each one whose todo is open.
To give such a todo a gain, write a line for the link in the file of `--levels`
in the same run, or run `prodrome link` later. A second run prints these links
again, because the verb reads them in the history of the goal.

If a todo has a deadline and its link has no missed level, the verb writes the
level of the goal as the missed level, and it prints the keys of these
links. Run `prodrome link` again for a link that needs a lower one.

If `migrate-links` replaced a function that measured the goal, the goal
gets a fixed level. To measure it again, run `prodrome revise GOAL --term
TERM`. The links stay.

**A store that an application writes.** The verb reads the reference payload,
and it signs no event. If your application signs its events, or if it has a
payload of its own, do not run the verb on its store: `verify` reports each
event with no signature. Call `prodrome::migrate::migrate` in the application.
Give it the nodes of the store, the rows of the prodrome that the application
appends to, the stores that these rows read, the policy, the instant, the
actor, the note and the levels as a map from `GOAL<TODO` to a level. It writes
nothing. It gives the events in `Migrated::events`, and the counts and the keys
that the verb prints. Sign and append all the events, in their order. If the
function refuses, it gives no event, and `Refused::Unstated` holds the links
that need a level.

This store shows each step. The build before this change wrote it. The goals `release` and `launch` are in the old
form. The goal `latency` lost its link to `cache` when a person gave it the
level 0.45. The todo `tests` is done, and `release` was judged before that.

```text
$ prodrome list --at 2026-12-06T12:00:00
6 open at 2026-12-06T12:00:00 — standing behind every writer — priced against the root program
0.640  release  an application release
0.971  latency  the pages answer fast
0.989  launch   an application launch
1.000  cache    cache the pages
1.000  docs     write the docs
0.346  program  an application program
$ echo 'release<docs 1.0' > levels.txt
$ prodrome migrate-work --levels levels.txt --actor ada --at 2026-12-06T12:00:00
goals given their own reading 2
goals given their links back 1
links written 4
functions ended 3
links with the offset 1, not written 0
links with the offset 1 whose todo is open 0
links with no missed level, written with the level of the goal 0
links not decided 0
$ prodrome list --at 2026-12-06T12:00:00
6 open at 2026-12-06T12:00:00 — standing behind every writer — priced against the root program
0.820  cache    cache the pages
0.920  docs     write the docs
0.450  latency  the pages answer fast
0.500  launch   an application launch
0.517  program  an application program
0.900  release  an application release
$ prodrome verify
ok: 35 objects, 7 heads
```

The goal `release` reads 0.900: its judged level was 0.4, and the todo `tests`,
which is done, takes it to 0.9. A second run of the verb writes nothing.

After the move, a link and a level of a goal do not change each other:

```text
$ prodrome link docs release --done 0.95 --actor ada --at 2026-12-06T13:00:00
$ prodrome revise latency --priority 40 --actor ada --at 2026-12-06T14:00:00
$ prodrome list --at 2026-12-06T15:00:00
6 open at 2026-12-06T15:00:00 — standing behind every writer — priced against the root program
0.761  cache    cache the pages
0.944  docs     write the docs
0.400  latency  the pages answer fast
0.500  launch   an application launch
0.480  program  an application program
0.900  release  an application release
```

**What a program changes.**

| Before | After |
|---|---|
| `prodrome::link::write` | `prodrome::work::link`, with a `work::Link` that says the level of the goal with the todo done, and the missed level where the todo has a deadline |
| `prodrome::link::goals_of` | `Effects::situations` |
| `prodrome::link::deadline_of` | the field `deadline` of `Effects::Due` |
| `Group::of_judged`, `Group::judged`, `Group::judging` | deleted: write the level of a goal as its spec |

## 11. The plan computes the level of a goal from the work of its todos

The commands and the output of this entry are those of release 0.14.0. A store
with effects that release 0.13.0 wrote takes entry 31 alone.

**What changed.** A goal keeps its own reading, which its spec states. A todo
keeps the work that it does, which its effects state. The plan computes the
level of the goal from both (SPEC §7.6). A *judgment* is a write of the spec
of the goal.

- A link holds the share of what is missing from the goal to 1 that the todo
  closes. A todo that is done closes that share, until the next judgment of the
  goal. Before, a done todo gave the goal nothing, and a person wrote the new
  level on the goal.
- `prodrome effects` can still write the bound `AtLeast(level=L)`: the todo
  raises the goal to at least `L`, and does nothing where the goal is there
  already. `prodrome link` writes the new bound `Closes(share=C)`. One commit
  of `main` between 0.13.0 and this change read `AtLeast` as a gain that adds
  to the others. If you wrote effects for that reading, run `prodrome link`
  for each of those links.
- A deadline that passed with the todo not done takes the goal down to the
  missed level. The goal stays there also after the todo is closed, until
  later work raises it or somebody judges the goal.
- A goal that is completed or cancelled reads 1. No finished work, no missed
  deadline and no cost moves it, so such a goal needs no judgment. A todo
  gains nothing through it, and keeps what it gains through its open goals.
- A missed level and the level of a cost take the goal down at their instant,
  and later work gains from there. Before, the done level of another todo won
  over them.
- Two todos with links of `prodrome link` to one goal add up. The greatest done
  level alone counts where the effects hold `AtLeast`, as before.
- An open todo that no effects name raises itself, whatever the rest of the
  store holds. Release 0.13.0 gave such a todo the price 1. The function of
  the todo is its *course*: how the todo reads while it stays open.
- Where a row of `list` has no price, `list` prints the level of the row.
  Before, it printed the row's own reading. `show` prints the line `level`,
  and a row of `--json` has the key `level`, where the work of other todos
  changes the level.

**What an old store reads as.** In a store with no effects, each todo has the
price of its own course, as entry 1 shows, where 0.13.0 printed 1. In a
store with effects, a goal that has one open todo with effects, and no todo
that was done or missed since its judgment, gives the same prices as before.
A goal that counts work which was finished after its latest judgment reads
the level that this work gives. If a person already knew of the work and left
the level as it was, that level is not the level that `list` prints now.

**The steps.** Each stored event keeps its bytes, and `AtLeast` and `AtMost` mean
what they mean in 0.13.0, so no verb moves the store.

1. Run `prodrome list`, and look at each goal.
2. If the level of a goal is not what you hold it to be, judge the goal
   again: `prodrome revise GOAL --priority N`. The judgment counts the work
   that was finished before it, also where `N` is the level that the goal
   already had.

A small store before and after: a store holds the goal `release`, judged at 0.4.
The todo `docs` takes it to 1.0. The todo `tests` takes it to 0.9, and to 0.3
where `tests` is not done by 2026-12-10. The first commands add a root and
finish `docs`:

```text
$ prodrome add program --body "an application program" --all-of release --actor ada --at 2026-12-06T09:00:00
$ prodrome done docs --actor ada --at 2026-12-06T11:00:00
$ prodrome list --at 2026-12-06T12:00:00
3 open at 2026-12-06T12:00:00 — standing behind every writer — priced against the root program
0.684  tests    write the tests
1.000  program  an application program
1.000  release  an application release
```

The build before this change printed 0.400 for `tests`, `program` and
`release` here. After the deadline of `tests`, the goal reads the missed
level, and a judgment ends that:

```text
$ prodrome list --at 2026-12-10T12:00:00
3 open at 2026-12-10T12:00:00 — standing behind every writer — priced against the root program
1.000  tests    write the tests
0.300  program  an application program
0.300  release  an application release
$ prodrome revise release --priority 40 --actor ada --at 2026-12-10T13:00:00
$ prodrome list --at 2026-12-10T14:00:00
3 open at 2026-12-10T14:00:00 — standing behind every writer — priced against the root program
1.000  tests    write the tests
0.400  program  an application program
0.400  release  an application release
```

**What a program changes.**

| Before | After |
|---|---|
| `plan::Gains`, `plan::Judgment` | deleted: there is one reading |
| `Objective::level_with`, `value_with`, `expected_with` | `level_in`, `value_in`, `expected` |
| `Objective { … }` | takes the new field `anchors`, an `&Anchors`; `Anchors::default()` counts no history |
| `Anchors::judged` | holds one instant for each situation |
| a match on `Bound` | has the new variant `Bound::Closes { share }`, with the new type `Share` |
| `groups::Anchors`, `groups::Plan::anchors_with` | deleted: `Plan::read_with` and `Plan::gaps_with` read the anchors |
| `todo::Reading { … }` | takes the new field `judged`, the instant of the write in force of the spec register |

## 12. The level of a goal over time takes the todos that are done now

**What changed.** `Plan::level_series_with` takes the set of todos that are
done at the instant of the reading, beside the todo whose level it draws. The
call is in no release: only commits of `main` after 0.14.0 hold it.

**What an old store reads as.** No stored byte, verb or reading changes, so no
store needs a move.

**What a program changes.** Pass an empty set to draw the line that the old
call drew.

| Before | After |
|---|---|
| `Plan::level_series_with(set, at, …)` | `Plan::level_series_with(set, (at, &BTreeSet::new()), …)` |

## 13. A page takes a stranger's texts without names

**What changed.** A page opens a replica on a stranger's objects with a JSON
list of texts, and the module computes the name of each text. Before, the page
sent rows `{hash, text}`. One row with an invalid name made each reading
refuse, and a false row that came first under a name hid the true row.

No stored byte changes, and no store needs a move. A program changes its calls:

| Before | After |
|---|---|
| `new Todos(JSON.stringify(rows))`, and each typed class | `new Todos(JSON.stringify(rows.map(row => row.text)))` |
| `new Declared(schema, JSON.stringify(rows))` | `new Declared(schema, JSON.stringify(rows.map(row => row.text)))` |
| `replica.since(tips)` answers `{since: [name], excluded}` | it answers `{hold, unsendable, since: [{hash, text}], excluded}` |
| `Todos.join([{label, pin, objects: rows}], at, untrusted)` | `objects` is the list of texts |
| `addresses[i].kept` of `join` can be `null` | it is a list of names |
| `verify_objects`, `fold`, `registers`, `entries` of `prodrome-wasm` take rows | they take the list of texts |
| `Replica::of(rows, Sender::Stranger)?` | `Replica::of(Opening::stranger(texts)?)` |
| `Replica::of(rows, Sender::Keeper)?` | `Replica::of(Opening::keeper(rows)?)` |
| `Replica::at`, `Replica::composed`, `Replica::declared` | each takes an `Opening` in place of the rows and the sender |

**The answer of `since`.** The argument is the list of names that the other
side holds, as before. `since` holds the objects to send, each with its text,
so the caller needs no map from names to texts. `hold` and `unsendable`
together are the names to send to the other side. The answer holds no husk and
no object that rests on one.

**Rows with `refused`, and husks.** Only `fromKeeper` reads the rows
`{hash, text, refused}`. A page that marks what its remote refused, or that
holds husks, uses `fromKeeper`.

**Do not send the text of a husk to a stranger constructor.** The name of a
husk is not the hash of its text. A stranger constructor computes another
name, and reads the text as another object. Before, it left such a row out. A
program that opens a replica on rows of its own keeper uses `fromKeeper`. A
program that sends objects to another side sends what `since` answers.

## 14. A row names an entry register in conflict

**What changed.** When two or more writes hold the register of one entry (a
note, a decision or a rule), the `conflicts` of the row now holds that
register. Its name is `entry:` and the id of the entry in lowercase hex. The
`readings` of the wasm also gives a key `entry:<id>` in `registers` for each
entry that a revision wrote, in conflict or not. No stored byte changes, so no
store needs a move.

**What an old store reads as.** Take a store in which two copies each revised
one entry, and neither saw the other. An earlier build prints no line for the
entry in `prodrome show`, and `show --json` gives the row no key for it in
`conflicts`. The new build prints this line, and `show --json` adds the key:

```text
conflict:entry:<id of the entry> <name of one write> <name of the other write>
```

To settle the conflict, write an `EntryRevised` of the entry that descends
from both writes. The command line has no verb that writes an entry.

**What a program changes.** A program that reads `conflicts`, or that walks
the `registers` of a wasm reading, must accept a key that starts with `entry:`.
A program that links the library changes these
calls:

| Before | After |
|---|---|
| `Registers::entry_conflicts()` | the `Kind::Entry(id)` pairs of `Product::conflicts()` |
| `Kind::ALL` | `Kind::FIXED`; `Product::registers()` also gives the entry registers |
| `kind.as_str()` | `kind.to_string()` |
| `Json::register` gives a `&str` | it gives a `Cow<str>` |
| a `match` on `Kind` with four arms | a fifth arm, `Kind::Entry(id)` |

## 15. What many todos do for their goals is one reading

**What changed.** `Plan::moved_with` takes the todos to read, where it took one
todo. It answers for each of them, with one answer for each candidate of its
effects. `Moved` has the new field `left`, the level that the goal reads just
after the deadline where nothing more is done. The call is in release 0.14.0.
For an open todo past its deadline, `done` is the level with the todo done at
its deadline, where 0.14.0 read the todo as done at the instant of the reading,
after the deadline.

**What an old store reads as.** No stored byte or verb changes, so no store
needs a move. `prodrome show` prints another number after `done` for one kind of
todo: an open todo past its deadline that moves a goal. For a todo that is done
once, 0.14.0 printed the same number after `now` and after `done`. Now the
number after `done` is the level that the goal would have if the todo was done
at its deadline.

**What a program changes.** The old answer is the answer of the first
candidate.

| Before | After |
|---|---|
| `Plan::moved_with(set, todo, now, moves, against)?` | `Plan::moved_with(set, [todo], now, moves, against)?` |
| the answer is a `BTreeMap<TodoId, Moved>` | it is a `BTreeMap<Located, Vec<BTreeMap<TodoId, Moved>>>`; the old answer is `answer[&located][0]`, where `located` is the prodrome and the key of `todo` |
| one call for each todo of a list | one call with all the todos |
| `Moved { now, done, missed }` | `Moved { now, done, missed, left }` |

## 16. A plan reads the whole function of a todo

**What changed.** The course of an open todo in a plan is its function at every
instant. Before, a plan took the term in force at the instant of the reading,
and kept it for the 32 days of the plan. The two differ where a loop of
references, or a node that does not link, exists at some instants only.

**What an old store reads as.** A store where no loop and no unknown node
exists at any instant reads as before. In any other store, the prices of a plan
change in two cases:

- A todo that is on a loop at the instant of the reading has a price. Before,
  `list` printed `∅` for it. The todo itself still reads `∅` there, and `list`
  still prints `[on a loop]`.
- A todo that goes on a loop later in the plan, or that does not link there,
  reads `∅` from that instant on. Before, it kept the reading of today. So its
  price, and the price of each todo of the same group, can change.

**The steps.** No stored byte changes, and no verb moves the store.

1. Run `prodrome list`, and look at the rows that print `[on a loop]`.
2. `prodrome show TODO` names the todos of a loop. To end the loop, revise one
   of them to remove its reference.

A small store before and after: the store of `cli/tests/fixtures/loops-form/`
holds the group `release` of the todos `report`, `slides` and `tests`. The todo
`slides` is priced as `report`. The todo `report` reads 0.6 until 2026-12-10,
and it is priced as `slides` from 2026-12-10T09:00:00 on. So the two are on a
loop from that instant on:

```console
$ prodrome list --at 2026-12-03T12:00:00
4 open at 2026-12-03T12:00:00 — standing behind every writer — priced against the root release
0.831  tests    write the tests
0.906  report   write the report
0.906  slides   make the slides
0.600  release  an application release
defined: from_day
$ prodrome list --at 2026-12-10T12:00:00
4 open at 2026-12-10T12:00:00 — standing behind every writer — priced against the root release
0.600  tests    write the tests
0.867  report   write the report  [on a loop]
0.867  slides   make the slides  [on a loop]
0.600  release  an application release
defined: from_day
```

On 2026-12-03, the build before this change printed 0.918 for `report`,
`slides` and `tests`. On 2026-12-10, it printed `∅` for `report` and `slides`.
A write that removes one reference ends the loop, and then both builds print
the same list:

```console
$ prodrome revise slides --priority 60 --actor ada --at 2026-12-10T13:00:00
$ prodrome list --at 2026-12-10T14:00:00
4 open at 2026-12-10T14:00:00 — standing behind every writer — priced against the root release
0.918  report   write the report
0.918  slides   make the slides
0.918  tests    write the tests
0.600  release  an application release
defined: from_day
```

**What a program changes.** No call is removed or changed. The new method
`Linked::whole` gives a link as one term over the whole time axis.

## 17. A checklist that was taken away stops counting

**What changed.** Take a todo that has no spec of its own. One of its records
holds a checklist, and a later record holds no item. From that record on, no
record in force states a demand. An earlier build priced the todo by the
items of its first checklist. The new build prices it `∅`, and the function of
the todo has a piece `Absent()` there. No stored byte changes, so no store
needs a move.

**What an old store reads as.** Take a todo `docs` with three open items,
which a later record replaced with no item. An earlier build lists it at
`0.500`. The new build lists it at `∅`:

```console
$ prodrome list --at 2026-12-04T00:00:00
1 open at 2026-12-04T00:00:00 — standing behind every writer
  ∅    docs  Write the docs
```

When two copies each wrote a record of one todo, and neither saw the other,
and only one of the two records holds an item, the function is a `Least` over
both, with `Absent()` among its terms. Its price is the price of the
checklist, as before.

**What you decide.** If the todo asks for nothing, you have nothing to do. If
it must have a price again, state one. The command line writes no checklist,
so give it a priority:

```console
$ prodrome revise docs --priority 40 --actor ada --at 2026-12-05T09:00:00
$ prodrome list --at 2026-12-06T00:00:00
1 open at 2026-12-06T00:00:00 — standing behind every writer
0.400  docs  Write the docs
```

A program that writes records can write a record with the items again instead.

**What a program changes.** `History::moment(now, first, head)` of
`prodrome-reading` is `History::moment(now, first)`. Remove the third
argument.

## 18. A page refuses a stranger's text that is not canonical

**What changed.** A page that is opened on a stranger's texts takes an object
only where the text is the canonical print, the one form that Prodrome writes.
Before, it also took a text with one more space, a line break at the end or a
comment, as an object under the hash of that text. One object could then have
two names.

**What an old store reads as now.** Each text that a release or a commit of
`main` wrote is canonical, so a page reads it as before. A store reads its own
files as before, and so do `prodrome` and `fromKeeper`. Only a text that
another program or a person changed by hand reads differently, and only in
`new Todos(texts)`, `new Declared(schema, texts)` and the other constructors
for a stranger. There, `verify` reports it as `unparsed`, with the words "the
text is not the canonical print of the object that it parses to". `excluded`
names it with the objects that rest on it.

**How to find such a text.** The Rust function `prodrome::store::verify_prints`
reports each file of a store that is not canonical, with the kind
`uncanonical`. No command changes the file, because its name is the hash of
its text, and other objects can name it. If a page must show such a store,
open it with `fromKeeper`.

**What a program changes.** A program that sends what `since`, `append` or
`sign` answered changes nothing. A program that adds a line break to a text
before it sends it stops doing so.

## 19. A record with a sum field is a `Sum`

**What changed.** `#[derive(Literal)]` writes `codec::Sum` for a record with a
field marked `#[literal(sum)]`, so a variant of an enum can hold the record.

**What an old store reads as.** No stored byte, reading or verb changes, so no
store needs a move.

**What a program changes.** A program that wrote `impl Sum` or `impl Record`
by hand for such a record does not compile: the impl conflicts with the
derived one (error `E0119`). Delete the hand-written impl. A program that wrote
the constructor table, the printer and the reader of an enum by hand, because
a variant could not hold the record, can derive `Literal` for the enum.

## 20. `Peer::hear` returns nothing

**What changed.** `exchange::Peer::hear` returned the names that no earlier
report stated, and it returns nothing. `Peer::names` borrows every name that
`Peer` holds: the names given to `Peer::new` or `extend`, and the names of
the reports that it heard. No release holds `Peer`.

**What an old store reads as.** No stored byte, reading or verb changes, so no
store needs a move. The names that a program stored are names that
`Peer::new` takes.

**What a program changes.** A program that used the value of `hear` does not
compile. After `hear`, take the names that its storage does not hold, and
write them:

```rust
peer.hear(report);
let unwritten = peer.names().difference(&stored);
```

A program that kept a copy of the names beside the `Peer`, only to know what
it had not written, can ask its storage and drop the copy.

## 21. A missed deadline is the deadline of the spec in force

The output of this entry is that of the build before entry 31.

**What changed.** Two answers of a plan change after a deadline passes.

- An earlier build took a todo as missed only when its spec was one `Decay`
  since the todo was created. If you moved the deadline once, the todo was never
  missed. The new build reads the deadline of the spec in force at the instant
  of the plan, so a todo whose deadline was moved is missed after its new
  deadline. It then reads the end level of its spec, and its price is 1 if its
  effects move no todo.
- An earlier build gave a missed todo without a value the missed level of its
  effects, so the level of a goal over it could rise. The new build leaves a
  todo without a value at `∅`, and no miss raises a goal.

A group whose one member is a call of a function that expands to a `Ref` has
its `rule` line in `prodrome show`, and it is a root of the plan. An earlier
build did not take it as a group.

**What an old store reads as.** Take the group `release` over three todos. The
deadline of `docs` was moved from 5 to 8 December. The todo `tests` has a
priority and no deadline. The todo `review` has no spec, and its effects have
the deadline of 6 December and the missed level 0.9. On 10 December both
deadlines are past. An earlier build lists the store so:

```text
4 open at 2026-12-10T12:00:00 — standing behind every writer — priced against the root release
0.127  docs     Write the docs
1.000  tests    Test the release
1.000  review   Ask for a review
0.066  release  Release the program
```

The new build prices `docs` at 1, because it is missed. The level of `release`
is lower, because the missed `review` adds nothing to it:

```text
$ prodrome list --at 2026-12-10T12:00:00
4 open at 2026-12-10T12:00:00 — standing behind every writer — priced against the root release
1.000  tests    Test the release
1.000  docs     Write the docs
1.000  review   Ask for a review
0.059  release  Release the program
```

A price before the deadline can change too, because a plan reads the days
after its instant. On 4 December an earlier build prices `docs` at 0.569,
`tests` at 0.620 and `review` at 0.948:

```text
$ prodrome list --at 2026-12-04T12:00:00
4 open at 2026-12-04T12:00:00 — standing behind every writer — priced against the root release
0.574  docs     Write the docs
0.615  tests    Test the release
0.907  review   Ask for a review
0.472  release  Release the program
```

A store in which no deadline was moved, in which no todo with a deadline in its
effects moves a todo without a value, and which has no group of a call reads as
before.

**The steps.** No stored byte changes, so no store needs a move. Run
`prodrome list`, and look at each todo that rose to `1.000`. If a missed todo
can still be done, give it a new deadline:

```text
$ prodrome revise docs --deadline 2026-12-15 --actor ada --at 2026-12-10T13:00:00
$ prodrome list --at 2026-12-10T14:00:00
4 open at 2026-12-10T14:00:00 — standing behind every writer — priced against the root release
0.558  tests    Test the release
0.674  docs     Write the docs
1.000  review   Ask for a review
0.472  release  Release the program
```

If it can no longer be done, drop it with `prodrome drop`.

**What a program changes.** No public call changes. A program that prints a plan
prints the new prices. A program that looks for the members of a group in the
stored spec can call `prodrome::groups::group_in`, which reads the expanded one.

## 22. A next change off the exact fragment is exact

`observe::next_change` names the instant at which a term's observed value next
changes (`SPEC.md` §7). A term is off the *exact fragment* when its value is
not a line between its breakpoints, as for a window, or a `Mean` with a
member whose value moves. For such a term an earlier build answered a bound: an instant with
`exact` false, which could be long before the change. For a `Mean` with a
member that has no value, the bound was one microsecond after `now`.

This build answers the instant of the change, with `exact` true. `exact` is
false only where no change comes before the instant, and the search stopped
there: a thousand years ahead, at the horizon of
`observe::next_change_before`, or where the term costs too much to search.
No store changes, and no price changes. The verbs of the command line print
no next change.

**What a program changes.** No call changes its form. `next_change`, its
`before` and `linked_` forms, and the wasm exports `next_change` and
`next_changes` can answer a later instant and another `exact`. A program that
waits for the instant and then reads again stays correct. A program that
reads `exact` false as "this term is off the exact fragment" reads it wrong. A
Rust program that needs that fact calls `observe::observed`, which answers
`None` for such a term. The wasm exports have no call that answers it.

One answer can also be an earlier instant. Where a binding of an outcome falls
between two microseconds, an earlier build could answer a later change, or
never, and this build answers the change at the microsecond before the
binding.

## 23. A letter states whether it begins or answers

**What changed.** A letter of `prodrome::exchange` states what caused it. Its
report has the word `Begin` where the writer sent the letter for a reason of its
own, and the word `Answer` where a letter of the reader caused it. An earlier
build wrote the word `Report` in both cases. So a message that was lost waited
until its own writer connected again (`SPEC.md` §3 and law 279). No release holds
`Peer`.

`exchange::Report` is an enum with the variants `Begin` and `Answer`, and each
has the fields `both` and `more`. `Peer::tell` and `Peer::letter` are deleted.
`Peer::begin`, `Peer::answer` and `Peer::owes` replace them.

**What an old store reads as.** No stored byte, reading or verb changes, so no
store needs a move. The names that a program stored are names that
`Peer::new` takes.

**What an old letter reads as.** `Letter::parse` refuses a letter of an earlier
build with this text:

```text
parse_literal: unknown constructor "Report"
```

An earlier build refuses a letter of this build also, and names the word `Begin`
or `Answer`. So two programs that exchange a store take the new build together. A
program that holds an old letter drops it: the next letter that begins carries
what the reader lacks. No vector in `conformance/` holds a letter, and the second
implementation reads none, so neither changes.

**What a program changes.** A program that calls `tell` or `letter` does not
compile. Send `begin` when the transport connects and after a write. Send what
`answer` gives after a letter arrives. When the clock says that a letter was lost,
send `begin` if `owes` is true:

```rust
let letter = peer.begin(&held, |name| held.print(name), limit)?;

peer.hear(report);
let answer = peer.answer(&held, |name| held.print(name), limit)?;

if peer.owes(&held)? {
    let again = peer.begin(&held, |name| held.print(name), limit)?;
}
```

A letter that begins always gets one answer. So where two stores are equal, a
connection costs two letters, also where both are empty.

Delete the comparison with the last letter that the program sent. `answer` does
not repeat an answer, and a program that compares again can hold back a letter
that is owed.

## 24. Two short texts for one todo are a conflict

**What changed.** Two copies of a store can each add a todo under one id,
with different texts and no `--detail`. After the copies are joined, an
earlier build showed one of the two texts and reported nothing. The new build
reports a content conflict. It holds while no content record writes the todo.
No stored byte changes. In the library, `TodoEvent::asks` returns false for a
`Created`: a policy of untrusted actors binds it, as it binds a content record.

**What an old store reads as.** Take a store in which `ada` added the todo
`soap` with the body `buy soap`, and `lin` added it with the body `buy two
soaps`. An earlier build lists it with the text `buy two soaps`. The new build
shows both texts and names the two `Created` events:

```console
$ prodrome list --at 2026-09-03
1 open at 2026-09-03T00:00:00 — standing behind every writer
  ∅    soap  buy soap | buy two soaps
$ prodrome show soap --at 2026-09-03
todo       soap
read at    2026-09-03T00:00:00
state      open
confidence confirmed
created    2026-09-02T12:00:00
price      absent
spec       Absent()
body       buy soap | buy two soaps
conflict:content b6386bb700f0476834e86c56af9e03226b22964553fed69a4b2d2bc7291cec13 f5d0c01c13cf080f2e0c02bc6486de407b2c390bd8bb9eb452291cc9434a67ce
stream     b6386bb700f0476834e86c56af9e03226b22964553fed69a4b2d2bc7291cec13
           f5d0c01c13cf080f2e0c02bc6486de407b2c390bd8bb9eb452291cc9434a67ce
```

**Move the store.** No move is needed. To end the conflict, choose the text:

```console
$ prodrome restate soap --actor ada --body "buy two soaps" --at 2026-09-04T12:00:00
$ prodrome list --at 2026-09-05
1 open at 2026-09-05T00:00:00 — standing behind every writer
  ∅    soap  buy two soaps
```

**What a program changes.** The row of such a todo has `content` in
`conflicts`, and `created.text` of the JSON reading holds both texts with
` | ` between them. A program that reads the texts of the candidates reads
the text of each named `Created` event.

## 25. The stored form of a body is the trait `Stored`

**What changed.** `schema::headed::Body` held `NAME`, `EVENTS`, `fields` and
`parse`, which say how the events of a body print. They are now the four items
of `schema::headed::Stored`, and `Body` requires `Stored`. The derive of
`Literal` on an enum with `#[literal(key = "name")]` writes all four. The items
`KEY`, `HEADED`, `headed_arm` and `parse_event` of `Stored` are deleted. No
stored byte changes.

**What an old store reads as.** Each store reads as it did. Where a print of
an event has two or more bad fields, the refusal can name another one of them:
the core reads the key and the body first, and then `at` and `actor`.

**Move the store.** No move is needed.

**What a program changes.** A body whose stored form the derive writes deletes
the four items from its `impl Body`:

```diff
 impl Body for Words {
     type Key = String;
     type Register = Only;
     type Registers<'a> = One<'a, Whole<Event<Words>>>;
     type Refusal = Infallible;
-    const NAME: &'static str = "Words";
-    const EVENTS: &'static [Constructor] = <Self as Stored>::HEADED;
     fn writes(&self) -> impl Iterator<Item = Only> { std::iter::once(Only) }
-    fn fields(&self) -> (Constructor, Vec<Value>) { self.headed_arm() }
-    fn parse(fields: &mut Fields) -> Result<Event<Self>, ProdromeError> {
-        <Self as Stored>::parse_event(fields)
-    }
 }
```

`NAME` is then the name of the enum. Only the refusal of an unknown event
constructor prints it.

A body whose stored form is written by hand moves the four items into an
`impl Stored`. `NAME`, `EVENTS` and `fields` do not change. `parse` answers the
key and the body, and the core reads `at` and `actor`:

```diff
+impl Stored for Numbered {
     // NAME, EVENTS and fields, as they were
-    fn parse(fields: &mut Fields) -> Result<Event<Self>, ProdromeError> {
-        let key = fields.get("key")?;
-        let at = fields.get("at")?;
-        let actor = fields.get("actor")?;
-        Ok(Event::of(key, at, actor, Numbered { number: fields.get("number")? }))
+    fn parse(fields: &mut Fields) -> Result<(String, Self), ProdromeError> {
+        Ok((fields.get("key")?, Numbered { number: fields.get("number")? }))
     }
+}
```

A program that writes a genesis, a key or a signature with a call of
`Replica::receive` for one object can call `Replica::put(object)` in its
place. `receive` does not change. A program that implements `Replica` needs no
change, because the trait provides `put`.

## 26. A todo event is a header and a kind

**What changed.** `TodoEvent` was a sum of nine kinds, and each kind repeated
the todo, the instant and the actor. It is now a struct with two fields. The
field `header` is a `Header`, which holds `todo`, `at` and `actor`. The field
`kind` is an `EventKind`, the sum of the nine kinds, and each kind holds only
its own fields. No stored byte changes, and no JSON changes.

**What an old store reads as.** Each store reads as it did. A print that was
refused is refused with the same words.

**Move the store.** No move is needed.

**What a program changes.** A program that matches on the event matches on its
kind, and it reads the todo, the instant and the actor from the header:

```diff
-use prodrome::event::TodoEvent;
+use prodrome::event::{EventKind, TodoEvent};

 fn line(event: &TodoEvent<Todo>) -> String {
-    let todo = event.todo();
-    match event {
-        TodoEvent::Created(e) => format!("{todo}: {} by {}", e.text, e.actor),
-        TodoEvent::Completed(e) => format!("{todo}: done at {}", iso(instant_of(e.at))),
+    let (todo, at, actor) = (&event.header.todo, event.header.at, &event.header.actor);
+    match &event.kind {
+        EventKind::Created { text, .. } => format!("{todo}: {text} by {actor}"),
+        EventKind::Completed { .. } => format!("{todo}: done at {}", iso(instant_of(at))),
         // the other kinds
     }
 }
```

The other changes follow from this one:

- The structs `Lifecycle`, `Created`, `SpecRevised` and `EffectsRevised` are
  deleted. Their own fields are the fields of the variants of `EventKind`.
- The methods `todo()`, `at()` and `actor()` of `TodoEvent` are deleted. A
  function that is generic over a schema calls `key()`, `at()` and `actor()`
  of the trait `Schema`, as before.
- `EntryRevised` holds only the entry, its state and the note, and
  `mk_entry_revised` answers the whole event. `EventKind::EntryRevised` holds
  it in a `Box`.
- `EventKind::Authored` and `Write::Content` hold the payload. The struct
  `Authored`, which `fold::content` answers, holds a `header` and the
  `payload`. `Registers::records` answers pairs of a header and a payload,
  and `json_record` of `prodrome-wire` takes the two as its arguments.

## 27. `Proof::grow` takes a table of checks

**What changed.** `Proof::grow(dag, taken)` is now
`Proof::grow(dag, taken, checks)`, and it checks each signature through
`checks`, a `sign::Checks`, as `Proof::through` does. No stored byte changes,
no command changes, and no proof answers differently. `Proof::grow` is not in
a release, so this entry is for a program that pins a commit of `main`.

**What an old store reads as.** Each store reads as it did.

**Move the store.** No move is needed.

**What a program changes.** Keep one table for the proofs over the same
objects, and pass it to each call:

```diff
+let checks = Checks::new(1 << 16);
 let taken = dag.grow(arrived);
-proof.grow(&dag, &taken);
+proof.grow(&dag, &taken, &checks);
```

A program that wants no table passes `&Checks::new(0)`, which remembers
nothing. A program that chose between `Proof::grow` and `Proof::through` by
the number of new objects can call `Proof::through` for the first proof and
`Proof::grow` after that. It calls `Proof::through` again only where `grow`
needs a new proof: a history lost an object, or holds as a husk one that was
whole.

## 28. A store takes one history, unless its handle names a genesis

**What changed.** A *history* is the objects that one genesis begins. All the
objects of a store from before geneses are one history too. A store took the
objects of any genesis, and only a later append said "the store holds 2
geneses". Now a store whose handle names no genesis takes one history. `sync`,
`accept`, `adopt`, `adopt_objects`, `receive`, `put` and an overlay's flush
refuse a second one with the text "the genesis … arrives, and it begins a
second history beside the one of the genesis …", and they take nothing. `admit`
answers the new reason `Why::SecondHistory`. A handle that `in_genesis` gives
takes every history, as before. On such a handle, `init` is refused, because a
new genesis is never the named one.

The refusal of an append into an empty store has new words. It tells a copy to
receive the objects of the other store first.

**What an old store reads as.** Each store reads as it did, also a store that
holds several histories. No stored byte changes.

**Move the store.** No move is needed, and no verb of the command line changes.
A store that already holds several histories takes more objects of each of them
(the test `a_store_that_holds_two_histories_receives_what_begins_none` reads
such a store). To let it take one more history, open it with `in_genesis`.

**What a program changes.** A program that keeps several histories in one store
names the genesis that it writes into:

```diff
-let both = MemoryStore::<Event>::default();
+let both = MemoryStore::<Event>::default().in_genesis(genesis);
 sync(&shared, &both, Sender::Stranger)?;
 sync(&private, &both, Sender::Stranger)?;
```

A program that matches on `Why` adds an arm for
`Why::SecondHistory { held, arriving }`, which names the genesis that arrives
and the genesis of the other history. A program that calls `init` and then writes
through `in_genesis` calls `init` on the handle that names no genesis.

## 29. The holder of one register is `fold::Hold`

This entry is for a program with a register holder of its own, which
implements the trait `Hold`. No stored form and no reading changes, so no
store needs a step. A program that uses `Frontier`, `Climb`, `Whole` or
`Bodies` changes nothing, and a product written by hand compiles as before.

The trait `Hold` now also holds the registers of a schema that has several,
so it no longer names a one-register schema. A program that uses the old form
does not compile. Make three changes:

1. Import `prodrome::fold::Hold` in place of `prodrome::fold::sole::Hold`.
2. Name the schema in the impl.
3. Take the register's name in `climbing`, and answer it if the register is
   inflationary.

```diff
 impl<'a> Hold<'a, Phases> for Floor<'a> {
+    type Schema = Floored;
+
     // the other methods
-    fn climbing(&self) -> Vec<Only> {
-        vec![Only]
+    fn climbing<N>(&self, name: N) -> Vec<N> {
+        vec![name]
     }
 }
```

A schema with several registers can now derive its product. Put
`#[derive(Product)]` on the struct and `#[register(NAME = TYPE)]` on each
field, and delete the impl of `Product`. The documentation of the trait
`fold::Product` has an example.

## 30. A report states its place

**What changed.** A report of `prodrome::exchange` states its `Place`: the name
of the run that wrote it, and the number of the letter. It also states `heard`,
the newest letter of the reader that its writer had heard: a number for each run
in one that begins, and one place in an answer. An earlier build took
the order in which reports arrived for the order in which they were written. So
a letter from before the loss of a store could hide the loss (`SPEC.md` §3, laws
272 and 285). No release holds `Peer`.

**What an old store reads as.** No stored byte, reading or verb changes, so no
store needs a move. The names that a program stored are names that `Peer::new`
takes.

**What an old letter reads as.** `Letter::parse` refuses a letter of an earlier
build with `Letter.report: Begin(...) is missing place`, or the same with
`Answer`. An earlier build refuses a letter of this one. So two programs that
exchange a store take the new build together. A program that holds an old letter
drops it: the next letter that begins carries what the reader lacks.

**What a program changes.** `Peer::new` takes a name for the run first. Give it
32 random bytes at each start, and do not store them. `Peer::answer` takes the
run that it answers, which is the one whose letter arrived:

```diff
-let mut peer = Peer::new(stored);
+let mut peer = Peer::new(Hash::of_digest(random), stored);

+let run = report.place().run;
 peer.hear(report);
-let answer = peer.answer(&held, |name| held.print(name), limit)?;
+let answer = peer.answer(run, &held, |name| held.print(name), limit)?;
```

A program that computes its letters on a copy of the `Peer` calls `Peer::pass` on
the `Peer` itself at each change of its state. A program that builds a `Report`
by hand states `place` and `heard`, and gives no two different reports to one
reader one place. A program that drops objects from its store makes a new `Peer`
with a new name.

## 31. A todo says what it costs a goal while it is open

**What changed.** A store held what each todo *gains* a goal, in the event
`EffectsRevised`. It now holds what each open todo *costs* a goal, in the event
`CostRevised`. The *cost* is a number from 0 to 1: what the todo leaves of the
level of the goal while nothing of the todo is done. A goal reads its level with
its open work done, times what each open todo leaves of it (`SPEC.md` §7.6). The
level of a goal that somebody writes is a `GoalRead`, which also holds what each
todo left of the goal then.

- The event `EffectsRevised`, its bounds `Closes`, `AtLeast` and `AtMost`, and
  its likelihood are deleted. So are the verbs `effects` and `migrate-work`.
- `prodrome link TODO GOAL` takes `--now`, `--done` and `--missed`.
- `prodrome cancel TODO` asks for `--why` where the todo holds a goal down:
  `no-fault` lets the goal rise, and `nobody` leaves it where it is.
- A todo whose deadline has passed can still be done. It still holds its goal
  down, so its price shows what the goal gains with it done. Before, its price
  was 1.

**What an old store reads as.** The new build does not read an `EffectsRevised`.
`prodrome list` leaves each one out, with every later event of the same todo, and
it prints a line for each one on the standard error:

```text
prodrome: left out object 1b7a12bd57958a951e8dd5e997902f6e4ef4216b8fc546d213f46769f61606d2 failed to parse: parse_literal: unknown constructor "Closes", and the 2 objects resting on it (`prodrome verify`)
```

The list is then wrong, and each write refuses, until you move the store. A store
in which no todo has effects reads as before.

**The steps.**

1. Copy the directory of the store. Keep the copy until you have looked at the
   moved store.
2. If the store can hold the form of entry 10, run `prodrome migrate-work` of
   release 0.14.0 on it first, as entry 10 says. The new verb does not read the
   links of that form, and it removes the events that `migrate-work` needs.
3. Run `prodrome migrate-costs --dry-run` with the new build. It writes nothing,
   and prints what the move changes.
4. Run `prodrome migrate-costs`.
5. Clone each other copy of the store again from the moved one. The move changes
   the names of later events. If you merge an old copy into the moved store, the
   verb refuses the store, and you go back to the copy of step 1.

The verb keeps the level that each goal has at the instant of the move. It
computes the moved store in memory first, and it writes nothing where a level
differs. A goal below 0.001 reads 0.001 afterwards. These are the lines that it
prints:

- **`made smaller GOAL`**: the gains of the open todos together were greater than
  what the goal lacks. The level now stays, and the gain of each todo gets
  smaller. Look at these goals. If a todo matters more than the new number says,
  write it again with `prodrome link TODO GOAL --done LEVEL`.
- **`changed GOAL with TODO missed`** or **`done`**: another level that reads
  otherwise. A dated todo has one fulfillment for all its goals, and it is at most
  0.98 while the todo is open, so some numbers of the old form do not fit.
- **`… so the link is dropped`**: a todo that lowers a goal or gives it nothing,
  or a goal with no level. If the work matters to the goal, give the goal a level
  with `prodrome revise`, and then link the todo.
- **`the deadline of TODO is dropped`**: the deadline was part of effects that
  move no goal now, or the todo has a level of its own that the deadline would
  change. Give it again with `prodrome revise TODO --deadline DAY`.
- **`the level of GOAL moved with time`**: a todo lowered the goal since somebody
  wrote that function, which the new form cannot say. The goal stays at its level
  now.

A todo whose deadline has passed keeps its date. Nothing of it is fulfilled, so it
leaves the goal the level now divided by the level with the todo done.

In a store with no root group, `list` prints the own value of a todo that holds a
goal down and that no todo holds down. The verb writes a new own value for such a
todo where it has a deadline: how much of it is done, as its goals need it to keep
their levels. The row of the todo can then print another number and change its
place, and the verb prints no line about it. For example, a todo with a deadline
in three weeks, no deadline in its effects, and a goal that it raises from 0.900
to 0.948 printed 0.980, and now prints 0.000. In a store with a root group, `list`
prints the price of a todo, which the own value does not give.

The store of `cli/tests/fixtures/moves-form/` holds the plan of a move of house,
which release 0.14.0 wrote. That release lists it so:

```text
12 open at 2026-06-01T12:00:00 — standing behind every writer — priced against the root move
0.708  form     Send the form
0.943  sink     Fit the sink
0.943  stove    Connect the stove
0.999  fence    Mend the fence
0.999  inspect  Book the inspection
1.000  fee      Pay the fee
1.003  dust     Do not raise dust
0.850  garden   The garden looks good
0.900  heating  The heating works
0.400  kitchen  The kitchen can be used
0.394  move     Move into the new house
0.300  permit   The permit is in hand
```

The todos `sink` and `stove` each take the kitchen from 0.40 to 0.70. The two
together take it above 1, so the move makes both smaller:

```console
$ prodrome migrate-costs --dry-run --actor ada --at 2026-06-01T12:00:00
would write 13 events and remove 8 of the old form
made smaller  kitchen  0.400 now
  sink  done 0.700 -> 0.632
  stove  done 0.700 -> 0.632
made smaller  permit  0.300 now
  fee  done 0.700 -> 0.519
  form  done 0.825 -> 0.578
garden does not rise when dust is done, so the link is dropped
nothing was written
$ prodrome migrate-costs --actor ada --at 2026-06-01T12:00:00
made smaller  kitchen  0.400 now
  sink  done 0.700 -> 0.632
  stove  done 0.700 -> 0.632
made smaller  permit  0.300 now
  fee  done 0.700 -> 0.519
  form  done 0.825 -> 0.578
garden does not rise when dust is done, so the link is dropped
wrote 13 events and removed 8 of the old form
$ prodrome list --at 2026-06-01T12:00:00
12 open at 2026-06-01T12:00:00 — standing behind every writer — priced against the root move
0.733  form     Send the form
0.760  fee      Pay the fee
0.947  sink     Fit the sink
0.947  stove    Connect the stove
0.999  fence    Mend the fence
0.999  inspect  Book the inspection
1.000  dust     Do not raise dust
0.850  garden   The garden looks good
0.900  heating  The heating works
0.400  kitchen  The kitchen can be used
0.394  move     Move into the new house
0.300  permit   The permit is in hand
$ prodrome verify
ok: 52 objects, 13 heads
```

Each of the five goals keeps its level. To say that the sink alone takes the
kitchen to 0.70, link it again. The kitchen stays at 0.40:

```console
$ prodrome link sink kitchen --done 0.7 --actor ada --at 2026-06-02T09:00:00
$ prodrome list --at 2026-06-02T12:00:00
12 open at 2026-06-02T12:00:00 — standing behind every writer — priced against the root move
0.733  form     Send the form
0.760  fee      Pay the fee
0.943  sink     Fit the sink
0.953  stove    Connect the stove
0.999  fence    Mend the fence
0.999  inspect  Book the inspection
1.000  dust     Do not raise dust
0.850  garden   The garden looks good
0.900  heating  The heating works
0.400  kitchen  The kitchen can be used
0.394  move     Move into the new house
0.300  permit   The permit is in hand
```

**A store that the verb refuses.** The verb writes nothing where the store holds a
`Sealed` or a `Woven` object, or a group record with a member whose name the move
changes (`SPEC.md` §3). Keep release 0.14.0 for such a store, or start a new store
and add its open todos. The verb also refuses a store that holds both forms, and a
store that holds a todo of another store with effects.

**A store that an application writes.** The verb reads the reference payload and
signs no event. An application that has a payload of its own, or that signs its
events, calls `prodrome::migrate::before` and `prodrome::migrate::migrate`, as
`cli/src/migrate.rs` does. It appends the events of the `Migration`, and then
removes the old ones with `prodrome::rewrite::rewrite`.

**What a program changes.**

| Before | After |
|---|---|
| `TodoEvent::EffectsRevised`, `Effects`, `Move`, `Bound`, `Outcome`, `Share` | `CostRevised` with a `Left`, and `GoalRead` |
| `work::Link` with the level with the todo done | `work::Link` also takes the level now |
| `prodrome::migrate::migrate` for the links of a goal | the function of the same name moves the effects to costs |
| `Schema::Register: Copy` | `Schema::Register: Clone`, because the name of a cost register holds its goal |
| `laws::valued(&event, register)` | `laws::valued(&event, &register)` |

The module `prodrome::migrate` and the verb `migrate-costs` are deleted in the
release after the next one.

## What did not break

- Each verb of v0.12.0 and of v0.13.0 takes the same arguments. For a store
  that v0.12.0 wrote, `list` and `show` print the same text, except for a todo
  of entry 24, and the keys of `show --json` only grow. The new verbs (`restate`, `manifest`,
  `link`, `migrate-costs`) and the new options (`--all-of`, `--weight`,
  `--offset`, `--exponent`, `--without`, `list --groups`) only add.
- A declared schema that names an event `Mean` or `Member` is refused only
  where a field of the schema is a `Term()`. No schema of v0.12.0 has such a
  field, so no schema of v0.12.0 is refused.
- The headings of `CHANGELOG.md` for 0.10.0 to 0.12.0 hold the entries of
  each release. The section `[0.13.0]` holds the changes after v0.12.0, and
  the section `[0.14.0]` holds the changes after v0.13.0.

## The rule for the next change

A change that breaks a stored form, a reading, a verb or a public call lands
with its entry on this page, in the same pull request. "Migrate, then
delete" covers each store form that the last release could write. `AGENTS.md`
states the rule.
