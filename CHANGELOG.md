# Changelog

All notable changes to this project are documented here. The format is
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html) for its
API. THE STORED BYTES ARE A SEPARATE PROMISE and a stricter one: a shipped
constructor's fields never change, in any release.

## [Unreleased]

### Added: the exchange of two holders of one store

- **`exchange::Peer` is what one holder of a store knows about another.**
  `tell` gives the letter that the holder owes, or none, up to a size that the
  caller gives. `hear` takes a report, and `reached` answers which objects the
  other has reported. The letters can be lost, repeated and reordered (SPEC
  §3, "An exchange", laws 267 to 270). The sharing guide shows two programs
  that exchange a store.
- **A report can be signed.** `Letter::sign` signs it for one reader, and only
  `SignedReport::open` gives it back, with the key that signed (law 271).
- **`Secret::sign_bytes` and `PublicKey::verifies` sign and check bytes that
  are no object**, under a word of their own (law 273). A stored `Signed` does
  not change.
- **`dag::read_text` and `Dag::from_texts` read a stranger's texts.** They
  compute each name, and take an object only in its canonical form (law 272).
  `Dag::print` gives the print of an object that the DAG holds.
- **`Proof::grow` adds objects to a proof** without making it again, from the
  answer of `Dag::grow` (law 274). `Dag::grow` and `Dag::holds` are documented.
- **`Secret::expose_seed` gives the seed to store**, `Secret` is `Clone`, a
  public key and a signature are literals, and `Datetime::EPOCH` is the start of
  1970 as a value.

### Changed: a page refuses a stranger's text that is not canonical

- **Breaking: a page that is opened on a stranger's texts takes an object only
  in its canonical print.** A text with one more space or a comment is no
  object there. `fromKeeper` reads as before. See `docs/UPGRADING.md`, entry
  16.

### Changed: what many todos do for their goals is one reading

- **Breaking: `Plan::moved_with` takes the todos to read and answers for each
  of them, by candidate of its effects.** A caller that lists many todos
  built the groups and the state of the set again for each todo. It now builds
  them once (SPEC §7.6, law 266). A caller with one todo passes `[entry]`.
  Where two writers revised the effects, the answer holds both candidates. See
  `docs/UPGRADING.md`, entry 15.
- **Breaking: `Moved` has the new field `left`,** the level that a goal reads
  just after the deadline where nothing more is done.

### Added: a page writes a snapshot

- **Each class of a page has `snapshot(genesis)`.** It writes the stored
  `Snapshot` that the store on disk writes, and answers `{hash, objects}`, as
  `append` does. After it, `since` lists one name for the genesis in `hold`,
  unless the genesis holds a husk (SPEC §9, law 265).
- **`MemoryStore::snapshot` writes one in a replica in memory.**

### Changed: the SPEC answers the questions of a second author

- **`SPEC.md` states the rules that a second author had to guess.** Among them
  are the bounds and the defaults of each field, the rules of `verify` outside
  the history, the definition of a loop at an instant, and the instants at which
  a window is sampled. The members of a group are distinct todos.
  `conformance/haskell/QUESTIONS.md` holds the seven questions that stay open.
  No stored byte and no answer of the library changes.

### Changed: a page takes a stranger's texts without names

- **Breaking: the constructors of a page for a stranger take a JSON list of
  texts.** The module computes the name of each text (SPEC §9, law 263). A
  text that is no object changes no reading. `fromKeeper` takes its rows as
  before. See `docs/UPGRADING.md`, entry 13.
- **Breaking: `since` of a page answers `{hold, unsendable, since, excluded}`**,
  and `since` holds each object as `{hash, text}` (law 264). A page that holds
  husks can send its sendable part to a stranger.
- **`Dag::lack` computes what a history tells a side that lists names**, with
  the new type `Lack`.
- **Breaking: `Replica::of`, `at`, `composed` and `declared` take an
  `Opening`.** `of` and `at` cannot fail.
- **Fixed: one row with an invalid name made every reading of a page refuse,
  and a false row that came first under a name hid the true row.**

### Changed: a row names an entry register in conflict

- **The `conflicts` of a row holds each register of the todo that two or more
  writes hold, an entry register among them** (SPEC section 6, law 6). Its
  name is `entry:` and the id of the entry in lowercase hex. `prodrome show`
  prints the line `conflict:entry:<id>` with the names of the writes, and the
  `registers` of a reading in the wasm holds the register under the same name.
  Before this change a row had no sign of such a conflict. No stored byte
  changes.
- **`Kind::Entry(Hash)` names the register of an entry**, so
  `Product::registers` and `Product::conflicts` of a todo hold it, and
  `Write::kind` gives it for an entry revision. `Registers::entry_conflicts`
  is removed. `Kind::ALL` is now `Kind::FIXED`, the four registers that each
  todo has. `Kind::as_str` is replaced by `Display`. `Json::register` of
  `prodrome-wasm-exports` returns a `Cow<str>`. See entry 14 of
  `docs/UPGRADING.md`.

### Added: a second implementation, in Haskell

- **`conformance/haskell/` holds an executable definition of the library.** Its
  author wrote it from `SPEC.md` without reading the Rust code. It checks every
  vector file, and it compares its answers with those of the `prodrome` binary
  on random stores. Its `QUESTIONS.md` lists what the SPEC leaves open, and its
  `DIFFERENCES.md` lists where the two programs disagree. No stored byte and no
  answer of the library changes.

### Added: a new copy takes what it shows first

- **`Lacking::wanted_first` gives the objects of a pull in the order that a
  host wants them.** The host gives names, in order. The list is what the
  first name rests on, then what each later name rests on less what is already
  listed, and then every other object in the linear order. It is a permutation
  of `Lacking::lacking`, and each prefix is closed under parents, so
  `pieces::cut` divides it and `Lacking::record_with` records each piece (SPEC
  laws 258 to 261).

### Added: a book on how much work matters

- **`docs/book/` teaches a person to put numbers on their own work.** Its nine
  chapters start from situations in ordinary life. They describe the level of
  a goal, the share that a todo closes, groups, curves over time, prices, how
  to find a number, how to correct one, and two copies of one store. The test
  `cli/tests/book.rs` runs each command of the book, compares each output, and
  draws each curve again with the evaluation of the library.
- **The book replaces Part II of `docs/guide.md` and two sections of
  `README.md`.** The guide keeps the numbers of its other sections.

### Added: the account of a level

- **`Plan::account_with` says how the level of a todo came about.** It gives
  the reading of the function of the todo, and then each todo that was done,
  was missed or recurs and changed the level, with the level after each. The
  account of a group holds the account of each member. The level of an account
  is `Plan::level` (SPEC §7.6, law 257). The new public types are `Accounted`,
  `Account`, `Happened` and `Cause`, and `Objective::account` gives the account
  of one situation.

### Added: the level of a situation over an interval

- **`Objective::reading_series` and `Plan::level_series_with` give a level
  over `[from, to]` as knots.** Each knot is the reading at its instant, so
  finished and planned work, deadlines and judgments show in the line. The
  knots are exact where each term that the reading reads is exact and no
  action that recurs closes a share of a situation (SPEC §7.6, law 256).
  `Plan::level_series_with` takes the set of todos that are done now, so a
  reader can draw a goal with a todo done beside the same goal left alone. The
  two lines give the levels of `Plan::moved_with` and the price of the todo
  (law 262).

### Added: a replica can be held twice

- **`Replica<E>` of `prodrome-wasm-exports` is `Clone`.** A clone holds the
  same set and reads it without reading a print again, and a write to either
  is not seen by the other (SPEC law 255). A program that keeps a replica and
  also makes a `SideReplica` of it does not print and parse the objects again.
- **`MemoryStore<E>` is `Clone`.** The copy holds the same prints and objects,
  and writes into the same genesis.

### Added: the parts of a link

- **A writer of several links can use the checks of one link.**
  `work::checked_share` gives a link with its level as a share, with each
  refusal that concerns one link. `work::open_todo` gives an open todo with
  its one value of effects. `work::link` is built from the two, and its
  behaviour does not change.
- **Two edits of effects.** `Effects::without_goals` removes the moves of
  some goals. `Effects::without_deadline` removes the deadline, and each goal
  keeps what the todo does for it once it is done.

## [0.14.0] - 2026-12-22

This release holds the changes of the pull requests #223 to #254. A plan
computes the level of a goal from the work of its todos, a link is stored in
the effects of its todo, and each todo prices by its own course. A read takes
a literal by move. `docs/UPGRADING.md` lists what a store that v0.13.0 or a
commit of `main` wrote reads as now, and the steps to move it. Each entry
below that says BREAKING names its entry on that page.

### Changed: BREAKING: the plan computes the level of a goal from the work of its todos

- **A goal keeps its own reading, a todo keeps the work that it does, and
  the plan computes the level.** The level of a goal starts from the reading
  that its spec states. Each todo whose effects raise the goal closes a part
  of what is missing to 1, from the latest judgment of the goal on. A
  *judgment* is a write of the spec of the goal, also where it writes the
  same level again (SPEC §7.6, laws 210 to 220, 244 to 250, 253 and 254). Before, the
  greatest done level was a floor, and it won over every missed level and
  every cost. A missed level and a cost now take the goal down at their
  instant, and later work gains from there (laws 166, 170, 249 and 250).
- **A link holds the share of the shortfall that the todo closes.** The
  shortfall is `1 − level`. The new bound `Closes(share)` of a move holds the
  share, a float in `(0, 1]`. A person says a level, and `prodrome link` turns
  it into the share once, against the level that the goal has at the write (law
  244). So no later write changes what a link means: not a judgment at the
  present level (law 254), and not a new link or a new deadline of the todo (law
  253). `AtLeast(level)` stays a floor, as in 0.13.0. `conformance/effects.py`
  gets five rows for `Closes`, and no other row changes.
- **Finished work counts until the next judgment.** A todo that was completed
  gives its gain to the goal with no write on the goal. A deadline that passed
  with the todo not done takes the goal to the missed level, also where the
  todo is closed later. A later judgment of the goal ends both (law
  245). A todo that was cancelled before its deadline changes nothing. A goal
  that is completed or cancelled reads 1, and no work moves it (law 248).
- **Each todo has one rule, whatever the rest of the store holds.** An open
  todo that is not a group, and that no other todo moves, raises itself to 1,
  beside its effects where it has any. Before, the first effects in a store
  changed how each todo of the store priced.
- **The command line prints the level of a goal.** Where a row of `list` has
  no price, its number is the level that `Plan::level` gives. `show` prints
  the line `level`, and a row of `--json` has the key `level`, where the work
  of other todos changes the level of the todo (law 207).
- **There is one reading of a gain.** `Objective` holds the `Anchors`, which
  `Plan::read_with` and `Plan::gaps_with` read from the stores.
- `docs/UPGRADING.md` entry 11 lists what a store reads as and the calls that
  changed. Each stored event keeps its bytes. A build before this
  change cannot parse an `EffectsRevised` that holds `Closes`.

### Added: answers kept by the heads they read

- **`prodrome::answers`.** A table of answers of named pure functions. An
  answer is keyed by a function name, the name of the arguments and the tips
  of the history that the function read (law 242). The table is a
  `memo::Cache`. `Answers::newest` gives the answers that no other answer's
  history strictly contains, whatever the order of arrival (law 243).
  Nothing that a store holds changes.

### Changed: BREAKING: a link is written in the effects of its todo, and a group holds parts only

- **A goal no longer holds its links.** An earlier commit of `main` stored a
  goal with links as the mean of a judged level and of one mean of its links.
  No release wrote that form, and no release holds the verb `migrate-links`.
  Only commits of `main` after 0.13.0 wrote it. `Group` loses the judged level
  (`judged`, `of_judged`, `judging`), and it holds parts only. The module
  `prodrome::link` is deleted.
- **New verb `prodrome link TODO GOAL --done LEVEL [--missed LEVEL]`.** It
  writes the effects of the todo and nothing on the goal (law 251). It refuses
  a link with no level or with a level that is not above the level that the goal
  has, a link from or to a group, and a link from a todo that is not open or
  whose deadline passed. The effects of a linked todo hold its deadline, and
  the todo keeps a function only where the function says more than open, done
  and missed. `prodrome::work::link` is the library call.
- **`show` prints what a todo does for each goal, in levels.** The line `works
  for` gives the level of the goal now, its level with the todo done now, and
  its missed level where the todo has a deadline. `Plan::moved_with` is the
  library call. `show --json` does not change.
- **New verb `prodrome migrate-work`, in the place of `migrate-links`.** It
  moves a store from the earlier form to the effects of the todos (law 252).
  A link with the offset d becomes the share 1 − d. A link with the offset 1
  closes nothing, so the verb leaves it out and prints it. A link with the
  offset 0 needs a level from the owner of the store.
  `prodrome::migrate::migrate` is the library call, generic over the payload. It
  gives the events and writes nothing, so an application that signs its events,
  or that has a payload of its own, appends them itself.
  `docs/UPGRADING.md` entry 10 gives the steps.
- `prodrome effects` writes the effects that it is given, in each store.
- `prodrome revise --priority` on a group replaces its function, as it did in
  0.13.0.
- `Effects::situations` gives the goals that a todo works for.

### Changed: BREAKING: each todo has its own course

- **A todo prices by its own course.** A plain todo with the percent p reads
  p until it is done, a todo with a deadline reads about 1 until its lead,
  falls to p at the deadline and reads p after it, and a done todo reads 1.
  A store with no effects in force prices each todo by its course, where
  0.13.0 priced each todo at 1 (laws 230 to 233).
- `Action::raising` builds the action that raises one todo to done.
- `docs/UPGRADING.md` entry 11 says what a store of 0.13.0 reads as. No stored
  byte changes.

### Fixed: the command line writes authored todos

- The verbs that write a todo (`revise`, `effects`, `done` and the others) now
  accept a todo that content records alone make, as `show` reads it. They
  refused it with exit status 3.

### Changed: BREAKING: a read takes a literal by move, and a DAG's nodes share their events

- **A read of a literal takes the value by move.** `Literal::from_value`,
  `Literal::from_field`, `Schema::from_value`, `Husking::read_dropped`,
  `Slot::from_value` and `codec::text` take a `Value`, where they took a
  `&Value`. A string of the value becomes the string of the result, and no
  read copies it. A caller that needs the value afterwards clones it first.
  `Record::from_call` and `Sum::from_arm` take a `&mut Call` and remove each
  field that they read, so a second read of one field finds it missing.
  `Fields` holds its call, `Fields::get` takes `&mut self`, and the `parse`
  of a `Body` takes `&mut Fields`. The helpers of `payload` (`required`,
  `string_field`, `tuple_field` and the others) take a `&mut Call` and answer
  an owned value. `Term::from_value` and `Body::from_value` still read a
  `&Value`: a term read builds new terms, so it copies no string of a body.
- **An envelope holds its event in an `Arc`.** The fields `event` of
  `Envelope::Sealed`, `Envelope::Woven` and `Change` hold an `Arc<E>`.
  `Envelope::shared_event` gives the `Arc`, `Envelope::event` still gives
  `&E`, and `mk_sealed`, `mk_woven` and `mk_change` still take the event by
  value. A `Node` holds the same `Arc` as the DAG, so `Dag::nodes` clones no
  event, and the fold gives each `Stamp` that `Arc`. `Node::into_event` and
  `Envelope::into_event` give an `Arc<E>`. A composed schema's
  `Node::left` and `Node::right` still copy the event of their side.
- On a generated store of 23,901 objects with bodies of 8.6 kB, `Dag::nodes`
  takes 12 to 16 ms where it took 80 to 90 ms. The `sync` bench does not
  change, because its events are small and its first read is the parse of
  the prints. No stored byte and no law changes. `docs/UPGRADING.md`, entry
  9, lists the calls.

### Changed: `observe` reads a term from the instant that it asks about

- **`fpl::onward(term, from)` cuts a closed term to the instants from
  `from` on.** The result reads as the term at each instant at or after
  `from` (SPEC §7, "From an instant on", law 229). It leaves out each piece
  of a `Piecewise` that no such instant reads, and it does not visit a piece
  that it leaves out. `observe::next_change`, `next_change_before`,
  `observed`, `linked_next_change`, `linked_next_change_before` and
  `linked_observed` cut the term first. A term that keeps a long history of
  past pieces now costs these functions what its present and future cost.
  The bench `cargo bench -p prodrome-core --bench observe_history` shows a
  group of ten children with 60 rewrites each: `observed` falls from about
  12 ms to 0.15 ms, and the bound search from about 145 ms to 0.36 ms.
- A past piece off the exact fragment no longer makes an answer a bound. So
  `observed` gives a schedule, and `next_change` gives an exact answer, for
  a term whose pieces from `now` on are all on the exact fragment. Each such
  answer is the next step of the value (law 38). No stored byte changes, and
  the hash of a term does not change.

### Added: `rewrite` moves the objects of a store in place

- **`prodrome_store::rewrite::rewrite(store, plan, map, sign)` rewrites a
  store once, under its lock.** A `Plan` keeps, leaves out, or writes again
  each object. The rewrite renames only the objects that must change: the
  objects that the plan writes again, and each object that rests on one of
  them. Every other object keeps its bytes, its name and its signatures. A
  signature by a key in `Signers` is made again over the new name, and a
  signature by another key is not. A husk stays a husk, and its whole is never
  placed. The answer, `Moved`, gives for each object that the store held its
  new name, or that it is left out. `dry_run` gives the same answer and
  writes nothing (SPEC §3, "`rewrite`", laws 221 to 228). The rewrite is the
  piece that an application uses to move an old stored form to a new one.
- **`Schema::filled` gives the filler of a husk's dropped parts.** The
  default answers the event itself, which is right for a schema with no
  husks. A schema that implements `Husking` answers it, as it answers
  `Schema::husk`. `Slot::filled` of `prodrome-slot` does this for a slot. No
  stored byte changes.

### Fixed: a replica in a page writes over objects that its schema reads with a loss

- **A write of a replica in a page no longer prints an admitted object
  again.** A schema's reader can keep less than a print holds, for example
  where it reads an old field as a default. The print of such an object
  then has another hash than the name of the bytes that the replica
  admitted. The first `append` or `sign` of the replica printed each object
  of its history again, so it refused with "object X hashes to Y, tampered
  or corrupt", and every later write to that replica refused too. The
  replica now keeps each print as the page sent it until its first write,
  and that write receives the history from those bytes (SPEC law 209). No
  stored byte and no public call changes.

### Fixed: `Completes:` accepts a row that the store holds only as a content record

- **A `Completes:` line can name an item whose first event is a content
  record.** The check used to refuse such an id, because it looked only for
  a `Created` event. A todo exists from its first event (law 87), so the check
  now reads a `Created` or a content record as the item. No stored byte
  changes.

### Added: a Rust example in the README that CI runs

- **`README.md` shows a Rust program that opens a store, writes three
  events and reads the rows.** The documentation tests of `prodrome-core`
  compile and run it. No stored byte and no API changes.

### Added: the price of a row in `list --json`

- **`list --json` and `show --json` give the price of each row at full
  precision.** Where the store has one root, each row adds the key `price`:
  the number of the price column of `list`, which the text rounds to three
  places, or `null` where the column holds `∅` or `—`. The key `value` is
  the row's own reading, and it differs from `price` where a plan prices the
  row against the root. A store with no root adds no key, and `value` is
  then the number of the column. The WebAssembly module's row does not change
  (SPEC law 207). No stored byte changes.

### Added: the effects in force in `show`

- **`show` and `show --json` give the effects in force of a todo.** The line
  `effects` of `show` gives each candidate of the effects register as the
  literal that `prodrome effects` takes, so a program can compare it with the
  effects that it wants and write only when they differ. A todo that no
  `EffectsRevised` wrote has no line. `show --json` adds the key `effects`,
  the array of those literals, and it holds `Open(moves=())` for such a todo.
  The rows of `list --json` do not change (SPEC law 208). No stored byte
  changes.

### Added: the gaps of an objective, from the reading's plan

- **`Plan::gaps_with(set, objective, now, moves, against, step)` gives the
  pull and the cover of each situation, by its todo.** It reads the same
  stores, moves and objective as `Plan::read_with`, and it returns a
  `BTreeMap<Located, Gap>` from one call of `Objective::gaps` under the empty
  plan. A reader of the `reading` crate no longer builds a kernel objective to
  get the gaps. `Plan::read_with` does not compute them, so a reader that
  needs only prices pays nothing for them. `groups::Gap` and `groups::Step`
  are the kernel types of the same names. No price, no reading and no stored
  byte changes.

### Added: the other new public items

- **The module `prodrome::work`** reads and writes the work of a todo: `link`,
  `linked`, `ended`, `spent`, `Link`, `Function` and `Refused`.
- **`fpl::plan`** adds `Anchors`, the history that a level reads,
  `Fulfillment`, how much of an action is done, `Share`, and `Unshared`. It
  adds the functions `factor`, `share` and `linked_level`,
  `Action::and_raising` and `Actions::moves`.
- **`reading::groups`** adds `Plan::share_with`, the share of a link, and
  `Moved`, the answer of `Plan::moved_with`.
- **Smaller items.** `Schedule::onward` cuts a schedule to the instants from
  one instant on. `Group::with_exponent` gives a group a new exponent.
  `Call::take` removes one field of a call and answers its value.
- A new field can break a caller: `Objective` takes `anchors`, the row
  `todo::Reading` takes `judged`, and `Bound` has the new variant `Closes`.
  `docs/UPGRADING.md` entry 11 lists them. No stored byte changes here.

## [0.13.0] - 2026-12-15

This release holds the changes of the pull requests #170 to #220. A plan
prices an open todo by its effects, and it reads a set of stores under any
objective. A todo carries effects and entries. A replica leaves out the
objects that a remote refused. The viewer, `typst/` and `typst-wasm/` are
removed. `docs/UPGRADING.md` lists each breaking change, what a store that
v0.12.0 or a commit of `main` wrote reads as now, and the steps to move it.
Each entry below that says BREAKING, or that lists calls that no longer
compile, names its entry on that page.

### Added: the upgrade page, and a rule that keeps it

- **`docs/UPGRADING.md` lists each breaking change since v0.12.0.** For each
  change it says what changed, what a store that v0.12.0, or a commit of
  `main` after it, wrote reads as under `main`, and the steps to move the
  store. The first entry is the deleted todo tree. A store that a commit
  from 2026-12-10 to 2026-12-12 wrote holds groups and no effects, so each
  todo of it prices at 1. No verb can move it, because each todo needs a
  decision (a goal, or a task, and what the task raises). The page gives a
  three-todo store before and after, with the commands, and the test
  `cli/tests/upgrading.rs` runs them on a fixture store that the build before
  the deletion wrote. The test shares the reader of `console` blocks with
  `cli/tests/guide.rs` (`cli/tests/console/mod.rs`). `AGENTS.md` and
  `CONTRIBUTING.md` now require an entry on the page in the pull request of
  each breaking change, and say that "migrate, then delete" covers each store
  form that the last release could write. No reading and no stored byte
  changes.

### Added: the gaps of a plan show where actions are missing

- **`Objective::gaps(plan, step)` gives the pull and the cover of each
  situation.** The pull is the value of the plan with the level of the
  situation raised by `step` from now on, divided by the value of the plan.
  The cover is the share of that step that the gains of the actions already
  claim, by their likelihoods. A situation with a high pull and a low cover
  needs actions that no one wrote down. `Step::DEFAULT` is 0.2. The gaps and
  `prices_of` read the levels and the value of the plan once, through one
  shared helper (laws 202 to 206). No price and no stored byte changes.

### Changed: the next change before a horizon makes one probe at the horizon

- **`observe::next_change_before` tests the horizon first, off the exact
  fragment.** When a horizon cuts the search, the search now evaluates the
  enclosure once up to the horizon. If the term holds one value there, the
  answer is the horizon. Before, the search also evaluated the enclosure at
  1 µs, 2 µs, 4 µs and so on up to the horizon. Every answer is the same as
  before (law 200), and no stored byte changes. On generated rows, 150 terms
  of the shape conjunction of two decays take 0.7 ms where they took 10 ms.

### Added: a replica does not believe the objects that the remote refused

- **A row of the objects that a page sends can carry `refused`, the
  remote's words.** The row is `{hash, text, refused}`, and a row without
  `refused` is as before. A replica in a page keeps a refused object, and
  every reading leaves out the object and the objects that rest on it, as it
  leaves out a print that is no object. So an application that reads the
  replica draws the item as it was before the refused write. Each reading
  names the refused object once, in `excluded`, with the words `was refused
  by the remote: ` and the remote's words, and beside it the objects that
  rest on it (law 201). `verify` and the reading of several stores
  (`join`) name it the same way.
- **`Dag::refuse` is new, and `Excluded::why` is an `Absent`.** The new
  `Dag::refuse(refused)` leaves each named object out of the history, with
  the remote's words. It is the one function that every reading of a
  replica passes through. BREAKING: `Excluded::why` was an
  `Option<Unread>`, and it is now the enum `Absent`, with the cases
  `NotHeld` (was `None`), `Unread(why)` (was `Some(why)`) and
  `Refused(words)`. `verify` of a page does not report a refused object,
  since the bytes of the object are sound. No stored byte changes, and no
  row without `refused` reads differently. `docs/UPGRADING.md` (entry 6)
  lists the change of call.

### Added: a horizon for the next change

- **`observe::next_change_before` and `observe::linked_next_change_before`
  take a horizon.** A caller that keeps the earlier of many answers passes
  the instant of the answer that it holds, and the search off the exact
  fragment stops there and does not look up to 2^55 µs ahead. An answer
  before the horizon is the answer without a horizon. Any other answer is not
  before the horizon and not after the answer without a horizon. With `None`
  the functions answer as `next_change` and `linked_next_change`, which now
  call them. The new `NextChange::sooner` is the earlier of two answers, and
  it keeps `exact` where the two answers name one instant (law 200). No
  stored byte and no answer without a horizon changes.

### Changed: the plan prices all open actions in one pass

- **The time to read the prices of a plan grows with the number of open
  actions, and no longer with its square.** `Objective::prices_of(plan,
  lefts)` gives the price of each set of actions of `lefts` under `plan`. It
  evaluates `value(plan)` once and reads the level of each situation once for
  all the sets, and for each set it adjusts only the situations that the set
  moves. Each price is, bit for bit, the price that `price_of` gave before
  (law 199). `Objective::price_of` and `Objective::price` call the same code
  with one set, and `Plan::read_with` uses one batch for all open todos. No
  stored byte and no observable value changes. The bench
  `cargo bench -p prodrome-core --bench plan_read` reads a generated store of
  150, 600 and 1000 open actions on 8 situations.

### Changed: the plan reads a set of stores, priced under any objective

- **BREAKING: `groups::Plan::read` is removed.** The new function
  `Plan::read_with(set, objective, now, moves, against)` reads the rows of
  every store of a set, the set of stores of `view::stores_with`, and the
  situations of each store. It prices each action of each store under the
  group `objective`, a group of any store. A caller with one store passes the
  root of the store as the objective. `Plan::read_unpriced` gives the
  readings of the groups and no price, for a store that has no one root.
  `groups::moved` is replaced by `Moves::of`, and `Plan::lacks` names each
  member that the set of stores does not hold. `docs/UPGRADING.md` (entry 7)
  lists the changed calls.
- **BREAKING: the store of `plan::Key` is a sum.** The key of a situation or
  an action was a pair of an option and a name, and `None` meant both "this
  store" and "the legacy chain". The key is now a `Node`: a `Prodrome`, which
  is a genesis or the legacy chain, and a key. A `Ref` in a tree names the
  legacy chain, and a `RefIn` names the genesis that it holds. `Objective`
  has the new field `envs`, the environment of each prodrome that holds a
  situation.
- **A group can name a todo of another store.** `Edge::member` is a
  `Referent`: a todo of the store of the group, or a todo of another store.
  `Group::of_term` accepts a `RefIn` member, and it no longer refuses the
  term. The types of `Groups`, `Root`, `Shape` and `Plan` name a todo by its
  store and its id, and `context::context` takes the store that it reads.
- Laws 194 to 198 are new. No stored byte changes, because a `RefIn` is a
  constructor that stores already hold, and no store needs a migration.

### Removed: the todo tree as a form of the plan

- **A plan has one form: the situations that a program states, and the actions
  that the effects of the other todos give.** `plan::leaves`, `plan::Leaf` and
  `plan::Against` are deleted, and so are `groups::Moves` and `Shape::leaves`.
  `Objective::price` and `Objective::price_of` take no base: the price is the
  value of the plan divided by the expected value of the plan with the action
  done now. `groups::Plan::read` takes the set of the todos that are
  situations, and the new function `groups::moved` gives the todos that the
  effects in force of the open todos move.
- **The command line states effects.** The new verb `prodrome effects ID
  EFFECTS` appends an `EffectsRevised` that holds the literal EFFECTS.
  `plan_of` of the command line reads the plan with the situations that
  `moved` gives. `list` and `show` give a price to each open todo that is not
  a group and not moved by the effects of another todo, and a todo with no
  price comes after the priced todos in the order that it has without a price.
  A todo that states no effects moves nothing and has the price 1. A store
  that a commit of `main` from 2026-12-10 to 2026-12-12 wrote has groups and
  no effects, so each todo of it prices at 1. `docs/UPGRADING.md` (entry 1)
  shows how to move such a store, with the commands.
- **Laws 149, 150 and 160 are retired.** Law 165 holds the bounds of a price
  that laws 149 and 150 held, and law 173 states the price of a store. Laws
  157, 164, 165, 169, 172 and 173 name no base. No stored byte changes. No
  release wrote the tree form, but a commit of `main` did, and its store
  needs the steps of `docs/UPGRADING.md`.

### Changed: the plan prices an action by its effects

- **A move of an action has a bound and a likelihood.** In `prodrome_fpl::plan`,
  `Action::Open` holds a `Move` for each situation, and `Action::Due` holds an
  `Outcome` for each situation, both of the types of `prodrome-data` that the
  effects register stores. The type `plan::Outcome` and its constructor
  `Outcome::new` of the kernel are removed. `plan` re-exports `Move`, `Bound`,
  `Outcome`, `mk_outcome`, `Level` and `Likelihood`.
- **A cost joins the ceiling.** In the level of a situation, an `AtMost` move
  that is done joins the `Least` of the ceiling, as a missed deadline does, and
  an `AtLeast` move joins the floor. A floor wins over every cap.
- **An action has worlds.** The moves of one action fail together, so each
  action has one world for each distinct likelihood of its moves, and one world
  where no move holds. `plan::World` says which moves hold, and
  `Objective::value_in`, `level_in` and `reading_in` read a plan in a world.
  `Objective::expected` gives the expected value of a plan over the worlds of
  some actions. `price_of` divides by it.
- **`groups::Plan::read` takes the moves and the base.** `Moves::Own` is the
  todo tree: each open todo moves itself, and no price changes. `Moves::Stated`
  takes the set of todos that are situations, and it prices each other open
  todo by the effects in force of its register. A todo with several candidate
  effects prices as the least price over its candidates.
- Laws 169 to 173 are new, and laws 161, 162, 163, 164, 165 and 166 are restated
  for bounds, likelihoods and worlds. No stored byte changes.

### Added: the entries of a todo and their context

- **The new kind `EntryRevised(todo, at, actor, entry, kind, words, state,
  note)` of the todo schema stores one entry on a todo.** A group is a todo,
  so a group carries entries. The field `entry` is the id of the entry, 64
  lowercase hex digits. The field `kind` is `note`, `decision` or `rule`. The
  field `words` is Typst markup source, and the parse refuses blank words. The
  field `state` is `in_force` or `retired`. A later `EntryRevised` with the
  same `todo` and `entry` revises or retires the entry. NEW STORED
  CONSTRUCTOR: `EntryRevised`. No constructor that a release holds changes,
  and every existing conformance vector keeps its bytes.
- **A todo has one register for each of its entries.** `Registers::entries`
  holds the frontier of each entry by its id. An `EntryRevised` writes the
  register of its entry only. `Registers::entries_in_force` gives the
  candidates that leave an entry in force, and `Registers::entry_conflicts`
  names the entries with two or more heads. The register is not a `Kind`,
  because a `Kind` is `Copy` and names a register that every todo has, and a
  todo has any number of entries. So `Schema::writes` of an `EntryRevised`
  names no register, and `Product::conflicts` does not list the entries. No
  fold of the environment, the specs, the content or the function reads the
  entry registers, so no reading and no price changes (laws 190 to 192).
- **`prodrome::context::context` reads the entries on the groups above a
  todo.** The function walks up from the todo through the groups that name
  it and through the situations that its effects move, reads each ancestor
  once at its least distance, and lists the entries in force nearest first.
  `prodrome::context::cut` keeps the longest prefix whose words fit in a
  budget of bytes (law 193). `Effects::situations` lists the situations that
  an effects value moves.
