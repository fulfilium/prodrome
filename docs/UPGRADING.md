# Upgrading

This page tells you how to move a store, and a program, from the last
release before 0.13.0, v0.12.0 (2026-11-30), or from a commit of `main`
after it, to release 0.13.0 (2026-12-15) and to the later `main`. It lists
each breaking change, what a store written before the change reads as under
0.13.0, and the steps to move it. The pull requests #170 to #219 are the
changes that 0.13.0 holds, and #220 added this page.

A *store* is the directory of objects that Prodrome writes. A *reading* is
what a program computes from a store at an instant, such as the price of a
todo.

## In five lines

1. Copy the store directory. A copy is a backup, because a store only grows.
2. Run `prodrome verify` on the store with the new binary. If it reports an
   object that `index.json` does not list, run `prodrome manifest` (entry 2).
3. If the store holds a group that `prodrome add --all-of` wrote, and a
   commit of `main` from #200 (2026-12-10) to #212 (2026-12-12) wrote it,
   every todo of the group's tree now prices at 1. Follow entry 1.
4. Run `prodrome list` and compare it with the list that you had.
5. After you write to the store with the new binary, do not read it with
   v0.12.0 any more (entry 3).

## Which entries apply to you

| Your store was written by | Entries that apply |
|---|---|
| v0.12.0, with no group | 2, 3 and 4. Its `list`, `show` and `--json` print the same text under `main`. |
| A commit of `main` from #200 to #212, with a group | 1 to 4 |
| A commit of `main` from #213 on | 2, 3 and 4. Entry 10 too, if the store holds effects, and entry 11, if the store holds a group. |

A program that links the library also reads entries 5 to 9 and entry 11.

The check "the same text" is a run of both binaries on one generated store
of two todos, a done todo and a todo with a deadline: `list`, `show` and
`list --json` print the same bytes.

## 1. The todo tree is deleted (#213)

**What changed.** From #200 to #212, the command line priced each todo
against the *root*, the one group that no group names. In that form, each
todo that is not a group was a situation and also an action that moves
itself: doing the todo raised its own level to 1, with likelihood 1. A
todo's place in the tree of groups said what it moves.

#213 deletes this form. A plan now has two kinds of todo:

- A *situation* is a todo that the effects of another open todo name. It has
  a level, which its own price gives.
- An *action* is an open todo that is not a situation. It has *effects*: the
  situations that doing it raises or lowers, each with a bound and a
  likelihood. The new verb `prodrome effects` writes them.

One todo cannot be both. The tree form needed no effects, so a store in that
form holds none.

**What the store reads as under `main`.**

- `prodrome verify` prints `ok`. No object is refused, and no message
  appears.
- A todo that states no effects moves only itself, so its price comes from
  its own course (entry 10). The earlier `main` printed 1.000 for each todo
  that is not a group.
- A group keeps its reading, and `list` prints it after the todos that are
  not groups. The `waits on` lines of `show` and `list --groups` do not
  change.
- The old prices are not reproduced by any effects. The old price divided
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
- A rule that gives every todo a twin that moves it would write effects, and
  the prices would no longer be all 1, but they would not be the prices of
  the old form, and the twin would duplicate each todo.

**The steps.** For each todo that the tree held, decide which kind it is.

1. A todo that states a goal stays as it is. It becomes a situation when an
   action names it. Its price, which the old store gave it, is its level.
2. For a task, add an action with `prodrome add`, and write what it does
   with `prodrome effects`. The literal of `effects` is `Open(moves=(…))`,
   or `Due(deadline=…, moves=(…))` for an action with a deadline. A move is
   `(situation, Move(bound=AtLeast(level=L), likelihood=P))` for a gain, and
   `AtMost(level=L)` for a cost. The command `prodrome effects --help`
   describes the literal.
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
for each. Each task raises its goal to 1 with likelihood 1:

