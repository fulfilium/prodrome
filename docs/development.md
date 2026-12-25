# Development

This page describes how to build and test Prodrome, what the CI runs, what
the conformance vectors are, and where each part of the repository is. If
you change the semantics, change [`SPEC.md`](../SPEC.md) in the same pull
request, and add a law or a vector that tests the change.

## Testing

```console
$ nix flake check              # fmt, tests and clippy, in the nix sandbox
$ nix develop -c cargo test    # the same tests, with the flake's toolchain
$ scripts/check.sh             # every command of the CI's cargo job
$ PRODROME_MAX_CASES=32 nix develop -c cargo test   # each law runs at most 32 cases
```

A law is a property that the code must satisfy for all inputs. A property
test checks a law on many generated inputs, called cases. Each property law
has a full number of cases. The variable `PRODROME_MAX_CASES` limits
each law to that number of cases. Every law still runs, with fewer cases.
One function, in `core/tests/common/cases.rs`, applies this limit, and the
configuration of every law calls it.

A test runs every command of the book in `docs/book/`, and draws each curve of
the book again with the library. The test fails if a curve differs from the
image in `docs/book/curves/`. If a change alters a curve on purpose, write
the images again with this command, and look at each image that changed:

```console
$ PRODROME_DRAW_BOOK=1 cargo test --locked -p prodrome-cli --test book
```

## CI

The workflow `.github/workflows/ci.yml` runs three jobs. The first two use the
flake's Rust toolchain.

- The `cargo` job is the fast loop. It runs two checks in parallel, with
  `scripts/check.sh`, which also runs on a contributor's machine:
  - `lint` runs fmt, the checks in `scripts/`, clippy with `-D warnings`,
    the docs with `-D warnings`, and the doctests.
  - `test` runs every other test in the workspace. Then it runs
    `prodrome verify` and `prodrome list` on the `roadmap-data` branch, with
    the binary that the tests built.

  Each check restores its `target/` directory from its last run on main.
  The script `.github/scripts/target-sources.sh` compares the git blob name
  of each source file with the blob name that `target/` was built from. If
  the names are equal, the file has not changed. So a pull request
  recompiles only the crates that it changes. On a pull request, each law
  runs at most 32 cases. On main, and in the nightly run, each law runs its
  full number of cases. The nightly run also uses new random seeds.
- The `nix` job is the gate. It runs `nix flake check`. This runs all of the
  checks above with the full number of cases, in the nix sandbox. It also
  builds the wasm and the release binaries.
  The job runs on pull requests and on main, and it uploads its results to
  the public `bmabsout` Cachix cache.
- The `second` job builds the second implementation, `conformance/haskell/`. It
  checks every vector file, and it compares 1000 random stores with the
  `prodrome` binary. It does not run in the nightly run.

The limit of 32 cases comes from a measurement. Each law ran with limits
from 2 to 128, and the results were compared with two runs at the full
number of cases. With a limit of 32, the laws together cover 98.7% of the
core's lines that the full runs cover. The fuzz laws are a separate case
(see below). Among the other laws, a limit of 16 leaves eight laws with
less coverage than one full run, and a limit of 32 leaves three. The lowest
of these three reaches 90% of its full coverage. The four laws in
`core/tests/all/fuzz.rs` search 4096 random inputs for rare cases, so a
limit does not suit them. Only main and the nightly run execute them.

## Conformance vectors

The directory `conformance/` holds vectors. A vector is a fixed input with
its expected output, and every implementation must reproduce it. The laws in
SPEC section 9 are property tests over generated logs and over pairs of
replicas.

The vectors are written in the crate's own literal grammar (SPEC section
2). The crate's own parser reads them, with a second closed vocabulary. If
the vectors used a second format, such as JSON, we would have to
keep two formats consistent. Each stored object, event and term in a vector
is a string that contains its canonical text, because the vector tests
exactly those bytes.

The project took most vectors from an earlier reference implementation.
These vectors are different:

- **`conformance/view/*.py`** (SPEC section 6.7) was drawn once from a
  seed, because no other implementation existed for it. This crate's own
  log generator (`a_log` in `core/tests/common/mod.rs`) created it. The files
  are fixed: `cargo test` only reads them, and no program writes them.
- **`conformance/absent/*.py`** (SPEC section 9.18) was drawn in the same
  way, for `Absent`. It contains terms, exact series, and logs from the
  generators that the laws of `∅` use (`core/tests/common/terms.rs`, and
  `a_log_with_absence`). The files are fixed in the same way.

A row of these files changes by hand. `conformance/README.md` gives the rules.
- **`conformance/link.py`** (SPEC section 7.2) is written by hand from the
  laws of `link`. It contains a few specs, the text that each one links to,
  their values at a few times, and one loop that `link` rejects. A reader
  can check every number in it by hand.