- **`MarkupSource` is in `prodrome-todo` without the feature `reference`.**
  `prodrome::reference::MarkupSource` is still the same type at the same
  path. The new trait `Word` holds the words of a closed set, and
  `EntryKind`, `EntryState` and `NoteSite` implement it. For `NoteSite`,
  `NoteSite::parse(text)` becomes `NoteSite::parse("Note.on", text)`,
  `NoteSite::as_str` is the method of `Word`, and `NoteSite::ALL` is a slice.
  The stored form of a note does not change.
- **The vector file `conformance/entries.py` holds the rows of the print and of
  the fold of the new kind.** The vector vocabulary has the new constructors
  `EntryVectors`, `EntryPrint`, `EntryFold` and `EntryWrite`.

### Added: the effects register of a todo

- **The new kind `EffectsRevised(todo, at, actor, effects, note)` of the todo
  schema stores what doing a todo does.** The field `effects` is `Open(moves)`
  or `Due(deadline, moves)`. Each move names one situation, which is a todo,
  with a bound, `AtLeast(level)` for a gain or `AtMost(level)` for a cost,
  and a likelihood in `(0, 1]`. In a `Due`, each move is an `Outcome(done,
  missed)`, where `missed` is the level of the situation after the deadline
  if the todo is not done. The print writes the bound and the likelihood of
  every move, the likelihood 1 included. NEW STORED CONSTRUCTORS: `EffectsRevised`,
  `Open`, `Due`, `Move`, `AtLeast`, `AtMost` and `Outcome`. No constructor
  that a release holds changes, and every existing conformance vector keeps its bytes.
- **The todo schema has a fourth register, `effects`.** `Registers::effects` is a
  frontier, as `spec` is, and `Kind::Effects` names it. An `EffectsRevised`
  writes it, and no other kind does. A todo that no `EffectsRevised` wrote reads
  the one candidate `Open(moves=())`. `Registers::effects_in_force` gives the
  candidates, and `todo::Reading::effects` shows them in a row of `view::entries`,
  as one candidate or as the candidates of a conflict. No fold of the
  environment, the specs, the content or the function reads the register, so
  no reading and no price changes (laws 167 and 168).
- **`Level` and the new type `Likelihood` are in `prodrome-data`, in `data/src/level.rs`.**
  `Level` was in `prodrome-fpl`, and `prodrome_fpl::plan::Level` is the same
  type at the same path. `prodrome-data` is the lowest crate that
  `prodrome-todo` and `prodrome-fpl` both depend on, and it defines the
  literal codec that stores them. `Move`, `Bound`, `Outcome` and `mk_outcome`
  are in `data/src/moves.rs` and are re-exported by `prodrome::event`.
- **`BTreeMap<K, V>` is a `Literal`.** It prints as a tuple of `(key, value)`
  pairs sorted by key. A read refuses another order and a repeated key.
- **The vector file `conformance/effects.py` holds the rows of the print and of the
  fold of the new kind.** The vector vocabulary has the new constructors
  `EffectsVectors`, `EffectPrint`, `EffectFold` and `EffectWrite`.

### Removed: this repository's own viewer

- **The GitHub Pages site shows the Prosopon store viewer.** The workflow
  `.github/workflows/pages.yml` builds the `prosopon-viewer` package of the
  repository `fulfilium/prosopon` at a fixed revision, and copies the objects of
  `roadmap-data` beside it. This repository no longer holds a viewer: the
  directories `viewer/`, `typst-wasm/` and `typst/`, the flake packages
  `prodrome-viewer`, `prodrome-typst-wasm`, `prodrome-typst-wasm-views`,
  `prodrome-typst-wasm-editor` and `prodrome-typst-examples`, the checks of
  the Typst code, and the flake input `typst-design` are deleted. The
  script that puts the objects beside the page is now
  `.github/scripts/assemble-site.sh`. Links to the old site keep working: the
  address grammar is the same. The new page has no editor on the item page,
  no selection of text by dragging, and no glyphs outside the Latin, Greek
  and Cyrillic ranges. NO STORED BYTE CHANGES. `docs/UPGRADING.md` (entry 8)
  lists the removed exports.

### Changed: calls that no longer compile (a minor change below 1.0)

`docs/UPGRADING.md` (entries 6 and 7) lists these calls in tables.

- **`plan::Todos` and `plan::Todo` are removed. `plan::Objective` reads
  situations and actions.** `Objective` has the fields `situations:
  &Situations` and `actions: &Actions` in place of `todos: &Todos`. A
  `Situations` maps a key to a `Course`. An `Actions` maps a key to an
  `Action`, and it keeps an index from each situation to the actions that
  move it. The functions `Objective::price` and `Objective::price_of` take a
  third argument, `Against`. A call that kept the old price passes
  `Against::EveryOtherDone`. The new function `plan::leaves` takes a todo as
  a `plan::Leaf`, which is `Done` or `Live(course)` as `Todo` was, and gives
  the `Situations` and the `Actions` of a tree of todos. The reading, the
  value and the price against `EveryOtherDone` of that tree are those of
  the removed types (law 160), so no price of `prodrome-reading` changes.
  A program that built a `Todos` calls `leaves` with the same pairs. NO
  STORED BYTE CHANGES.

- **`codec::Sum` has a required method `position`.** The method gives the
  place of the constructor of a value in `Literal::CONSTRUCTORS`. The derive
  writes it. A program that implements `Sum` by hand adds the method, and a
  program that implements `Record` by hand gets `Sum` and does not
  implement it. A hand-written `Record` lists its constructor in
  `Literal::CONSTRUCTORS`, as a derived one does. NO STORED BYTE CHANGES.

- **`view::list_order_by` takes a tie key.** The function has a new second
  argument, `tie: impl Fn(&Entry<E>) -> K` with `K: Ord`. The order compares
  the number, then the tie key, then `(genesis, key)`. `list_order` passes a
  tie key that is always `()`, so its order does not change. A call that gave
  no tie key adds `|_| ()` as the second argument. A program that lists the
  rows of several stores gives the place of the row's store as the tie key.
  NO STORED BYTE CHANGES.

- **`Hash` is a `Copy` value of 32 bytes.** `prodrome_data::event::Hash`
  held its 32 bytes and a `String` of their 64 hex digits, so each copy of
  a name into a map or a set allocated. It now holds the 32 bytes alone,
  and a copy allocates nothing. Over a generated store of 3,001 objects in
  100 todos, `EventStore::dag` on a handle that has read nothing makes
  322,499 allocations in place of 367,479. Equality, order and
  `std::hash::Hash` are as before, and a name still orders as its text
  does. THE TEXT OF A NAME DOES NOT CHANGE: its literal, its JSON and its
  print are the same 64 lowercase hex digits, and no stored byte changes.
  The text is spelled when it is asked for:

  | Before | Now |
  |---|---|
  | `name.as_str()`, `name.as_ref()` | `name.to_hex()`, which gives a `String`; `{name}` writes the same digits |
  | `name.into_string()` | `name.to_hex()` |
  | `name.digest()` (unix only, hidden) | `name.to_digest()`, public, on every target |
  | `Hash::of_digest(bytes)` (hidden) | public, and `Hash::of_digest(name.to_digest()) == name` |
  | `Token::as_str()` of `store::frontier` | `Token::to_hex()` |

  A program that has 32 bytes makes a name with `Hash::of_digest`, with no
  hex. `Hash::new` still takes text.
- **`Since` has the variant `Tips(BTreeSet<Hash>)`.** A `match` on
  `prodrome::store::frontier::Since` without a `_` arm needs an arm for it
  (see "Added").
- **`KernelF` has the variant `Mean { members, p }`.** Each member is a
  `prodrome::term::Member { weight, term }`. A `match` on `KernelF` or
  `TermF` without a `_` arm needs an arm for it. A `Mean` reads as a `Conj`
  with a weight on each member (see "Added").

### Added

- **Situations and actions in `plan`.** The leaves of a tree can be
  situations, which are facts with a level, and the things that get done can
  be actions, which move situations. An `Action` is `Open(moves)` or `Due {
  deadline, moves }`. A move gives a `Level`, a number in `[0, 1]` that
  `Level::new` checks. A move of a due action is an `Outcome`, which holds a
  done level and a missed level, and `Outcome::new` refuses a missed level
  above the done level. The level of a situation under a plan is `Most(floor,
  Least(course, ceiling))` (SPEC §7.6, `Objective::level`). `Against` is
  `EveryOtherDone`, which is the price of before, or `ThePlan`, which prices
  an action against the plan as it is, so two actions that raise the same
  situation each have the gain of doing it next. `Objective::reading` gives
  the reading of the tree at one instant. Laws 160 to 166. NO STORED BYTE
  CHANGES.

- **A tail of fields in `headed_constructors!` and in the derive.** The macro
  takes an optional list `tail: ["words"]`. Each constructor of its table
  lists the head fields, then its own fields, then the tail fields. The
  derive takes `#[literal(tail)]` on a field of a struct that has a field
  marked `#[literal(sum)]`. That field prints after the fields of the
  variant, so a constructor's fields are the head fields, the variant's
  fields, then the tail fields. A field without `tail` prints before the
  variant's fields, as before. The function `codec::tailed` is `codec::headed`
  with a tail. The `#[doc(hidden)]` functions `headed_len`, `headed_names` and
  `headed_table` take the tail as a new argument. NO STORED BYTE CHANGES: a
  type without `tail` prints as it printed.

- **`codec::json_field`, a field stored as its JSON text.** With
  `#[literal(with = json_field)]`, a field of a type `T: Serialize +
  DeserializeOwned` prints as one string that holds its JSON, and reads back
  from that string. The module needs the new feature `json` of `prodrome-data`
  and of `prodrome-core`, which is off by default and adds `serde` and
  `serde_json`. NO STORED BYTE CHANGES: no existing type uses the module.

- **`prodrome add` and `revise` write the exponent of a group, and `revise`
  takes members out of a group.** The option `--exponent P` goes with
  `--all-of`. It sets the exponent of the mean of the group, from -32 to 0.
  Without it, a new group has the exponent -4 ("all of"), and a group that
  `revise` changes keeps its exponent. At 0 ("most of"), the readings of the
  members multiply. The command refuses an exponent outside -32 to 0, and an
  exponent given without `--all-of`. The option `--without TODO,…` is a form
  of the price of `revise`, so the command refuses it beside another form.
  The todo becomes the group that it is now, without the named members. The
  members that stay keep their weights, offsets and order, and the exponent
  does not change. The command refuses a todo that is not a group, a member
  that the group does not hold, a member named twice, and a removal that
  leaves no member. `prodrome_todo::group::Group` has the method `without`.
  The words of a group (`Stated`'s `Display`) write `--exponent P` where the
  exponent is not -4. NO STORED BYTE CHANGES: both options write a group
  that `Group::new` could already build.
- **`groups::Groups`** (law 159) reads the groups of a store from the term in
  force of each todo, without a fold or an environment. `Groups::of` takes
  pairs of a todo id and its term in force. The value has `root`, `group`,
  `groups_of` and `ids`, which mean the same as the methods of `Plan` that
  have these names. `Plan` holds one `Groups`, and `Plan::root`,
  `Plan::group` and `Plan::groups_of` read from it. A program that has only
  the terms in force builds a `Groups` in place of a `Plan`.
  NO STORED BYTE CHANGES.

- **`#[derive(Literal)]` takes a type with type parameters.** Each impl
  bounds each type parameter by `Literal`, so `Reply<C>` derives and prints
  as the same sum with the type of `C` in its fields. The derive refuses a
  variant that holds a type that names a parameter, and a field marked
  `sum` whose type names one, because the length of a table of constructors
  cannot depend on a parameter. A body of an event, with `key`, takes no
  parameter. NO STORED BYTE CHANGES.
- **`Box<T>` is a `Literal`, and a variant of a derived sum can hold a
  `Box`.** A box prints and reads as the value in it, and takes the
  constructors of that value. A variant `Asked(Box<S>)` prints and reads as
  `Asked(S)` does. NO STORED BYTE CHANGES.
- **`codec::headed_constructors!` lists derived constructors with a head.**
  The macro gives a `&'static [Constructor]`: the constructors of the given
  sums, one after the other, each with the head fields in front of its own
  fields. A hand-written `Schema` gives the table to its own `Body::EVENTS`
  or vocabulary and does not copy the constructors. The program does not
  compile if a head field has the name of a field of a constructor. The
  derive of a record with a sum and of a body uses the same macro. NO STORED
  BYTE CHANGES.
- **The derive writes the stored form of a body of `schema::headed`.** An
  enum with `#[literal(key = "name")]` is the body of events whose key is
  stored as `name`. The derive writes `schema::headed::Stored`, whose
  `HEADED`, `headed_arm` and `parse_event` give the host's `Body` impl its
  `EVENTS`, `fields` and `parse`. The host keeps the key's type, the
  registers, `writes`, `asks` and `admits`. A host calls none of
  `headed_table`, `headed_names` and `headed_len`. The key is one field whose
  type is a `Literal`. NO STORED BYTE CHANGES.
- **A variant of a derived sum can hold a sum.** A variant whose one unnamed
  field is a derived sum prints and reads as the calls of that sum, so one
  variant can print several constructors. The constructors of the outer sum
  are the constructors of its variants in order, and a read asks the held
  sum's table for the name of the call. Two variants whose tables share a
  constructor name are refused when the program compiles. A variant that
  holds a record reads as before. NO STORED BYTE CHANGES.

- **`groups::Plan::groups_of`** gives, for a todo id, each open group whose
  own term names the todo as a member, in id order. It gives the groups
  directly above the todo, not every ancestor, and nothing for a todo that
  no group names. `Plan::read` builds the map once from the groups it holds.
  NO STORED BYTE CHANGES.

- **Groups of todos, a price against the root, and the verbs for them**
  (laws 157 and 158, section 11 of `docs/design-plan-value.md`). A group is
  an ordinary todo whose spec is a `Mean` over references to its members;
  NO STORED BYTE CHANGES AND NO CONSTRUCTOR IS ADDED. The crate
  `prodrome-todo` has `group::Group`, which builds the term of a group
  (weights, offsets and the exponent, with "all of" at −4 as the default),
  reads it back, and writes the group's rule in words. The crate
  `prodrome-reading` has `groups::Plan::read`, which reads the groups of a
  fold, finds the root (the one group that no group names), and gives each
  open todo its price against the root, and each group its reading. The
  kernel has `plan::Objective::price_of`, the price of several todos
  together, and `view::list_order_by`, the order of `list_order` by another
  number. The facade has the modules `group` and `groups`. The command
  `prodrome` has `--all-of TODO,…` with `--weight` and `--offset` on `add`
  and `revise` (on `revise`, the todos are added to the group), `list` that
  orders by price and says so in its header where the store has a root,
  `list --groups` that follows the tree, and the lines `rule` and
  `plan price` of `show`. A store with no root lists as before, and `--json`
  does not change. `Stated::of` of `prodrome-cli` takes the group that the
  todo is now.

- **A pull can name the replica's tips** (laws 155 and 156,
  `docs/design-frontier-tips.md`). `store::frontier::Since` has the variant
  `Tips(BTreeSet<Hash>)`. When the store of record does not know a token, the
  replica can name the tips of the objects that it holds. `Frontiers::answer`
  then reaches the closure of the named tips that the store holds, passes
  over each name that it does not hold, and lacks only the other objects. An
  unknown token lacked every object. The answer to `Tips` is never
  `Reached::Unknown`. No record, token or stored byte changes. The library
  has no pull client, so a host owns the request and the retry.

- **A weighted power mean in the kernel, and the value of a plan in form C**
  (laws 152 to 154, stage 2 of `docs/design-plan-value.md`). THE STORED
  FORMAT GAINS A CONSTRUCTOR OF A TERM, `Mean(members, p)`, whose members
  are the rows `Member(weight, term)`. It reads as `Conj` reads, with the
  weight of each member: the power mean, with the exponent `p` in
  `[-32, 0]`, of the members that have a value, each value clamped to at
  least 0.001, and `∅` where no member has a value. The smart constructor
  `fpl::mk_mean` refuses a `Mean` with no member, and a weight that is not
  finite and greater than 0. With every weight 1, a `Mean` reads as `Conj`
  reads (law 152). `Conj` and every other stored constructor keep their
  encoding and their meaning. `conformance/hash.py` holds the bytes and the
  hash of a `Mean`. Because the term vocabulary holds the names `Mean` and
  `Member`, a declared schema with a term field may not name an event
  `Mean` or `Member`: the unique law refuses such a declaration, which an
  earlier version admitted. The JSON of a `Mean` at the wasm boundary is
  `{"kind": "mean", "members": [{"weight": …, "term": …}], "p": …}`, and its
  explanation holds the explanation of each member's term.
- **The value of a plan reads a done todo as 1.** THE VALUE OF A TREE WITH
  A DONE TODO UNDER A MEAN CHANGES. In a plan, a reference to a done todo
  reads 1, where it read `∅` before and its mean left it out. A reference
  to a todo whose course is missed now reads the missed reading of its
  course, where it read `∅` before. The price of a todo is defined as
  before. The module `plan` gains the builders `progress(f)`, which is
  `Open(Flat(f))`, and `due(deadline, lead)`, which is `Missable` over
  `Decay(0.98, 0, deadline, lead)`, and the function `translate`, which
  gives the leaf of a todo's own state for a priority or a deadline of the
  command line (law 154). The new function `Closed::checked` builds a
  closed term of one layer through the checks of the smart constructors.
- **The value of a plan, and the price of a todo** (laws 146 to 151). The
  new module `prodrome::plan` reads a tree of todos at seven instants, now
  and 1, 2, 4, 8, 16 and 32 days after now, under a plan that gives a day
  for each todo that is done in it. `Objective::value` joins the seven
  readings by a weighted power mean, and `Objective::price` divides the
  value with every other todo done by the value with every todo done. A
  todo is `Done` or has a `Course`; only a `Missable` course, which takes a
  deadline, answers missed. `docs/design-plan-value.md` describes the
  design and the stages after it. The new function
  `fpl::weighted_power_mean` is the one power mean of the evaluator, and
  `fpl::power_mean` is that mean with every weight 1, with the same floats.
  No stored byte changes.
- **Sealed slots** (issue 83, laws 142 to 145). The new crate
  `prodrome-slot`, which the core re-exports as `prodrome::slot`, seals
  content under a key of its own. A schema puts a `Slot` in its events and
  names the constructors `SEALED` and `DROPPED` in its vocabularies for
  wholes and for husks. A `SlotKey` is 32 bytes that the host draws. The
  cipher is XChaCha20-Poly1305, from the new dependency `chacha20poly1305`,
  with a nonce that the host draws for each seal. A `Keyring` keeps each
  key with its end, and answers the key's state at an instant as one sum,
  `KeyState`: `Live` seals and opens, `Expired` only opens, and `Destroyed`
  opens nothing. The keyring refuses a key that it destroyed. `Live::reseal`
  seals the content of a slot under a new key. `erase` destroys a key and
  then husks each change whose every slot is under a key that the keyring
  does not keep, so the history keeps every name and `verify` stays clean.
  THE STORED FORMAT GAINS TWO CONSTRUCTORS FOR A SCHEMA THAT USES SLOTS,
  `SealedSlot(key, nonce, box)` and `DroppedSlot(key)`. No existing stored
  constructor changes. The hidden functions `sign::hex` and `sign::unhex` of
  `prodrome-data` give the hex of bytes, and `sign::bytes` reads through
  `unhex`. The design note is `docs/design-sealed-slots.md`.

- **The verb `manifest`, and a check of `index.json` by `verify`** (issue
  91, law 141). `prodrome manifest` writes `index.json` in the store's
  directory: a JSON array of the name of every file in `objects/` that is
  named like an object, sorted, with no space, and a newline. A host that
  cannot list a directory serves the file, and the viewer reads it. The
  library method is `EventStore::manifest`. When `index.json` is in the
  store, `verify` reports three new kinds of finding: `unlisted` for an
  object that the file does not list, `unheld` for a name that the file
  lists and `objects/` does not hold, and `manifest` for a file that is not
  a JSON array of object names. The new variants of `Finding` are
  `Unlisted`, `Unheld` and `Manifest`. A store with no `index.json`
  verifies as before. Because a reading with `--json` refuses a store that
  does not verify, it also refuses a store whose `index.json` is out of
  date. `viewer/assemble.sh` takes the command as its fourth argument and
  runs it, in place of the shell pipeline that wrote the file. The crate
  `prodrome-store` depends on `prodrome-json` to read the file. The design
  note `docs/design-viewer-stores.md` marks this stage as built. No stored
  byte of an object changes, and no constructor changes.

- **The verb `restate`** (issue 187, law 140). `prodrome restate ID --body
  TEXT [--detail TEXT] [--note TEXT]` appends a content record to a todo
  that the store holds. The store gives the record every head of the todo as
  its deps, as it does for each write, so the record has seen every content
  record that the store holds. It settles a `conflict:content`, which two
  copies of a store cause when each adds a todo under one id with different
  bodies. Until now no verb could settle it, because `add` refuses an id
  that the store holds. The record replaces the whole content of the todo,
  and a detail that the command does not give is empty. `restate` writes no
  price, so `revise` still settles a `conflict:spec`. `add` and `restate`
  build their record with one function. No stored byte of an existing store
  changes, and no constructor changes.

- **The frontier of an entity, kept as objects come and go** (issue 83,
  law 139). The new type `dag::Rests` is an index of what rests on what.
  A program calls `hold(entity, name, rests_on)` and `forget(name)`, and
  reads `frontier(&entity)`. The answer is the new type `dag::Frontier`:
  `Heads` of the entity where everything its held objects rest on is held,
  and otherwise `Lacks` of the names that are missing. Each call reads the
  objects that moved and no other object of the entity. The store's memory
  keeps its tips with `Rests`, and no longer takes its tips again from the
  whole history when an object leaves it. `Memory::tips` returns an owned
  set. `Dag::settle` answers the names that left the history, and the
  memory forgets exactly those, also the members of a group that the
  history no longer holds whole. `Dag::prodrome` is public but hidden. The function `lacked_among`
  of the crate `prodrome-dag` is removed: it was marked as for the
  library's own code. No stored byte changes. The design note is
  `docs/design-frontier-index.md`.

- **The order in which the store gives a file its name** (issue 83, law
  138). A reader of a store's files learns a name from a directory
  listing or from the record of heads. Every writer of a name in
  `objects/`, in `groups/` or in the root now calls one function, which
  writes every file to a temp file, makes the bytes durable, renames each
  temp file to its name, and syncs the directory. The store wrote the same
  order before, in three copies: the placement of a batch, the write of one
  file, and the replacement of an object by its husk. The husks of one call
  are now one batch. No stored byte changes, and no public interface
  changes. SPEC §3 states the order, and the record of a group is the one
  name that appears before its content, as a declaration. Law 138 checks,
  at each step of the writes of generated scripts, that no name a reader
  can learn is unread or missing. The design note is
  `docs/design-publish-order.md`.

- **A group of objects that a store admits whole or not at all** (issue
  83, law 134). A writer can post a unit of objects to the new method
  `EventStore::admit(prints, unit, sender)`: one object
  (`Unit::One(name)`), or a group (`Unit::Group(group)`) of two or more
  objects made as one act. The store judges the unit's objects together
  with the check of arriving objects (`Dag::would_find`), and takes all of
  them or none. A refusal (`Admission::Refused`) holds the unit and the
  reason, which names the object: `Missing`, `Unread`, `Unordered` or
  `Found`. A refused unit leaves every file of the store as it was, but
  `.writes`. Where two or more objects are new, the store first writes the
  record of their group, `Group(members=(<names>))`, durably, as the new
  file `groups/<name>.py`, and then the objects. A reader lists
  `objects/` before `groups/`, and every read holds back the members of a
  group until the store holds every member. So no reading shows part of a
  group, also while the group is written or after a write that stopped.
  The new type `Group` and the new method `Dag::groups` are in
  `prodrome_dag::dag`. `Dag::excluded` and `verify` name a member of a
  group that no object is, as `broken`. `verify` reports a file of
  `groups/` that is no record as `garbage`. THE STORED FORMAT GAINS THE
  DIRECTORY `groups/`; no object and no constructor changes, and a store
  that holds no record reads as before. A placement whose rename fails
  removes the temps that it did not rename, as a failed staging does.
- **The list of several stores is the core's (issue 91, SPEC §6 item 8,
  laws 135 to 137).** The new module `join` of `prodrome-reading`, which
  `prodrome-core` re-exports, reads several stores as one list.
  `join::group` puts the addresses that share a prodrome into one store,
  refuses an address that does not hold the genesis of its pin, splits each
  store into its prodromes, and shows no legacy chain where two stores
  hold one. `join::list` reads the shown prodromes together, in the list
  order of §6.7, and names each reference in force of a row as a row of
  the list (`Loaded`), a key that a shown prodrome does not hold
  (`Unheld`), or a store that the list does not show (`Elsewhere`). Each
  row also names the rows that wait on it. The WebAssembly class of todos
  has the new static method `Todos.join(addresses, at, untrusted)`, which
  reads each address's objects, groups and lists them, and answers each
  row's key, store and waits, each part's label and objects, and the words
  of each notice. The viewer calls it once for a page, and keeps in
  TypeScript only the fetch, the page and the links: the grouping, the
  split, the keys, the resolution of a wait and the words of a notice moved
  from `viewer/src/stores.ts` into Rust. A part's label takes the whole
  genesis where 8 characters do not tell two labels apart, so the viewer no
  longer refuses a store for its label. Where two stores of a link hold a
  legacy chain, the viewer shows neither chain and says why: it showed the
  first, so its list depended on the order of the link. The new module `waits` of
  `prodrome-reading` is the one reader of the references in force of a
  term (`waits::on`): `Words::waits`, the command line's `show` and the
  list read the waits through it. No stored byte changes, and the JSON of
  a row of `entries` and of the command line does not change.
- **A check of objects that a DAG does not hold yet** (issue 81, law 131).
  The new method `Dag::would_find(arriving, policy)` answers the findings
  that `verify` reports of the arriving objects once the DAG holds them, of
  the kinds `stranger`, `crossing`, `foreign`, `redundant`, `forged`,
  `dated`, `below` and `unmet`. It refuses an arriving object that rests on
  a name that neither the history nor the arriving objects hold. It reads
  the linear order and the index that the DAG keeps, so it does not build
  a second DAG. A program that admits objects from another program calls
  it before it stores them. The new method `Finding::object` gives the
  name of the print that a finding reports. `verify` and the new check
  read one copy of each rule of one object: the new types `Known` and
  `Places` of `dag/src/dag/` replace the methods of `Dag` that read only
  the history and the walk of `Index::beneath`. The new `arriving_cost`
  example measures the check against a second DAG. No stored byte and no
  finding of `verify` changes.