```console
$ prodrome add write-docs --body "write the docs" --priority 50 --actor ada --at 2026-12-12T09:00:00
$ prodrome add fix-tests --body "make the tests pass" --priority 50 --actor ada --at 2026-12-12T09:00:00
$ prodrome effects write-docs "Open(moves=(('docs', Move(bound=AtLeast(level=1.0), likelihood=1.0)),))" --actor ada --at 2026-12-12T09:00:00
$ prodrome effects fix-tests "Open(moves=(('tests', Move(bound=AtLeast(level=1.0), likelihood=1.0)),))" --actor ada --at 2026-12-12T09:00:00
$ prodrome verify
ok: 13 objects, 5 heads
$ prodrome list --at 2026-12-12T12:00:00
5 open at 2026-12-12T12:00:00 — standing behind every writer — priced against the root release
0.949  fix-tests   make the tests pass
0.949  write-docs  write the docs
0.437  docs        the docs are written
0.475  release     release 1.0
0.539  tests       the tests pass
```

The store has no effects in force, so `prodrome effects` writes a link for
each move (entry 10). The goals `docs` and `tests` read the mean of their
linked tasks and of its own reading, and each task prices by its own course.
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

To link the crates of 0.13.0, point the `Cargo.toml` of the program at the
git tag `v0.13.0`. Give each Prodrome crate the same tag, and take none from
crates.io (the crates.io registry holds 0.12.0, not 0.13.0):

```toml
[dependencies]
prodrome-data = { git = "https://github.com/fulfilium/prodrome", tag = "v0.13.0" }
prodrome-store = { git = "https://github.com/fulfilium/prodrome", tag = "v0.13.0" }
```

To link a commit of `main`, write `rev = "<commit>"` in place of
`tag = "v0.13.0"`, in each crate.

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

## 10. Each todo has its own course, and a goal reads its links

**What changed.** A todo now has a *course*: how bad it is, now, that the
todo stays open. A todo with the percent p has the course "p". A todo with a
deadline has a course that reads about 1 until its lead, falls to p at the
deadline, and reads p after the deadline. A done todo reads 1. The price of
a todo is the value of the plan with the todo's course set to done, divided
by the value as it is.

A *link* is a member of a goal's group. A goal with an *own reading*, such
as the level J that a person states for the goal directly, reads the mean of
two rows: the own reading, and one inner mean of its links. Both means have the
exponent of the group, and each row has the weight 1. The own reading keeps
half of the weight, and the links share the other half, so the number of
links does not wash out the own reading (laws 237 and 238). A goal with no
own reading reads the mean of its links. The link is a reference to the todo,
never a weight. A level above a leaf is derived from its links, and no typed
"at least" is needed (law 235).

Each link has an *offset* d, which the link writer computes from the move
that the link replaces. A move raises the goal to the level x with the
likelihood q. With the goal judged at J, the lift is `q·max(0, x − J)/(1 − J)`,
and 0 where J is 1. The offset is d = 1 − lift (law 241). A todo that reads v
reads `1 − lift·(1 − v)` to its goal. A move to a level at or below J gives
d = 1, and its todo has no gain.

`prodrome effects TODO EFFECTS` writes a link and a percent when the store
holds no effects in force. When the store holds effects in force, the verb
writes effects as before, and stage 4 of this change removes that form.
`prodrome migrate-links` moves a store that holds effects.

An application that writes moves with the library calls instead of the
command line calls `prodrome::link::write` (the crate `prodrome-reading`,
module `link`). It takes the rows of the reading (`Rows::entries()`), the
set of stores of the reading (`Rows::stores()`), the instant, the actor, the note, the todo and its `Effects`, and it gives the
events to append. The function gives the same events as the verb `effects`:
a link and a course where the rows hold no effects in force, and one
`EffectsRevised` where they hold some. An application that appends an
`EffectsRevised` itself puts effects back in force in a store that was
moved, and the whole store reads in the old form again. Call `write` in
place of the constructor `mk_effects_revised`. The functions `movers`,
`costs`, `link` and `cleared` of the same module are what `migrate-links`
calls.

