# prodrome

A temporal, content-addressed event database with fulfillment-priority
semantics.

[![CI](https://github.com/fulfilium/prodrome/actions/workflows/ci.yml/badge.svg)](https://github.com/fulfilium/prodrome/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

Prodrome stores a history of events about todos. A program adds events to
the history and never changes or deletes them. To read the store, you choose
a time. Prodrome then computes the state of each todo at that time from the
events dated at or before that time: whether the todo is open, and how well it is
fulfilled. Each todo has a spec. A spec is a formula in FPL, a small fuzzy
temporal logic, and it gives a number from 0 to 1 for each point in time. A
low number means that the todo is urgent. A list sorted by this number shows
the most urgent todo first.

- **Fulfillment changes with time.** For example, the value of a todo with a
  deadline falls as the deadline comes near. A group of todos is only as
  well fulfilled as its weakest member. A todo can wait on another todo.
- **You can read the past.** If you ask for the open todos at a past time
  `t`, Prodrome gives the same answer that it gave at `t`.
- **Replicas merge without a server.** Every store is a full copy, called a
  replica. You can write to a replica offline and then exchange objects with
  another replica. All replicas that hold the same objects give the same
  answers, and they do not need a shared clock. If two people change the
  same field and neither has seen the other's change, Prodrome keeps both
  values and shows them as a conflict. A person then settles the conflict.
- **Each object is named by its hash.** Each object is one file. The name of
  the file is the SHA-256 hash of the file's bytes. So you can check a store
  for damage from its files alone.
- **Your program decides whom to trust.** For each event, Prodrome asks your
  policy whether the event takes effect or is only a suggestion. Prodrome
  keeps both results.
- **It runs in the browser.** The same core compiles to WebAssembly.

## Installation

A release of the library is a git tag, such as `v0.13.0`. Add
each crate that the program needs at one tag. The library has eighteen
crates, and a program rarely needs all of them. Depend on the crates
in this table, and
not on the facade `prodrome-core`, unless the program uses most of the
library or the law kit:

| The program | Depends on |
|---|---|
| builds, prints, parses, hashes and time-stamps events, or has a schema of its own | `prodrome-data` |
| reads the registers of an entity from its events under a policy | `prodrome-data`, `prodrome-memo` (the caches), `prodrome-dag` (the DAG of a store's objects, its fold, the policies, the proof of signatures) |
| opens a store, appends to it and reads it under a policy | the three crates above, and `prodrome-store` (the store on disk and in memory, replicas, doors, frontiers) |
| adds a second backend for a replica | the same four crates; the backend implements `store::Replica` |
| admits schemas declared as text | `prodrome-data`, `prodrome-term` and `prodrome-declared` |
| seals content under a key of its own, and erases it by destroying the key | the four crates of a store, and `prodrome-slot` |
| keeps tag sets held in registers | `prodrome-tags`, with `prodrome-data` and `prodrome-dag` |
| keeps histories held in registers | `prodrome-nest`, with `prodrome-data`, `prodrome-memo` and `prodrome-dag` |
| keeps a summary tree over a log | `prodrome-digest`, with `prodrome-data` and `prodrome-memo` |
| builds, prints and parses FPL terms | `prodrome-data`, `prodrome-memo` and `prodrome-term` |
| also writes the todo schema's events | `prodrome-data`, `prodrome-term` and `prodrome-todo` |
| evaluates a term | `prodrome-data`, `prodrome-term` and `prodrome-fpl` |
| reads a todo's price and its row in a list | `prodrome-data`, `prodrome-memo`, `prodrome-dag`, `prodrome-term`, `prodrome-fpl`, `prodrome-todo`, `prodrome-declared` and `prodrome-reading`; it reads no store |
| builds a group of todos, reads it back, and writes its rule in words | `prodrome-data`, `prodrome-term` and `prodrome-todo` |
| reads the groups of a fold, its root, and the price of each open todo against the root | the crates of the row that reads a todo's price; it reads no store |
| prints a todo's row, and the list of rows, as JSON, as the command line and the WebAssembly module do | `prodrome-wire`, which depends on `prodrome-data`, `prodrome-dag`, `prodrome-term`, `prodrome-fpl`, `prodrome-reading` and `prodrome-todo`; it reads no store |
| reads JSON into typed values, in a WebAssembly module of a small size | `prodrome-json`, with `#[derive(FromJson)]` from the declaration and the `#[serde]` options of each type; of the library, it depends only on `prodrome-derive` |
| runs the law kit, or uses most of the library | `prodrome-core`, which re-exports the modules of thirteen of the other crates (not `prodrome-wire`, `prodrome-json`, `prodrome-derive` or `prodrome-github`) |

The root documentation of `prodrome-core` gives the size of each crate's
public API in tokens, so that a reader knows what a dependency costs to
read. This is a `Cargo.toml` of a program that opens a store:

```toml
[dependencies]
prodrome-dag = { git = "https://github.com/fulfilium/prodrome", tag = "v0.13.0" }
prodrome-data = { git = "https://github.com/fulfilium/prodrome", tag = "v0.13.0" }
prodrome-memo = { git = "https://github.com/fulfilium/prodrome", tag = "v0.13.0" }
prodrome-store = { git = "https://github.com/fulfilium/prodrome", tag = "v0.13.0" }
```

This is the dependency on the facade:

```toml
[dependencies]
prodrome = { package = "prodrome-core", git = "https://github.com/fulfilium/prodrome", tag = "v0.13.0" }
```

Take EVERY crate from git, at one tag or at one commit, and none from
another source: a crate from git and the same crate from crates.io are two
different crates to the compiler. The facade requires the exact version of
each of the other crates that it is released with. Below 1.0 a new minor
version may change the API, so name the tag exactly, as above. To use a
commit that is not released yet, write `rev = "<commit>"` in place of
`tag = "v0.13.0"`, in each crate:

```toml
[dependencies]
prodrome-data = { git = "https://github.com/fulfilium/prodrome", rev = "<commit>" }
prodrome-wire = { git = "https://github.com/fulfilium/prodrome", rev = "<commit>" }
```

The workflow `.github/workflows/publish.yml` uploads the crates of a tag to
crates.io. A release can be on crates.io later than its tag, or not at all.
A program that takes the crates from crates.io names the exact version of one
release, with `=`, for each crate.

The path of an item depends on the dependency: a
program that depends on `prodrome-data` names `prodrome_data::event::Hash`,
and a program that depends on the facade names `prodrome::event::Hash`.

The library needs Rust 1.85 or later. The command-line tool is called
`prodrome`, and it is in the crate `prodrome-cli`. Install the release from its git tag
with cargo, or the newest commit with cargo or nix. This README describes the
newest commit, which can do more than the release (`CHANGELOG.md` lists
what):

```console
$ cargo install --git https://github.com/fulfilium/prodrome --tag v0.13.0 prodrome-cli --locked
$ cargo install --git https://github.com/fulfilium/prodrome prodrome-cli
$ nix build github:fulfilium/prodrome#prodrome-cli
```

## Example

A store is a directory. This example creates a store, adds two todos, and
reads the store at three different times. Each command that writes prints
the names of the objects that it adds. The listing below does not show these
names.

```console
$ export PRODROME_ACTOR=ada
$ prodrome init work && cd work
$ prodrome add write-the-report --body "write the report" \
    --deadline 2026-09-15 --at 2026-09-08T09:00:00
$ prodrome add water-the-plants --body "water the plants" \
    --priority 80 --at 2026-09-08T09:00:00
$ prodrome list --at 2026-09-14
2 open at 2026-09-14T00:00:00 — standing behind every writer
0.335  write-the-report  write the report
0.800  water-the-plants  water the plants
$ prodrome done water-the-plants --at 2026-09-14T10:00:00
$ prodrome list --at 2026-09-14T12:00:00
1 open at 2026-09-14T12:00:00 — standing behind every writer
0.251  write-the-report  write the report
$ prodrome list --at 2026-09-13       # a read of the past gives the same answer
2 open at 2026-09-13T00:00:00 — standing behind every writer
0.501  write-the-report  write the report
0.800  water-the-plants  water the plants
$ prodrome verify
ok: 6 objects, 2 heads
```

The value of the report falls as its deadline comes near, so the report
moves to the top of the list.

### The same example in Rust

This program does the first steps of that example with the library. It
opens a store in a directory, writes three events, reads the events back
as a fold, and prices each todo at a time that you choose. The facade crate
`prodrome-core` has the name `prodrome` in the code. `cargo test` compiles
and runs this program. For a longer program, see the
[quick start](core/src/lib.rs) in the crate documentation.

```rust
use prodrome::composed::{self, Composed};
use prodrome::event::{mk_created, mk_spec_revised};
use prodrome::fpl::{delta_from_hours, instant_of, mk_decay};
use prodrome::literal::{Datetime, ProdromeError};
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::schema::{both::Both, side::Side};
use prodrome::sides::Sided;
use prodrome::store::EventStore;
use prodrome::view::entries;
fn main() -> Result<(), ProdromeError> {
    let dir = std::env::temp_dir().join("prodrome-readme-example");
    let _ = std::fs::remove_dir_all(&dir);
    let vocabulary = composed::vocabulary::<Todo>().expect("the schemas compose");
    let store = EventStore::<Composed<Todo>, _>::at(&dir, Untrusted::none(), vocabulary);
    store.init("work")?;
    let todo = |event| Both::of(Side::Left(event));
    let at = Datetime::new(2026, 9, 8, 9, 0, 0, 0)?;
    store.append(todo(mk_created("write-the-report", at, "ada", "write the report", "")?))?;
    let deadline = instant_of(Datetime::new(2026, 9, 15, 17, 0, 0, 0)?);
    let spec = mk_decay(0.55, 0.05, deadline, delta_from_hours(72.0), None)?;
    store.append(todo(mk_spec_revised("write-the-report", at, "ada", spec, "")?))?;
    store.append(todo(mk_created("water-the-plants", at, "ada", "water the plants", "")?))?;

    let (nodes, bodies) = Composed::<Todo>::sides(store.dag()?.nodes()?);
    let now = Datetime::new(2026, 9, 14, 0, 0, 0, 0)?;
    let rows = entries(&nodes, &bodies, now, store.policy())?;
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|row| row.state() == "open"));
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
```

### Plan with groups

A group is a todo that is made of other todos, its members. A group reads
well only when its members read well: by default its rule is "all of", so
the weakest member counts most. The root is the one group that no other
group names. If the store has a root, `prodrome list` gives each open todo a
price against the root. The price is the value of the root if every other
todo were done, divided by the value of the root if every todo were done. The
value looks at the next 32 days, and it gives less weight to the days that are
further away. A low price means that the todo is urgent. A todo that no group
names has the price 1, because it does not change the root. A todo that is a
group has no price against the root. Its line shows the value of its own spec,
and `list` puts it after the todos that have a price.

This example uses three todos, and one of them has a deadline. It makes two
groups, `work` and `week`. The option `--all-of` names the members of a
group. On `revise`, it adds members to the group. The option `--offset`
sets the least value that a member gives to its group, so the member cannot
pull the group below that value. The option `--weight` sets how much a
member counts beside the other members. Both options apply to each todo that
the same `--all-of` names.

```console
$ prodrome init plan && cd plan
$ prodrome add write-the-report --body "write the report" \
    --deadline 2026-09-15 --at 2026-09-08T09:00:00
$ prodrome add book-the-hotel --body "book the hotel" \
    --priority 60 --at 2026-09-08T09:00:00
$ prodrome add water-the-plants --body "water the plants" \
    --priority 80 --at 2026-09-08T09:00:00
$ prodrome add work --body "work" \
    --all-of write-the-report,book-the-hotel --at 2026-09-08T09:00:00
$ prodrome add week --body "the week" \
    --all-of work --at 2026-09-08T09:00:00
$ prodrome revise week --all-of water-the-plants --offset 0.5 \
    --at 2026-09-08T09:00:00
$ prodrome list --at 2026-09-14
5 open at 2026-09-14T00:00:00 — standing behind every writer — priced against the root week
0.212  write-the-report  write the report
0.992  book-the-hotel    book the hotel
0.999  water-the-plants  water the plants
0.459  week              the week
0.389  work              work
```

The header of the list names the root. The report is urgent because its
deadline is near, and it is a member of `work`, which is a member of the
root. The plants have the highest price, because the group `week` reads the
plants at 0.5 or more. The lines of `week` and `work` are groups, so they
come last and show the value of their own specs.

`prodrome list --groups` follows the tree. Each group has one line with its
rule, and with its reading in brackets. The reading is the value of the
tree below the group. Under each group, its members that are not groups come
first, in the order of their prices, and its member groups come after them.
`prodrome show write-the-report` prints the line `plan price`, and
`prodrome show work` prints the line `rule`.

```console
$ prodrome list --groups --at 2026-09-14
5 open at 2026-09-14T00:00:00 — standing behind every writer — priced against the root week — each group by its rule
0.459  week  all of work, water-the-plants (offset 0.5)  [reads 0.162]
0.999    water-the-plants  water the plants
0.389    work  all of write-the-report, book-the-hotel  [reads 0.137]
0.212      write-the-report  write the report
0.992      book-the-hotel  book the hotel
```

When a todo is done, it reads 1, and the prices of the other todos change.
After the report is done, the hotel is the most urgent todo of `work`:

```console
$ prodrome done write-the-report --at 2026-09-14T10:00:00
$ prodrome list --groups --at 2026-09-14T12:00:00
4 open at 2026-09-14T12:00:00 — standing behind every writer — priced against the root week — each group by its rule
0.764  week  all of work, water-the-plants (offset 0.5)  [reads 0.764]
0.977    water-the-plants  water the plants
0.692    work  all of write-the-report, book-the-hotel  [reads 0.692]
0.809      book-the-hotel  book the hotel
```

A group has the rule "all of" by default: the weakest member counts most.
The option `--exponent` gives the group another exponent, from -32 to 0. At
0 the rule is "most of", and a member that reads high makes up for a member
that reads low. On `revise`, `--exponent` goes with `--all-of`, and without
it a group keeps its exponent. The option `--without` takes members out of a
group, and the members that stay keep their weights and offsets. The
command refuses a todo that is not a group and a member that the group does
not hold.

```console
$ prodrome revise work --all-of write-the-report,book-the-hotel --exponent 0 \
    --at 2026-09-14T11:00:00
$ prodrome revise work --without write-the-report --at 2026-09-14T11:30:00
$ prodrome list --groups --at 2026-09-14T12:00:00
4 open at 2026-09-14T12:00:00 — standing behind every writer — priced against the root week — each group by its rule
0.682  week  all of work, water-the-plants (offset 0.5)  [reads 0.682]
0.986    water-the-plants  water the plants
0.600    work  most of book-the-hotel  [reads 0.600]
0.723      book-the-hotel  book the hotel
```

### Say what a todo does for a goal

A goal that is not a group keeps its own reading: the level that a person
gives it, or a term that measures it. The command `prodrome link` writes what
a todo does for a goal: the level of the goal once the todo is done, and,
where the todo has a deadline, the level once the deadline passed with the
todo not done. The first level must be above the level that the goal has now.
The command stores the link with the todo, as the share of what is missing from
the goal to 1 that the todo closes. So a new level of the goal does not remove
a link, and it does not change the share.

```console
$ prodrome init goals && cd goals
$ prodrome add release --body "the release is ready" \
    --priority 40 --at 2026-09-08T09:00:00
$ prodrome add docs --body "write the docs" --at 2026-09-08T09:00:00
$ prodrome add tests --body "write the tests" \
    --deadline 2026-09-20 --at 2026-09-08T09:00:00
$ prodrome add app --body "the application" \
    --all-of release --at 2026-09-08T09:00:00
$ prodrome link docs release --done 0.6 --at 2026-09-08T09:00:00
$ prodrome link tests release --done 0.9 --missed 0.2 --at 2026-09-08T09:00:00
$ prodrome list --at 2026-09-14
4 open at 2026-09-14T00:00:00 — standing behind every writer — priced against the root app
0.390  tests    write the tests
0.708  docs     write the docs
0.400  app      the application
0.400  release  the release is ready
```

When a todo is done, the plan computes the new level of the goal, and nobody
writes it. When a person gives the goal a level again, that level counts the
work that was finished before it:

```console
$ prodrome done tests --at 2026-09-14T10:00:00
$ prodrome list --at 2026-09-14T12:00:00
3 open at 2026-09-14T12:00:00 — standing behind every writer — priced against the root app
0.964  docs     write the docs
0.900  app      the application
0.900  release  the release is ready
$ prodrome revise release --priority 70 --at 2026-09-14T13:00:00
```

The command `prodrome list` without a root prints the list of the first
example, and `--json` does not change. A program that uses the library reads
the same groups with `prodrome::groups::Plan::read_with`, and it builds a group
with `prodrome::group::Group`.

### Reading the store from a program

A program that drives the command line reads JSON and not text. Give
`prodrome list` or `prodrome show` the flag `--json`, and the command prints
one JSON object on one line. The text output does not change. The names in
`stream` below are the hashes of the two objects that `add` wrote.

```console
$ prodrome show write-the-report --at 2026-09-14 --json
{"at":"2026-09-14T00:00:00","created":{"write-the-report":{"at":"2026-09-08T09:00:00","text":"write the report"}},"definitions":[],"effects":["Open(moves=())"],"entries":[{"at":"","begun":"2026-09-08T09:00:00","calls":[],"claimed":"","conflicts":{},"content":null,"loop":null,"shown":"Decay(start=0.55, end=0.05, end_date=datetime(2026, 9, 15, 17, 0, 0), lead_up=timedelta(days=3), start_date=None)","spec":"Decay(start=0.55, end=0.05, end_date=datetime(2026, 9, 15, 17, 0, 0), lead_up=timedelta(days=3), start_date=None)","state":"open","stream":["f4c025c502c8a65c2e4a8f411a63ec5838dca9123e8bacf1d100fac343eacb50","dad75f034c11058065d2d85191589f8a4f4aa7848cb265af527c42e68cfa93ba"],"todo":"write-the-report","unconfirmed":false,"unexpanded":null,"unlinked":null,"value":0.3347222222222222,"waits":[]}],"order":["write-the-report"],"priced_by":[{"actor":"ada","at":"2026-09-08T09:00:00","note":""}],"records":{}}
```

The object has the shape that the WebAssembly module's `entries` prints, and
one function in the crate `prodrome-wire` prints both. The key `entries`
holds one row for each todo. The key `order` lists the ids of those rows,
most urgent first. The key `records` holds the content records that the rows
name, and the key `created` holds the text and the first instant of each
todo's `Created` event. A row's `value` is a number, the string `"absent"`
where the todo has no price or is on a loop of references, or `null` where
the price does not link, and then `unlinked` holds the reason. Where the todo is on
a loop, `loop` holds the path of the loop and its `text`, and otherwise
`loop` is `null`. A row's `shown` is its spec with each call written by
its word, `calls` lists the bodies that its spec calls, `unexpanded` holds
the finding of a call that stops the row from linking (or `null`), and
`waits` lists the todos that the price reads at the instant. The key
`definitions` holds the words of each store that defines words, and
`priced_by` and `effects` (in `show --json`) hold the writes that name the
price and the effects in force, each as the literal that `prodrome effects`
takes. Where the store has one root, each row of `list --json` has the key
`price`: the number of the price column of the text, or `null`. `list --json`
holds the open todos, and `show --json` holds the one todo. The flags `--at` and `--untrusted` give
the same shape.

A program can rely on these exit statuses, and on no other:

| Status | Meaning |
|---|---|
| 0 | The answer is on the standard output. |
| 1 | `verify` or `fsck` found a problem in the store. |
| 2 | The command refused, for example for a bad argument. With `--json`, it also refuses a todo id that two prodromes of the store hold, because a reader of the answer cannot tell the two rows apart. Nothing is on the standard output. |
| 3 | The store holds no todo with the id that the command names. |
| 4 | With `--json` only: the store does not verify, which means that `prodrome verify` reports a finding. Nothing is printed, and the standard error names the findings. Without `--json`, the text is printed, and the status is 0. |

A stored type has one literal form: a call of a constructor with named
fields. To give a Rust type that form, write
`#[derive(prodrome::literal::codec::Literal)]` on it. The derive writes the
print, the read, and the table of the constructor's name and field names
from the type's declaration. A test can pin that table, so that a renamed
field fails the test before it changes a stored object. The derive's
documentation lists the forms and the options.

## Where to go next

- [The guide](docs/guide.md) describes the model first. Then it describes the
  Rust API, the files on disk, and WebAssembly.
- [The term kernel](docs/kernel.md) lists the forms of a term on one page,
  with an example that the documentation tests run.
- [A store you can share later](docs/guide-a-store-you-can-share-later.md)
  describes the choices that cannot change after a store's first object: the
  genesis, the actor names, one store for each audience, the schema and the
  signatures. Read it before you keep the items of your own assistant in a
  store that you may share with another person's program.
- [`SPEC.md`](SPEC.md) is the specification. Section 9 lists the laws that
  every implementation must pass.
- [`CHANGELOG.md`](CHANGELOG.md) lists the changes in each release, and
  which changes affect the stored format.
- [The documentation index](docs/README.md) lists the design notes, the
  development guide, and the description of the GitHub issue mirror.
- [The roadmap](docs/roadmap.md) describes the work that is left for this
  crate. The roadmap is itself a Prodrome store, on the
  [`roadmap-data`](https://github.com/fulfilium/prodrome/tree/roadmap-data)
  branch.
- [The viewer](docs/viewer.md) shows the roadmap in the browser, on
  [GitHub Pages](https://fulfilium.github.io/prodrome/), with the Prosopon
  store viewer.
- Run `cargo doc --open` to read the API documentation.
- Run `python3 scripts/catalogue.py` to print the catalogue, a list of the
  public items of the libraries, one line for each. `nix build .#catalogue`
  gives the same text as a file.

## Contributing

Issues and pull requests are welcome. See [`CONTRIBUTING.md`](CONTRIBUTING.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or
  <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or
  <http://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall
be dual licensed as above, without any additional terms or conditions.