- **SPEC law 132: a digest's merge ends at the low water, or where no
  closing lowers the view (issue #104).** A new property test checks, over
  a run of appended lines, that each arrival that puts the view over its
  high water leaves a view that costs at most the low water, or a view
  that no admissible closing makes cheaper. The test helper that finds the
  closings that lower a view takes the caller's line cost. The example
  `digest_prefix` also measures a low water of 80% of the high water. No
  behaviour and no stored byte changes.
- **The new crate `prodrome-json`, a JSON reader for a small WebAssembly
  module, and `#[derive(FromJson)]` in `prodrome-derive`.** `Tape::new`
  checks a text once and writes one node of 16 bytes for each value; the
  trait `FromJson` reads a typed value from the tape, and the crate
  implements it for the types of the standard library that serde reads.
  The derive writes the read of a struct or an enum from its declaration
  and its `#[serde(...)]` options: `rename`, `rename_all`, `tag`,
  `content`, `untagged`, `deny_unknown_fields`, `default`, `try_from`,
  `from`, `into`, `transparent`, `skip`, `skip_serializing_if` and
  `flatten`. It refuses every other option of `#[serde]` when the program
  compiles, and it refuses `with`. A read refuses a missing field, an
  `Option` field included, a wrong shape and an unknown variant, with the
  path of the value. No crate of the core depends on it, and no stored
  byte changes. Laws 128 to 130 check it against `serde_json` and serde's
  derived `Deserialize`. The reader of `#[literal(...)]` and the reader of
  `#[serde(...)]` share one reader of an attribute's options
  (`derive/src/attribute.rs`).
- **The store library cuts a pull's answer into pieces between groups**
  (law 127). The new function `store::pieces::cut` divides the list that
  `Lacking::lacking` gives into pieces, in its order. The caller gives each
  object a group and a size in bytes. A cut falls only where every group
  lies wholly on one side, so a replica that applies a piece never holds
  only the oldest objects of a group, such as a thread of messages. The
  new type `store::pieces::Schedule` gives the size of each piece: a small
  first size, and then each size times a whole growth, up to a ceiling.
  An application that sends the first piece small shows its first screen
  sooner. The new `pieces_cut` example cuts a generated DAG of 30,000
  objects in three ways. The answer of `Frontiers::answer` and the stored
  format do not change. SPEC section 3 describes the cut.

- **A declared schema can have a field whose type is a term** (issue 136).
  The schema language has the new field type `Term()`. A field of this type
  holds a term of SPEC section 7, such as a price or a goal, in the term's
  canonical print. The parse of an event builds the term with the smart
  constructors of a todo's spec, so it refuses a term that a constructor
  refuses, with the constructor's words after the name of the field. A
  reference in the term names a todo and not an object, so neither an
  append nor `verify` checks it, and the store never evaluates, links or
  expands the term. A reader links the term with `fpl::link_term`. A
  register reads a term under `Discrete()`, and a list of terms under
  `Inclusion()`. Two terms are one value when their canonical prints are
  equal, so `Flat(value=0.0)` and `Flat(value=-0.0)`, which have one hash,
  are two values. Where a field is a term, the unique law refuses an event
  that takes the name of one of the 22 constructors of a term. The crate
  `prodrome-declared` now depends on `prodrome-term`. The enums
  `declared::Type` and `declared::Datum` have the new variants `Type::Term`
  and `Datum::Term`, so a program that matches on them must handle the new
  variants. The stored format gains a new field type only: a schema that
  declares no `Term()` keeps its text and its name, and every stored byte,
  print, hash and reading stays as it was. A program of an earlier version
  refuses a schema text that names `Term()` under the grammar law, so it
  reads no store at such a schema. SPEC section 6 states the rules, law 125
  checks them, and `conformance/declared_term.py` holds hand-written
  vectors.

- **The terms of a declared entity are nodes of a set of stores** (issue
  174). A register of a declared schema whose type is `Term()`, or a list
  of terms, holds the price of its entity. The entity prices as `Least`
  over the terms of the candidates of these registers, and a list prices
  as `Least` over its terms, or as `Absent` where it is empty. A program
  that builds a set of stores with `fold::stores` over a store at a
  declared schema now reads each entity of the store as a node, as it
  reads a todo. So `fpl::lacks` names a store or an entity that a term
  names and the set does not hold, `fpl::steps` and the link step to the
  entities that a term names, and `fpl::loop_path` finds a loop through a
  term. `Declared` implements `schema::Price`, `schema::History` and
  `schema::Bind`, and the crate `prodrome-reading` now depends on
  `prodrome-declared`. The new methods are `Declaration::holds_terms`,
  `Datum::terms` and `Registers::candidate_terms`. A term field that no
  register writes is no part of a price. No stored byte, schema text,
  schema name or reading of a register changes. SPEC section 6 states the
  rules, and law 133 checks them.

### Fixed

- **A test shows that the pull request check on the roadmap store fails
  when `verify` fails (#97).** The two steps of the `cargo (test)` job
  that read the `roadmap-data` store are now one script,
  `.github/scripts/verify-roadmap.sh`. The script runs the binary that the
  pull request builds. It verifies and lists the store as a fresh checkout
  holds it, and verifies a copy of the store after one write. A failed
  command fails the step, and the step prints one `::error::` line that
  names the state that `verify` refused. The script writes only to a
  temporary copy and never to the checkout. The new test
  `cli/tests/roadmap_check.rs` runs the script over three fixture stores:
  a store that verifies, a store whose `.gitignore` does not name
  `/.writes`, and a store with a damaged object. No stored byte changes.
- **The viewer's list and an item's page read one standing (#96).** The
  viewer decided in two places whether an item is open: the Typst list
  (`typst/lib.typ`'s `roadmap`, with `_existed`) and the plain list that
  `viewer/src/main.ts` shows before Typst loads. The item page did not
  decide at all: it showed the row's state. So an item whose first event
  is dated after the reader's clock was left out of the list, while its
  page said "open". The new function `standing` in `viewer/src/view.ts`
  gives each row `later`, `open` or `closed` once, and the Typst list, the
  plain list and the item page read only that. The page of a `later` item
  says when the item begins. `_existed` and the copy of its test in
  `main.ts` are deleted. A row in the Typst package's data now has the key
  `standing`, which the host gives (`typst/README.md`). The fixture store
  `delta` gains the item `d-later`, dated in 2099. `viewer/test/stores.mjs`
  checks over each fixture store, and `viewer/test/smoke.mjs` over the
  site's store, that the list's open items are exactly the items whose page
  says "open". No stored byte and no answer of the core changes.
- **A store no longer writes an object that no reader can parse** (law
  126). An append refuses an event whose object would print nesting deeper
  than the 128 levels that the parser reads, with the nesting of the
  object, and writes nothing. Before, a program could append a todo's
  `SpecRevised` that it built without a parse, with a spec that nests more
  than 126 levels: the store wrote the object, every reader left it out,
  and `verify` reported it as an object that does not parse. A store that
  holds such an object keeps it. The store makes the check where it seals
  each object that it writes, so the check holds for every schema and for
  the store on disk, the store in memory and the overlay. The new function
  `literal::readable` states the check. The
  generator of law 104 drew such specs, and it now draws them within the
  bound.

- **A holder of a cache file no longer drops a pair after another holder
  compacts the file** (issue 168). A holder keeps an index of the place,
  the length and the check of each record that it read. Another holder
  could forget a key, which compacts the file, and then append another
  value of the same key at the same place. The first holder then read that
  record as the record that its index described, because the holder checked
  only that the record was whole and of the same key. So it answered that
  the key already held the value that it was adding, and it did not append
  the pair. The file lost the pair, and a key that held two values read as
  a hit of one of them, not as a finding. A holder now reads a record only
  when its check is the one that the index describes, and otherwise it
  reads the file again. Every record in a file that a holder wrote is a
  valid record of a pair that a holder added, before and after this fix,
  so an existing file reads as it is. The fault needs two different values
  at one key, so it never affects a cache of a pure function. SPEC section
  6 states the rule, and law 57 checks it over two and over three holders.
  The generator of law 57 for several holders draws a forget as often as a
  removal, and draws one key most of the time: over 20,000 cases, it finds
  the fault in 110 cases with two holders and in 248 with three, and the
  former generator found it in none.
- **The wasm exports read back the JSON of every term that the link gives**
  (issue 165). The exports read the text of a term, a link or a list of
  stores with `serde_json`, which refuses JSON that nests more than 128
  levels. The JSON of a term nests up to three levels for each layer, so
  an export refused a linked term deeper than about 64 levels, which the
  link gives. The exports now read that text with a reader that keeps its
  own stack. The reader admits the JSON of every term within the bound on
  the depth of a term, 1,162 levels, and the term reader admits a path of
  386 layers. Both limits are computed from the bound of 192 levels, and a
  deeper text is refused with an error that names the bound, never by an
  overflow. The reader refuses an object that holds one key twice, where
  `serde_json` kept the last value. The JSON shape of a term does not
  change, so a viewer that a browser cached works with the new module as
  before. A call in its literal form, which the JSON of a term can hold, is
  now refused where it is deeper than the bound, as every other layer is.
  The refusal of a malformed argument of a call names its index and its
  kind, and no longer prints the argument. SPEC section 7.2 states
  the rule, and law 124 checks it on a stack of one MiB. The measurement
  in the pull request compares this reader with a flatter JSON shape, a
  list of nodes: the flatter shape is 7% larger and reads no faster.

### Added

- **`Form`, the form of a read object** (issue 79). `Form` says whether a
  print is the whole that its name is the hash of, or a husk of it. The
  store and the wasm exports each kept a private copy of it. The library
  now has one: `prodrome::store::Form`, which `Stored::form` and
  `Dag::form` answer. No stored byte, print, hash or reading changes.

### Changed

- **A sync or an adoption from an overlay parses each print of the base
  once, not twice** (issue 79). `Overlay::kept` parsed the print that its
  base keeps under a name, to decide whether to answer it, and the receiver
  parsed the same print again. A print that hashes to its name is now
  answered without a parse, and only a print that does not hash to its name
  is parsed, to tell a husk from a damaged file. The answers do not change.
  Over a base of 10,000 generated objects, in a release build, the median
  time of a sync from the overlay falls from 117 ms to 86 ms, and of an
  adoption from 122 ms to 87 ms. A flush takes the overlay's own prints,
  where the base keeps none, so it costs the same as before.

## [0.12.0] - 2026-11-30

A todo can be priced by a call: a program writes a definition (a name for a
body, a term with parameters), and a todo's price calls that body with
arguments (`docs/design-kernel-definitions.md`, stages 3 to 5, pull requests
#151, #159, #163, #166 and #167). The command line prices a todo as another
todo of its store or of another store (`docs/design-cli-references.md`,
stages 1 to 4, pull requests #155 and #156). A term has a bound on its depth
(#164), and a reading links every row against one state (#161). Appends and
receipts take time that grows linearly with their number (#160 and #157).

THE STORED FORMAT gains one event constructor, `Defined` (SPEC §4). No stored
byte, print, hash, constructor field or vector that 0.11.0 holds changes. A
store that holds no `Defined` reads at the composed schema, byte for byte, as
it reads at the todo schema alone (SPEC law 110).

### Before you upgrade

Decide these three things before a program of yours writes to a store with
0.12.0. To list the rows of your stores that change, run the check in
section 14 of `docs/guide.md` with both releases.

1. **The first `Defined` of a store is a step that cannot be undone (#159,
   #166).** After it, a program that opens the store at the todo schema
   alone, such as any program built with 0.11.0, reads each `Defined` as a
   file that does not parse. That program reads every other object of the
   store as before, but its reading leaves out each `Defined` and each
   object that rests on one: each signature of a `Defined`, each snapshot
   that a program took after the `Defined`, and each todo change whose deps
   name a `Defined`. It keeps every other todo write. It refuses every
   append to the store while the store holds such a file, and it refuses a
   receipt whole when the replica that it receives holds a `Defined`. A
   store with no `Defined` reads as before, byte for byte, at either
   schema. The command line writes the first `Defined` only with
   `--start-definitions`. Without the flag, `prodrome define` writes
   nothing, exits with status 2, and says what the programs of the store
   lose. Give the flag only when every program that writes the store reads
   it at the composed schema.
2. **A term is bounded at 192 levels of depth (#164, issue 162).** These
   rows read a number in 0.11.0, and they do not link in 0.12.0: the head
   of a chain of more than 192 dependent todos (each todo a layer over the
   next, and each row more than 192 todos from the end of the chain), and a
   todo whose call expands to a term that nests deeper than 192 levels. The
   row prints "the linked term nests deeper than 192 levels". The smart constructors `mk_*` refuse a term
   deeper than 192 levels with an error, and `mk_body` refuses a draft
   deeper than 192 (`Inadmissible::TooDeep`).
3. **`show` prints more lines (#155, #156, #166, #167).** For a price that
   no shorter words write, such as `Flat(value=0.705)`, `Absent()` or a term
   with an `After`, `show` prints the line `stated --term …` and the line
   `priced by`, which names the actor, the instant and the note of each
   write that the reading of the spec register names. For every other
   priced todo, `show` prints the line `stated` with the command words that
   write the price again (`--priority 40`, `--deadline 2026-10-15`, `--as
   a`). It prints `waits on` for each todo that the price reads, and `waited
   on by` for each todo that reads it. A program that reads the text of
   `show` or `list` reads each of these lines. `show --json` and `list
   --json` keep every key and every value of 0.11.0 and add keys (see
   "Added"), so a program that reads the JSON needs no change.

### Changed: calls that no longer compile, and what to write instead

To open a store of todos, build the composed vocabulary and open the store
at `Composed<P>`. A store with no `Defined` reads as before. To read it,
split the nodes of the DAG into the todo nodes and the bodies of each
prodrome. The quick start in the documentation of `prodrome-core` shows the
calls:

```rust
let vocabulary = composed::vocabulary::<Todo>()?;
let store = EventStore::<Composed<Todo>, _>::at(&dir, policy, vocabulary);
let (nodes, bodies) = Composed::<Todo>::sides(store.dag()?.nodes()?);
let rows = view::entries(&nodes, &bodies, now, store.policy())?;
```

`EventStore::<TodoEvent<Todo>>::new(&dir, policy)` still compiles. It opens
the store at the todo schema alone, which reads as the first item of
"Before you upgrade" says. A reader of a store that holds no `Defined`
passes the empty `Library` (`Library::new()`).

`prodrome-term`:

| Item | Before | After |
|---|---|---|
| `TermF` | the 16 constructs of `KernelF` and `Ref` | adds the variant `Call { definition: Hash, args }` (#151). A `match` on `TermF` without a `_` arm needs an arm for it. A reader that reads terms from a link reads a `Closed` term, which holds no call. |
| `schema::FieldSource` | the types are fixed to `Term`, `f64`, `Instant` and `Delta` | adds the types `Scalars` and `Child` and the methods `entity`, `hash` and `arguments`, and `real`, `at`, `span`, `child` and `children` return `Field<Self::Scalars::…>` and `Field<Self::Child>` (#151) |
| `schema::Slot<A>` and `schema::Fields<A>` | `Slot<A>`, `Fields<A>` | `Slot<A, H = Infallible>` and `Fields<A, H = Infallible>`, with the variants `Arg`, `Arguments` and `Hash`, and `Rows` over `Fields<A, H>` (#151) |
| `schema::kernel_fields` | `kernel_fields<A>(&KernelF<A>)` | `kernel_fields<A, S: Scalars>(&KernelF<A, S>)`, and it lists a slot of any scalars (#151) |
| `schema::build` | `build(kind, source: &mut impl FieldSource)` | `source` must be a `FieldSource<Scalars = Given, Child = Term>` (#151) |
| `Scalars` | the types `Number`, `At`, `Span` and `Entity` and four slot functions returning `Slot<A>` | adds the type `Hole` and the functions `literal_number` and `literal_span`, and the slot functions return `Slot<A, Self::Hole>`. A program that implements `Scalars` changes them (#151). `Given` is the only implementation in this repository. |
| `mk_*` and `Term::depth` | the smart constructors accept a term of any depth | each smart constructor refuses a term deeper than 192 levels with an `FplError` (#164). `Term::new` does not check. `Term::depth`, `Closed::depth` and `Expanded::depth` are new. |

`prodrome-fpl` and `prodrome-reading`:

| Item | Before | After |
|---|---|---|
| `fpl::Standing::Unknown`, `observe::Seen::Unknown` | `Unknown(BTreeSet<Node>)` | `Unknown(Unknown)`. `Unknown { nodes, calls, nesting }` holds the todos that the set does not hold, the finding of each call that does not expand, and whether the link would be deeper than the bound (`Nesting::Within` or `Nesting::TooDeep`) (#151, #164). Write `unknown.nodes` where the code read the set. `Unknown::is_empty` is true where all three are empty. |
| `breaks::Unlinked::nodes`, `view::Standing::Unknown`, `view::Unlinked::nodes` | `BTreeSet<Node>` | `Unknown` (#151). `view::Unlinked` has the new field `names`, so a struct literal names it. |
| `reading::fold::stores` | `stores(folded, at, policy)` | `stores(folded, bodies: &Library, at, policy)` (#159) |
| `reading::view::entries` | `entries(nodes, t, policy)` | `entries(nodes, bodies: &Library, t, policy)` (#159) |
| `dag::Finding` | the variants of 0.11.0 | adds `Uncanonical(Hash)` (#153). A `match` on a `Finding` adds an arm. |
| `dag::Policy` | a policy implements the methods of 0.11.0 | adds the provided method `limit`, which gives the limit of the gas of one call. Its default is `policy::LIMIT`, 49,150 nodes (#151), so a policy compiles unchanged. |
| `data::fold::Product` | the methods of 0.11.0 | adds the provided methods `of_writes` and `readings` (#160), so a product compiles unchanged. |

`prodrome-wire`:

| Item | Before | After |
|---|---|---|
| `Rows` | `Rows<D, P>`, and `Rows::dag()` gives `&Dag<TodoEvent<P>>` | `Rows<D, E>` with `E: Sided<Side = TodoEvent<P>>`, and `dag()` gives `&Dag<E>`. For a store at `Composed<P>`, `E` is `Composed<P>` (#159). |
| `Rows::of(dag, at, policy)` | `policy: &impl Policy<TodoEvent<P>>` | `policy: &(impl Policy<TodoEvent<P>> + Policy<Definitions>)`. It reads the todo side and the bodies of the DAG (#159). `Untrusted` implements both. |
| `json_entries` | `json_entries<D, P>(&Rows<D, P>, &Select)` | `json_entries<D, E, P>(&Rows<D, E>, &Select)` (#159) |
| `json_entry` | `json_entry(entry)` | `json_entry(entry, words: &Words, at)`. Call `rows.words(entry)` for the `Words` of a row, and pass the instant of the reading (#166). |

`Rows::with_stores`, `Rows::stores`, `Rows::names`, `Rows::words`,
`json_calls` and `json_definitions` are new (see "Added").

`prodrome-cli` and `prodrome-github`:

| Item | Before | After |
|---|---|---|
| `prodrome_cli::Store` | `EventStore<TodoEvent<Todo>, Untrusted>` | `EventStore<Composed<Todo>, Untrusted>`. Open it with the new `prodrome_cli::open(root, policy)` (#159). |
| `prodrome_cli::Reading::rows` | `Rows<Arc<Dag<TodoEvent<Todo>>>, Todo>` | `Rows<Arc<Dag<Composed<Todo>>>, Composed<Todo>>`. `Reading` has the new field `others` (#159, #156). |
| `prodrome_cli::read` | `read(store, at)` | `read(store, at, others: Others)`. Pass `Others::none()` to read the store alone (#156). |
| `render::list`, `render::show`, `json::show` | `list(reading)`, `show(reading, todo)` | `list(reading, waits: &mut Waits)`, `show(reading, waits, todo)`, and `json::show(reading, &Waits, todo)`. Build the `Waits` with `Waits::of(&reading, policy)` (#155, #156). |
| `prodrome_cli::Outcome::left_out`, `Error::Unverified` | `left_out: Vec<String>`, `Unverified(Findings)` | `warnings: Vec<String>`, `Unverified(Of, Findings)`, where `Of` names the store that did not verify (#156) |
| `prodrome_cli::command::Price`, `Command` | the fields `priority`, `deadline`, `start`, `end`, `lead_up_days` | adds the fields `priced_as`, `call`, `args`, `snapshot_of` and `term`, so a struct literal names them. `Command` has the new variant `Define`. (#155, #156, #166, #167) |
| `prodrome_cli::price::term_of` | `term_of(&Price)` | removed. `price::Stated::of` parses a `Price` once into a `Stated`, and `Stated::term` gives the term (#155). |
| `prodrome_github::plan`, `prodrome_github::Price` | `plan(delivery, proposal, dag: &Dag<TodoEvent<Todo>>)`, and `Price::Flat`, `Price::Deadline`, `Price::Ref` | `dag: &Dag<Composed<Todo>>`, and `Price::Stated(Stated)` in place of the three variants (#155, #159) |

The WebAssembly module `prodrome-wasm-exports` (not published to crates.io)
reads every store at `Composed<P>` as the command line does (#163):

| Item | Before | After |
|---|---|---|
| the macro `schema!` | `schema!(Todos = TodoEvent<P>, priced)` | `schema!(Todos = P, composed)`. The arm `priced` is gone. |
| `Replica` | `Replica::of` for the todo schema | `Replica::composed(objects, sender)` for `Composed<P>` |
| `entries`, `prices`, `next_changes` | `<E: RowJson + History + Bind>(&Replica<E>, …)` | `<E: Sided<Side: RowJson + History + Bind>>(&SideReplica<E>, …)`. `Side: History + Bind` is enough for `prices` and `next_changes`. |
| `Json` | `key_fields`, `key_values`, `register`, `value` | adds `fields_of(schema, key)` and `registers_of(schema, key)`, with defaults. `Json` is implemented for `Definitions` and for `Both<A, B>`. |
| `prodrome_reading::sides::Sided` | `on_side`, `sides` | adds `side_vocabulary(vocabulary)` |

`Holds` and `SideReplica` are new. The free `verify_objects`, `fold`,
`registers` and `entries`, and `seal` and `merge_object`, read and write at
`Composed<P>` too. A sealed event is a todo event, as the command line
writes one.

### Changed: readings

Only two readings change. No other reading of a store that 0.11.0 can read
changes, and every vector of 0.11.0 passes.

- **A term deeper than 192 levels is not read (#164).** See the second item
  of "Before you upgrade". A row that reads a number in 0.11.0 does not
  link in 0.12.0 where its link would be deeper than 192 levels. Its JSON
  holds `"tooDeep": true`, and the JSON of a finding of a call holds
  `"finding": "tooDeep"`. The depth of a term counts the layers on its
  longest path, and a `Piecewise` adds none, so the normal form never makes
  a term deeper. The bound is 192: the 128 levels that the parse reads, and
  64 more. A call counts each layer and each call of its expansion, from
  one level below the place of the call in the stored term. The bound is
  measured for a stack of one MiB in a build that optimizes the crates that
  read a term. A program built at `opt-level = 0`, or one with a smaller
  stack, runs a reader of a term on a thread of at least eight MiB.
  `cargo run --release --example term_depth -p prodrome-core` prints the
  depth at which each reader overflows.
- **A todo change whose deps name a `Defined` is read (#159).** A store of
  todos at the composed schema reads every write of the todo side, also a
  change whose deps name an object of the definitions side. The fold reads
  such a dep as a dep on an object of another entity, which places nothing,
  and `verify` reports it. A program at the todo schema alone leaves out the
  change (see the first item of "Before you upgrade"). A store with no
  `Defined` holds no such change.

### Added

Each item below changes no existing reading, and no existing call fails to
compile because of it.

- **Bodies, calls and `expand` (#151; SPEC §7.5, laws 100 to 103).** A body
  is a term whose fields can hold parameters of six sorts. A call is the
  hash of a body and its arguments, and `expand` replaces each call with its
  body, with its arguments in place of its parameters. `link` reads every
  function expanded with the bodies of its own prodrome. A call that cannot
  expand is an error and never a value: its row does not link, with the
  call's finding, as a row that reads an unknown todo does not link.
  - `prodrome-term`: `Holed`, `Param`, `Sort` and `Hole`; `BodyF`, `Draft`,
    `Body` and `mk_body`, which admits a draft whose parameters are `0 … n −
    1`, each used, each with one sort; `Argument` and `mk_call`, which a
    writer calls at its edge to refuse a call that does not expand;
    `expand(term, bodies, limit) -> Expanded`, which is total; `Expanded`,
    `ExpandedF` and `Unexpanded` (`Undefined(hash)`, `Unfit(hash, Unfit)`,
    `TooLarge(hash, gas)` and, from #164, `TooDeep(hash)`); `Bodies`;
    `gas(term, bodies)` and `LIMIT`; `fpl::parse_body` and
    `fpl::print_body`; `schema::body_fields`; `hash::body_own`;
    `fpl::rebuilt`.
  - `prodrome-fpl`: `Stores::defining`, `Stores::bodies`,
    `Stores::limited` and `Stores::limit`; `fpl::Library`, the bodies of
    each prodrome; `Standing::Unknown` holds the findings of the calls that
    did not expand (see the table above).
  - The gas bounds the work of `expand`. `expand` decides the fit of a call
    before it builds any of it, compares the gas of each call with the limit
    first, and builds a term argument only where the body reads it. So a
    call that does not fit, or that names no body, builds none of what it
    holds (law 101). A call whose plain expansion reaches a callee that the
    reading does not hold does not expand (`Undefined`), so a `Defined` that
    arrives later never takes a number away. A `Piecewise` that holds a
    finding in a piece is not spliced, so no normal form drops a finding.
  - The wasm JSON writes a call as `{"kind": "call", "definition", "args"}`.
    A stretch that does not link because of a call has the key `"calls"`
    beside `"nodes"`.
- **Definitions as events (#159, #163; SPEC §4, law 118).** A `Defined(name,
  at, actor, body, note)` gives a word a body. Every reading collects the
  body of every `Defined` of a prodrome, of every word and every writer,
  and each call of that prodrome calls those bodies. A call holds the hash,
  so a later `Defined` of a word changes no call (law 122).
  - `prodrome-term`: `definitions::Definitions`, `Definition`,
    `DefinitionsVocabulary` and `mk_defined`. The key is a word,
    `word::Word`: a `Name` that is not 64 lowercase hex characters, because
    a reader reads such a text in `Call(definition=…)` and in `--call` as a
    hash. A `Defined` whose name has that form is a print that does not
    parse, for every program. `Name`, the type of `Authored.kind` and
    `Authored.category`, does not change. `Body` implements `Literal`, with
    `Body::to_value` and `Body::from_value`.
  - `prodrome-todo`: `composed::Composed`, `ComposedVocabulary` and
    `vocabulary`, which refuses a payload whose names collide with the
    schema of definitions.
  - `prodrome-reading`: `fold::bodies` collects the bodies of the nodes of a
    composed store, at no instant and under no policy. `sides::Sided` gives
    a reader of one schema the nodes of its side and the bodies. The todo
    schema alone holds no body. `names::Names` reads the names of each
    prodrome under a policy, and `Named::resolve` is the one function that
    resolves a word. `words::Words` prints a term, a call and a finding
    with the words of a prodrome, for the command line, the JSON and the
    viewer.
  - `prodrome-data`: `Name` implements `Literal`, and the trait
    `schema::headed::Body` gains `nested` and `nested_names`, whose defaults
    read `NESTED`, so that a schema can nest a vocabulary that is built at
    run time. `policy::LIMIT` is the limit of the gas of one call.
  - The WebAssembly module and the viewer read every store of todos at
    `Composed<P>`, so a row priced by a call reads its value in the
    browser. A row whose call does not expand does not link, and its
    `unlinked` text gives the finding in the library's words. The viewer
    says "priced by" and the call, explains the expanded term on the item
    page, lists the definitions of the stores, and shows the `waits` of a
    row as `prodrome show` names them. It shows no `Defined` as a row. A set
    of objects that holds no `Defined` answers every export with the same
    bytes as before. The answer of `prices` and of `link_in`, `link_node`
    and `link_nodes` can hold `bodies`, the §2 print of each body of the
    prodrome. The new export `link_nodes(genesis, stores)` answers the link
    of every todo of a member from one `Links` value.
- **The command line defines words and calls them (#166).** `prodrome
  define NAME BODY` writes one `Defined` and prints the hash of the body.
  In the body, `Call(definition=WORD, …)` takes a hash or a word of the
  store, which the command writes as the hash that the word names now, and
  prints each resolution on the standard error. `add` and `revise` take
  `--call NAME|HASH` with one `--arg` for each parameter, and print the hash
  that the word resolved to. `--start-definitions` allows the first
  `Defined` of a store (see "Before you upgrade"). Each `--arg` is read by
  the sort of its parameter: a number for `unit` and `real`, an ISO instant,
  whole days (`3d`) or hours (`12h`) for a span, a todo id for `entity`,
  and, for `term`, a number as `Flat`, a todo id as `Ref`, `todo:ID` as
  `Ref` of a todo whose id reads as a number, and `STORE/TODO` as `RefIn`.
  The command builds the call with `mk_call` against the bodies of the store
  before it writes, and refuses, with the exit status 2 and no object
  written: a word that the store does not define, a word in conflict, a
  word that only an untrusted writer defines, a body that the store does
  not hold, a wrong count of arguments, an argument that its sort does not
  read, a finding of `mk_call`, a todo that the store does not hold, and a
  loop. The store itself refuses none of these. `show` and `list` print a
  call by its word (`claim(0.7, 0.4)`; `or?(…)` for a word in conflict;
  `#8d007a77(…)` for a body that no word names), `show` gains the line
  `calls`, and `list` ends with one line `defined: …` for each prodrome that
  defines words. A store with no `Defined` prints as before.
- **The JSON names the calls (#166; SPEC §6.7).** A row of `list --json` and
  `show --json`, and of the WebAssembly module's `entries`, adds `shown`,
  `calls` (each body that the function calls, with its `head`, its `names`
  and its line), `unexpanded` (the finding of each call that keeps the row
  from linking, or `null`) and `waits` (the references in force at the
  instant). The answer of `list --json` adds `definitions`, one member for
  each prodrome that holds a `Defined`. `show --json` adds `priced_by`.
  `wasm/snapshots/dag-1.txt` and the recorded answers of
  `core/tests/fixtures/todos-defined` gain only these keys. In
  `prodrome-wire`, `json_calls`, `json_definitions`, `Rows::names` and
  `Rows::words` build them.
- **The command line prices a todo as another todo (#155, #156; issue
  114).** `add` and `revise` take `--as TODO`. A repeated `--as` writes
  `Least` of the references, sorted by id, so the order of the words changes
  no byte. `--as DIR/TODO` and `--as GENESIS/TODO` write `RefIn(genesis,
  todo)` with the whole genesis. The text before the last `/` is a genesis
  where it is exactly 64 lowercase hex characters, and the path of a store
  directory otherwise. No path is stored. The command refuses, with the exit
  status 2 and no object written: a todo that the store does not hold, the
  todo itself, a todo named twice, a price that puts the todo on a loop of
  references at the write's own instant, a directory with no `objects/`, a
  legacy chain, a store that leaves objects out, the store of the write
  itself, and a store with no prodrome or with two prodromes that hold the
  todo. The loop check is a courtesy outside the store's decision. `list`
  and `show` take `--with DIR`, repeatable, which reads other stores for the
  prices of the rows. Two directories of one store are one store, their
  objects joined (issue 125). `list` marks a row that waits, at any depth,
  on a store that the reading does not hold: `[waits on a store not read]`.
- **A snapshot: the price of a todo as it stands, written as a plain term
  (#167; stage 5, SPEC §7.2 "A snapshot", law 104).** `fpl::snapshot(links,
  node)` gives the link of a node over all of time as one term with no
  reference and no call: each stretch of the link compiled against the
  environment of the node's member. It refuses a node with a stretch on a
  loop or that does not link (`Unsnapped::OnLoop`, `Unsnapped::Unlinked`),
  a term deeper than the bound (`TooDeep`), a term with an instant that the
  grammar does not print (`Unprintable`), and a term whose print nests
  deeper than a stored event holds, 126 levels (`Nests`,
  `fpl::TERM_NESTING`). `fpl::Taken` holds the term, each qualified
  reference that the walk meets and that names no node of the set, and the
  nodes that the function reads. `literal::nesting` gives the level of the
  deepest expression of a print, as the parse counts it. The command line
  writes a snapshot with `add` or `revise` and `--snapshot-of TODO` or
  `--snapshot-of DIR/TODO`, with `--with DIR` for the stores that the other
  todo reads, and writes a term with no reference and no call with `--term
  TERM`. The note of the write says where the term came from (`snapshot of
  TODO as read at ISO`). The command names, on the standard error, the first
  write that the stores hold to a todo that the snapshot read and that is
  dated after the instant of the snapshot, which the snapshot does not hold.
  No stored constructor and no event is new.
- **`fpl::steps` and `fpl::lacks` (#155, #156; SPEC §7.2, laws 113 and
  115).** `steps` gives one `First` for each reference of the piece in force
  of a term at an instant, and for each reference beneath a constructor that
  moves time. `lacks` gives each qualified reference that the walk of a node
  meets and that the set does not hold, as an `fpl::Lack`. `Stores::reach`
  and `Stores::target` give the node that a reference names. The walk of
  `loop_path` and `returns` takes its steps from `steps`.
- **The rows of one store, priced through other stores (#156; law 114).**
  `view::entries_with`, `stores_with` and `read_with` take the set `others`
  of other stores, and `Rows::with_stores` and `Rows::stores` are their
  counterparts in `prodrome-wire`. A host builds `others` with
  `fold::stores` over the union of the objects of the stores that it reads.
  `view::entries` and `Rows::of` are these with no other store.
- **`fpl::Links`: one link state for every row (#161; issue 144; law
  117).** `Links::new(&stores)` answers `link`, `link_term` and `lacks` for
  any node of the set, and keeps the graph of the references, its
  components, the stretches of each component and the schedule of each node.
  `fpl::link(node, stores)` is the value asked once. `view::read_with`, `view::entries`,
  `Rows`, the wasm export `next_changes` and the command line's waits link
  through one value. The value builds the components from the bottom up, so
  a chain of 10,000 references links on a stack of 1 MiB. The link of one
  node alone costs 1.1 to 7 times more than before on the sets below, because
  it builds the graph of what it reaches before it builds a term; a reader
  that links more than one node of a set makes one `Links`. On generated
  sets (`cargo run --release --example link_cost -p prodrome-core`),
  `view::entries` takes, before and after:

  | set | before | after |
  |---|--:|--:|
  | 200 random todos | 5.1 ms | 5.1 ms |
  | 2,000 random todos | 76 ms | 67 ms |
  | 10,000 random todos | 546 ms | 487 ms |
  | a chain of 1,000 | 807 ms | 19 ms |
  | a chain of 10,000 | stack overflow | 235 ms |
  | a ring of 50 | 172 ms | 7.7 ms |
  | a ring of 200 | 13.9 s | 148 ms |
  | 2,000 todos that reach an unknown todo | 1.15 s | 74 ms |
  | 10,000 todos that reach an unknown todo | 15.3 s | 419 ms |
- **The cost of an append and of a receipt (#160; issue 158; law 123).** A
  run of appends to one entity takes time that grows linearly with its
  length. An append read every write to its entity twice: once to ask the
  refusal of the product of all of them (`Product::grows`), and once to find
  the heads, its deps. The fold of a store now keeps, for each entity, the
  heads and, for each inflationary register, the writes of its reading, and
  updates them as it places each write. An append reads only what the fold
  keeps. The names, the deps, the refusals and the readings do not change.
  On generated data, 10,000 appends to one entity in memory took 19.1 s
  before and take about 110 to 150 ms now. On disk they took 20.2 s and take
  1.0 to 2.7 s. An entity of 10,000 concurrent writes folds cold in 158 ms
  (30 ms before), and one append above them takes 13 ms (199 ms before).
  Where those 10,000 writes are incomparable values of one inflationary
  register, the cold fold takes 39 s (28 ms before) and the append 34 s (23
  s before): each write is compared with each value of the reading. Run
  `cargo run --release --example append_run -p prodrome-core` and `...
  --example wide_run ...` for the tables. `MemoryStore::receive` and
  `Overlay::receive` held a second reference to the DAG until
  `Memory::admit` ran, so each receipt copied the whole DAG; they change the
  DAG in place now. On generated data, two writers who append 10,000 events
  to one entity and sync after each turn of 5 took 1.9 s of appends and 3.7
  s of syncs, and take about 150 ms of each now.
- **The twin index (#157; issue 80; law 116).** The twin check of an append
  (SPEC §3) printed every held event with the same key and instant again for
  each append. The store now groups those objects by the digest of the print
  of their events (`event_id`) and prints each held event once. The names
  that `append_all` answers and the objects it writes do not change. On
  generated data, 10,000 appends with one key and one instant made
  50,015,000 prints in 42.4 s before, and make 29,998 prints in 8.3 s now.
  Run `cargo run --release --example twin_run -p prodrome-core` for the
  table.
- **A finding has a short form, and law 1 has a check over a directory
  (#153; law 111).** `Finding::short()` returns a `Short` that prints the
  kind of the finding and the names of what it is about, and nothing else:
  `tampered <name>`, `unparsed <name>`, `garbage objects/stray.tmp`, `io`.
  `Display` prints the same sentence as before, byte for byte. A host that
  read a sentence to learn what happened matches on the variant of `Finding`
  instead, and a host that must not print the content of a store prints
  `finding.short()`. `store::verify_prints(root)` checks that each file of
  `root/objects/` is named `<name>.py`, that its bytes hash to the name,
  that they parse as one literal of SPEC §2 in the open vocabulary, and that
  they are the canonical print of that literal. It names no schema and
  changes nothing. The new variant `Finding::Uncanonical(name)` reports a
  file that hashes to its name, parses, and is not canonical; only this
  check reports it. `dag::read_print` is the one function that reads a
  print, and `dag::decode` is `read_print` at a schema.

### Fixed

- **The walk of `loop_path` keeps its own stack (#164; law 120).** It took
  one frame of the call stack for each reference that it followed, and on
  one MiB it overflowed at a chain or a loop of about 1,019 todos in a
  release build. `view::entries`, which gives the loop path of each row on a
  loop, reads a ring of 3,000 todos on one MiB now. The walk takes its steps
  in the same order.
- **`scripts/check.sh` with no argument stops at a failed command of
  `lint` (#164).** It ran `lint && test`, and bash does not apply `set -e`
  inside a function on the left of `&&`, so a failed `cargo doc` did not stop
  it when the last command of `lint` passed. The CI runs the two parts as
  two calls, and was not affected.

### Known

- **Issue 168: two holders of one memo file can read different relations.**
  The law `memo_file::two_holders_over_one_file_are_one_relation` fails on
  one generated script of writes of two holders. The fault is in 0.11.0 too.
  This release does not change it.

### Laws and vectors

- **New laws (SPEC §9), each with the property test that checks it:**
  laws 100 to 103 (`core/tests/all/expansion.rs`; #151); law 104
  (`core/tests/all/snapshot.rs`, `snapshot_vectors.rs` and
  `cli/tests/snapshot.rs`; #167); law 111 (`core/tests/all/finding_kinds.rs`;
  #153); law 112, the renumbered law of declared schemas (#154); laws 113
  and 115, `fpl::steps` and `fpl::lacks` (`core/tests/all/link_laws.rs`; #155
  and #156); law 114 (`core/tests/all/sets.rs`; #156); law 116
  (`core/tests/all/twins.rs`; #157); law 117 (`core/tests/all/link_laws.rs`;
  #161); law 118 (`core/tests/all/definitions.rs`; #159); laws 119 to 121
  (`core/tests/all/depth.rs`, `depth_calls.rs` and `depth_readers.rs`; #164);
  law 122 (`cli/tests/words.rs`; #166); law 123
  (`core/tests/all/append_basis.rs`; #160).
- **The law "A declared schema is its interpretation" is law 112 (#154).**
  SPEC section 9 gave the number 40 to two laws. Law 40 stays "A store reads
  the largest down-set it holds", which the tests and the doc comments of
  the code cite by that number. The declared-schema law takes the next free
  number, 112. Earlier releases call it law 40: read "law 40" in an entry
  about a declared schema (design §5, stage 10) as law 112. No law changes
  its text. `scripts/law_numbers.py` is new. It fails when SPEC section 9
  holds a number twice or out of order, when a list item renders another
  number than the one written, or when a "law N" in a tracked file names a
  number that section 9 does not hold.
- **Changed laws.** Law 2 gains a second exception: a `Defined` that arrives
  changes the earlier readings of the rows that did not link because the
  definition was not held (#159). Law 108 holds for the store of todos with
  definitions, and law 110 for the store that the command line of 0.11.0
  wrote, which `core/tests/fixtures/todos-0.11` holds with the answers of
  that release (#159).
- **New vectors, written by hand.** `conformance/bodies.py` (seven bodies and
  eleven calls; #151), `conformance/finding.py` (one tiny store for each kind
  of finding but a cycle; #153), `conformance/define.py` (six stores of todos
  with definitions; #159) and `conformance/snapshot.py` (the snapshot of the
  worked case, its print and its readings; #167). The vector vocabulary gains
  `Expansions`, `BodyCase`, `CallCase`, `Findings`, `FindingCase`, `File`,
  `Bytes`, `Directory`, `Found`, `Defines`, `DefineCase`, `Wrote`, `Priced`,
  `Named`, `Snapshots` and `SnapshotCase` (SPEC §2). No vector of 0.11.0
  changes.
- **New fixtures.** `core/tests/fixtures/todos-0.11` (a store that the
  command line of 0.11.0 wrote, with its answers), `todos-defined` and
  `todos-snapshot`, and `wasm/snapshots/defined.txt`.

## [0.11.0] - 2026-11-29

A loop of references heals (`docs/design-loops-heal.md`, stages 1 to 3,
pull requests #131, #142 and #146). A todo on a loop reads `∅` at the
instants at which its references return to it, and a revise that removes
the reference from the piece in force ends the loop from the revise's
instant on. Release 0.10 refused every todo that reached a loop or an
unknown todo in any piece of any function, at every instant. The release
also adds the hash of a term (#141) and three forms of the declared schema
language (#140), and gives a term a type for each of its stages (#147,
`docs/design-kernel-definitions.md`, stage 2): `Closed`, the term that a
link builds and that every evaluator reads, cannot hold a reference. A
store can also hold the events of two schemas over one DAG (#150).

No stored byte changes, so a host migrates no store. The readings of some
rows change, and each row that changes is a row that 0.10 reads as "does
not link" (law 98). Before you upgrade, list the rows of your stores that
change with the check in section 14 of `docs/guide.md`.

### Changed: calls that no longer compile, and what to write instead

- **`TermF` is `Kernel(KernelF<A>) | Ref { store, entity }` (#147).**
  `KernelF` holds the 16 constructs that are not references. Where a host
  matched `TermF::Flat { value }`, it matches `TermF::Kernel(KernelF::Flat {
  value })`. Where it built `Term::new(TermF::Flat { value })`, it builds
  `Term::layer(KernelF::Flat { value })` (a method of the trait `Stage`) or
  `Term::new(TermF::Kernel(KernelF::Flat { value }))`. `TermF::as_ref` is
  removed.
- **`KernelF`, `CurvePoint` and `Schedule` take a type of scalars (#147).**
  `KernelF<A, S: Scalars = Given>` has `traverse`, `map`, `children` and
  `kind`. `Scalars` gives the types of the number, instant, span and entity
  fields, and `Given` gives `f64`, `Instant`, `Delta` and `String`.
  `CurvePoint` is `CurvePoint<S: Scalars = Given>`, and `Schedule` is
  `Schedule<A, S: Scalars = Given>`. A host that names these types with
  their old parameters compiles unchanged, because `Given` is the default.
  `Schedule::new` and `Schedule::constant` stay over `Given`, and
  `Schedule::pieces` is new.
- **`Closed` is in `prodrome-term` (#147).** It is
  `prodrome_term::term::Closed`, and `prodrome_fpl::fpl::Closed` names the
  same type. It is the fixed point of `KernelF`, with `new`, `out`, `cata`,
  `para`, `any` and `normalize`. Write `Closed::of(&term)` for
  `Closed::of(term)`. `Closed::term` returns the `Term` by value, and no
  longer `&Term`, and `Closed::into_term` is removed: write `closed.term()`.
- **`term::normalize(&Term)` is removed (#147).** Write
  `Closed::of(&term)?.normalize()`. A term that holds a reference has no
  normal form that a reader reads.
- **`fpl::holds_absent` and `breaks::breakpoints` take `&Closed` (#147)**,
  and no longer `&Term`. Write `Closed::of(&term)` first, or pass the
  closed term of a link.
- **`Explanation::node` is a `Box<KernelF<Explanation>>` (#147)**, and no
  longer a `Box<TermF<Explanation>>`, because an explanation holds no
  reference. Match `KernelF::Flat { … }` where the host matched
  `TermF::Flat { … }`.
- **`fpl::link(term, specs)` is `link(node, stores)` (#142).** It returned
  `Result<Closed, LinkError>`. It takes a `&Node` and a `&Stores`, and it
  returns a `Linked`, a schedule of standings over all of time. It never
  fails. Build the set with `fold::stores(&state, now, policy)?`, which
  holds every prodrome of the DAG, the legacy chain included. Then call
  `link(&Node::new(fold::prodrome_of(genesis.as_ref()), key), &set)`. To
  read the link at an instant, match `linked.at(now)`, or call
  `linked.fulfillment(now, &env)`, on the three cases of
  `fpl::Standing`: `Term(closed)`, `OnLoop`, and `Unknown(nodes)`, the
  todos that the set does not hold. `Linked` and `Standing` take the type
  of the term as a parameter, `Closed` by default. The quick start in the
  documentation of `prodrome-core` shows the calls.
- **`fpl::link_in(term, specs, stores)` is removed (#142).** For a term
  that is no todo's function, call `link_term(&term, &prodrome, &stores)`,
  with the term's own prodrome as a member of `stores`. A term that
  `link_term` links is on no loop. Where it reads a todo on a loop, it
  reads `∅` for that todo. To read a todo, link its node with `link`, and
  not its function with `link_term`: for `alpha = OffsetBy(delta=Ref(alpha),
  …)`, `link_term` of `alpha`'s function reads the checklist, 0.5, and the
  row of `alpha` reads `absent` (law 14).
- **`fpl::Stores` is keyed by a `fpl::Prodrome` (#142).** A key is
  `Prodrome::Genesis(hash)` or `Prodrome::Legacy`, the chain that has no
  genesis. Write `Stores::with(Prodrome::Genesis(genesis), member)` for
  `Stores::with(genesis, member)`, and `member(&Prodrome::Genesis(genesis))`
  for `member(&genesis)`. The set holds the home prodrome of a link as a
  member, so the functions that 0.10 took as `specs` go into the set as the
  member of their prodrome. `Stores::function`, `Stores::target` and
  `Stores::members` are new.
- **`fpl::LinkError` is removed (#142)**, with its variants `Unknown` and
  `Cycle` and its conversion into `ProdromeError`. A `?` on the answer of a
  link no longer compiles, because a link does not fail. Match
  `Standing::OnLoop` and `Standing::Unknown(nodes)` instead. To print the
  reason, use `view::Unlinked` and `view::Loop`.
- **`view::Price` has private fields (#142).** Write `price.spec()` for
  `price.spec`, `price.linked()` for `price.linked`, and
  `price.standing()` for `price.value`. The standing is a
  `view::Standing`: `Value(Option<f64>)`, `OnLoop(path)` or
  `Unknown(nodes)`. `Price::read` builds a price.
- **`view::Entry` (#142, #146).** `Entry::value` returns
  `Result<Option<f64>, Unlinked<'_>>`, and no longer
  `Result<Option<f64>, &LinkError>`. A row on a loop reads `Ok(None)`.
  `Entry::unlinked` returns `Option<Unlinked<'_>>`. `view::Unlinked` holds
  the unknown todos and prints one sentence for each, as 0.10 printed
  `LinkError::Unknown`. `Entry::linked` returns `&Linked`, and no longer
  `Option<&Closed>`: match `linked.at(t)` for `Standing::Term(closed)`.
- **`breaks::Series` has the field `unlinked` (#142).** A struct literal or
  a pattern that names every field of a `Series` names `unlinked` too. For a
  closed term, the field is empty.
- **New variants of public enums (#140).** A match without a `_` arm on one
  of these enums adds an arm: `prodrome-declared`'s `Type::Real`,
  `Type::ReferenceTo`, `Poset::TotalFrom` and `Datum::Real`, and
  `prodrome-dag`'s `Finding::Unmet`.
- **The WebAssembly module (#142).** `link_in(term, home, stores)` takes
  the home member of `stores`: a genesis, or `null` for the legacy chain.
  `link` and `link_in` answer the JSON of a link: a closed term where the
  link is one `Term` stretch, which is every answer of 0.10, and otherwise
  `{"kind": "linked", "head", "knots"}` with a standing on each stretch.
  `fulfillment`, `explain`, `compile`, `next_change` and `series_knots`
  read a closed term or the JSON of a link. `fulfillment` reads a loop as
  `∅` and throws where the link does not link. `explain` names the
  standing. `compile` of a link with several stretches answers the print
  and the links of each stretch. `series_knots` adds the key `unlinked`
  where a span of the window does not link. `parse_stores` reads a legacy
  member. To read a todo, call the new export `link_node(genesis, key,
  stores)`.

### Changed: readings

- **A loop reads `∅` where and when it stands (#142, laws 93 to 98).** At
  each instant, a row reads the pieces of the functions in force at that
  instant. A loop or an unknown todo in an earlier piece, or in a piece that
  is not in force, decides nothing (laws 93 and 96). A row on a loop at `t`
  reads `absent` (`∅`), and its entry holds the path of one loop through it.
  A row whose references at `t` meet an unknown todo does not link at `t`,
  as in 0.10. A row that reads a todo on a loop reads `∅` for it, as each
  constructor reads an absent child (law 18 (a)). A reference beneath
  `Shift`, `Within`, `Periodic`, or the `term` branch of `After` or `Recur`
  reaches every piece of its target, so a loop through such a reference
  reads `∅` wherever the piece that holds the reference is in force. Where
  release 0.10 links a todo, the link and the reading are the same, byte for
  byte (law 98).
- **Twelve values of `conformance/absent/view.py` change (#142).** Each
  read `None`, "does not link", in 0.10. Nine rows read `'absent'`: three
  of `alpha` in seed 5, two of `beta` in seed 12, two of `gamma` in seed 20
  and two of `alpha` in seed 23. In each, the piece in force refers to the
  todo itself through the delta of its checklist, a loop of one. Three rows
  read `1.0`: one of `alpha` in seed 13 and two of `alpha` in seed 16. The
  todo is completed, and only its earlier pieces name a loop or an unknown
  todo. Section 6 of `docs/design-loops-heal.md` lists each row.
- **Two cases of `conformance/link.py` change (#142).** `Ref(todo='x')`,
  where `x` and `y` read each other, reads `∅`, with the loop path
  `x → y → x`. 0.10 refused it as the cycle `x → y → x`. `Ref(todo='z')`,
  where `z` is unknown, is `Unknown` at every instant, and still does not
  link.
- **`breaks::series_knots` gives no knot before its window (#142).** It put
  a knot one second before each jump in the window, also where that second
  fell before `from`, for a jump less than a second after `from`. A window
  that starts at least a second before each jump in it gives the same knots
  as before.
- **`next_changes` of the WebAssembly module (#142)** answers a row that
  does not link with its next change, and no longer with `null`.

### Added

- **The hash of a term (#141, law 99, SPEC §7.4).** `Term::hash` computes a
  name of 32 bytes that identifies a term's syntax: a fold with one step
  for each layer, which hashes the layer's own fields and its children's
  hashes with `memo::name`. The hash is total, also for an instant that the
  print refuses. `term::Hashed` holds the hash at each node, so that
  `memo::fold` memoises a fold over terms by their hashes, and
  `term::hash::stored` caches the hash of a stored term by its object's
  name in any `memo::Holder`. No reader uses the hash yet. `memo::Namer`
  builds the name of `memo::name` one child at a time, with no allocation,
  and `memo::name` gives the same names as before. `prodrome-term`
  depends on `prodrome-memo`.
- **A `Real()` field type in a declared schema (#140, law 105).** A field
  of this type holds a finite 64-bit float, the type
  `prodrome-declared::Real`, and the value `Datum::Real`. The event prints
  the number as SPEC §2 prints a term's number. The parse refuses an
  integer literal, `-0.0` and a literal that is not finite, and `Real::new`
  gives `0.0` for `-0.0`, so each real has one print. `Discrete()` or
  `Total()` can read a real field, and `Total()` compares reals as numbers.
  The WebAssembly module prints a real as a JSON number.
- **A total order with a least value, `Total(least=…)` (#140, law 106).**
  The least value is an integer over an integer field and a real over a
  real field. A register under this order can be inflationary, so a count
  that only grows can be declared with `Total(least=0)`. The parse of an
  event refuses a value below the least value. `Total()` keeps its text,
  its meaning and its name. The schema refuses an inflationary register
  under `Total()`, with a message that names `least`. The variant
  `Poset::TotalFrom` and the type `Least` hold the order, and
  `Declaration::least` gives the least value of a register.
- **A checked reference, `Reference(to=…)` (#140, law 107).** A
  `Reference(to='E')` field names an event of the constructor `E` of the
  schema. An append refuses an event whose such field names an object that
  the store holds and that is no `E` event. The append takes a name that
  the store does not hold, because the event can arrive later. `verify`
  reports, as the finding `Finding::Unmet`, each `Reference(to=…)` that
  names an object that the store does not hold, and each one that names a
  held object of another kind. `Reference()` does not change: its text, its
  name and what `verify` reports are the same. A reference adds no edge to
  the DAG (law 21). A schema written as code reports its references
  through the method `Schema::references`, whose default names none, so the
  todo schema reports nothing new. A schema that uses none of the forms of
  laws 105 to 107 keeps its text and its name.
- **The path of a loop in each reader (#142, #146).** `view::Loop`, which
  `Entry::looped` returns, prints the path of a loop: an arrow for a
  same-instant step, `(read at another time)` after a moved step, and the
  todos whose revise ends the loop. `Entry::loop_path` gives the path.
  `show` prints the text after `absent: `, for example `absent: on a loop:
  a → b → a; to end the loop, revise a or b to remove its reference`.
  `list` ends the line of a row on a loop with `[on a loop]`. The help of
  `show` and `list` says what `∅` means on a loop and how a loop ends.
  `prodrome-wire`'s `json_entry` has the new key `"loop"`, which
  `json_path` prints: `{"from", "steps": [{"to", "read"}], "text"}` where
  the row is on a loop, else `null`. The command line's `--json` and the
  WebAssembly module's `entries` print it. The viewer links each todo with
  `link_node` and shows the path beside `∅`. A todo on a loop, or one that
  does not link, has no explanation tree on its page. The item page of
  `typst/lib.typ` shows the text of the loop beside the price, and shows
  `does not link:` and the unknown todos where the function does not link.
  A row of `roadmap` on a loop says "on a loop".
- **The public items of a link (#131, #142).** `fpl::Node`,
  `fpl::Prodrome`, `fpl::loop_path`, `fpl::returns`, `fpl::Path`,
  `fpl::Step` and `fpl::Read`. Each reader of a closed term has a form over
  a link: `Linked::fulfillment`, `Linked::explained`,
  `observe::linked_next_change`, `observe::linked_observed` with
  `observe::Seen`, `breaks::linked_series_knots` with `breaks::Unlinked`,
  `chain::compile_linked` and `chain::compile_linked_chain`.
  `fold::prodrome_of` names the prodrome of a genesis, and `fold::stores`
  gives the legacy prodrome as a member. `topo::components` gives the
  strongly connected components of a graph.
- **`schema::kernel_fields` (#147)** gives the fields of a layer of the
  kernel. `schema::fields` does not change. The trait `Stage`, hidden from
  the docs, holds the constructors of a `Piecewise` (`layer`,
  `into_schedule`) for `Term` and for `Closed`, so `fpl::piecewise` and
  `fpl::least_of` take a schedule or terms of either stage. `mk_least`
  stays over `Term`. No stored byte, print, parse, hash, JSON or reading
  changes with the stages of a term, and no vector changes.
- **The definition of a standing, for tests (#131).** The module
  `prodrome-fpl::standing` holds the functions of section 1.2 of
  `docs/design-loops-heal.md`: the walk of a todo's references at one
  instant and `standing`, over a set of stores in which each member has its
  own environment. The module is private unless the feature `oracle` is
  on, and only the core's tests turn it on. Laws 93 to 98 use it as their
  oracle.
- **A composed schema, `schema::both::Both<A, B>` (#150, laws 108 to
  110).** A store can hold the events of two schemas over one DAG (SPEC §4,
  "A composed schema"; `docs/design-kernel-definitions.md`, stage 3). The
  key of `Both<A, B>` is `schema::side::Side<A::Key, B::Key>`. Each entity
  reads the registers of its own schema through `schema::both::Registers`,
  which holds the product of the entity's schema. Its vocabulary is a
  `schema::both::Union`, which `Union::new` builds only from two
  vocabularies whose event names the other does not admit and whose shared
  nested constructors have the same fields; it refuses the others with a
  `Collision`. A vocabulary lists its names for the union through the new
  trait `schema::both::Listed`, which the vocabularies of `schema::headed`,
  the todo schema and a declared schema implement. An event prints as the
  event of its own schema, so no stored byte changes, and a store of todos
  with no husk, opened at `Both<todo, B>`, reads as before. A reader of one
  schema reads its side through `Node::left` or `Node::right` of
  `prodrome-dag`, at the types of that schema, so `view::entries` and
  `Bind` read the todo side of a composed store unchanged.
  - A composed store reads no husk: it reads a print that does not hash to
    its name as tampered, and then refuses every write.
  - The composition goes one way. After the first event of the second
    schema, a program that opens the directory at the first schema alone
    reads that object as unparsed and refuses every write.
  - An event whose reference names an object of the other schema is refused
    by the composed append, where a store of its schema alone takes it.
- **`Product::of` and `Product::of_stream` (#150).** A fold makes an
  entity's product with `Product::of(key)`, so that a product with no write
  knows its entity; a composed product takes its side from the key. The
  default is `Default::default`, so no existing product changes. A stamp
  keeps a copy of its write at the schema of its side, made on first use,
  so that a composed product copies each write once.
- **`verify` asks one write of each register (#150)** whether the register
  is inflationary, where it asked the first object. For a schema of one
  kind, `verify` finds what it found.
- **Laws 93 to 98, 99, 105 to 107 and 108 to 110** in SPEC section 9, each
  with its tests.

### Vectors

Each vector below was added or changed by hand. No vector was regenerated,
and no program writes a vector file now: the examples
`generate_absent_vectors` and `generate_view_vectors` are deleted (#149),
because neither wrote the frozen files back, and `conformance/README.md`
says how a row changes: by hand, with its reason in the pull request and in
this file.

- `conformance/absent/view.py` (#142): the twelve values above, and no
  other byte. The generator `generate_absent_vectors.rs` does not
  reproduce the frozen files on the commit before that change, so the
  values were edited.
- `conformance/link.py` (#142): rewritten for the new case grammar, a
  schedule of standings for each case. The two cases above change. The
  seven other prints and readings do not change. The vector vocabulary
  gains `Loops`, `LoopCase`, `LoopStore`, `LoopEvent`, `LoopReading`,
  `LoopRow`, `Stretch`, `LoopPath` and `LoopStep`, and loses `Refused`.
- `conformance/loops.py` (#142) is new: the seven cases of section 4 of
  `docs/design-loops-heal.md`, 45 rows, with their values and their loop
  paths.
- `conformance/hash.py` (#141) is new: the exact bytes and hashes of
  fourteen terms.
- `wasm/snapshots/dag-1.txt` (#142): each row of `entries` gains
  `"loop": null`. No row of its store is on a loop.

## [0.10.2] - 2026-11-29

Only `prodrome-cli` changes what it did: the exit statuses of the command
line, and the fields of its library type `Reading`. The Rust API of every
other crate of 0.10.1 is unchanged, and `prodrome-wire` is new. No stored
byte changes.

### Added

- **`prodrome list --json` and `prodrome show --json`.** A program that
  drives the command line reads one JSON object on one line, and does not
  match the text. The object has the shape that the WebAssembly module's
  `entries` prints (`at`, `entries`, `order`, `records`, `created`). The
  flags `--at` and `--untrusted` give the same shape. The text output does
  not change. No stored byte changes.
- **The crate `prodrome-wire`.** It holds the functions that print a row
  (`json_entry`), a content record, and the answer that lists rows
  (`json_entries`). They moved from `prodrome-wasm-exports`, which now calls
  them, so that the command line and the WebAssembly module print through one
  function. The JSON that the module prints does not change.

### Changed

- **The command line has five exit statuses.** `done`, `cancel`, `reopen`,
  `revise` and `show` exit with 3, and no longer with 2, when the store holds
  no todo with the id. The message on the standard error does not change.
  These verbs and `add` check that the store leaves no object out before they
  check the id, and refuse with 2 where it does, because a damaged file may
  hold the `Created` of the todo.
  With `--json`, `list` and `show` exit with 4 and print nothing when the
  store does not verify, which means that `prodrome verify` reports a finding.
  They exit with 2 when two prodromes of the store hold a todo with one id,
  because the JSON has no key that tells the two rows apart. Without
  `--json`, a reading prints its text and exits with 0, as before. Each
  verb's `--help` lists its statuses.
- **The WebAssembly module's `entries` refuses a store in which two
  prodromes hold a todo with one id.** It printed two rows with one id, and a
  `created` entry that mixed the two todos. The answer for any other store
  does not change.
- **`prodrome_cli::Reading` holds its rows in one field, `rows`.** The fields
  `at`, `entries`, `dag` and `nodes` are the methods of `prodrome_wire::Rows`.

## [0.10.1] - 2026-11-28

### Added

- **A guide: a store you can share later
  (`docs/guide-a-store-you-can-share-later.md`).** The guide explains the
  choices that cannot change after a store's first object: the genesis,
  the actor names, one store for each audience, references between stores,
  the schema, signatures, what must never go into a shared store, and how
  to follow and merge stores today. The test `cli/tests/guide.rs` runs each
  command of the guide and compares each output that the guide shows, and
  `cargo test` runs each Rust sample of the guide as a documentation test
  of `prodrome-core`. No stored byte and no API changes.
- **A workflow publishes a tagged version to crates.io
  (`.github/workflows/publish.yml`).** On a pull request that changes a
  manifest, the workflow packages every publishable crate and builds each
  crate from its package. A person starts an upload by hand and names the
  version, and the workflow uploads the tree of that version's tag.

### Fixed

- **`prodrome-store` can be published.** The store's tests depend on
  `prodrome-core`, and the core depends on the store. That test dependency
  named a version, so cargo looked for the core on the registry when it
  packaged the store, and neither crate could be published first. The
  dependency names a path and no version, and cargo leaves it out of the
  published manifest. Version 0.10.0 cannot be published for this reason.
  No API and no stored byte changes.

## [0.10.0] - 2026-11-28

### Added

- **The viewer's `read` can explain every todo in one reading.** `read`
  takes `explained`: `"focus"` explains the page's focus only, as the
  viewer's pages ask, and `"every"` explains every todo. A program that
  writes the page of every item, such as a static site, asks for `"every"`
  and does not fold the store a second time to explain each todo.

- **The viewer shows any public store named in its address, and several
  stores as one list (docs/design-viewer-stores.md).** A link names each
  store after `#/?`: a base URL under which `objects/` lies, or
  `gh:owner/repository[@ref][/dir]`, each with an optional label and an
  optional pinned genesis. The page reads a store's `index.json`, or
  GitHub's tree listing where there is none, and keeps only the objects
  that the core keeps. It names each object that it leaves out, and why.
  The list of several stores is the core's list over the union of their
  objects: each row names its store, items of two stores never merge, and
  an item that waits on an item of another loaded store reads that item's
  price and links to it. With no store in its address, the page shows the
  site's own store as before. The page sends no address to its own host.
  The page names every address above the list, caches only objects that
  the core checked, and bounds what one address costs
  (docs/design-viewer-stores.md, section 6). The sanitiser of typeset HTML
  also drops styles, forms, SVG animations, `name`, and every link of an
  SVG `a` that an HTML link may not have.
- **prodrome-wasm exports `link_in(term, specs, stores)`** (SPEC §7.2, law
  41). It links a term as `link` does, and binds each qualified reference
  in `stores`, the `prices` answer of a set of stores. No stored byte
  changes.

- **A store says when it is opened whether other programs may change it
  (SPEC §3, "The doors a store has"; laws 84 to 86).** `Doors::Shared`, the
  default, keeps the rule that a decision lists `objects/`. A store opened
  with `Doors::Alone` lets a decision trust the mark of the last hold, so
  an append on a handle that has read the store takes 5.8 ms in place of
  121 ms, and a post of 256 objects 30 ms in place of 150 ms, on a
  generated store of 50,000 objects. An object that arrives
  by a door such a store said it lacks is reported by `verify` and read by
  a fresh handle. A hold in which a write failed keeps no mark, so the next
  decision lists and removes the temps; the mark is drawn from the
  system's random source, so two forked processes never draw the same
  one; and a change of a handle's doors forgets its mark. The example
  `store_doors` measures a store opened either way. No stored byte
  changes.
- **The mark of the last hold lets a warm handle read without a listing
  (SPEC §3, "The mark of the last hold"; laws 40, 45 and 81).** Every hold
  of a store's lock writes a fresh random mark into `root/.writes`. A
  handle that has read the store reads that file, and lists `objects/`
  only when the mark is not the one it keeps. A read on such a handle of a
  store of 50,000 objects takes 0.08 ms in place of 130 ms. A change by a
  door that the store does not own is read at the next hold of the lock;
  after such a door, a host calls `record_heads()`. Every process that
  writes a store moves to this version together: an older binary holds the
  lock and writes no mark, so its writes are a door to a newer one. A new
  store's `.gitignore` also holds the line `/.writes`; the host of an older
  store adds that line, and `verify` reports a `.heads` or `.writes` that
  the `.gitignore` does not name (`Finding::Unignored`). No stored object
  changes.
- **A large batch of placements costs one sync of its bytes (SPEC §3, "A
  write is durable", laws 82 and 83).** A batch of 256 prints or more, on
  Linux 5.8 or later and on ext4, XFS, btrfs or ZFS, writes every temp
  file first, makes all of them durable with one `syncfs` through a handle
  opened before the first byte, renames them parents first, and syncs
  `objects/` once. A post of 2,560 objects takes 347 ms in place of
  1,180 ms on a generated store of 50,000. Every other batch syncs each
  file, as before. A staging or a sync that fails removes its temps, and
  the next hold of the lock removes the temps of a write that stopped. No
  stored object changes.
- **The file store reads, keeps and makes husks (SPEC §3, laws 71 to
  75, 77, 78 and 80).** A husk is a `Change` whose event has each sealed part
  replaced by the name of its key, kept under the name of the whole
  change. A schema that has sealed parts implements `store::Husking` and
  answers the new defaulted method `Schema::husk` with
  `HuskObject::of_other`. At such a schema, a print that does not hash to
  its name, from its keeper of record, reads as the husk that it holds or
  as tampered; at every other schema such a print is tampered, as before.
  `EventStore::husk(names)` replaces each named whole that holds a sealed
  part with its husk, under the store's lock, and never takes a whole
  back. `Dag::husks` names the husks that a DAG holds. `dag::decode` now
  takes a `store::Sender` and answers `store::Stored`, the whole or the
  husk. A husk is exactly one print: any other print that parses to the
  same object is tampered (law 78). The stored format gains the husk; no
  stored constructor changes, and `conformance/husk.py` holds the new
  vectors.
- **`store::Sender`, whose word a receipt takes for a husk.** A replica
  reads a print that does not hash to its name as a husk only from its
  keeper of record (`Sender::Keeper`); from a stranger
  (`Sender::Stranger`) such a print is tampered. The party that writes a
  store's directory speaks as its keeper (SPEC §3). The doors that take
  it are listed under "Changed".
- **`Secret::sign_whole`, which signs only an object held whole (law 80).**
  It refuses a name the history holds as a husk, or does not hold: a
  signature of a husk's name would prove a whole the signer never hashed.
  The wasm export `sign` signs through it.
- **`Proof::standing`, and `sign::Proved`.** A signature proves only the
  bytes that hash to its name. For a husk held under that name it vouches
  instead (§5, law 77): `standing` answers `Proven`, `Vouched` or
  `Unsigned`. `Proven` binds a husk that the proof vouches for, and
  `verify` does not report one as unsigned.
- **A run of appends (law 76).** `EventStore::append_all` and
  `Decision::append_all` decide a sequence of events over one look and
  place every new object at the end, with one directory sync, and stop at
  the first refusal with `Stopped`, which names the events placed before
  it. An append is a run of one, and so are the writes of `init`,
  `snapshot` and `merge` and the placement of a receipt. A placement that
  fails leaves the store's memory as a cold read of its files (law 79).
  10,000 appends as one run cost one look in place of 10,000.
- **`codec::assert_pinned`, a pin of a schema's stored names.** A test
  gives the constructors as text, one `Name(field, …)` on each line, and
  the function fails unless the declared constructors spell that text. The
  reference payload, `Heads`, the note schema, the two tag schemas and the
  test schemas of this repository pin their constructors with it.
- **A derived sum's variant can hold one record.** A variant whose one
  unnamed field is a record, as `Email(Draft)`, prints and reads as the
  record's call, with the record's constructor and fields. Two variants
  whose constructors have one name are refused when the program compiles.
  `codec::distinct` is the check.
- **`TodoId` is a `Literal`, as `Actor` is.** Its literal is its text, and
  a read checks the text with `TodoId::new`. A host's newtype over a
  `TodoId` derives its codec.
- **`#[literal(crate = path)]`, the path of the core in a derived impl.**
  A program that imports `prodrome-core` under another name gives that
  name, and needs no `extern crate` alias. The default is `::prodrome`.
  The option applies to a struct or an enum.
- **The script machine opens to its host (law 68).**
  `laws::script::run_with` reads the claimed reading under the host's
  policy, and calls the host's check after every step with each actor and
  what its replica holds, read-only, so that an application checks its own
  invariants on the same scripts. `laws::script::run` is `run_with` with
  the policy `Everything` and no check. `laws::Registers`, the reading that
  the laws compare, is public, and `laws::script::long_run` runs many
  scripts and returns their `Rate`, scripts and steps per second.
  `docs/script-law.md` shows the three with an example.

- **`#[derive(Literal)]`, in the new crate `prodrome-derive`.** The core
  re-exports it as `prodrome::literal::codec::Literal`. It writes the
  `Literal` impl of a struct with named fields (one constructor), an enum
  (one constructor for each variant) or a newtype, from the type's
  declaration. The options `rename`, `default`, `skip`, `with` and `new`
  keep a stored name, read a missing field as its default, leave a field
  out, give a field its own codec, and send the fields to a smart
  constructor. A struct that marks one field `#[literal(sum)]` has one
  constructor for each variant of that field's enum, with the struct's
  other fields first, as an event whose kinds share leading fields does.
  `Literal::CONSTRUCTORS` gives each derived type's
  constructors as data, so that a test can pin them. The reference payload
  and `Actor` derive their codec. Their prints and their reads, refusals
  and messages included, do not change, and no stored constructor changes.
  `docs/design-literal-derive.md` gives the routes that were weighed and
  the measurements.
- **`laws::script`, the script law (SPEC law 68).** A machine drives three
  replicas (in memory, an overlay, or on disk) through a random script of
  steps: appends with and without faults, partial and whole syncs in any
  order, refused receipts, key revocations (a key revoked more than once
  among them), reads at instants and through a cache, readings recorded at
  down-sets, snapshots, forgets and flushes. After every step it checks
  every invariant of law 68. It is generic over a schema, behind the
  `laws` feature, and `docs/script-law.md` shows an application how to run
  it. The core runs it over the todo schema and the tag set's two schemas,
  and a nightly run calls a longer run. `snapshot::attest` is the store's
  rule for what a snapshot attests, which `EventStore::snapshot` now calls.
  No stored constructor changes.

- **`prodrome-github` completes the roadmap items that a merged pull request
  names.** A pull request's description names each item that it completes
  in a line `Completes: <id>`. For a `pull_request` payload,
  `prodrome-github` checks that the store holds every named item. When the
  pull request has merged, it writes one `Completed` for each item, as
  `github-mirror`, at the instant of the merge, with the note `completed by
  pull request #N`, and a replay writes nothing. The new workflow
  `completes.yml` runs the check on every change to a pull request against
  `main`, and records the completions on every push to `main`, for the
  pushed commit's pull request and the recent merges. `pages.yml` publishes
  the viewer again when a `completes` run finishes. No stored constructor
  and no core API changes.

- **`Dag::heads`, the heads of a history derived from a DAG (SPEC law 65).**
  It answers the DAG's kept tips and the count of its objects. A host
  that places its own files derives its record of heads with it, and no
  longer builds a whole `Held` (with a fold over every object) to read
  the tips and the count. `Replica::heads` and the derived path of
  `EventStore::heads` call it, so the crate has one derivation. The
  WebAssembly fixture `core/tests/fixtures/dag-sizes` stays at 89,664
  bytes after `wasm-opt -Oz`.
- **`dag::Reach` and `Dag::reach`: a set of a DAG's objects as positions in
  its linear order (SPEC law 64).** A DAG keeps an index of its order
  beside the order: each object's parents as positions, and a search from
  a name to its position. A reach holds one bit for each object, so its
  closure, what lies outside it and its tips are walks over integers.
  `Frontiers::answer` and its records read a frontier's reach this way,
  for any token. On the new `frontier_pull` example (a generated DAG of
  30,000 objects, pulled in pieces of 1,000), a pull in the store's order
  takes about 80 to 110 ms in place of about 520 to 610 ms, and a pull in a
  host's own order with `record_with` takes about 75 ms in place of about
  840 to 1,050 ms. The answer to the last piece takes about 0.4 ms in place
  of about 21 ms. No answer's bytes change.
- **A store on disk records its heads: `EventStore::heads`,
  `EventStore::record_heads`, `Replica::heads` and `dag::Heads` (SPEC §3,
  laws 60 to 63).** The store keeps a file, `root/.heads`, that holds the
  tips of its history and the count of its objects. `heads()` reads that
  file, and one `stat` for each recorded tip, in place of a listing of
  `objects/`. A write removes the record, durably, before it places
  objects, and writes it once when it releases the lock, so no stop of a
  write leaves a served record that is not the derived heads. The record
  is derived and local, and the store writes a `.gitignore` with the line
  `/.heads` where the root has none. No object and no stored constructor
  changes. On the new `store_heads` example (a generated store of 30,000
  objects), `heads()` takes about 0.2 to 0.4 ms, and `tips()` takes about
  70 ms on a handle that has read the store and about 340 ms on a new
  handle in a new process. An append takes 66 to 73 ms, against 59 to
  71 ms before the change.
- **A cache held in a file: `memo::Holder`, `memo::File` and `memo::Front`
  (SPEC §6, laws 51 to 58).** `Holder` is the one interface of a cache's
  pairs. `memo::Memory` holds them in memory, and `File` holds them in one
  file, so a new process reads what an earlier process computed. `Cache`
  is a holder under an eviction policy, `Cache::held` puts a policy over
  any holder, and `Front` reads a holder through a cache in memory.
  `memo::fold` runs over any holder. `Cache::forget` drops a set of keys
  and erases their values from the file. SPEC §6 gives the layout of a
  cache file. A cache file is a new kind of file, and no object of a store
  changes. On the new `memo_file` example (a generated store of 40,000
  objects and a cache file of 5.6 MB), a new process opens the warm file
  in about 25 ms and folds the store's tree with one hit. Without a cache
  file, the same fold takes about 85 ms. After one object is appended, the
  fold computes 10 to 14 of the tree's 50,000 nodes.
- **`sign::Checks` and `Proof::through`, a table of signature checks
  (SPEC law 49).** `Checks` keeps whether each `Signed` object verifies,
  under the object's content name, at most its capacity of them, the least
  recently used dropped first. It computes that name from the `Signed`
  object it is given, so no caller can make a check of one object answer
  for another. `Proof::through(dag, registrar, &checks)`
  answers what `Proof::of` answers, and a history read again checks only
  the signatures that the table does not hold.
- **`digest::Tree::cover`, the nodes that tile a span of lines (SPEC law
  50).** Over any `Measure`, it answers the largest nodes that lie within
  the span, in order, or `None` for an empty span or one past the last
  line.

### Changed

- **Every public item of the thirteen crates is reviewed, and 15 lose
  `pub` (issue #92, section 14 of `docs/design-core-face.md`).** The note
  lists each item with its reason. The library is below 1.0, so these
  narrowings are in one release, with no deprecation release. No
  behaviour, stored byte, canonical print, conformance vector or law
  changes. These items are narrowed, by crate:
  - `prodrome-data`: `BitSet::open`; `Change::to_value` and
    `Change::from_call`; `Genesis::to_value` and `Genesis::from_call`;
    `Snapshot::to_value` and `Snapshot::from_call`; `Signed::from_call`;
    `KeyAdded::to_value` and `KeyAdded::from_call`; `KeyRevoked::to_value`
    and `KeyRevoked::from_call`; `literal::codec::required`, which
    `payload::required` calls and which stays public;
  - `prodrome-dag`: `registers::Folded::push`;
  - `prodrome-fpl`: `breaks::SAMPLES`.

  Ten items of `prodrome_data::literal::codec` that the derive of
  `Literal` calls are now `#[doc(hidden)]`: `read`, `read_or_default`,
  `call_of`, `headed_len`, `headed_names`, `headed_table`, `names_field`,
  `distinct`, `Site` and `Reader`. They stay public, because the derive's
  output names them, and they carry no promise. Every `#[doc(hidden)]` item
  of the library now starts its doc with "For this library's own code; no
  promise.", and the note lists all of them. The root doc of
  `prodrome-core` says which crate to depend on for each kind of program,
  with the size of each set in tokens, and `README.md` and
  `docs/guide.md` point at the crates. `scripts/outside.py` lists who names
  each public item. The docs of the ten longest items of each crate, and
  of each item that changed, are shorter.

  **Migration.** A program that names none of the items above, on the
  facade or on a crate, changes nothing. A program that names one changes
  as follows. Read and print an object through `Envelope`
  (`Envelope::from_value`, `Envelope::to_value`) in place of the
  conversions of `Change`, `Genesis`, `Snapshot`, `Signed`, `KeyAdded` and
  `KeyRevoked`. Fold nodes with `Folded::insert` or `registers::extend` in
  place of `Folded::push`. Copy the constant 96 in place of
  `breaks::SAMPLES`, and call `payload::required` in place of
  `codec::required`. A hand-written codec that called a hidden helper of
  the derive keeps compiling, and reads fields with `Fields::of` and
  `Fields::get`.
- **The smart constructors refuse a span that does not fit in 64 bits of
  microseconds and an instant outside the years 1 to 9999 (SPEC §7, "The
  time axis").** `mk_shift`, `mk_within`, `mk_decay`, `mk_after` and
  `mk_periodic` refuse the span, and `mk_decay`, `mk_curve`, `mk_after`,
  `mk_recur`, `mk_periodic` and `mk_piecewise` refuse the instant. The
  literal reader already refused both, so no stored term changes. A term
  that these constructors refuse could not be printed. The constructors
  already returned a `Result`, so no signature changes. `us_of`, a hidden
  function, returns an `i128` where it returned an `i64`.
  `Schedule::shift` drops a knot that falls after the last instant of the
  axis, and turns a knot before the first instant into the head. The new
  public items are the constants `FIRST` and `LAST`, and the new hidden
  items are `advance`, `retreat` and `delta_of_us`.

- **`digest::view` takes two waters and the cost of a line (issue #104,
  SPEC laws 88 to 91).** The signature is
  `view(tree, line, summarized, waters)`. `line(node)` gives what a line
  costs in the view, and `Waters::new(high, low)` gives a high water and a
  low water at or under it. When a line's arrival puts the view over the
  high water, the view closes nodes until it costs at most the low water
  or no closing is admissible. Between two such merges, an arrival adds
  one part at the end of the view and changes no other part, so a reader
  that caches the view's text as a prefix keeps it. `digest::read` takes
  the same `line` argument, so that it stays a sound key. To keep the
  earlier behaviour, pass `Node::bytes` as `line` and `Waters::at(budget)`
  as the waters: `view(tree, Node::bytes, summarized, Waters::at(budget))`
  answers what `view(tree, summarized, budget)` answered, and
  `read(tree, Node::bytes, summarized)` the same name as
  `read(tree, summarized)`. No stored byte changes.
- **The readings of a schema's history are the crate `prodrome-reading`,
  and `prodrome-core` is a facade (issue #92, section 13 of
  `docs/design-core-face.md`).** A program that reads a todo's price and
  its row in a list can depend on `prodrome-data`, `prodrome-memo`,
  `prodrome-dag`, `prodrome-term`, `prodrome-fpl`, `prodrome-todo` and
  `prodrome-reading`: 63,808 tokens by `scripts/face.py --lines`, in place
  of the 114,465 tokens of `prodrome-core` and the crates below it. The
  new crate reads no store. `prodrome-core` holds only the law kit, behind
  the feature `laws`, and re-exports every other module at its old path,
  so a program that depends on `prodrome-core` changes nothing. No
  behaviour, stored byte, canonical print, conformance vector or law
  changes, and no item is renamed. Two hidden items are narrowed: `after`
  and `ratio` of `prodrome-term` became private. A program that moves to the
  new crate changes these paths:
  - `prodrome::fold` becomes `prodrome_reading::fold`, which holds
    `readings`, `env`, `specs`, `content`, `flatten`, `price`,
    `link_specs`, `member` and `stores`, and re-exports
    `prodrome_dag::fold` and `Kind`, `Registers` and `Write` of
    `prodrome_todo::todo`;
  - `prodrome::schema` becomes `prodrome_reading::schema`, which holds
    `Price`, `History`, `Bind` and `Row`, and re-exports
    `prodrome_data::schema`;
  - `prodrome::todo` becomes `prodrome_reading::todo`, which holds
    `Reading` and the impls of the four traits for `TodoEvent`, and
    re-exports `prodrome_todo::todo`;
  - `prodrome::view` becomes `prodrome_reading::view`;
  - `payload::spec_field` is `prodrome_todo::payload::spec_field`.

  `after` and `ratio`, which were public and `#[doc(hidden)]` in
  `prodrome_term::fpl`, are private to `prodrome-fpl`, because only the
  evaluator calls them.

- **The terms, the evaluator and the todo schema's events are crates of
  their own: `prodrome-term`, `prodrome-fpl` and `prodrome-todo` (issue
  #92, section 12 of `docs/design-core-face.md`).** A program that builds,
  prints and parses a term can depend on `prodrome-data` and
  `prodrome-term` alone: 26,827 tokens by `scripts/face.py --lines`, in
  place of the 113,095 tokens of `prodrome-core` and the crates below it.
  A program that also writes a todo's events adds `prodrome-todo` (31,870
  tokens), and a program that evaluates a term adds `prodrome-fpl` (32,532
  tokens with the data and term crates). Neither `prodrome-term` nor
  `prodrome-todo` depends on the evaluator. `prodrome-core` depends on the
  three crates and re-exports each moved item at its old path, so a
  program that depends on `prodrome-core` changes nothing. No behaviour,
  stored byte, canonical print, conformance vector or law changes, and no
  item is renamed or narrowed. A program that moves to the new crates
  changes these paths:
  - `prodrome::term` becomes `prodrome_term::term`, and
    `prodrome::schedule` becomes `prodrome_term::schedule`;
  - the smart constructors (`mk_flat`, `mk_decay`, `mk_curve`, `mk_conj`
    and the other `mk_*`, `least_of`, `checklist`), the spans (`Delta`,
    `div_delta`, `total_seconds`, `delta_from_hours`, `hours`),
    `print_term`, `parse_term`, `PRIORITY_POWER`, and `Env`, `Outcome` and
    `Candidates` move from `prodrome::fpl` to `prodrome_term::fpl`, which
    also re-exports `Instant`, `instant_of`, `datetime_of`, `iso`,
    `parse_iso` and `FplError` of `prodrome_data::instant`;
  - the rest of `prodrome::fpl` (the evaluator: `Closed`, `fulfillment`,
    `explained`, `link`, `link_in`, `Stores` and the others),
    `prodrome::chain`, `prodrome::breaks` and `prodrome::observe` become
    `prodrome_fpl::fpl`, `prodrome_fpl::chain`, `prodrome_fpl::breaks` and
    `prodrome_fpl::observe`. `prodrome_fpl::fpl` re-exports
    `prodrome_term::fpl`, so it holds every item of `prodrome::fpl`;
  - `prodrome::event`, `prodrome::payload` and `prodrome::reference`
    become `prodrome_todo::event`, `prodrome_todo::payload` and
    `prodrome_todo::reference`. The feature `reference` of `prodrome-todo`
    is on by default, and the feature `reference` of `prodrome-core` turns
    it on;
  - `TodoVocabulary`, `TODO_SIGNATURES`, `State`, `Spec` and `Content` of
    `prodrome::todo`, and `Registers`, `Kind` and `Write` of
    `prodrome::fold`, become items of `prodrome_todo::todo`, because the
    impl of `Schema` for `TodoEvent` must be in the crate of `TodoEvent`.
    `todo::Reading`, the readings of a todo and the impls of `Price`,
    `History`, `Row` and `Bind` stay in `prodrome-core`;
  - `prodrome::nest::Segment` is also `prodrome_data::segment::Segment`,
    because `mk_ref_in` checks a name by its rule. `prodrome_nest`
    re-exports it.

  The core no longer uses `chrono` in its library, so `chrono` is a
  dev-dependency of `prodrome-core`. So `prodrome-core` no longer turns on
  chrono's feature `clock` for a program that depends on it. A program
  that calls `chrono::Utc::now` or `chrono::Local::now`, and got the
  feature only through the core, turns it on in its own dependency on
  `chrono`.

  Two items that were private to the core are public and
  `#[doc(hidden)]` in `prodrome-term`, because `prodrome-fpl` and the
  readings call them and `pub(crate)` does not reach across crates:
  `prodrome_term::fpl::piecewise`, which puts a schedule of terms in normal
  form, and `prodrome_term::fpl::us_of`, a span in whole microseconds.
  Their docs start with "For the evaluator" and carry no promise between
  versions.

- **The store, the tag sets, the nests and the digest are crates of their
  own: `prodrome-store`, `prodrome-tags`, `prodrome-nest` and
  `prodrome-digest` (issue #92, section 11 of
  `docs/design-core-face.md`).** A program that opens a store, appends to
  it and reads it under a policy can depend on `prodrome-data`,
  `prodrome-memo`, `prodrome-dag` and `prodrome-store` alone: 63,091
  tokens by `scripts/face.py --lines`, in place of the 112,003 tokens of
  `prodrome-core` and the crates below it. `prodrome-core` depends on the
  four crates and re-exports each moved item at its old path, so a
  program that depends on `prodrome-core` changes nothing. No behaviour,
  stored byte, conformance vector or law changes, and no item is renamed
  or narrowed. A program that moves to the new crates changes these
  paths:
  - `prodrome::store` becomes `prodrome_store::store`, and
    `prodrome::snapshot` becomes `prodrome_store::snapshot`, which holds
    `attest` and `Attestation` and re-exports `prodrome_data::snapshot`.
    The crate depends on `prodrome-data` and `prodrome-dag`. The husk
    types and `Sender`, which `prodrome_store::store` re-exports, are in
    `prodrome_data::husk`;
  - `prodrome::tags` becomes `prodrome_tags`, whole, on `prodrome-data`
    and `prodrome-dag`;
  - `prodrome::nest` becomes `prodrome_nest`, whole, on `prodrome-data`,
    `prodrome-memo` and `prodrome-dag`;
  - `prodrome::digest` becomes `prodrome_digest`, whole, on
    `prodrome-data` and `prodrome-memo`;
  - `prodrome::event::Lifecycle` becomes `prodrome_data::event::Lifecycle`,
    because it holds only data. The other records of the todo schema stay
    in `prodrome-core`.

  The unit tests and the doc tests of the store drive it with the todo
  schema, so `prodrome-store` has `prodrome-core` as a dev-dependency.

- **The caches, the readings and the declared schemas of a store are
  their own crates, `prodrome-memo`, `prodrome-dag` and
  `prodrome-declared` (issue #92, section 10 of
  `docs/design-core-face.md`).** A program that reads the registers of an
  entity from its events under a policy can depend on `prodrome-data`,
  `prodrome-memo` and `prodrome-dag` alone. Their faces are 19,654, 7,697
  and 14,424 tokens by `scripts/face.py --lines`, 41,775 in all, in place
  of the 92,204 tokens of `prodrome-core` and the 19,231 of
  `prodrome-data` that such a program read before. `prodrome-core`
  depends on the three crates and re-exports each moved item at its old
  path, so a program that depends on `prodrome-core` changes nothing. No
  behaviour, stored byte, conformance vector or law changes, and no item
  is renamed or narrowed. A program that moves to the new crates changes
  these paths:
  - `prodrome::memo` becomes `prodrome_memo`, whole. The crate depends on
    `prodrome-data` alone;
  - `prodrome::declared` becomes `prodrome_declared`, whole. The crate
    depends on `prodrome-data` alone. A store reads a declaration through
    `EventStore::at`, which stays in `prodrome-core`;
  - `prodrome::dag`, `prodrome::registers` and `prodrome::sign` become
    `prodrome_dag::dag`, `prodrome_dag::registers` and
    `prodrome_dag::sign`. `prodrome_dag::sign` re-exports the object types
    of `prodrome_data::sign`, and `prodrome_dag::registers` re-exports
    `prodrome_data::stamp::Stamp`;
  - `prodrome::fold::read` becomes `prodrome_dag::fold::read`.
    `prodrome_dag::fold` re-exports the register algebra of
    `prodrome_data::fold`, with `Product` and `fold::sole`. The readings of
    a todo, such as `readings`, `env` and `flatten`, stay in
    `prodrome-core`;
  - `prodrome::policy::{Policy, Proven}` become `prodrome_dag::policy::…`.
    `Standing`, `Everything` and `Untrusted` become
    `prodrome_data::policy::…`, because they name only an `Actor`, and
    `prodrome_dag::policy` re-exports them. The trait `Policy` names a
    `Dag` in `Policy::at`, so it is in `prodrome-dag`, with its impls for
    the three types.

  The items of `prodrome-dag` that only `prodrome-core` uses are public
  and `#[doc(hidden)]`, with no promise between versions, and
  `prodrome-core` requires the exact version of each new crate. Of these,
  `Dag::husk` lets the kept tips and order go where a husk rests on other
  names than the object it replaces, `Folded::rewrite` passes over a stamp
  whose instant differs, and `Reach::insert` passes over a position past
  the order. The doc comments of `prodrome-declared` are shorter by the
  rule of stage 1, and its module example is the test
  `declared/tests/admit.rs`.
- **The conversions between a stored `Datetime` and an instant are in
  `prodrome-data` (issue #92, section 9 of `docs/design-core-face.md`).**
  The type `Instant`, the functions `instant_of`, `datetime_of`, `iso` and
  `parse_iso`, and the error `FplError`, which `parse_iso` returns, are in
  the new module `prodrome_data::instant`. `prodrome-core` re-exports each
  of them at its old path in `prodrome::fpl`, so a program that depends on
  `prodrome-core` changes nothing. A program that reads and writes the
  instants of events can depend on `prodrome-data` alone, and changes
  `prodrome::fpl::` to `prodrome_data::instant::` in these paths. The doc
  comments of `prodrome-data` are shorter, by the rule of stage 1, and its
  root doc lists what a program needs to build, stamp, print, parse and
  hash events. The face of `prodrome-data` is 19,231 tokens by
  `scripts/face.py --lines data`, in place of 22,291, and 11,669 tokens by
  the rustdoc measure, in place of 14,083. This change narrows no item. No
  behaviour, stored byte, conformance vector or law changes.
- **The data of a store is its own crate, `prodrome-data` (issue #92,
  stage 3 of `docs/design-core-face.md`).** A program that only builds,
  prints, parses and hashes events can depend on `prodrome-data` alone.
  Its public face is 22,260 tokens by `scripts/face.py --lines data`, and
  14,083 tokens by the rustdoc measure, in place of the 113,539 and
  52,026 tokens of `prodrome-core` that such a program read before. It
  depends on chrono, ed25519-dalek, memchr, sha2, thiserror and
  prodrome-derive. `prodrome-core` depends on it and re-exports each moved
  item at its old path, so a program that depends on `prodrome-core`
  changes nothing, except for the four items in the last item of this
  list. No behaviour, stored byte, conformance vector or law changes.
  A program that moves to `prodrome-data` changes `prodrome::` to
  `prodrome_data::` in these paths:
  - `literal`, `genesis`, `change` and `topo`, whole;
  - `event`: the names (`Hash`, `TodoId`, `Actor`, `Name`), `Envelope`,
    the envelope constructors, `ENVELOPE_SIGNATURES`, `EventVocabulary`,
    and the prints, parses and hashes. The todo schema's events
    (`TodoEvent`, `Created`, `Lifecycle`, `SpecRevised`, `Authored` and
    their `mk_*`) stay in `prodrome-core`;
  - `payload`: the field reads, such as `string_field` and `required`.
    `Payload`, `RECORD_PREFIX`, `record_signature` and `spec_field` stay;
  - `schema`: `Schema` and `schema::headed`. `Price`, `History`, `Bind`
    and `Row` stay;
  - `snapshot`: `Snapshot` and `mk_snapshot`. `attest` and `Attestation`
    stay;
  - `sign`: `PublicKey`, `Signature`, `Signed`, `KeyAdded`, `KeyRevoked`
    and `mk_key_revoked`. `Secret`, `Registrar`, `Proved`, `Proof` and
    `Checks` stay;
  - `fold`: the register algebra (`Product`, `Register`, `RegisterType`,
    `GrowSet`, `Order`, `Discrete`, `Inflationary`, `Total`, `grows`,
    `maximal`, `Frontier`, `Climb` and `fold::sole`). The folds and the
    readings stay;
  - `store::{Hashed, Husk, HuskObject, Husking, NotAHusk, Other, Sender,
    Stored}` become `prodrome_data::husk::…`, and `registers::Stamp`
    becomes `prodrome_data::stamp::Stamp`.

  `#[derive(Literal)]` still writes `::prodrome::…` paths. A program with
  `prodrome-data` alone writes `#[literal(crate = prodrome_data)]` on each
  derived type.

  Four items that only the library uses leave the public face, with no
  deprecation, because the version is below 1.0. `literal::print_float`
  is no longer public; `print_literal` prints a `Value::Float`. The
  macro `newtype_str!` is `#[doc(hidden)]` at
  `prodrome_data::newtype_str!`, and `prodrome-core` no longer exports it.
  `BitSet` is `#[doc(hidden)]` at `prodrome_data::bitset::BitSet`, and
  `prodrome-core` no longer exports it at `registers::BitSet`. `topo::Topo`
  is `#[doc(hidden)]`. Nineteen other items that only `prodrome-core` uses
  are public in `prodrome-data` and `#[doc(hidden)]`, because `pub(crate)`
  does not reach across crates; `docs/design-core-face.md`, section 8,
  lists them. A program can also reach a hidden item through a path of
  the facade, such as `prodrome::event::rests_on`. A hidden item carries
  no promise at either path, and `prodrome-core` requires the exact
  version of `prodrome-data`.
- **The viewer shows every item's text as written, and runs none of it as
  Typst.** An item's text comes from whoever can write to the store, and
  the issue mirror writes each issue's title, which anyone may write. No
  store can say yet who may write markup.
- **The doc comments of the core's public items are shorter (issue
  #92).** Each doc comment now states the item's contract in one
  sentence, keeps the invariants, hazards, outside facts and law numbers
  that the code does not show, and cites the section of `SPEC.md` for the
  rest. The public face of `prodrome-core` is the signatures and doc
  comments of its public items. Measured with `scripts/face.py`, it falls
  from 67,722 to 51,886 tokens, and in the line measure of
  `scripts/face.py --lines` from 131,100 to 113,381 tokens. No code,
  name, signature or stored byte changes. `docs/design-core-face.md`
  proposes the next stages: narrowing what is public, and dividing the
  core into crates.
- **Every door that takes prints from another party takes a `Sender`
  (SPEC §3).** A host whose schema has no husks passes
  `Sender::Stranger`, and reads as before:
  - `Replica::receive(seeds, print_of)` is now
    `receive(seeds, print_of, sender)`; an implementation of `Replica`
    takes the argument too.
  - `accept(from, to, chosen)` is now `accept(from, to, chosen, sender)`.
  - `sync(from, to)` is now `sync(from, to, sender)`.
  - `EventStore::adopt(source, digest)` is now
    `adopt(source, digest, sender)`.
  - `EventStore::adopt_objects(objects, digest)` is now
    `adopt_objects(objects, digest, sender)`.
  - `Dag::from_prints(schema, prints)` is now
    `from_prints(schema, prints, sender)`.
  - `dag::decode(schema, name, bytes)` is now
    `decode(schema, name, bytes, sender)`, and answers `store::Stored`
    (`Whole` or `Husk`) in place of the `Envelope`; `Stored::into_object`
    gives the object.
  - The wasm exports' `Replica::of`, `Replica::at` and
    `Replica::declared` take the sender as their last argument. A class's
    JS constructor reads as a stranger's, and `fromKeeper` reads as the
    keeper's. A `verify` row gains `husk`.
- **`Replica::kept` replaces `Replica::print` as the required method.**
  `kept(name)` answers the print a replica keeps under a name, the whole
  or its husk, and `accept` sends it. `print` is now a provided method
  that answers only bytes whose hash is the name. A host that implements
  `Replica` renames its `print` to `kept`; with no husks the two answer
  the same.
- **`Fields` refuses in the words of a derived read (SPEC law 69).**
  `Fields::of`, `Fields::among` and `Fields::get` are built on
  `codec::call`, `codec::call_of` and `codec::read`, the reads that a
  derived impl makes, so a hand-written read and a derived one word each
  refusal alike. `Fields::get` reads a field with `Literal::from_field`.
  `no_arm(sum, name)` takes the name of the sum's type and words its
  refusal as a derived sum does: `Reject is not one of Verdict's
  constructors`. `Fields::among` takes the name of the sum too, and
  `schema::headed::Body` gains `NAME`, the name of the body's type, which
  `Event::from_value` passes to it. What each read accepts does not change:
  a property compares the old `Fields` and the new one, and four readers of
  this repository as they were and as they are, over generated values and
  changed ones. Only the messages change, and no stored form changes.
  Every refusal of a field names the field: the default
  `Literal::from_field` leads a refusal of `from_value` with the field's
  context (`Heads.count: expected a natural number …`), and so does a
  derived newtype for its smart constructor's refusal. A refusal inside a
  nested record reads as a path (`Thread.first: Review.remark must be a
  string, got …`). `ProdromeError::within` leads a refusal with a context
  and keeps its kind. `dag::Heads` derives its codec. A breaking change to `Fields::among`,
  `no_arm` and `Body`.
- **An inflationary register reads the greatest of all its writes (SPEC
  §6, law 32).** The fold read every register from its frontier, so a
  write below the reading, which the append refuses and a receipt takes as
  a change whose deps name the higher write, lowered the reading. An
  inflationary register is now held by `fold::Climb`, which keeps its
  frontier and the writes that no other write outranks, and its reading is
  the maximal values of all its writes. The reading is a function of the
  object set, and it never falls as objects arrive. `receive` still takes
  every valid object, and `append` still refuses a write below its
  reading. In a history that appends wrote the reading is the frontier's,
  write for write, so no honest reading changes, and no stored byte and no
  conformance vector changes. `verify` reports a write below what it rests
  on (`Finding::Below`). A host's fixtures that were built by hand, as
  changes with chosen deps, can show this finding at their next `verify`:
  the review fixture of the wasm exports wrote `Closed` over `Review`, which
  the review order does not allow, and its close now rests on nothing.
  `verify` checks each write against the product of its nearest writes
  beneath it, so a chain costs one join for each write, and a schema with no
  inflationary register (`Product::climbing` is empty) costs nothing. `Product::frontier_mut` becomes
  `Product::join_to`, `Product::join` gets a default, `Product::climbed`
  states law 32 between two readings, `Frontier::grows` moves to
  `Climb::grows`, and `fold::sole::Sole` chooses how its register is held
  (`Sole::Held`, `fold::sole::Hold`) instead of overriding `Sole::grows`.
  The script law (law 68) writes a write below its reading as a fault
  (`laws::script::Writing::Below`), checks that no reading of an
  inflationary register falls, and runs over the proposal schema.
  `docs/design-inflationary-reading.md` gives the reasons and the costs.
- **`Payload` requires `Record`, and loses `KIND`, `FIELDS`, `fields` and
  `from_fields`.** `Record::CONSTRUCTOR` gives the record kind's name and
  fields, `Record::values` the values, and `Record::from_call` the read. A
  host derives `Literal` for its payload to get all four. `Literal` gains
  `from_field`, a read that names the field's context, and the payload
  helpers (`string_field` and the others) are reads of it. `mk_note`,
  `mk_subtodo` and `mk_todo` take any string type for their text. No print
  and no refusal message changes.
- **The printable set of a string's print is the one of Unicode 16.0.0, in
  every build (SPEC §2, law 67).** This is a clarification, and it changes
  the name of no valid object. The printer writes a printable character
  outside ASCII as itself and any other one as an escape, so the set
  decides the print and the name of each object that holds a string. The
  printer asked the crate `unicode-general-category` at any version 1.x
  for each category, so a version with the data of a later Unicode would
  print a newly assigned character as itself, and would give the object
  another name. The set is now a table in the core,
  `literal::printable`, that `scripts/printable.py` generates from the
  `UnicodeData.txt` of Unicode 16.0.0. SPEC §2 names the version and
  states the SHA-256 of the set. A test compares the table with version
  1.1.0 of the crate for every character, and names each code point that
  differs. The function `literal::is_printable` moves to
  `literal::printable::is_printable`. Unicode 18.0.0 assigns 17,810 code
  points that are unassigned in 16.0.0, and each of them prints as an
  escape. The WebAssembly module has a new export `printable`, which
  answers the Unicode version and the digest. The module
  `prodrome_bg.wasm` falls from 1,418,987 to 1,375,397 bytes, because the
  table holds only the printable set and not every category. No stored
  constructor changes.

- **`verify` finds a redundant dep with one walk over the linear order
  (SPEC law 66).** The rule reports a dep of a change that another dep of
  the same change rests on. It built the closure of each dep's parents, so
  a store of long histories cost time that grows with the square of a
  history's length. Where the DAG has a linear order, a change with one
  dep now costs no walk, and a change with more deps costs one walk down
  the positions of the order, from the deps to the least of them. Where
  the DAG has no linear order (a missing parent or a cycle), the rule
  builds the closures as before. The findings do not change for any
  store. On the new `verify_cost` example, a generated chain of 40,000
  changes verifies in about 170 ms in place of about 930 s.
- **`Reached::Known` holds a `&Reach`, `Reached` has a lifetime, and
  `Lacking::reached` returns it by value.** A host that read the reach as
  a `BTreeSet<Hash>` reads it through `Reach::len`, `Reach::contains` and
  `Reach::iter`, or collects `iter()`. The reach borrows the DAG that the
  answer reads, as `Lacking` already does.
- **The facts that a `Dag` keeps are compiled once, not once for each
  schema.** The tips, the linear order and the order's index are functions
  of the names and their parents alone, so their code no longer depends on
  the schema. On the new fixture `core/tests/fixtures/dag-sizes` (a
  program that uses `Dag` at three schemas, built for
  `wasm32-unknown-unknown` and run through `wasm-opt -Oz`), the module is
  89,664 bytes, against 103,838 bytes before the linear order was kept and
  105,009 bytes after.
- **`verify` reports a stale record of heads (`Finding::StaleHeads`).** A
  host that merges stores by their files (a union or copy of object files,
  a same-name move from a staging store, or a `git merge` or checkout of
  the directory) changes `objects/` without the store. After such a step,
  `verify` reports that the record of heads is older than the objects,
  until a write, a `decide`, a call of `EventStore::record_heads` or a
  deletion of `.heads`. A host that never calls `heads()` needs nothing
  else for correctness, because `tips()` and every decision derive. A host
  that expects a clean `verify` after such a step calls `record_heads` or
  deletes `.heads`. `Decision` now writes the record when it is dropped.
- **A DAG keeps its linear order, and `Dag::linearise` returns a borrowed
  slice (SPEC law 59).** A `Dag` derives its order on the first ask and
  keeps it until its objects change, as it keeps its tips.
  `Dag::linearise` returns `Result<&[Hash], ProdromeError>`, and a caller
  that needs to own the list calls `to_vec`. So a second answer of
  `Frontiers::answer` on a DAG that did not change orders no object, and
  `Dag::nodes`, `Dag::verify` and `EventStore::snapshot` read the kept
  order too. The kept order costs about 120 bytes for each object. On the
  new `frontier_answer` example (a generated DAG of 30,000 objects), a
  second answer from nothing takes about 3.6 ms instead of 32 ms. No
  stored byte and no answer changes.
- **`memo::Lookup` holds owned values, and `Cache::keys`, `Cache::pairs`,
  `Cache::findings` and `Cache::join` work over any holder.** A value read
  from a file is decoded, so a lookup owns it: `Lookup::Hit(V)` and
  `Lookup::Finding(Vec<V>)`. `Cache::join` takes `&mut impl Holder<V>`,
  `Cache::pairs` and `Cache::findings` take `&mut self` and answer a `Vec`,
  and `Cache::keys` answers an iterator of owned keys.
  `Cache<V, E>` is `Cache<V, E, Memory<V>>`, so code that names a cache in
  memory does not change. `Evict` has a new method `learn`, with a default.
- **The check of the examples' pictures compares pixels, not bytes.**
  `checks.prodrome-typst` compared each committed picture of an example
  with a fresh render byte for byte. The rasteriser does not give the same
  bytes on every machine: two builds of the one derivation differed in a
  few pixels (a normalised RMSE of 0.0004), so the check failed on any
  machine that rendered again and passed only where the binary cache held
  the first render. It now passes when the RMSE between the two pictures
  is at most 0.002, which three wholly changed pixels exceed, and fails
  when the two have different sizes.
- **`digest::view` no longer takes time quadratic in the log's length.**
  The view tries a closing with two queries of a segment tree that it keeps
  for each level of the tree. A segment tree is a binary tree over a
  sequence that answers a range's sum and its largest prefix sum in
  logarithmic time. The view keeps the nodes that may close and are not yet
  refused, so it does not scan every open node after each line. The view's
  answer is unchanged, and the new law `the_view_is_the_reference_view`
  checks it against a copy of the earlier view. On the new `digest_view`
  example (15,900 lines, a 16 KiB budget), one view at 3,000 of 3,938
  summaries goes from about 2.9 s to about 6 ms. With every node
  summarised, it goes from about 4.3 ms to about 5.5 ms.
- **A cold read of a store is several times faster.** On the new
  `store_read` example (23,901 objects, 151 MB), a cold `EventStore::dag`
  goes from about 2.95 s to about 0.69 s on four cores, from 3.07 s to
  1.32 s on two, and from 3.14 s to 1.79 s on one, on an x86 machine
  without the SHA instructions. The literal parser reads bytes and copies
  a string's text between escapes in one piece, with `memchr`, a new
  dependency of the core: it parses about 3x faster on one thread. A store
  reads, hashes and decodes its files, and takes their metadata, on every
  core that `std::thread::available_parallelism` reports, and on one
  thread where it reports none, as in the browser. The history is built
  over places instead of names, a memory that held nothing derives its
  tips in one pass, and an object name (`Hash`) compares by the 32 bytes
  of its digest, held in place beside its text. Every object reads to the
  same value and the same name, and every refusal has the same words: the
  tests of `literal_parser.rs` compare the parser with a frozen copy of
  the one it replaced, and a new law in `events.rs` checks that a name
  orders as its text does. Without the SHA instructions, the SHA-256 of
  every file bounds the read: reading and hashing the files alone takes
  about 0.40 s on four cores of that machine.
- **A pull that lacks nothing walks no object (SPEC law 47 (d)).** When
  the tips recorded under a pull's token are the DAG's own tips,
  `store::frontier::Frontiers::answer` answers the new
  `Reached::Everything`: no closure is built, the objects are not put in
  their linear order, and `Lacking::record` records the same tips with the
  count of every object. Before, each such pull walked and ordered the
  whole store. `Dag::tips` is derived on its first ask and kept until the
  DAG's objects change, so a store of record that keeps its DAG answers it
  without a pass over the objects. A breaking change to `Reached`. Test
  `frontier.rs::a_token_at_the_store_s_tips_reaches_everything_and_lacks_nothing`,
  which also asks the same token over a DAG with one more object and is
  answered `Known`; the law's model accepts `Everything` exactly where the
  token's closure is every object.

### Fixed

- **An item page's link back to the list shows the list's title.**
  prodrome-typst's `item` takes `back-title`, the words of the link back to
  the list, with `Roadmap` as the default. The viewer passes the title that
  its list page shows. Before this change, the item page of a store with a
  label showed "← Roadmap", and the list page showed the label.

- **The evaluator no longer stops on a time shift past the calendar
  (SPEC §7, "The time axis"; law 92).** Evaluation panicked where it added
  a span to an instant and the sum left the range of the calendar type. A
  `Shift` of 100 million days did this, and so did a long `Within` window,
  a `Periodic` period, a `Decay` lead-up, and the search of `next_change`.
  A program that folded a store that held such a term stopped. Now every
  instant that evaluation computes is on the time axis, and a sum that
  would leave the axis stops at the end that it passes. A reading inside
  the axis keeps its value, its print and its vectors. `conformance/axis.py`
  is a new file of seven readings past the ends of the axis. The same change
  removes three more panics: the count of microseconds of a span of more
  than 292,000 years, the rounding of `div_delta` for a divisor of more
  than 2⁶², and `delta_from_hours` for an hour count of more than 2⁶³
  microseconds.

- **A list shows a todo that content records alone make (SPEC §6.7, law
  87).** A todo whose first event is an `Authored` record, with no
  `Created`, was missing from the open list of `prodrome list` and of the
  viewer, although its own page read it as open. Both lists asked for the
  todo's first `Created`. A §6.7 row now carries `begun`, the least instant
  of the events that name its todo, of any kind, and `Entry::exists_at(t)`
  is the one test of existence. The new field is a breaking change for code
  that builds a `view::Entry`. The command line's `list` and `show`, and
  the viewer's list, read it. The viewer's closed list keeps the same rows
  that exist. prodrome-wasm's row (`entries`, and `Todos.entries`) gains
  the key `begun`; the `created` map keeps its meaning and serves only as
  the body of a todo with no record. No stored byte changes.
- **The pull request checks verify the roadmap store after a write.** The
  `.gitignore` finding of `verify` (law 81) needs a `.writes` file, which a
  fresh checkout lacks, so the check of each pull request passed while the
  issue mirror, which writes first, failed. The check now verifies the
  `roadmap-data` store as it is checked out, and again after a copy of it
  takes a write. A run of the issue mirror, the pricing step or the
  completions that fails says so in a comment on its issue or pull request.

- **The append asks the schema's refusal of an entity's first write (SPEC
  §3, law 70).** `registers::deps_for` returned no deps for an entity that
  the writer held no write of, before it asked `Product::grows`. So an
  append took a first write that the schema's refusal refuses on the empty
  reading, and `verify` then found the write `Below`. A schema whose
  refusal is its order admits every value on the empty reading, so no
  schema of this repository showed the fault. `deps_for` now reads the
  entity's stream, the empty stream for an entity with no write, and asks
  `grows` of it in every case. Every append goes through `deps_for`: a
  store's, an overlay's, a store in memory's, the wasm exports' and
  `prodrome-github`'s. `Folded::stream` answers the stream of one entity,
  and five readers that looked it up by hand use it. A receipt still takes
  such a write, and `verify` still reports it. Law 70 states that the
  append refuses exactly what `verify` finds. The floored review schema of
  the tests (`core/tests/schemas/floored.rs`) refuses a merge that does
  not stand on a review, and the law's tests and the script machine (law
  68) run over it. No stored form changes.

### Added

- **The wasm exports read a schema whose key has several fields.** A row
  names its entity by every field of its key, each under its name, so
  `schema!` takes a schema such as `tags::membership`, whose key is a pair
  of a target and a tag. `Json::key_field` is now `Json::key_fields`, and
  the new `Json::key_values` gives the key's values as JSON; the trait no
  longer asks that a key be a string. The exports implement `Json` for
  the two `tags` schemas: a membership row names its target and its tag,
  and reads its `presence` as `"on"` or `"off"`, and an alias row reads
  its `alias` as the tag the name stands for, or `null`.
  `tags::membership::Membership::presence` is public again. The JSON of
  every other schema does not change. A breaking change to `Json` under
  this file's rule, for the exports crate alone. Tests in
  `wasm/exports/src/tags.rs`, over reviews tagged with labels.
- **The law kit (`prodrome::laws`), behind the `laws` feature, which is off
  by default.** The laws of SPEC §9 that ask nothing of a schema are
  functions an application runs over its own schemas and stores: `printed`
  (law 1: every print parses, prints back byte for byte and hashes to its
  name), `free`, `routed` and `valued` (law 33: a reading is a function of
  the object set, folded in any parents-first order a `Shuffle` gives, with
  objects folded twice, and split into two replicas; a write folds to its
  entity and joins exactly the registers it names; a register type values
  exactly those writes), and `synced` (law 35's join clauses, between
  replicas of any two kinds: a cut sync takes nothing, a down-set then the
  whole reads as the union, a second sync takes nothing, and either order
  into a third replica reads the same). `history` builds a history,
  `holding` a store in memory that holds one, `a_shuffle` draws a
  `Shuffle`, and `Shuffle::halves` splits a history into two replicas.
  Each law answers `Ok` or the law it found `Broken`, naming the first
  entity and register that differ with both sides. The feature adds the
  optional dependency `proptest`. The crate's tests enable it through a
  dev-dependency on the crate itself, and run the kit over the todo, review
  and note schemas (`schema_laws.rs`, `kit.rs`, `replica.rs`), with a
  known-broken input for each law. A MINOR change under this file's rule:
  new API only, and no stored byte, vector or export moves.
- **`tags`, mergeable tag sets (SPEC law 48).** A host implements
  `tags::Tagging`: the type of a target, the type of a tag (which can be
  the same type), and the field name of each. A compile-time check
  refuses two equal names, and the names `at`, `actor` and `to`. The
  membership schema prints `Added(<target>, <tag>, at, actor)` and
  `Removed(…)`, and its pair's register reads the greatest presence of
  its frontier under `Off < On`: an observed-remove set where an add
  wins. The alias schema prints `Aliased(<tag>, at, actor, to)` and
  `Unaliased(<tag>, at, actor)`, and refuses a tag as an alias of
  itself. Both schemas use `fold::sole::Bodies` for their one register.
  `TagSet::of` reads one prodrome of each store. It follows each name's
  chosen alias, reads a ring and every chain into it as the ring's least
  name, lists each `Disagreement`, and returns the events for `add`,
  `remove` and `rename`. A MINOR change under this file's rule: new API
  only. Tests in `core/tests/all/tags.rs`, over notes tagged with
  labels.
- **`fold::sole::Bodies<B>`, the register type whose value is an
  `Event<B>`'s body under the body's own `Order`.** A one-register schema
  whose reading is its bodies (a flag set off or on, a discrete label)
  writes no register type of its own: `One<Bodies<B>>` is its product. Two
  writes with equal bodies are one value, named by the least write, and an
  event whose body writes no register joins nothing. `Order` holds for a
  reference to an ordered value, as for the value. A MINOR change under
  this file's rule: new API only. Tests in `core/tests/all/bodies.rs`, a
  flag schema with an ordered body and a view that writes nothing, over
  laws 31 and 33.
- `store::frontier`, a frontier token for a pull over a wire (SPEC §3,
  law 47). `Token::of` names a set of tips by the sha256 of their sorted
  names, one on each line. `Frontiers::answer` reads a pull's token against
  a store's objects and answers a `Lacking`: what the token reaches, or
  `Reached::Unknown` when the store of record does not hold the token or
  the store no longer holds one of its tips, and the objects outside it in
  linear order. `Lacking::record` and `Lacking::record_with` record the
  tips of what the replica then holds, at most the kept number for each
  store, through `Records`, an effect that the host supplies. No stored
  byte changes.

### Changed

- The repository moved to the `fulfilium` organization: it is
  `github.com/fulfilium/prodrome`, and the viewer is at
  `https://fulfilium.github.io/prodrome/`. The links, the package metadata and
  the issue mirror's comments name the new home.

The Prodrome in the browser, a read-only viewer of this crate's roadmap
folded and typeset on the reader's machine, and GitHub issues mirrored onto
that roadmap. Typst and GitHub enter the repository only as optional extras
beside the core; `core/` and `cli/` depend on neither, and no stored byte
changes.

And `Absent`, the empty term (`docs/design-empty-term.md`): an object with no
claim on attention is priced by a term whose value is `∅`, so FPL is total
and an unpriced todo stops being a special case in every reader. A MINOR
change under this file's rule: no stored object changes, a term without
`Absent` reads exactly what it read, and the API breaks where a value was an
`f64`.

And the object store is durable and its fsck honest, which are PATCH fixes
under this file's rule: no stored byte changes, and a healthy store reads and
verifies exactly as it did.

And change identity (`docs/design-change-identity.md`, SPEC §3): a change is
named by its prodrome, its event and the writes it supersedes, never by
where it was written, so appending is idempotent, changes to different todos
are independent, and a conflict prices as its most urgent candidate. A MINOR
change under this file's rule: `Genesis`, `Change`, `Snapshot` and `Least`
are new constructors and no stored object changes; a legacy store derives,
linearises and verifies as it did, and reads as it did wherever no register
holds two candidates. The API breaks where a register had a winner.

And register types, stage 1 (`docs/design-register-types.md`): a register's
values are partially ordered and its reading is their maximal values. A
MINOR change under this file's rule: the todo's registers are discrete, so
every reading and every stored byte is as it was.

And register types, stage 2: a store is opened at a SCHEMA, the type of its
events, and the store, the fold, `verify` and the view are generic over one;
the todo schema is the reference one. A MINOR change under this file's rule:
no stored byte and no object name moves, and every vector reads as it did.
The API breaks wherever a type was parameterised by the payload.

And register types, stage 3: prodrome-wasm's exports are generic over a
schema, and a host builds ONE module of all its schemas with a macro, from a new
library crate. A
MINOR change under this file's rule: no stored byte moves, and every export
the reference module had answers byte for byte as it did.

And a schema's price is what the design says a valuation is: `Price`, the
term each candidate of a reading prices as, the reading priced as `Least`
over them. What the todo alone has, a price that changes with its history,
what a `Ref` reads of an entity, and what a list row shows, are `History`,
`Bind` and `Row`, each implemented only by a schema that has it. Unreleased
API only: `schema::Valuation` and the wasm's `PricedJson` never shipped in a
release, and every vector and export reads byte for byte as it did.

And a store remembers what it has read (`docs/design-register-types.md`
§6.1, stage 7's in-memory replica): a handle verifies each object once and
holds it with the fold of them all, so an append and a read cost the objects
new since it last looked and not the store. At 3,500 objects (17.6 MB) a
warm append falls from about 235 ms to about 15 ms and a warm read from
about 120 ms to about 8 ms (`core/examples/store_cost.rs`). A MINOR change
under this file's rule: no stored byte moves, every vector reads as it did,
and a store read through its memory reads exactly as one read cold. The API
breaks where `dag()` answered a copy.

And replicas (`docs/design-register-types.md` §6.1, stage 7): a store on
disk, a store in memory and an overlay are one `Replica`, `sync` is the
join of any two, and a coordinated decision is a type only the store on
disk has. A MINOR change under this file's rule: no stored byte moves,
every vector and export reads as it did, and the reference module's
classes gain a method.

And a change rests on what its writer saw (SPEC §3, laws 36 and 37): its
deps are its entity's heads, every write to it in any register that no
other descends from, where they were the frontiers of the registers it
writes. One writer's add and complete of one entity are no longer recorded
as concurrent, so the stream orders them as written and no instant has to.
A MINOR change under this file's rule: no shipped field changes and no
stored object moves or reads differently; an append over a history writes
a different object than before wherever its entity has a head outside the
registers it writes. A reader before this one reports such a dep as
writing no register its change writes.

And caches (`docs/design-register-types.md` §6.2, stage 8): a cache is a
tabulation of a pure function, a store of (key, value) pairs joined by
union, and hierarchical caching is one memoised fold over a
content-addressed tree of any shape. A MINOR change under this file's
rule: a new module, and no stored byte, vector or export moves.

And nesting (`docs/design-register-types.md` §6.3, stage 9, SPEC law 39):
a register may hold a history by its heads, a nest of such histories
flattens into one history keyed by path, renaming no object, and every way
one replica takes chosen objects from another is one restricted join. A
MINOR change under this file's rule: new API only, no stored byte moves,
the object model gains no constructor, and every vector and export reads
as it did.

And time's one type (`docs/design-register-types.md` §6.2): a behaviour
that is piecewise constant is a `Schedule<A>`, a step function with its
algebra law-tested, and what reimplemented one (a `Piecewise`'s pieces, a
register's history, the wire's environment over time, an observed value)
is one or a function of one, with one fold over time where there were two.
A MINOR change under this file's rule: no stored byte, vector or export
answer moves; the API breaks where a `Piecewise` layer had two fields.

And a change rests on its genesis (SPEC §3, law 43): what an object rests
on is the edges it names and the genesis it names, so a genesis is no
longer a head forever beside the changes begun from it, and no
linearisation puts a change before its genesis. A MINOR change under this
file's rule: no shipped field changes and no stored object moves or reads
differently; `snapshot()` over a prodrome holding anything writes a
different object than before, since its tips no longer hold the genesis,
and `conformance/change.py`'s snapshot chain is derived again for it.

And a reading is total over what a replica holds (SPEC law 44): a print
that does not parse at the schema a page reads at leaves out itself and
everything resting on it, as a store's largest down-set does (law 40), and
every reading of the wasm exports' classes answers what it left out instead
of refusing. A MINOR change under this file's rule: no stored byte moves; a
reading that refused now answers, with one key more; the reference module's
free functions answer and refuse as they did.

And the store of record reads totally, as a replica does (SPEC law 45): a
file of `objects/` that is no object is left out of every read of an
`EventStore` with what rests on it, and named in the `Dag` the read answers,
where one such file used to refuse every read. Writes still refuse while
anything is unread, naming the file. A MINOR change under this file's rule:
no stored byte moves, a healthy store reads, writes and verifies exactly as
it did, and a read that refused now answers.

And a digest (`docs/design-register-types.md` §6.5, SPEC law 46): a long
log of lines read through summaries, as a tree of the lines' names, a view
that tiles the log under a byte budget, and zoom. A MINOR change under
this file's rule: a new module, and no stored byte, vector or export
moves. `memo::balance` builds a different tree of a sequence than before
(every element at one depth, every chunk off the path to the last element
holding two or more), so a cache filled by a fold of a balanced sequence
misses once.

### Added

- **A generic event type for application schemas (`schema::headed`), and
  a product for a schema with one register (`fold::sole`).** `Event<B>`
  holds a key, `at`, `actor` and a body `B`, and implements `Schema`. It
  prints as `Constructor(<key fields>, at, actor, <body fields>)` through
  `literal::codec`. The trait `Body` gives the rest of the schema: the key
  type, the registers, the event constructors, the registers that a body
  writes, whether a policy is asked about it, the check of a key and a body
  together (`Body::admits`, with a typed `Refusal`), the print of the body
  and the parse of a whole event. `Event::new` asks `Body::admits` and is
  the only way to build an event, so every event that exists passed the
  check; a body whose `Refusal` is `Infallible` also gets the total
  `Event::of`. `KeyFields` gives the fields of a key, and every `Literal`
  key has one field. `Constructors<B>` is the vocabulary of `Event<B>`.
  `fold::sole::One<R>` is the product of a schema whose events write one
  register, `Only`. Its parameter is the register's type: a
  `RegisterType` that also implements `Sole`, which names the schema and
  can refuse an append that falls below the reading. `One` reads the
  frontier under that type, and joins a write only where the type gives
  the write a value, so an event that writes no register supersedes
  nothing. `Whole<E>` is the register type whose value is the whole event,
  so its reading is the frontier's candidates. A MINOR change under this
  file's rule: new API only, and no stored byte, vector or export moves.
  A note schema at `Event`, with a title that writes the register and a
  view that writes none, is the example of `schema::headed`'s module
  documentation (`core/src/schema/headed/example.rs`, inside every build's
  source), and the tests include the same file. Law 31 (a register type's
  reading) and laws 33 and 36 (schema laws) run over it, and
  `core/tests/all/note.rs` checks its print, its parse, the refusal of an
  empty name, a conflict that a third title settles across two replicas,
  and a view that supersedes no title.
- **A codec between Rust values and literals (`literal::codec`).** The
  trait `Literal` gives a type one stored form that reads back exactly,
  with `to_value` and `from_value`. `record` and `headed` build the call of
  a `Constructor` (a name and its field order), and `Fields` reads the call
  back by field name. `arm` and `no_arm` help a reader of a sum. The module
  implements `Literal` for `String`, `bool`, `u32`, `u64`, `usize`,
  `Datetime`, `chrono::NaiveDate` (as `YYYY-MM-DD`), `Option`, `Vec` and
  `BTreeSet` (a sorted tuple, each member once), and `event` implements it
  for `Actor` and `Hash`. The macro `text_literal!` implements it for a
  type whose literal is its text, read back through the type's
  `TryFrom<String>`. The macro `word_literal!` implements it for a type
  with a finite set of values, each printed as a word, and reads a word
  back from the list of all the type's values. `literal::Table` holds a list of `Constructor`s, which
  is the same type as before. A MINOR change under this file's rule: new
  API only, and no stored byte, vector or export moves. Tests in
  `core/tests/all/codec.rs`.
- **A store's reads are total (SPEC law 45).** `EventStore::tips`, `dag`,
  `folded`, `events`, `ancestors`, `concurrent` and `Replica::held` answer
  the history of the files that verify: a file failing its hash, not text
  or not parsing at the store's schema is held as unread, what rests on it
  waits, and the `Dag` answered names it in `excluded()` exactly as a
  replica handed the same prints does. A `Dag` holds the objects waiting
  outside its history, so `interior()` keeps every print and `excluded()`
  and `verify()` answer of it what they answer of the prints. The store
  reads what it lacks by `Dag::from_prints`, the replica's own function,
  and `verify` and `fsck`'s quarantine are views of the same look into an
  empty memory. `EventStore::decide`, and every write, refuses while
  anything is unread, with `Dag::whole`, which now borrows and names every
  print it refuses with. Laws in `core/tests/all/unread.rs`. The command
  line's `list` and `show` print what their reading left out on the
  standard error, each name with why and how many objects rest on it
  (`Outcome::left_out`).
- **A digest (design §6.5, SPEC law 46):** `digest`. `tree(leaves)` over
  a set of lines given in any order, each a `Leaf` with a name, the lines
  it rests on, a cost and a `Measure` (a monoid, `()` for none), ordered
  by `topo::linear`, a cycle refused as `Cycle`; a `Node`'s name, span,
  level, bytes, measure and children, and `Tree::settled` for a node no
  appended line renames. `pending`, the settled nodes whose summary can be
  written now; `view(tree, summarized, budget)`, the parts tiling the log,
  what they cost and what is `waiting` to be summarised, each closing,
  with what decay forces beside it, lowering the cost; `zoom`, a part's children; `Part::handle`,
  `first+lines`; `read`, a sound key for a cached view; `Measured`, the
  measure as a `memo::Algebra`. Laws in `core/tests/all/digest.rs`;
  `core/examples/digest_prefix.rs` measures what an append keeps of the
  printed view.
- **`topo::linear`:** the crate's one causal order, Kahn's walk with ties
  by key, which `Dag::linearise` now is and the digest orders its lines by.
- **`memo::balance` builds a tree that only grows:** a run closes at a
  boundary once it holds two, and a level's last run as it is, so an
  element appended renames only chunks holding the last element
  (`memo_balance.rs::an_append_renames_only_the_spine`).
- **What a history leaves out (SPEC law 44).** `Dag::excluded`: every
  name a set of prints holds or its objects rest on that is no object
  there, why (`Unread`, or `None` for a parent no print is), and the
  objects resting on it, by `Dag::above`, the up-set dual of `closure`.
  The interior is exactly the objects no `resting` names. `Dag::verify`'s
  unread and broken findings are read off it, unchanged. `Dag` implements
  `Extend`, the union with more objects. In the wasm exports, a class's
  history is the interior of what it was sent, and `tips`, `since`,
  `readings`, `proven`, `entries`, `prices` and `next_changes` each answer
  `excluded: [{name, why, resting}]` beside what they read (`why` is
  `"failed to parse: …"`, the parse's refusal); `Read::whole` refuses for
  an answer with no room for it. Laws in `core/tests/all/down_set.rs` and
  `wasm/exports/src/unread.rs`, over `common/draw.rs`, the history
  generator the two crates now share.
- **Schedules (design §6.2):** `schedule::Schedule<A>`, a head and knots at
  strictly increasing instants, meaning the function whose value at `t` is
  the last knot at or before `t` (`at`, `since`, `last`). `new` refuses
  knots out of order (`schedule::Unordered`) and `of` builds one from a
  map. `map` and `traverse`, `zip` and `sequence` with `constant`, `+` and
  `Sum` where the value is a monoid, `join` for a schedule of schedules,
  `shift`, `normal` and `next_change`. `fold::readings`, an entity's
  registers as a schedule, of which `fold::read` is the value at an
  instant. `observe::observed`, the observed value of an exact term from an
  instant on, as a schedule. Laws in `core/tests/all/schedule.rs`,
  `fold_laws.rs` (a reading at a moment is the readings at it) and
  `observe.rs` (the observed schedule is the observed value).
And device signatures (`docs/design-register-types.md` §6.4, stage 12,
SPEC §3, §5 and law 42): who wrote an object can be proven. A signature is
an object of its own naming what it signs, so no object's bytes or name
change and an object gains signatures at any time; a key belongs to an
actor because an object says so; and a policy may require the proof. A
MINOR change under this file's rule: `Signed`, `KeyAdded` and `KeyRevoked`
are new constructors, no stored object changes, and a history whose actors
have no keys reads, verifies and exports exactly as it did under every
policy that does not require signatures. The API breaks where a policy
answered about an event: it answers about an object.

### Added

- **Signatures and keys as objects (SPEC §3):** `sign`. `Signed(object,
  key, signature)`, Ed25519 (`ed25519-dalek`, strict verification) over
  `prodrome object ` and the object's name, its one parent the object it
  signs; `KeyAdded(genesis, actor, key)`, with no parents;
  `KeyRevoked(genesis, deps, actor, key)`, keeping the signatures beneath
  its deps. `sign::Secret`, a device key from the seed its host keeps,
  signing deterministically; `sign::PublicKey`, `sign::Signature`.
- **The proof (SPEC §5, law 42):** `sign::Proof::of(dag, registrar)`, the
  objects a key registered to their actor signed, beneath every revocation
  of it, a function of the object set; `sign::Registrar::Anyone` (every
  key object, as `verify` reads them) or `Roots`.
- **The policy that requires signatures (SPEC §5):** `policy::Proven<P>`,
  the meet of any policy and the proof, its keys registered by root keys,
  made at a history (`Proven::new(policy, roots, history)`) and read at
  another by `Policy::at`; `Standing::and`. An unproven object claims, a content record included.
- **`verify` reports** a `Signed` that does not verify
  (`Finding::Forged`) and an object whose actor has a key and which no key
  of that actor's proves (`Finding::Unsigned`).
- **The wasm exports:** every schema's class gains `sign(secret, object)`,
  sealing a held object's signature into the page's replica and answering
  `{hash, objects}` as `append` does; `proven(roots)`; and the static
  `public_key(secret)`. Every reading's policy argument also takes
  `{untrusted, roots}`; an array of actor names reads as it did.

### Changed (breaking)

- **A policy answers about an object:** `Policy::standing(object, event)`
  and `Policy::confirms(object, event)` take the object's name, and a
  policy is asked of every object carrying an event, where the readers
  asked only of events the schema `asks` about. `Untrusted` and
  `Everything` answer exactly as they did; a host's own policy binds what
  the schema does not ask about by checking `asks` itself, as `Untrusted`
  does. `Policy::at(history)`, the policy at a history (`None` for one
  that reads nothing of a history), which the store's `verify` asks.
- **`dag::Finding`** gains `Forged` and `Unsigned`.

And a schema as data (`docs/design-register-types.md` §5 and §6.0, stage
10, SPEC law 40): a schema may arrive as text at run time, is admitted only
when its laws hold, and is read by the code a Rust schema is read by. A
MINOR change under this file's rule: no stored byte moves, the object model
gains no constructor, no object carries its schema, and every vector and
export reads as it did. The API breaks where a schema's vocabulary was a
type with a `Default`: it is now a value a store is opened at.

And a set of prodromes is a prodrome (`docs/design-register-types.md`
§6.3.1, SPEC §7.2 and law 41): a qualified reference, `RefIn(store,
entity)`, prices a term in one store by an entity in another, through a set
of prodromes the host passes. A MINOR change under this file's rule: `RefIn`
is a new term constructor, so no stored byte moves, and every unqualified
`Ref` links and reads as it did. The API breaks where `TermF::Ref` had one
field.

### Added

- **A qualified reference (SPEC §7.2):** `fpl::mk_ref_in` and the term
  `RefIn(store, entity)`, the same variable as `Ref` with a qualifier:
  `TermF::Ref { store, entity }`, `store` none for an unqualified one, which
  prints as `Ref(todo)` did. `fpl::Stores`, a set of prodromes as qualified
  references read it (`fpl::Member`, each member's functions and
  environment, by genesis, and `Stores::named` for a host's names), and
  `fpl::link_in`, of which `link` is the case with no stores. A qualified
  reference is linked in its member and compiled against that member's
  environment, so it reads what its entity reads at home; a store or an
  entity the set lacks reads `∅`. Its JSON kind is `refIn`. Laws in
  `core/tests/all/sets.rs`.
- **A set of prodromes (design §6.3.1, SPEC law 41):** `nest::Set`, a
  replica's prodromes as a nest keyed by genesis, each read by a member
  level, whose join puts every object at `genesis/key`; `Dag::genesis_of`,
  the genesis of an object's prodrome. `fold::member`, one prodrome as a
  term elsewhere reads it, and `fold::stores`, a fold's prodromes as an
  `fpl::Stores`; `view::entries` prices through `fold::member`, and links
  each entry through the set of its DAG's prodromes, so a qualified
  reference to a sibling prodrome prices as that prodrome's view does. Laws in
  `core/tests/all/sets.rs`: disjointness, a set of sets is associative, and
  the set's reading is the product of its members'.
- **The inbox, priced by what it serves (design §0, §6.3.1):** a test
  schema, `core/tests/schemas/inbox.rs`, whose proposal's `Price` is a
  qualified reference to the todo it serves; read through a set of it and
  two todo prodromes, its price is that todo's and moves exactly when that
  todo's history does (`sets.rs`).

- **A schema as data (design §5, §6.0, stage 10, SPEC law 40):** `declared`.
  `declared::Form`, a schema in the schema language, the objects' own §2
  literal grammar under a closed vocabulary: event constructors with typed
  fields (text, integer, instant, reference, a closed enum, a list), the
  key, and registers with an order (`Discrete`, `Total`, a `Machine` given
  by its covering relation, `Inclusion`), inflationary or not, and the
  fields that write them; `print` is canonical, every set sorted.
  `declared::Declaration::admit(text)`, the only way to a declaration,
  asks eight laws in order and refuses with the first that fails
  (`declared::Law`, `declared::Refusal`): grammar, canonical (the text is
  its own print, so its name is its hash), unique names, the key, a stamp
  on every event, typed routes, every order a partial order (a machine's
  covers acyclic) and a bottom under every inflationary register.
  `declared::Declared`, an event of a declared schema, implements `Schema`
  with the declaration as its vocabulary; its registers are `Frontier`s
  read under the declared order (`declared::Valued`, the core's own
  orders interpreted) and an inflationary one climbs by `fold::grows`.
  Laws in `core/tests/all/declared.rs`: a differential against the
  proposal schema written in Rust (`core/tests/schemas/proposal.rs`) over
  generated histories and through stores, law 1 and law 2 over the
  declared schema, a lawful generated schema admitted and a broken one
  refused under the law it breaks; `nest_histories.rs` nests it.
- **`EventStore::at`, `MemoryStore::at`, `Replica::schema`:** a store
  opened at a schema value; an overlay parses at its base's.
- **`literal::Signature::Owned`:** a field order a vocabulary holds as
  owned names, bound by the function that binds a static one.
- **The wasm exports over a declared schema:** `schema!(Name, declared)`, a
  class `new Name(schema, objects)` that admits the schema first, with
  `declaration()`; the reference module exports it as `Declared`.

- **Nesting (design §6.3, stage 9, SPEC law 39):** `nest`. `nest::Path`,
  the free monoid on `nest::Segment`s, and `nest::History<T>`, a set of
  `(path, value)` pairs that is a monad (`unit`, `fmap`, `join`, `bind`),
  read at a path by `at` and joined with chosen values of an inner history
  by `accept`. `nest::Heads<I>`, a register value holding a history of the
  schema `I` by its heads, ordered by inclusion; `nest::Nests`, a schema's
  held registers; `nest::pointer`, a held register's reading, the union of
  its maximal writes' heads. `nest::Nest`, a tree of content-addressed
  histories read from each level's replica by `nest::Leaf` and
  `nest::Holding`: `flatten` (the join), `below` and `past` (happens-before
  across levels), and a `memo::Tree`, so `memo::fold` folds it.
  `store::accept(from, to, chosen)`, the restricted join for replicas;
  `sync`, `EventStore::adopt` and `Overlay::flush` are it, and
  `Overlay::accept` takes a batch object by object. Laws in
  `core/tests/all/nest.rs`, `nest_histories.rs` and `replica.rs`.
- **Caches (design §6.2, stage 8, law 8):** `memo`, depending on the hash
  type alone. `memo::Cache`, pairs keyed by `memo::Key` (a function's
  name and its argument's), each key a register in the flat order:
  `get` answers a miss, a hit or a `Finding` (two values, held and never
  chosen), `insert` and `join` (union) answer the findings they make,
  and any entry may be removed. `memo::Evict` decides what is dropped;
  `Keep` and a bounded `Lru` ship. `memo::fold`, the memoised
  catamorphism over any `memo::Tree` (a content name and children) by any
  `memo::Algebra` (a name and a step), memoised at every node by
  (algebra, node) and answering a `memo::Report`: per node and by depth,
  what hit, what was computed and which keys held two values.
  `memo::name`, the Merkle name a node must have, covering its children's.
  `memo::balance`, a long sequence as a balanced tree of the host's own
  measured chunks, its shape a function of the elements alone. Laws in
  `core/tests/all/memo.rs`, `memo_fold.rs` and `memo_balance.rs`.
And a behaviour names its next observed change
(`docs/design-register-types.md` §6.2, SPEC §7 and law 38): a view reads a
fulfillment through an `Observation`, and `next_change` answers when what it
shows next changes, exactly on the exact fragment and never late elsewhere.
A MINOR change under this file's rule: new API only, no stored byte moves,
and every vector and export reads as it did.

### Added

- **The next observed change (design §6.2, SPEC §7 and law 38):**
  `observe::Observation`, a quantisation of `[0, 1] ∪ {∅}` (`levels` equal
  steps, `Rounding::{Down, Nearest, Up}`, `Observation::PERCENT`), and
  `observe::next_change(term, now, env, observation)`, answering
  `NextChange { at, exact }`: the first microsecond after `now` at which the
  observed value differs, `None` for never. Exact on the exact fragment,
  each atom's closed form cutting time into affine stretches bisected
  against the evaluator; conservative elsewhere, by an enclosure of the term
  over `[now, t]`, never later than the true change. The wasm exports carry
  it: `next_change(term, now, env, observation)` in the reference module,
  and `next_changes(at, untrusted, observation)` per row on a priced
  schema's class, an observation crossing as `{levels, rounding}`.

- **Replicas (design §6.1, stage 7, SPEC §3 and law 35):** `store::Replica`,
  what every store is: `held` (its objects, fold and tips of one look),
  `tips`, `print`, `append` and `receive`, which takes in what some seeds
  rest on, every object verified before any is taken, parents first.
  `store::sync(from, to)`, one function over any two. `store::MemoryStore`,
  a store in memory that appends by the decision an `EventStore` makes
  (`Memory::change`), byte for byte. `store::Overlay`, which writes to
  memory, reads `own ∪ base` from the base's memory with its own objects
  admitted over it, and is flushed by `sync`. `store::Decision`, from
  `EventStore::decide`: the lock held and the memory level with the
  directory, reads as of the lock and an append written through; an
  overlay and a store in memory have none (compile-fail doctests). A
  borrowed replica is a replica.
- **The wasm exports append:** each schema's class has `append(event,
  genesis)`, sealing an event's print into the page's replica as a `Change`
  over its own fold and answering `{hash, objects}`, the objects
  (`[{hash, text}]`) to send the host, none for a twin.
- **A store's memory (design §6.1, stage 7):** `EventStore` holds every
  object it has read, each verified once (rehashed from its file, or sealed
  by its own append), their tips and their fold. A read or an append lists
  `objects/` and reads only the names the memory lacks; a held file is read
  again only when its `stat` no longer matches what was seen when it was
  verified (or it changed too recently for `stat` to tell, git's racily
  clean), and `verify` still rehashes everything. An append decides its
  twin check and its deps on the memory under the store's lock, after the
  look that brings the memory level with the directory, so another
  writer's objects are always in it. `EventStore::folded` answers the fold
  (`fold(&dag.nodes_across_gaps()?)`), kept by insertion. Laws, in
  `core/tests/all/memory.rs`: any interleaving of appends by this handle,
  another and a fresh one, a third replica's files arriving in no causal
  order, deletions and reads reads as a fresh handle does (objects, fold,
  readings, heads); every append writes the bytes a fresh handle's would;
  and an adoption through the memory is idempotent, order-free, completes
  when interrupted, and reads as the union of the two directories.
- **`Folded::insert`:** an object placed where the linearisation of the
  union puts it, so the fold is an action of the object SET: in any
  parents-first order, inserting is `fold` of the whole. It holds where
  every object rests only on objects of its own scope (`Folded::local`,
  true of every store an append wrote); elsewhere it answers
  `registers::Elsewhere` and changes nothing. `Folded::push` is the monoid
  action's step `extend` was made of, and `BitSet::open` makes room for a
  position.
- `core/examples/store_cost.rs`: an append and a read, cold and warm,
  against a store of a host's size.

- **`prodrome-wasm-exports`, the exports generic over a schema** (a new
  library crate, `wasm/exports/`): `Replica` reads a set of objects once at
  a schema, and `verify`, `tips` (each prodrome's heads by its genesis),
  `since` (what a replica holding some tips lacks), `readings` (each
  register's maximal writes, for any schema), and, for a schema with a
  `Row`, a `History` and a `Bind`, `entries` and `prices` answer over it.
  `Json` is what a schema says to cross the boundary (the field its events
  name an entity by, its registers' names, its values' JSON) and `RowJson`
  its row's reading's JSON; the todo schema has both, at any payload.
  `prodrome_wasm_exports::schema!(Name = Schema)`, with `, priced` for a
  schema with those three, instantiates them as a JS class per schema in one
  module. The
  term codec (`json`) and the wire shapes (`wire`) moved into it.
  prodrome-wasm, the reference module, instantiates `Todos` with it, beside
  its exports, which answer as they did.
- **`fold::Product::reading(register)`:** a register's reading by name, its
  frontier's maximal writes under its type's order, so a reader holding
  only `Schema::REGISTERS` reads any schema. SPEC law 33's test compares it
  too. The tests' review schema is `core/tests/schemas/review.rs`, which
  prodrome-wasm's tests instantiate through `schema!` over a small store.

- **`schema::Schema` (SPEC §4, §6, §8):** what a store's events are and what
  each writes: the vocabulary (`Vocabulary`, `to_value`, `from_value`), the
  `key`, `at` and `actor` of an event, the registers it supersedes in
  (`Register`, `REGISTERS`, `writes`), an entity's registers as a
  `fold::Product`, and which events a policy is asked about (`asks`). The
  event type is the schema; `TodoEvent<P>` is the todo schema, in the new
  `todo` module with its vocabulary `TodoVocabulary`, its register types
  `State`, `Spec` and `Content`, and its row's `todo::Reading`.
- **`fold::Product` and `fold::RegisterType`:** an entity's registers as a
  product of semilattices joined by the schema's route, with each superseding
  register's frontier by name, its conflicts, and the append's refusal
  (`grows`); a register type names its values, their order and the value a
  write gives it. `Frontier::reading` reads a frontier under one, and
  `Frontier::grows` refuses a write below an inflationary one's reading.
  `fold::read` is the one fold, over any schema.
- **`schema::Price`:** the optional price of a schema's entities, the term
  each candidate of a reading prices as (`terms`), the reading priced as
  `Least` over them, their meet in the fulfillment order (`fold::price`). An
  entity whose schema has none has no price, which is not `Absent`.
- **`schema::History`, `schema::Bind` and `schema::Row`**, each what only a
  schema that has it implements, the todo's at any payload: `History: Price`
  is a price that changes with the entity's history, the terms of each
  `moment` that `fold::flatten` makes a piece of §6.4's function; `Bind` is
  what FPL's `Ref`s read of an entity in this store (`fold::env`), its key a
  string; `Row` is what a §6.7 row shows (`Reading`, `reading`) and when it
  is provisional (`disputes`, `unconfirmed`). `view::entries` asks for all
  three; a `Ref` to an entity in another store is a host's environment,
  passed in, never a schema's method.
- `event::ENVELOPE_SIGNATURES` and `todo::TODO_SIGNATURES`, the two halves of
  what `EVENT_SIGNATURES` was.
- SPEC law 33, a reading is a function of the object set, over the todo
  schema and a review schema in the tests (`core/tests/all/review.rs`,
  `schema_laws.rs`), which also drive law 32 through the store's append.
- SPEC law 34, a conflict prices as `Least` over its candidates' terms,
  stated over `Price` and run over the todo schema and the review schema,
  which is priced by a flat term per phase.

- **`fold::Order` (SPEC §6):** a partial order on a register's values, with
  `Discrete` (the default), `Total` and inclusion on a set as instances;
  `fold::maximal` and `Frontier::read` are the completion, a register's
  reading as the maximal values of its frontier. `fold::Inflationary`
  declares a register that may only grow, and `fold::grows` is the refusal an
  append of a write that goes back meets; no todo register supersedes a write
  it could refuse, so the store calls it from stage 2's schemas. SPEC laws
  30–32 and their evidence, `core/tests/all/order_laws.rs`.

- **`Absent`, a new leaf of `TermF` (SPEC §7):** `∅` at every instant,
  printed `Absent()`, built by `fpl::mk_absent`. `∅` is the identity of
  composition: `Conj` and `Within` mean over what has a value (`∅` when
  nothing does; `Conj([])` is still 0.5), an absent gate or `OffsetBy` delta
  is none, and every other operator passes `∅` through. `After`'s and
  `Recur`'s `pending` may be absent; a cancelled `After` is still 1.0.
- **A `Ref` to a known todo with no spec links to `Absent` (SPEC §7.2)**,
  where it was refused; `LinkError::Unknown` is now only an id the store
  has never seen, and says so. `fold::link_specs(functions, known)` takes the
  todos the store knows.
- **One list order (SPEC §6.7):** `view::list_order`, ascending in value,
  ties by id, then every row with no number, `absent` or not linking, by id.
  `prodrome list` sorts by it; prodrome-wasm's `entries` answers it as
  `order`; the Typst package lists by it (`listed`, which replaces
  `by-fulfillment`) and sorts nothing itself.
- prodrome-wasm: `fold` answers `functions`, every todo the objects mention
  with its function or `absent`, which is what `link` binds against; the JSON
  codec has `{"kind": "absent"}`.
- `fpl::holds_absent`. The chain compiler writes a cancelled link over a body
  holding an `Absent` as `Gate(body, Flat(1.0))`, since an offset of `∅` is
  `∅`; an `Absent`-free body is still `Offset(1.0, body)`.
- **SPEC law 18** and its evidence: `core/tests/fpl_laws.rs` (an absent
  member changes no conjunction, a term without `Absent` has a value
  everywhere, `∅` composes as §7 says, `explain` carries it and gives it no
  share, an exact term's knots are its curve), whose generators, moved to
  `core/tests/common/terms.rs`, now draw `Absent` so laws 5, 13 and 14 cover
  it too; `core/tests/fold_laws.rs` (a `Ref` links to `Absent` for a known
  todo with no function, and every row reads that link).
  `conformance/absent/{fpl,series,view}.py` are NEW and SEEDED like the view
  vectors, by `core/examples/generate_absent_vectors.rs`, run by hand.

- **`typst-wasm/`**, Typst 0.15.1 compiled to WebAssembly
  (`nix build .#prodrome-typst-wasm`), in a cargo workspace of its own so the
  core's lock file never sees it. Exports `compile_html(source, files)` (the
  HTML document or diagnostics with spans, as a value, never a throw),
  `highlight`, `complete`, `hover` and `add_font`; every offset is UTF-16.
  The module is 22.0 MB, 6.3 MB with brotli.
- **`typst-wasm/` for views**: `Project`, a world kept between compilations
  as typst-cli's watch mode keeps one. A host sets each view module on its
  own (`set(key, text)`, `remove(key)`): a file set again unchanged keeps its
  parse and its hash, and an edited one is `Source::replace`d, so only the
  edit reparses. The state is each compilation's own argument
  (`compile(main, state)`, read as `/state.json`), never one JSON object of
  every file. `Project.restricted()` compiles markup whose author is not
  trusted: its library has no `html` module and no `plugin`, under any name,
  `eval` and `std` included, and completion there offers neither.
  `Project.complete` and `Project.hover` answer over a file of the project.
  `compile_html`, `highlight`, and `complete` and `hover` (typst-ide) are
  each a cargo feature, all on by default, so `prodrome-typst-wasm` is the
  viewer's module as before; `nix build .#prodrome-typst-wasm-views` is
  `Project` and `highlight`, and `.#prodrome-typst-wasm-editor` adds
  typst-ide. Each writes `web/typst_bg.wasm.br` (brotli, quality 11) beside
  the wasm, for a host to serve precompressed.
  `checks.prodrome-typst-wasm-bench` times a 250-item page and a keystroke,
  old export against new (`typst-wasm/bench/views.mjs`), and
  `checks.prodrome-typst-wasm-tests` runs clippy, pedantic, over every
  feature set. What each feature costs, after `wasm-opt -Os`:

  | module (`nix build .#…`)    | features                | raw         | brotli     |
  | ---------------------------- | ----------------------- | ----------- | ---------- |
  | `prodrome-typst-wasm`        | oneshot, highlight, ide | 22 064 360  | 6 266 825  |
  | `prodrome-typst-wasm-editor` | highlight, ide          | 22 054 373  | 6 268 139  |
  | `prodrome-typst-wasm-views`  | highlight               | 21 824 480  | 6 209 471  |

  Feature by feature, in bytes: `ide` 230 600 raw and 66 000 brotli,
  `oneshot` 10 000 and 3 900, `highlight` 2 400 and nothing measurable, the
  parser being the compiler's own. So an editor costs its host 1% more if it
  loads `-editor` instead of `-views`, and a second, lazily loaded module
  would cost it 6.3 MB more.

  Little, because link-time optimisation already drops what no export
  reaches: the module is the compiler and the data its dependencies embed,
  which no feature of this crate can leave out.
- **`typst/`**, the `prodrome-typst` package: the roadmap list ordered by
  fulfillment, an item's page, and two marks: a value's pie beside its
  percentage, and a todo's thirty days (fifteen back, fifteen ahead) as one
  thick line, the past faded, in a 0–100% frame. Its look is the design
  system `typst-design` (a flake input, `@local/typst-design`): the
  fulfillment scale, the pie, the trace and the words for a value are
  imported from it, and the layouts are set in its faces, type scale,
  tones, capsule rules and diamond separators; the package keeps only the
  laying out of a store's reading. Problem, Watch and Fine are words only.
  Instants read as dates, and an item's
  price in words ("42% now, falling from 55% to 5% by Sep 29, 17:00, over 3
  days"), with its explanation's parts beneath it. It reads the core's JSON
  and computes nothing about fulfillment. `checks.prodrome-typst` compiles
  its examples to PDF and HTML, and its laws (`tests/laws.typ`), and
  compares the examples' committed pictures with a fresh render;
  `checks.prodrome-typst-restricted` compiles them in typst-wasm's
  restricted project, whose library has no `html` and no `plugin`.
- **`viewer/`**, the static web app (`nix build .#prodrome-viewer`), with
  routes `#/` and `#/todo/<id>`, a Typst editor demo on the item page, and a
  service worker that caches the shell per build and the objects forever. It
  never scrolls sideways at a phone's width, and its smoke test checks the
  list against `prodrome list`'s order at 420px.
  `viewer/assemble.sh` puts any store's objects beside it. It bundles the
  whole Typst package path (`prodrome-typst` and `typst-design`), and its
  stylesheet's colours and faces are read from the design system by
  `viewer/tokens.typ` at build time.
- **`.github/workflows/pages.yml`** deploys it on pushes to `main`, by hand,
  and after `roadmap-data`'s `verify` succeeds on a push (`workflow_run`: a
  push trigger for that orphan branch would never fire from `main`).
- `prodrome-wasm`: `entries` also answers `created`, each todo's first
  `Created` instant and last `Created` text, the body `prodrome list` shows
  for a todo with no record. Additive; the rows are unchanged.
- **`prodrome-github PAYLOAD.json`**, in its own crate `github/`, apart from
  the core and its CLI: one GitHub webhook delivery, `issues` or
  `issue_comment`, applied to a store. An opened issue becomes item
  `gh-<number>` (a `Created` and a record with the title as its body, the
  issue's URL as its `source.message_id`, category `issue` and a flat 80%); a
  retitle is a content revision with no spec; closed is `Completed` and
  reopened is `Reopened`. A `/price` comment by an OWNER, MEMBER or
  COLLABORATOR is a `SpecRevised` written as the commenter: `/price 40`,
  `/price 30 --deadline 2026-10-15 [--end N] [--lead-up DAYS]`, `/price ref
  gh-7`, or `/price accept`, which re-issues `pricing-bot`'s latest proposal.
  Anyone else's `/price` is ignored before it is parsed. `--proposal FILE`
  records a pricing reply's `/price` line as a claim by `pricing-bot`, dated no
  earlier than what its deps rest on, so it keeps §3's clock rule for a
  reader who names the bot untrusted. Deterministic and offline: every
  instant comes off the payload, and a delivery already applied appends
  nothing. Pinned by fixture payloads and two properties — replaying what was
  applied changes nothing, and close then reopen folds to open.
- **`.github/workflows/mirror.yml`** runs that verb on every issue event and
  `/price` comment and pushes the result to `roadmap-data`, welcoming each new
  issue once with its item link.
- **`.github/workflows/price.yml`**: Claude, with no tools and one turn,
  proposes a price for each new or edited issue; a job without the model
  records it as a `pricing-bot` claim and posts it.
- `docs/github-agent.md`: the flow and its trust boundaries.
- `Price::DEFAULT_START`, `DEFAULT_END` and `DEFAULT_LEAD_UP_DAYS` in
  `prodrome-cli`, so `--deadline` and `/price … --deadline` write one decay.
- **Three objects (SPEC §3):** `Genesis(label, nonce)` begins a prodrome and
  its name is the prodrome's identity; `Change(genesis, deps, event)` is an
  event over the frontiers of the registers it writes, so its deps never
  leave its todo; `Snapshot(genesis, tips, previous)` attests everything its
  tips rest on, chained to the snapshot before. Modules `genesis`, `change`
  and `snapshot`, and `event::event_id`, an event's name apart from where it
  was written.
- **`EventStore::init(label)`** writes a store's `Genesis`, once;
  **`snapshot()`** writes a `Snapshot` of the genesis's tips, or answers the
  last one when nothing is new; `in_genesis(genesis)` names the prodrome a
  handle writes into, for a store that holds several. `prodrome init` writes
  the genesis, and **`prodrome snapshot`** is new.
- **`Least(terms)`, a new node of `TermF` (SPEC §7):** the minimum of the
  members that have a value, `Absent` its identity; exact, its breakpoints
  including the crossings; `fpl::mk_least` and `least_of`, and
  `{"kind": "least"}` in prodrome-wasm's JSON.
- **`dag::Dag`**, the DAG as a value: tips, closure, linearisation, the
  geneses and each object's, the nodes the registers read, and `verify` as
  `dag::Finding`s. `registers::deps_for` is what `append` depends on.
- `verify` reports five new findings, each by name: an object naming a
  genesis the store does not hold, an edge between geneses, a dep another
  dep rests on, a dep writing no register its change's event writes, and an
  object a snapshot attests that the store lacks.
- **SPEC laws 19–29** and their evidence: `core/tests/all/change.rs` (a name
  is its genesis, event and view; replaying writes nothing; deps name one
  todo; geneses are disjoint; a snapshot attests its closure; placement is
  not identity, over two plain stores), `fold_laws.rs` (one candidate reads
  as before, a conflict is its most urgent world, any linear extension folds
  alike, a claim settles nothing), `fpl_laws.rs` (`Least` is a
  semilattice), and `conformance/change.py`, NEW and written by hand.

### Changed (breaking)

- **A `Piecewise` holds a schedule:** `TermF::Piecewise(Schedule<A>)`,
  where it had `head` and `pieces`; `fpl::in_force` is gone, being
  `Schedule::since`. `mk_piecewise` refuses what it refused, with the same
  message. The wasm `History` (`series_knots`'s argument) refuses a todo's
  bindings out of order, which it read wrongly before; `fold`'s own
  `history` is always in order.
- **`EventStore::fsck` sets aside every file failing its hash**, then
  verifies, where `EventStore::quarantine(name)` set aside one named file;
  `prodrome fsck` replaces `prodrome quarantine <name>`, and a read's
  refusal names it. `verify` (and `prodrome verify`) still changes nothing.
  Unreleased API only: `quarantine` never shipped in a release.

- **`Dag::nodes_across_gaps` is gone**: a set of objects missing a parent
  reads as its `Dag::interior()`, whose `nodes()` never refuses one, and
  `EventStore::dag` answers that interior (SPEC §3, law 40).

- **Only a `Dag` makes a `registers::Node`** (SPEC §3, §8): `Node::of` is
  gone and the fields are private, read by `name()`, `parents()`,
  `event()`, `genesis()` and `into_event()`. An object's prodrome is a
  function of the set it is in, since a `Change` naming a legacy root is in
  the legacy prodrome and nothing in its bytes says so; a node made of one
  envelope put such a change in a prodrome of its own. A caller folds
  `Dag::nodes()`, and a test that built nodes by hand builds the objects
  and collects them into a `Dag`. Two compile-fail doctests pin it.

- **A schema's vocabulary is a value (design §5, stage 10):**
  `Schema::Vocabulary` asks `Clone + Debug + Send + Sync` and no longer
  `Default`; `Schema::from_value`, `parse_event`, `parse_envelope`,
  `Envelope::from_value`, `Change::from_call`, `dag::decode`,
  `Dag::from_prints` and `memory::receive` take the schema they parse at;
  `Schema::REGISTERS` is `Schema::registers(vocabulary)`, and
  `fold::Product` gains `registers`, which `conflicts` reads.
  `EventStore::new`, `MemoryStore::default` and the wasm's `Replica::of`
  stay, for a schema whose vocabulary has a `Default`. The wasm's `Json`
  names its key field and registers off the schema value (`Json::KEY` is
  `Json::key_field`, `Json::register` takes the schema).
- **A change's deps are its entity's heads (SPEC §3):** `registers::deps_for`
  answers every write to the entity, in any register, that no other write
  to it descends from (`registers::heads`), so the store on disk, the store
  in memory, the overlay, a `Decision` and the wasm `append` all write
  them. Supersession is unchanged and per register (§6.6): a write still
  supersedes exactly the writes to its own registers it descends from.
  `verify` accepts a dep in any register of the change's entity, and
  reports one of another entity (`Finding::Foreign`, where
  `Finding::Unwritten` reported a dep in no register the change writes).
  `conformance/change.py`'s written objects and answers are derived again
  under the rule; its bases, verify rows and prices are as they were. A
  host changes nothing but what it expects of new objects' deps; one that
  stamped its own writes instants apart to order them may stop.

- **`EventStore::dag` answers `Arc<Dag<E>>`**, the memory's, where it
  answered a copy; a caller that needs an owned `Dag` clones it.
  `EventStore<E, Pol>` asks `E: Schema` of its type. `EventStore::load`
  rereads one file and no longer feeds anything. `adopt` and
  `adopt_objects` refuse a store holding a file that does not verify, as
  every read of it does; quarantining the file first, then adopting the
  object back, is the repair.

- **`fold::Product` has a required method, `reading`**: a product names its
  registers' types, which only it knows. An implementation answers each
  register's `Frontier::reading` under that register's type.

- **A store's type parameter is its schema, the event type, where it was the
  payload.** `EventStore<P, Pol>` is `EventStore<TodoEvent<P>, Pol>`, and so
  `Dag`, `Envelope`, `Change`, `registers::{Node, Stamp, Folded, Prodrome}`,
  `fold::Frontier`, `decode`, `parse_envelope`, `parse_event` and
  `EventVocabulary`. `Policy<P>` is `Policy<E: Schema>`, and asks about
  `&E`: a call through a blanket policy (`Untrusted`, `Everything`) on an
  `Arc<E>` or a `&&E` names the event, `policy.standing(&*stamp.event)`.
- `Folded::todos` is `Folded::entities`. `registers::deps_for` answers a
  `Result`, refusing a write an inflationary register would refuse.
- `fold::Registers::read(stream, at, policy)` is `fold::read(stream, at,
  policy)`; `frontier` and `conflicts` are `fold::Product` methods, so a
  caller imports the trait. `fold::env` takes any `Bind`, `fold::flatten`
  any `History`, and `fold::link_specs` any key that reads as a string.
- **`view::Entry` is `Entry<E: Row>`:** `todo` is `key`; `outcome` and
  `content` are the todo `reading`'s fields, `entry.reading.outcome` and
  `entry.reading.content`, read by `Entry::outcome()` and
  `Entry::content()`; `claim` is the claimed `todo::Reading`;
  `conflicts` is keyed by the schema's register names (`fold::Kind` for a
  todo); `list_order` is generic.
- `EVENT_SIGNATURES` is gone: `event::ENVELOPE_SIGNATURES` and
  `todo::TODO_SIGNATURES` are its halves.

- **A value is `Option<f64>`**, `None` being `∅`, so it cannot be read as a
  number: `fpl::fulfillment`, `Compiled::fulfillment`, `Explanation::value`
  and `breaks::Knot::value`. prodrome-wasm's `fulfillment` answers
  `undefined` for `∅`, and a knot or an explanation node `null`.
- **Every `view::Entry` has a function:** `Priced` is `Price` and
  `Entry::priced: Option<Priced>` is `Entry::price: Price`, whose `spec` is
  `Absent` where the todo has no spec and no checklist and whose `value` is
  `Result<Option<f64>, LinkError>`. `Entry::spec` answers `&Term` and
  `Entry::value` a number, `∅` or the `LinkError`.
- On the wire an entry's `value` is a number, `"absent"`, or `null` where it
  does not link, and its `spec` is always a print. `prodrome show` prints
  `price absent` and the spec `Absent()`; `prodrome list` shows `∅` in the
  price column (`—` still marks a function that does not link).
- The Typst package reads `order` from its data, and draws `"absent"` and
  `null` values as unpriced; the viewer marks every todo the store knows.
- The frozen view vectors change in exactly their unpriced rows, which now
  read `value='absent'` and `spec='Absent()'`.
- **`prodrome::term` holds the functor:** `Term`, `TermF`, `CurvePoint` and
  `normalize` move there from `fpl`. `TermF::traverse` is the one function
  that names every field; `map` borrows the layer, `as_ref` joins
  `children`, and `transpose` is gone. `Term::cata`, `try_cata`, `para` and
  `any` fold a term, `breaks::Breaks` is a monoid whose `Default` is its
  identity (`exact: true`), and `breaks::constant` is gone.

- **`append(event)` writes a `Change` (SPEC §3)**, and nothing when the
  prodrome already holds an event that prints the same, answering the first
  object carrying it; its `parents` argument and the sealing on every tip
  are gone. A store needs a genesis to append to: `init` one, or a legacy
  store's root is its genesis. `merge` stays, for a legacy store's tips.
- **A register reads as its candidates (SPEC §6):** the distinct events of
  its frontier, twins one. `Folded::chosen`, `chosen_of` and the
  linearisation's pick are gone, and so are the sequential folds
  (`chronological`, `env_at`, `specs_at`, `authored_at`), `fold::Binding`,
  `fold::Env` and `evaluation_env`: `fold::env`, `specs`, `content` and
  `flatten` project a todo's registers at an instant, keyed by `(genesis,
  todo)`, and answer `fpl::Env`, whose outcomes are `fpl::Candidates`.
  `After` reads the least of its candidates, and `flatten` writes `Least`
  over a conflict's worlds.
- **`view::Entry`** carries its `genesis`, its `outcome` and `claim` as
  candidate sets, and `content` as the candidate records' names;
  `list_order` breaks ties by `(genesis, id)`.
- `store::tips_of` and `linearise` are `Dag` methods; `registers::nodes_of`
  is `Dag::nodes`; `read_dag`, `read_dag_named`, `read_dag_at`,
  `objects_from` and `read_chain` are gone.
- prodrome-wasm: an outcome in conflict crosses as the array of its
  candidates, `null` for open, in `fold`'s `env` and in an entry (`state`
  joined by `|`). `fold`'s `history.bindings` is each todo's state register
  read at every instant the reading changes, ascending, where it was every
  binding write in chain order; `series_knots` reads either. Over the pinned
  DAG, no knot moves. `verify_objects`' `genesis` lists `Genesis` objects
  and legacy roots, never a change with no deps. No export is added or
  removed.
- prodrome-github leaves a replay to `append` rather than filtering the
  prints the store holds, and dates a claim past what its deps rest on
  rather than past every event in the store.
- `conformance/dag.py`: the `env` of seeds 9, 27 and 34, whose state is in
  conflict, reads as the candidate set (law 22). Nothing else moves.

### Changed

- **The README is short, and a new guide explains the model.** The README
  now contains a description of Prodrome, its properties, the installation
  steps, one example, and links. The other sections moved to `docs/`:
  - `docs/guide.md` first explains the model: how Prodrome computes the
    state of every todo at a chosen time from the full history of events.
    Then it explains pricing, the Rust API, the files on disk, and
    WebAssembly.
  - `docs/development.md` explains the tests, the CI, the conformance
    vectors, and the layout of the repository.
  - The roadmap and the viewer each have their own page, `docs/roadmap.md`
    and `docs/viewer.md`.
  - `docs/README.md` lists all of these pages.

  This change does not change any code, law, vector, or stored byte.
- **CI: the pull request loop is about a minute (README, Testing).** A
  pull request's `cargo` job runs fmt, clippy and the doctests (`lint`)
  beside the workspace's other tests (`test`), with the flake's toolchain,
  each in a `target/` restored from its run on main, and recompiles only
  the crates whose sources it changed: freshness
  is decided by the git blob names of what an artefact was built from
  (`.github/scripts/target-sources.sh`), not by checkout times. Each
  property law runs at most `PRODROME_MAX_CASES` cases, 32 on a pull
  request, through one rule every law's configuration now goes through
  (`core/tests/common/cases.rs`); main and a new nightly run take every
  law's full count, the nightly with fresh seeds. `nix flake check` stays
  the gate on main and runs beside the loop on a pull request. No law,
  vector or stored byte changes.

### Fixed

- **A change rests on its genesis (SPEC §3, law 43).** `parents_of`, the
  one definition of what an object rests on, left out the genesis a
  change, a snapshot or a key object names, so every `Genesis`-rooted
  store's heads held its genesis, `ancestors` and `closure` stopped short
  of it, and the linearisation could put a change before it. It now
  answers the genesis beside the edges, and every reader moved with it:
  `Dag::tips` and `tips_in`, `linearise`, `closure`, `interior`,
  `ancestors`, a store's memory and `receive` (whose second definition,
  parents plus genesis, is gone), `verify`'s missing parent, and the wasm
  exports' `tips`, `since` and `verify`. The fold's incremental insert
  counts a scope's genesis as inside it, since it orders nothing within
  one; `verify` reports an edge to a stranger genesis once, as the
  stranger. `Snapshot::parents`, a snapshot's edges without its genesis,
  is gone: `parents_of` is the one answer. Laws:
  `core/tests/all/rests_on.rs`.
- **`fsck` quarantines what fails its hash and loses no byte (SPEC §3,
  law 40).** One damaged file stopped every read until someone named it to
  `quarantine`; `fsck` now finds and moves every such file, durably and
  under the lock, names each in its report, and never overwrites one set
  aside before (a second file under one name lands beside it). The store
  then reads the history without the object and everything resting on it.
  Law: `quarantine_is_the_down_set_without_what_rests_on_it` in
  `core/tests/all/down_set.rs`; `prodrome-cli`'s verbs.
- **A store reads the largest down-set it holds (SPEC §3, law 40).** A
  store missing an object (set aside, or not arrived) read every other
  object across the gap: an object resting on the missing one was folded,
  was a tip, and was a head an append wrote over, though no replica that
  lacks the object could hold it, and `events()` and the CLI's reads
  refused outright on the missing parent. The store's history is now the
  interior of its objects, `Dag::interior`, every object whose ancestors
  are all held; one outside it waits, verified, and joins when what it
  rests on arrives. `Dag::nodes_across_gaps` is gone. Laws:
  `core/tests/all/down_set.rs`.
- **Every file the store writes is written durably (SPEC §3).** One write
  serves them all: a randomly named temp in the target's own directory,
  synced, renamed, and the directory synced. A directory the store makes
  (the root, `objects/`, `quarantine/`) was not synced into its parent, so
  a crash could lose a fresh store's `objects/` with every object synced
  inside it; each is now synced into its parent as it is made.
- **The store writes its own `.gitattributes` (SPEC §3, README).** The
  attribute that keeps git from rewriting an object's bytes was documented
  and only this repository carried it, so a store elsewhere in a repository
  was unprotected. A write to a store with no `.gitattributes` in its root
  writes one, `objects/** -text -diff` and `quarantine/** -text -diff`, and
  one that is there is never rewritten. `verify` names a temp the root's
  write left (`Finding::Garbage` is now a path within the store). Tests:
  `the_gitattributes_is_written_durably_and_never_rewritten`,
  `a_directory_is_made_with_its_ancestors` and, now asserting the store
  reads as it did, `a_crash_before_the_rename_leaves_only_a_temp`, in
  `core/src/store.rs`.
- **A mixed store reads each todo as one stream.** A caller folding a store
  of legacy objects and changes object by object (`Node::of`) split a todo
  whose changes name the legacy root into two prodromes; nodes now come
  only from the DAG, which places every such change with the `Sealed`s of
  its todo. Test: `a_mixed_store_folds_a_todo_as_one_stream` in
  `core/tests/all/registers.rs`.
- **A handle sees a file change under a name it has read (SPEC §3).** The
  parent index a handle kept said what it gave up: an object tampered with
  after the handle verified it was not noticed by `tips()`. The memory keeps
  each file's `stat` instead, and a file that no longer looks as it did is
  read and verified again before anything is read from memory. Test:
  `a_file_changed_under_a_held_name_is_read_again`.
- **A write is durable (SPEC §3).** An object was written to `<name>.tmp`
  and renamed with no sync, so a power loss could leave a zero-length file
  under a name that promises content. It is now written to a randomly named
  temp file created exclusively, synced before the rename, and `objects/` is
  synced once per append or adoption. Law: a crash between the write and the
  rename leaves no object, only a temp that `verify` reports
  (`a_crash_before_the_rename_leaves_only_a_temp` in `core/src/store.rs`).
- **`verify` sees everything in `objects/` (SPEC §3).** It looked at `.py`
  files only, so a temp an interrupted write left, or any other stray, was
  never reported. Every entry that is not `<name>.py` for a well-formed name
  is now a finding, by name; the reads pass over such entries rather than
  refusing a `.py` whose stem is not a name. Law: `verify_names_every_stray`
  in `core/src/store.rs`.
- **One damaged object no longer stops every write (SPEC §3).** `tips()`
  refused a store holding a file that fails its hash, and `append` asks
  `tips()`, so one such file stopped the store with no way out. It still
  refuses rather than guess, and now names the object and the fix:
  `EventStore::quarantine(name)`, and `prodrome quarantine <name>`, move a
  file failing its hash from `objects/` to `quarantine/` (a file that hashes
  to its name is refused), after which the store answers and `verify`
  reports a receipt for the quarantined file until the object is restored.
  Test: `after_quarantine_the_store_answers_and_verify_holds_the_receipt` in
  `core/src/store.rs`, and `prodrome-cli`'s verbs.
- **Git must not rewrite object bytes (SPEC §3, README).** A store under git
  needs `objects/** -text -diff` in its `.gitattributes`, or a line-ending
  conversion leaves files that no longer hash to their names; documented,
  and added to this repository's own `.gitattributes`.
- `breaks::series_knots` puts a knot a second before a jump that falls
  exactly on the window's end, as it does for every other jump, instead of
  drawing a ramp across it. No frozen series moves.

### Unchanged

- **The stored bytes.** `Absent` is a new constructor; a record whose `spec`
  is `None` reads as `Absent` at the todo, and `flatten` is unchanged, so an
  old store reads as before except that a `Ref` to an unpriced todo now
  links. Every reference vector answers what it answered.
- `Genesis`, `Change`, `Snapshot` and `Least` are new constructors, and
  `Sealed` and `Woven` are read as ever. A store with none of the new
  objects derives, linearises and verifies exactly as it did, and reads as
  it did wherever no register holds two candidates.
- Every object written before a change's deps became its entity's heads
  keeps its deps and reads exactly as it did: `conformance/dag.py`, every
  other vector, `wasm/snapshots/dag-1.txt` and
  `wasm/conformance/term-json.json` are unchanged. A replay of an event the
  prodrome holds still writes nothing: the twin check compares the event,
  not the deps.

## [0.9.0] - 2026-09-27

A MINOR version under this file's rule: no stored object
changes, every vector answers what it answered, and the API breaks where the
heads used to be. A store's tips are DERIVED from its objects (SPEC §3), so a
store is its `objects/` and nothing else, and a `git merge` of two clones of a
store is the Prodrome's own union with nothing that can conflict.

### Changed (breaking)

- **Tips are derived (SPEC §3):** the objects no object names as a parent.
  `store::tips_of` is the pure function; `EventStore::tips` applies it to the
  store and is now fallible (`Result<BTreeSet<Hash>, _>`), since it reads
  every object it has not verified.
- **`HEAD` and `refs/` are gone, not cached.** Nothing needed them: every read
  already loaded the objects, the objects imply exactly the heads the files
  named (law 17, checked on every `conformance/dag.py` store laid out as the
  0.8 writer left it), and a cache is a second record of the heads that can
  disagree with the first — which in a git-tracked store is also the one file
  two clones can conflict on, the thing this change exists to remove. Old
  stores READ unchanged; the store never writes or deletes those files, and
  `verify` reports each as a leftover, so dropping them (`git rm HEAD refs`)
  is an explicit act. This repository's own `roadmap/HEAD` is removed; the
  tip derived is the tip it named.
- `EventStore::tip` is removed. "The" tip of a store with two is not a
  question with an answer; callers ask `tips`.
- `append(event, None)` seals on EVERY tip: none is genesis, one is a
  `Sealed` byte for byte as before, several is a `Woven` carrying the event.
  In 0.8 it sealed on `HEAD` alone and left the other head standing; now the
  next write after a union settles it. `merge(None, _)` joins every tip, as
  before.
- `verify` no longer reports an unreachable object or a stale head (neither
  can exist: every object is a tip or beneath one), nor anything about HEAD
  and `refs/` agreeing; it reports a leftover `HEAD` or `refs/`. Every
  missing parent is reported, not only the first a walk reached. An object
  that nothing names — once an "orphan" — is a tip.
- `adopt`/`adopt_objects` verify every object before writing any, and write
  parents before children, because an object is in the store the moment its
  file is: a refused adoption leaves nothing behind, and a crash mid-adoption
  leaves a store closed under parents. There is no placement step left.
- `prodrome-wasm`: `verify_objects(objects)` derives the tips from the
  objects it was handed (the `tips` argument is gone) and answers them.

### Added

- `EventStore::objects`, every object by name, reverified — the one read the
  others are taken from; `read_dag` is one pass over the files.
- **A parent index** in each `EventStore` handle (shared by its clones): name
  → parents for every object it has verified, so `tips` is a directory
  listing plus the objects it has not seen. A memo of a pure function (a
  name is the hash of its bytes), so it needs no invalidation, and a deleted
  file is simply no longer listed. Measured in release, on a synthetic store
  of 1000 objects (366 KB): 39 ms to derive by loading everything, 2.8 ms
  warm through the index, against 2.6 µs to read 0.8's `HEAD`; 0.6 ms for all
  40 `dag.py` stores. The one thing it gives up, stated and test-pinned: a
  handle that verified an object before it was tampered with keeps its
  parents for `tips`. Every read of the objects, and `verify`, rehash every
  file.
- **SPEC law 17** and its evidence: `core/tests/tips.rs` (a union's tips
  compose, and two stores' files in one directory derive them; the listing
  order does not matter; the tips cover the store and none rests on another,
  on random DAGs, pure and on disk); `core/tests/fold_laws.rs` (two writers'
  unioned directories read, fold and view as their `adopt`-merge, and the
  next append weaves what a merge would); `core/tests/dag.rs` (derived tips
  equal the old `HEAD`/`refs/` on every conformance store). The vectors are
  unchanged.

## [0.8.0] — 2026-09-25

A MINOR version: recurrence, as one new event kind and two new terms. No
stored byte changes and every existing vector answers what it answered; the
environment's type grows a second half, and every caller follows it.

### Added

- **`Tended(todo, at, actor, note)`, a new event kind (SPEC §4):** a pass at
  a todo that is never done. It changes no state, spec or content, and it puts
  no piece in `flatten`. `event::mk_tended`; the reference policy lets a
  roster actor's tending only claim, like a completion.
- **The tendings (SPEC §6.1):** per todo, the instant of every binding
  `Tended`, a grow-only set folded by union. `env_at`, `history` and the
  registers carry it; a tending writes no register, so concurrent tendings
  are their union and never a conflict. `fpl::last_tended(env, todo, now)` is
  the latest tending at or before `now`.
- **`Recur(todo, anchor, term, pending)` (SPEC §7.3):** `term`, authored
  against `anchor`, re-anchored to the last tending of `todo` as `After` is to
  a completion; `pending` before the first. `mk_recur` refuses a `todo`
  `TodoId` would refuse. Its explanation notes `bound` (`pending` or
  `tended`), and when tended, `tended` and `agoHours`.
- **`Periodic(period, anchor, term)` (SPEC §7.3):** `term` read at `anchor +
  ((now − anchor) mod period)`, the remainder Euclidean, so moments before
  `anchor` repeat too. `mk_periodic` refuses a period that is not positive.
  Its explanation notes `cycleStart`.
- `fpl::phase(period, anchor, now)`, the instant a `Periodic` reads.
- The chain compiler resolves a `Recur` into the schedule its tendings make:
  pending before the first, and from each tending the body slid by its
  slippage. §9.13 now quantifies over tendings too.
- **SPEC laws 15 and 16** and their evidence: `core/tests/fold_laws.rs` draws
  `Tended` among the generated kinds and checks a tending changes no state,
  spec, content, function, register or entry, and that tendings merge by
  union; `core/tests/fpl_laws.rs` checks `last_tended` reads as of now,
  `Recur` re-anchors, waits and ignores later tendings, `Periodic` repeats,
  and both round-trip and refuse what they must. `conformance/recur.py` is
  NEW and written BY HAND: `Tended` prints folded under the reference policy,
  a claimed pass among them, and readings to 1e-9. `Recurs` and `RecurCase`
  join the vector vocabulary.
- `prodrome-wasm`: `lifecycle` spells `Tended`; the JSON codec has `recur`
  (`todo`, `anchor`, `term`, `pending`) and `periodic` (`periodHours`,
  `anchor`, `term`).

### Changed (breaking)

- `fold::Env` and `fpl::Env` are structs, `outcomes` beside `tended`
  (`TodoId`/`String` → `BTreeSet<Instant>`), where they were maps of
  outcomes. A caller that read the map reads `env.outcomes`; `Env::new()` is
  still the empty environment. `fold::History` holds the tendings too and
  answers them from `tended()`.
- `TodoEvent` has a `Tended` arm; an exhaustive match gains one.
- The wasm environment crosses as `{"outcomes": {…}, "tended": {"<todo>":
  ["<iso>", …]}}`, both in `fold`'s `env` and in what `fulfillment`,
  `explain` and `compile` read; `fold`'s `history` is `{"bindings": {…},
  "tended": {…}}`, which `series_knots` reads. A half left out is empty, so
  `{}` is still the empty environment; any other key, the old bare map
  included, is refused.

### Unchanged

- **The stored bytes**, and every existing conformance vector: `Tended`,
  `Recur` and `Periodic` are new constructors, and a store without them reads
  exactly what it read before. `flatten` gains no case.

## [0.7.0] — 2026-09-25

A MINOR version: a new constructor, and the evaluator's signatures move so
that an unbound reference is a type error. No stored byte changes, and every
existing vector answers what it answered.

### Added

- **`Ref(todo)`, a new FPL leaf (SPEC §7.2):** the fulfillment of another
  todo, for subtodos and groups whose demand is composed from other todos'.
  It prints as `Ref(todo='<id>')`; `mk_ref` and the parse refuse an id
  `TodoId` would refuse. A term holding one is OPEN.
- **`fpl::link(term, specs) -> Result<Closed, LinkError>`:** every `Ref(x)`
  replaced by `specs[x]`, recursively — bind for the free monad over `TermF`.
  A rebuilt `Piecewise` goes back through the normal form. Refusals are
  values: `LinkError::Unknown(id)`, and `LinkError::Cycle(path)`, found on
  the path being expanded, so `link` is total and never loops.
- `fpl::Closed`, a term with no `Ref`: `Closed::of(term) -> Option<Closed>`,
  `term()`, `into_term()`, `normalize()`. `TermF::transpose`, the traversal
  in `Result` that `link` is written with. `From<LinkError> for
  ProdromeError`.
- `fold::link_specs(&flatten(…))`: a chain's functions as `link` reads them,
  so `Ref(x)` means x's whole function, its lifecycle included.
- `Entry::unlinked() -> Option<&LinkError>`.
- **SPEC law 14** and its evidence: `core/tests/fpl_laws.rs` checks a closed
  term links to itself, a reference reads what its spec reads, linking
  commutes with substitution order, the linked term is in normal form, a
  loop is refused with a real cycle, and `Ref` round-trips print and parse.
  `conformance/link.py` is NEW and written BY HAND from those laws: exact
  linked prints, readings to 1e-9, an unknown todo and a cycle refused. Its
  names, `Links`, `LinkCase` and `Refused`, join the vector vocabulary.
- `prodrome-wasm` exports `link(term, specs)`, answering the closed term in
  the JSON shape (`{"kind": "ref", "todo": …}` is the new tag). `json_entry`
  grows one key, `unlinked`.

### Changed (breaking)

- `fpl::fulfillment` and `fpl::explained` take `&Closed`, as do
  `breaks::series_knots` and `chain::compile`; `chain::compile_chain` and
  `chain::chain_order` take `&BTreeMap<String, Closed>`, and
  `Compiled::term()`/`into_term()` answer a `Closed`. A caller holding a
  `Term` with no reference wraps it with `Closed::of`; one holding a
  function from `flatten` links it with `link(term, &link_specs(&functions))`.
- `view::Priced::value` is `Result<f64, LinkError>`: the entry's value is its
  function LINKED against every todo's function (§6.7). `Entry::value()`
  still answers an `Option<f64>`, `None` where the function does not link.
- The wasm exports that evaluate refuse a term that still holds a `ref`.

### Unchanged

- **The stored bytes**, and every existing conformance vector: `Ref` is a new
  constructor, and a store with none reads exactly what it read before.

## [0.6.0] — 2026-09-10

A VERSION because the core's public API grew: `prodrome::chain` is a module a
reader can depend on. NOTHING ELSE MOVED — no stored byte changes, no vector
changes, no reading changes, and the interpreted path is the one it was.

### Added

- **`chain`, the chain compiler (SPEC §7.1).** `After` is the ONE term that
  reads history; every other constructor is a function of `now` and its
  subterms. `chain::compile(term, env)` erases it — the term comes back with
  every `After` resolved against the snapshot and `normalize`d, so a chain of
  dependencies is ONE schedule at the root instead of a freeze quantifier the
  evaluator re-enters at every sample. `Compiled`'s readers — `term`,
  `fulfillment(now)`, `explain(now)`, `notes`, `links`, `moot` — take NO
  ENVIRONMENT, which is the claim: a compiled term cannot consult one, because
  the only constructor that would is gone.
- EACH LINK IS ONE GRADED OFFSET δ ∈ [0, 1], applied with §7's corrected form.
  `x·(1 − |1|) + max(0, 1) = 1` for every `x`, so a CANCELLED upstream is
  `Offset(1.0, …)` — the moot constant written as the offset it is, with the
  demand that was dropped still in the tree where a reader can see it. δ = 0 is
  the identity and is elided, as is a zero `Shift`. A completed upstream is a
  `Piecewise` whose piece slides the body by the slippage; an unbound one is
  its pending branch and nothing else.
- A cancellation is REPORTED and never silent (§7): every link is a `Link` on
  the compiled term, `moot()` names the cancelled ones, and `explain` carries
  them at the root under `moot`. A 1.0 from a cancellation is indistinguishable
  from a 1.0 from a demand met, and the note is the only thing that tells them
  apart.
- `chain_order` and `compile_chain` take the chain as a MAP of todo to
  function — `fold::flatten`'s answer — and read the graph its links draw over
  those todos. A cycle is refused as a VALUE, `ChainError::Cycle(path)`, the
  path naming the loop; a link onto something outside the map is not an edge,
  because the snapshot answers it.
- **`After.needs` is CONSUMED, by the compiler and not by the evaluator.** §7's
  semantics have never read it and this does not start: consuming it as a value
  would move a reading. It is the link's declared LEAD TIME, and the compiler
  is the first reader holding it beside the upstream's actual instant, so a
  resolved link reports `ready = at + needs`. A host schedules by it.
- **SPEC §9.13**, the law that makes the above an OPTIMISATION and not a second
  semantics: `fulfillment(compile(t, env).term, now, ∅)` equals
  `fulfillment(t, now, env)` to 1e-9 at every instant, the compiled side read
  against the EMPTY environment. `core/tests/fpl_laws.rs` quantifies it over
  the same `a_term()` and `an_env()` §9.5 runs on, with two more properties
  beside it — no `After` survives, and an environment that answers differently
  about everything changes nothing.
- `core/tests/chain.rs` pins the cases: what each link compiles to, as an exact
  print; the cancellation report; that `needs` moves no number; the cycle and
  its message; and THE COST, as a test rather than as a claim — a chain of
  three links under one `Within` costs up to 65·3 = 195 environment lookups per
  interpreted evaluation and none at all compiled, asserted on the counting env
  in both its readings (the `After` nodes that could ask, and an environment
  that would show if one did) and never on the clock.
  MEASURED AND STATED AS MEASURED: 390 000 lookups become 0 for a 19 µs
  compile, and the wall clock moves about 7% in release, because a lookup in a
  three-entry map is cheap. What the compiler buys is that the environment
  leaves the query path — a compiled term can be cached, stored, shipped and
  evaluated where no history exists — and not a constant factor.
- `prodrome-wasm` gains ONE export, `compile(term, env)`, returning the
  compiled term's canonical print beside its links. The other exports are
  unchanged in shape and in answer.

### Unchanged

- **The stored bytes**, and every conformance vector. The compiler adds no
  constructor, reads no new field and changes no existing term's value; §9.8's
  150 terms answer exactly what they answered, which is the frozen pin under
  §9.13's property.
- **The interpreted path.** `fpl::fulfillment`, `fpl::explained` and
  `breaks::series_knots` are untouched, and a host that never compiles reads
  what it read before. Compiling is an optimisation a caller opts into.
- The wasm wire, apart from the one export added above.

## [0.5.0] — 2026-09-10

A VERSION AND NOT AN `Unreleased`: a new crate ships in the workspace and
`packages.default` changes, which are things a reader can depend on, and both
belong under a number rather than under a heading that never settles. Nothing
about the format moved.

### Added

- **`prodrome-cli`**, the `prodrome` binary, over `prodrome-core` with the
  reference payload (`reference::Todo`) and the reference policy
  (`policy::Untrusted`). The verbs: `init`, `add`, `done`, `cancel`, `reopen`,
  `revise`, `list`, `show`, `verify`, `weave`. `--store DIR` defaults to
  `./roadmap` when that directory exists and to `.` otherwise; `--actor`
  defaults to `$PRODROME_ACTOR`, then `$USER`; `--untrusted NAME,…` (or
  `$PRODROME_UNTRUSTED`) is the READER's standing policy, so one invocation
  shows the confirmed reading and the claimed one at once.
- IT IS A HOST, AND IT IS WHERE THE CLOCK IS. The core has none — an event's
  `at` is data (§4) and a fold is a query at an instant the caller names (§6) —
  so `--at` names one and the machine's clock is only what a caller who did not
  falls back to. On a write `--at` is the instant STAMPED ON the event, which
  is how a todo that became true yesterday says so.
- A price is stated as `--priority N`, a constant, or as `--deadline
  YYYY-MM-DD` with `--start`, `--end` and `--lead-up-days`, a `Decay` onto
  17:00 that day. The scale is fulfillment as a percentage, so LOW IS URGENT
  and there is no second scale to invert.
- `weave` is `EventStore::merge(None, None)`: every head into one `Woven`
  carrying no event, which is what settles a store two branches both appended
  to. No actor and no note, because a merge asserts structure and not a fact
  about a todo (§3).
- **`roadmap/`**: this crate's own todos, as a store of objects, seeded by the
  verbs above and committed like any other directory. The historical items
  carry the instants their releases were actually cut, so `prodrome list --at`
  answers about the past with what was believed then. It is the one example
  that cannot go stale: CI runs `prodrome verify --store roadmap` and
  `prodrome list --store roadmap`, so a pull request that appends to it proves
  its objects rehash and that the store still folds.
- THE STORE HOLDS NO POLICY and CI names no allowlist — 0.3's point, applied to
  this repository. Objects are content-addressed and never rewritten, so a pull
  request's diff is exactly the objects it adds, the objects are reviewed like
  code, and merging one is a maintainer's act. README's *Contributing* says it
  in those words.
- `nix build .#prodrome-cli` builds and tests the binary, and it is a
  `nix flake check` check. `packages.default` is now the binary rather than the
  wasm; `nix build .#prodrome-wasm` is unchanged. `roadmap/` is deliberately
  NOT in the flake's fileset: it is data the binary reads, not source it is
  built from, so appending a todo rebuilds nothing.

### Unchanged

- **The stored bytes.** No constructor, field or print changed; every object
  written by 0.1.0 through 0.4.0 parses, prints back byte for byte and hashes
  to the same name. `roadmap/` is written by the same printer that wrote the
  vectors.
- **The wasm wire**, and every conformance vector.
- `prodrome-core`'s API. The binary is a consumer of it and added nothing to
  it: `EventStore`, the folds, `view::entries` and `policy::Untrusted` are what
  the verbs are made of.

## [0.4.0] — 2026-09-10

### Changed

- **The vectors are literals** (SPEC §2). `conformance/` held 1.9 MB of JSON
  in a crate whose claim is that there is ONE reading of its data: one closed
  grammar, one printer, one parser. Evidence written in a second format was a
  second format to keep in step. `conformance/*.py` is that evidence in the
  crate's own grammar, read by the crate's own parser against the VECTOR
  VOCABULARY — a second closed whitelist, disjoint from a store's, so a vector
  name is refused in an object and an object's kind is refused in a vector.
  Every stored object, event and term inside one is a STRING holding its
  canonical print, because those exact bytes are what a vector is evidence of
  (§9.1); instants are `datetime(...)`, and the mappings the JSON keyed by
  todo id or object name are tuples of a named constructor.
- A CHECKED MIGRATION, not a refresh: the vectors are frozen and have no
  generator left to re-run, so the converting commit read the JSON, built the
  literal, printed it, parsed it back, asserted the two values equal, mapped
  the literal back to JSON and asserted it equalled what it started from —
  exactly, no tolerance, every key and every float — for all 400 vectors, and
  ran that under `cargo test`. The counts are unchanged: 120 logs, 40 DAGs,
  150 terms, 60 windows, 30 + 30 view cases.
- **The JSON codec leaves the core.** `fpl::to_json`, `fpl::from_json`,
  `fpl::explanation_json` and `fpl::explain` are `prodrome-wasm`'s
  `json` module now — JSON is JavaScript's literal grammar and the wasm crate
  is the JavaScript boundary. The core keeps `fpl::explained`: the decoration
  is §7's, only its JSON was not. SPEC §7 no longer names `to_json` as part of
  the contract.
- `prodrome-core` depends on neither `serde` nor `serde_json`, as a dependency
  or a dev-dependency. Nothing in the crate parses a second format.
- `core/examples/generate_view_vectors.rs` emits literals, laid out one case
  per line so a diff is readable.

### Added

- `wasm/conformance/term-json.json`: the `json` and `explain` halves of what
  was `conformance/fpl.json`, unchanged, for the same 150 terms — the JSON
  boundary's evidence, in the crate where the JSON is produced.
  `wasm/src/json.rs`'s test replays all of them, and `wasm/src/wire.rs` gains
  the first test of `json_entry`'s ten keys.
- `core/tests/common/vectors.rs`: the vector vocabulary and the accessors a
  suite reads a case with. `common::entry_value` (an `Entry` as the vector
  grammar's `Row`) and `common::explanation_value` (an explanation's
  DECORATION — kind, value, notes — beside the term's own print) replace the
  copy of `json_entry` the core kept in step with the wasm crate by hand.

### Unchanged

- **The stored bytes.** No constructor, field or print changed; every object
  written by 0.1.0, 0.2.0 and 0.3.0 parses, prints back byte for byte and
  hashes to the same name. The format of the EVIDENCE changed; the format of
  the DATA did not.
- **The wasm wire.** Every exported function's arguments and answers are the
  shapes they were — `term_json`, `explain`, `series_knots`, `entries`,
  `fold`, `registers` included, down to the lowercase kind tags, the ISO
  instants and the spans in hours.
- **Every expected answer**, to the digit: what `conformance/*.py` says is
  what `conformance/*.json` said.


## [0.3.0] — 2026-09-09

### Changed

- **Standing is the host's** (SPEC §5, rewritten). The core carried one
  deployment's trust policy: a set of untrusted actor names, plus a
  kind-dependent rule (their lifecycle events did not bind, their content
  records did), plus a `verify` clock rule keyed on the same set. None of that
  is a fact about a DAG of events — it is the same move 0.2 made for the
  record. The database now asks the HOST, one event at a time, and gets a
  `policy::Standing`: `Binds` (the folds take it) or `Claims` (stored, shown,
  never folded). Nothing in the core reads an actor name to decide anything.
- `policy::Policy<P>` is that question as a trait. One required method,
  `standing(&self, event: &TodoEvent<P>) -> Standing`; one provided method,
  `confirms(&self, event) -> bool` ("is this the host's own word"), whose
  default is `standing(event) == Binds`. Not sealed: a host implements it.
- `fold::Untrusted` is now `policy::Untrusted`, the REFERENCE policy — the
  rule `conformance/` was taken under, in the core rather than behind the
  `reference` feature, because it is a policy over the core's own event kinds
  and needs no payload. `Untrusted::none()`, `::of` and `::actors` are
  unchanged; `Untrusted::binds` is gone (ask `standing`). `policy::Everything`
  is new: the policy under which every event binds, which is what §6.7's
  CLAIMED reading is taken under.
- Every fold takes `&impl Policy<P>` where it took `&Untrusted`:
  `fold::{env_at, specs_at, flatten, history}`, `registers::{extend, fold}`,
  `view::entries`. `EventStore<P>` is now `EventStore<P, Pol = Untrusted>` and
  holds the policy by value, so `EventStore::<Todo>::new(root, policy)` takes
  an `Untrusted` where it took a `BTreeSet<Actor>`; `EventStore::policy()`
  hands it back.
- `event::binds(event, &BTreeSet<Actor>)` is gone. It was §5 hardcoded; the
  rule is `Untrusted`'s `Policy` impl now.
- `view::Standing` is `view::Confidence` and `Entry::standing` is
  `Entry::confidence` — the name went to the event-level sum, which is what
  §5 is about. `Provisional` and `Confidence::{of, is_provisional}` are
  unchanged, and `Provisional::Content` now means "the winning content record
  is one the policy does not `confirm`" rather than "its actor is untrusted".
- §3's `verify` states its clock rule through the policy: an event the policy
  does not `confirm`, dated behind any of its ancestors. Same rule, same
  findings, same wording — the reference policy `confirms` exactly the actors
  off its roster, whatever the kind, which is why it overrides the default.
- SPEC §5 is rewritten as STANDING; §3, §6.1–6.5, §6.7 and §8 quantify over
  the policy.

### Added

- SPEC §9.10–9.12, the laws that make "the host decides" honest, as proptests
  over generated logs in `core/tests/fold_laws.rs`:
  - **9.10** under the policy that binds everything, the claimed and confirmed
    readings are equal — every fold answers alike, no entry carries a claim,
    no entry is provisional (`the_two_readings_agree_under_a_policy_that_binds_everything`);
  - **9.11** a claiming event never moves the confirmed reading — append one
    and every confirmed answer at every moment is the answer it was
    (`a_claiming_event_never_moves_the_confirmed_reading`);
  - **9.12** standing selects events, not positions — folding under a policy
    is folding the sub-log of the events it binds, under any permutation of
    the log (`standing_selects_events_and_not_positions`).
- `conformance/view/*.json` (SPEC §6.7): `view::entries` had no frozen
  vectors — they were scrubbed when this crate went public, taken as they
  were on a private chain. SEEDED instead: random logs from this crate's own
  generator (`core/tests/common/mod.rs`'s `a_log`, the same one
  `core/tests/fold_laws.rs`'s properties draw from), under a fixed seed,
  folded at several instants under two reference policies (rostering
  `"triage"` and, inverted, `"bassel"`). `core/tests/conformance_view.rs`
  replays them; `core/examples/generate_view_vectors.rs` is the only thing
  that regenerates them, run by hand, never by `cargo test` or CI.

### Unchanged

- **The stored bytes.** No constructor, field or print changed; every object
  written by 0.1.0 and 0.2.0 parses, prints back byte for byte and hashes to
  the same name.
- **The wasm wire.** `fold`, `registers` and `entries` still take `untrusted`
  as a JSON array of actor names; `wire::parse_untrusted` turns that array
  into the reference policy, which is the rule the argument always meant.
  Every exported function's arguments and answers are the shapes they were,
  `entries`' `unconfirmed` included.
- **Every conformance vector**, byte for byte. `conformance/*.json`'s
  `untrusted` fields are read through the reference policy; the prints,
  hashes, linearisations, frontiers, fulfillments, entries and `verify`
  findings are the ones the vectors held.

## [0.2.0] — 2026-09-09

### Changed

- **A record's fields are the host's** (SPEC §4). `Authored` used to name one
  deployment's schema — `kind`, `created`, `body`, `spec`, `rationale`,
  `category`, `waiting_on`, `detail`, `source`, `subtodos`, `notes`, `note` —
  inside the database. The record kind is now `KIND(todo, at, actor, <the
  host's fields>)`, where a `payload::Payload` supplies the constructor name,
  the fields and their order, the vocabulary those fields nest, their parse and
  print, and the only two readings the folds take: the spec a record carries
  and its checklist length.
- Every type that carries an event is generic over that payload:
  `Authored<P>`, `TodoEvent<P>`, `Envelope<P>`, `EventStore<P>`,
  `registers::{Node, Write, Frontier, Folded}<P>`, and the folds, registers and
  `view::entries` that read them. A type parameter and never a `dyn`: one store
  is parsed against one closed vocabulary, and that vocabulary is the core's
  names union the payload's.
- `literal::Signature` borrows its field order from the vocabulary that
  answered (`Signature<'a>`), so a vocabulary assembled at runtime can lend
  one. `Table::find` keeps the `'static` a static table has.
- `wasm`: a record crosses the boundary as its payload's own `fields()`, keyed
  by the names it stores them under, each literal mapped to JSON by the obvious
  rules. Two keys inside `content`/`records` changed shape: `created` and
  `source.date` are full ISO instants rather than `%Y-%m-%d`, and a record's
  `spec` arrives in the literal shape rather than `fpl::to_json`'s. `todo`,
  `notes`, and a `kind` tag on nested calls are new.

### Added

- `payload::Payload`, and the field readers a host's `from_fields` needs
  (`string_field`, `datetime_field`, `tuple_or_empty`, `spec_field`, …), which
  are the ones the core's own kinds are parsed with.
- `prodrome::reference`, behind the default `reference` feature: the payload
  `conformance/*.json` was taken with, `Todo`, with `Source`, `SubTodo`,
  `Note`, `NoteSite`, `MarkupSource` and `StringSource`. A worked example of
  the trait, and the fixture the conformance suites drive. Turn it off with
  `default-features = false`.
- SPEC §9.1 now says the round trip explicitly for the generic path, and
  `tests/folds.rs` checks it: every `Authored(...)` print in the vectors parses
  under the reference payload and prints back byte for byte.

### Removed

- From `prodrome::event`: `MarkupSource`, `StringSource`, `Source`, `SubTodo`,
  `Note`, `NoteSite`, `mk_authored`, `mk_source`, `mk_note`, `mk_subtodo`, and
  the record's entry in `EVENT_SIGNATURES`. All of it is in
  `prodrome::reference`, unchanged. `mk_record` is the core's constructor for a
  record now: the three fields it owns, and a payload.

### Unchanged

- The stored bytes. Every object written by 0.1.0 parses, prints back byte for
  byte and hashes to the same name under the reference payload.
- The literal grammar, `Hash`, `TodoId`, `Actor`, `Name`, the lifecycle kinds,
  `SpecRevised`, FPL, the folds' semantics, the registers' semantics, and every
  conformance vector.

## [0.1.0]

- The first public release: the literal grammar (§2), objects and the DAG (§3),
  events (§4), trust (§5), the folds and registers (§6), FPL (§7), and the
  conformance vectors the laws in §9 are checked against.