- **`conformance/recur.py`** (SPEC section 7.3) is written by hand in the
  same way. It contains a chore that was tended twice and claimed once, a
  rent payment that repeats, and their values.

The directory `wasm/conformance/` holds the vectors for the JSON interface:
the output of `to_json` and `explain` for the same 150 terms. These files
were fixed when the JSON code moved to that crate.

## The second implementation

The directory [`conformance/haskell/`](../conformance/haskell/README.md) holds
an executable definition of the library in Haskell. Its author wrote it from
`SPEC.md` without reading the Rust code. It checks every vector file, and it
compares its answers with those of the `prodrome` binary on random stores. If
your change alters a value that the SPEC defines, change this program too.

## Repository layout

```
data/         prodrome-data, the data of a store: literals, events, the
              objects that hold them, and their names. The core re-exports
              it at the paths that a program names.
memo/         prodrome-memo, the caches: tabulations of pure functions, on
              the data crate. The core re-exports it as `prodrome::memo`.
declared/     prodrome-declared, schemas declared as text at run time, on
              the data crate, and on the term crate for a field that holds
              a term. The core re-exports it as `prodrome::declared`.
dag/          prodrome-dag, the readings of a store: the DAG of its objects,
              the fold of the DAG, the policies and the proof of signatures,
              on the data and memo crates. The core re-exports each module.
store/        prodrome-store, the store on disk and in memory, its replicas,
              doors and frontiers, and the attestation of a snapshot, on the
              data and dag crates. The core re-exports each module.
slot/         prodrome-slot, content sealed under a key of its own, the
              key's lifetime, a reseal, and an erasure, on the data, dag and
              store crates. The core re-exports it as `prodrome::slot`.
nest/         prodrome-nest, histories held in registers, on the data, memo
              and dag crates. The core re-exports it as `prodrome::nest`.
tags/         prodrome-tags, mergeable tag sets, on the data and dag crates.
              The core re-exports it as `prodrome::tags`.
digest/       prodrome-digest, a summary tree over a log, on the data and
              memo crates. The core re-exports it as `prodrome::digest`.
term/         prodrome-term, the terms of FPL as data: their smart
              constructors, their print and parse, and the environment that
              a term reads, on the data crate. The core re-exports `term`
              and `schedule`, and each item of its `fpl` at `prodrome::fpl`.
fpl/          prodrome-fpl, the evaluator of FPL, the chain compiler,
              breakpoints and the next change of a view, on the data and
              term crates. The core re-exports each module.
todo/         prodrome-todo, the todo schema as data: its events, its
              payload, its vocabulary and its registers, on the data and
              term crates. The module `reference` is the payload of the
              vectors. The core re-exports each module.
reading/      prodrome-reading, the readings of a schema's history: its
              price, its history as a function of time, its binding for FPL
              and its row in a list, and their instances for the todo
              schema, on the data, dag, term, fpl and todo crates. The core
              re-exports each module.
wire/         prodrome-wire, the JSON of a todo's row and of the answer that
              lists rows, on the data, dag, fpl, reading and todo crates. The command
              line (`--json`) and the
              WebAssembly module (`entries`) print through it. It is not a
              part of the core.
core/         prodrome-core, the facade: it re-exports every crate above at
              the paths that a program names, and holds the law kit behind
              the feature `laws`. The module list in core/src/lib.rs gives
              the SPEC section of each module.
derive/       prodrome-derive, the procedural macros `#[derive(Literal)]`
              and `#[derive(Product)]`, which the data crate and the core
              re-export as literal::codec::Literal and fold::Product, and
              `#[derive(FromJson)]`, which the JSON crate re-exports
json/         prodrome-json, a JSON reader that checks a text once into a
              tape of 16 bytes for each value, and reads typed values from
              the tape, for a small WebAssembly module. It is not a part of
              the core.
cli/          prodrome-cli, the `prodrome` binary. It gives the commands, with
              the reference payload and the reference policy. It is the only
              code in the workspace that reads the system clock.
wasm/         prodrome-wasm, the core compiled for the browser with the
              reference payload. `wasm/exports/` holds the exports, which work
              for any schema, and `json`, the JSON format of terms.
conformance/  the vectors, in the grammar of SPEC section 2, and in
              `conformance/haskell/` a second implementation, in Haskell
docs/         the guide, the design notes, and these pages
.github/      the CI, the workflows that mirror and price issues, and the
              workflow that publishes the Prosopon viewer with the roadmap
SPEC.md       the specification

              OPTIONAL PARTS. Nothing above depends on them:
github/       prodrome-github, the binary that mirrors GitHub issues into a store
```

**The core does not depend on a markup language.** `core/` and `cli/` store
the text of a record as an opaque string. They never parse it as Typst,
Markdown, or any other format. The issue mirror writes issue titles as
plain text.