**What an old store reads as.** A todo that states no effects moves only
itself, so it prices by its own course. A todo that an old `EffectsRevised`
moves keeps reading as before until you run `prodrome migrate-links`. A goal
that an earlier commit of `main` wrote as one flat mean (the judged level and
the links as rows of one `Mean`, each link with offset 0) is not a group of
this form, and it is not migrated by a verb: no release wrote it. The
reading changes as follows, for the store of `cli/tests/fixtures/effects-form/`
with a second goal `launch`, a root `program` and a second move of `docs`,
which the first commands add:

- Before the verb, `list` prints 0.529 `docs`, 0.689 `tests`, 0.500 `launch`,
  0.437 `program` and 0.400 `release`.
- After the verb, `list` prints 0.693 `docs`, 0.957 `tests`, 0.563 `launch`,
  0.322 `program` and 0.275 `release`. The numbers differ, because each goal
  now reads its own reading and its links, and each link has the offset of its
  move.

**The steps.** Copy the store. Run the verb. The verb writes, for each todo
with effects in force, a link in the goal and the todo's own course, and then
it clears the effects of each todo. The offset of each link is the d of its
move (see above). In the example, `docs` moves `release` to 1.0 with the
likelihood 1.0, and `release` is judged at 0.4, so the lift is 1 and the
offset is 0. `tests` moves `release` to 0.9 with the likelihood 1.0, so the
lift is 0.833 and the offset is 0.167. `docs` moves `launch` to 0.8 with the
likelihood 0.6, and `launch` is judged at 0.5, so the lift is 0.36 and the
offset is 0.64. A todo that has a course keeps it, also
when the course is a `Recur`, a `Curve` or a computed form, and the verb prints
how many todos kept a course. The verb does not copy the deadline of the old
effects to a course that has none, so give the deadline again with
`prodrome revise TODO --deadline DATETIME`. A todo that has no course gets the percent 0.5,
and the verb prints how many. A goal that was a leaf keeps its
price as its own reading. The verb prints counts and no titles.

```console
$ prodrome add launch --body "an application launch" --priority 50 --actor ada --at 2026-12-06T08:00:00
$ prodrome add program --body "an application program" --all-of release,launch --actor ada --at 2026-12-06T08:10:00
$ prodrome effects docs "Open(moves=(('launch', Move(bound=AtLeast(level=0.8), likelihood=0.6)), ('release', Move(bound=AtLeast(level=1.0), likelihood=1.0))))" --actor ada --at 2026-12-06T08:30:00
$ prodrome list --at 2026-12-06T12:00:00
5 open at 2026-12-06T12:00:00 — standing behind every writer — priced against the root program
0.529  docs     write the docs
0.689  tests    write the tests
0.500  launch   an application launch
0.437  program  an application program
0.400  release  an application release
$ prodrome migrate-links --actor ada --at 2026-12-06T09:00:00
moves in force 3
links written 3
todos with effects before 2
todos linked after 4
effects in force after 0
goals before 3
goals after 3
own courses kept 2
todos given the default 0.5 0
goals with an own reading 2
$ prodrome list --at 2026-12-06T12:00:00
5 open at 2026-12-06T12:00:00 — standing behind every writer — priced against the root program
0.693  docs     write the docs
0.957  tests    write the tests
0.563  launch   an application launch
0.322  program  an application program
0.275  release  an application release
$ prodrome list --groups --at 2026-12-06T12:00:00
5 open at 2026-12-06T12:00:00 — standing behind every writer — priced against the root program — each group by its rule
0.322  program  all of release, launch  [reads 0.308]
0.563    launch  all of judged 0.5, docs (offset 0.6399999999999999)  [reads 0.563]
0.693      docs  write the docs
0.275    release  all of judged 0.4, docs, tests (offset 0.16666666666666663)  [reads 0.262]
0.693      docs  write the docs
0.957      tests  write the tests
$ prodrome verify
ok: 18 objects, 5 heads
```

**A store that an earlier commit of `main` migrated.** An earlier commit of
`main` wrote a course over a todo whose price was a group and which also had
effects. The members of that group then had no group, so each one was a root,
and `list` refused to price against a root. The old members are in the history
of the store, and only the owner knows which of them to keep. To put the group
back, run `prodrome revise TODO --all-of MEMBER,MEMBER` for each todo that
lost its group. The verb adds the members to the todo as a group.

**A store that an earlier commit of `main` migrated, and a course.** An earlier
commit of `main` wrote the percent 0.5 over a course that was a `Recur`, a
`Curve` or a computed form. The old course is in the history of the store, and
only the owner knows which one to restore. To restore it, run
`prodrome revise TODO --term TERM` with the term of the old course (or
`--call`, `--priority` or `--deadline` for a simpler course), for each todo
that lost its course.

**A decision of the owner.** A link has no cost. If the store holds a move
with the bound `AtMost`, the verb refuses, and it writes nothing:
`the store holds N cost moves (AtMost), and a cost has no link: nothing was
written`. Remove the cost from its effects, or state the goal directly, and
run the verb again. The verb folds the "done" level and the likelihood
of an old move into the offset of the link. It drops the "missed" level of an
old move.

## 11. A goal keeps its own reading beside the work linked to it

**What changed.** A goal is a pair: its *own reading*, a term, and the todos
linked to it. The own reading was one number, the judged level. It can now be
any term, such as a `Curve` over a measured number, and the reading of the
goal follows it with time. The stored form uses no new constructor (SPEC §7.6),
and each group that the last release or an earlier commit of `main` wrote
with a judged level, or with no judged level, reads as before.

These verbs change:

- `prodrome revise` on a group with `--priority`, `--deadline`, `--as`,
  `--most-urgent-of`, `--call`, `--snapshot-of` or `--term` sets the own
  reading, and the members stay. Before, only `--priority` kept the members of
  a group, and each other option replaced the group by a price with no
  members. A `--term` that is itself a group still replaces the whole spec.
- `prodrome revise --all-of` on a todo that has a price and is no group keeps
  the price as the own reading. Before, the group held only the named todos.
- `prodrome effects` and `prodrome migrate-links` keep the price of a goal as a
  term. Before, they stored its level at the instant of the write. The last
  line that `migrate-links` prints is `goals with an own reading N`, in place
  of `goals with a judged row N`.
- A write to a goal that has a checklist, an outcome or two concurrent specs
  keeps its members.

These library calls change:

| Before | Now |
|---|---|
| `Group::judged() -> Option<f64>` | `Group::own() -> &Term`, which is `Absent` where the group has no own reading |
| `Group::of_judged(p, level)` | `Group::of_own(p, term)` |
| `group.judging(level)` | `group.with_own(term)` |
| `group.term_with(children)` | `group.term_with(own, children)` |
| `link::write(rows, at, …)` and `link::link(rows, at, …)` | `link::write(rows, stores, at, …)` and `link::link(rows, stores, at, …)`, where `stores` is `Rows::stores()` |
| the public field `Shape::term` | none: `Plan::reading` gives what the plan reads for a group |

A program that builds a `Reading` of the module `todo` also fills its new field
`specs`, the specs in force as their writers wrote them. A program that wrote a
new measurement of a goal with `mk_spec_revised` replaced the group and lost its
links. Call `prodrome::goal::revised` in its place. A program that showed
`Group::judged` as the level of a goal calls `prodrome::goal::levels` with the
own reading, and shows the level at the instant that it shows.

**What an old store reads as.** `prodrome verify` prints the same text. One
form reads differently: a todo whose price a writer stated as a `Mean` of one
term, or of one term and one `Mean` of references, where the term is neither a
`Flat` nor a reference and the weights are 1. No verb wrote this form, except
`--term` with that literal. The todo is now a goal. For example, in the store
of entry 10 with the price
`Mean(members=(Member(weight=1.0, term=Curve(…)),), p=-4.0)` for `launch`, an
earlier commit of `main` prints `0.859  launch` among the todos of `list`, and
this build prints `0.380  launch` after them, with the rule `all of its own
Curve(…)` in `list --groups`. The first number is the price of a todo that can
be done, and the second is the level of a goal.

A goal that lost its measurement to a link holds a fixed level. The old term
is in the history of the store, and `prodrome show TODO` prints it in the line
`spec`.

**The steps.** No store must move. To give a goal its measurement back, state
the term again. The links stay. This example continues in the store of
entry 10. The level of `launch` falls from 0.5 to 0.3 in ten days, and the goal
follows it:

```console
$ prodrome revise launch --term "Curve(points=(CurvePoint(at=datetime(2026, 12, 1), value=0.5), CurvePoint(at=datetime(2026, 12, 11), value=0.3)))" --actor ada --at 2026-12-07T09:00:00
$ prodrome list --groups --at 2026-12-07T12:00:00
5 open at 2026-12-07T12:00:00 — standing behind every writer — priced against the root program — each group by its rule
0.314  program  all of release, launch  [reads 0.295]
0.432    launch  all of its own Curve(points=(CurvePoint(at=datetime(2026, 12, 1, 0, 0, 0), value=0.5, label=''), CurvePoint(at=datetime(2026, 12, 11, 0, 0, 0), value=0.3, label=''))), docs (offset 0.6399999999999999)  [reads 0.389]
0.770      docs  write the docs
0.275    release  all of judged 0.4, docs, tests (offset 0.16666666666666663)  [reads 0.259]
0.770      docs  write the docs
0.957      tests  write the tests
```

To make a goal a plain todo again, which `prodrome revise TODO --deadline` did
before, take out its members, take away its own reading, and state its price:

```console
$ prodrome revise launch --without docs --actor ada --at 2026-12-08T09:00:00
$ prodrome revise launch --term "Absent()" --actor ada --at 2026-12-08T09:05:00
$ prodrome revise launch --deadline 2026-12-20 --actor ada --at 2026-12-08T09:10:00
$ prodrome list --groups --at 2026-12-08T12:00:00
5 open at 2026-12-08T12:00:00 — standing behind every writer — priced against the root program — each group by its rule
0.324  program  all of release, launch  [reads 0.274]
0.906    launch  an application launch
0.273    release  all of judged 0.4, docs, tests (offset 0.16666666666666663)  [reads 0.255]
0.725      docs  write the docs
0.937      tests  write the tests
$ prodrome verify
ok: 22 objects, 5 heads
```

The option `--term "Absent()"` alone, on a goal that has members, takes away
its own reading and keeps the members. This is the form that `--all-of` wrote
before for a todo with a price.

## What did not break

- Each verb of v0.12.0 takes the same arguments, and it prints the same text
  for a store that v0.12.0 wrote. The new verbs (`restate`, `manifest`,
  `effects`) and the new options (`--all-of`, `--weight`, `--offset`,
  `--exponent`, `--without`, `list --groups`) only add.
- A declared schema that names an event `Mean` or `Member` is refused only
  where a field of the schema is a `Term()`. No schema of v0.12.0 has such a
  field, so no schema of v0.12.0 is refused.
- The headings of `CHANGELOG.md` for 0.10.0 to 0.12.0 hold the entries of
  each release. The section `[0.13.0]` holds the changes after v0.12.0.

## The rule for the next change

A change that breaks a stored form, a reading, a verb or a public call lands
with its entry on this page, in the same pull request. "Migrate, then
delete" covers each store form that the last release could write. `AGENTS.md`
states the rule.
