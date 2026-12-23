# A second implementation, in Haskell

This directory holds a second implementation of the library. It is an
executable definition: each module states one section of `SPEC.md` as Haskell
values and functions, and does no work for speed. Its author wrote it from
`SPEC.md`, the README, the guide and the vector files, without reading the
Rust code. So where the two programs agree, the vectors have evidence that
does not come from the program that they test.

To check every vector file, run these commands at the root of the
repository:

```console
$ nix build .#prodrome-conformance
$ result/bin/prodrome-conformance conformance
```

The program prints one line for each file, and each comparison that differs.

To compare this program with the command line of the library on 1000 random
stores, from seed 1, give it an empty directory for the stores:

```console
$ nix build .#prodrome-cli --out-link result-cli
$ result/bin/prodrome-compare result-cli/bin/prodrome "$(mktemp -d)" 1 1000
```

It checks a few laws of the definitions, and then the stores. For each answer
that differs, it prints the seed and the smallest store that it finds.

## The modules

The directory `src/` holds the definition. Read it beside the SPEC in this
order:

| Module | Section of `SPEC.md` |
|---|---|
| `Literal` | 2: the values, their print and their parse |
| `Form` | 2: how a Haskell type is written as a literal |
| `Object` | 3: the objects, their names, and what each one rests on |
| `Dag` | 3: the graph of objects, its history and its tips |
| `Husk` | 3: a change whose sealed parts were dropped |
| `Store` | 3: what a writer adds to a graph |
| `Ed25519` | 3: when a signature verifies |
| `Verify` | 3: what a store on disk breaks |
| `Event` | 4: the events of the todo schema |
| `Definition` | 4 and 6: the names of bodies |
| `Standing` | 5: what a policy says about an event |
| `Fold` | 6: the folds, over any schema |
| `Todo` | 6: the folds of the todo schema |
| `Declared` | 6: a schema given as a text |
| `View`, `Words` | 6, item 7: the row of a todo, and its words |
| `Join` | 6, item 8: the list of several stores |
| `Env` | 6.1: what a term reads of the world |
| `Context` | 6.3: the entries that a person who works on a todo reads |
| `Term` | 7 and 7.4: the terms, their normal form and their hash |
| `Meaning` | 7: a term as a function of time |
| `Explain` | 7: the value of each node of a term |
| `Series` | 7: the breakpoints, the series and the next change |
| `Window` | 7: the exact value of a `Within` |
| `Chain` | 7.1: the chain compiler |
| `Link` | 7.2: references |
| `Body` | 7.5: bodies, calls and expansion |
| `Plan` | 7.6: the level of a situation, the value of a plan, and a price |
| `Goals` | 7.6: the plan that the todos of some prodromes state |

The directory `check/` holds the checker: it reads the rows of the vector files and
compares them. A field of a row that no check reads is a failure. It also
computes the lists of three chapters of `docs/book/`, because no vector holds
a price.

The directory `compare/` holds the comparison: `Generate` draws a store,
`Compare` asks both programs, and `Laws` states laws of the definitions.

`QUESTIONS.md` lists what the SPEC leaves open, with the reading that this
program takes. `DIFFERENCES.md` lists where the two programs disagree, with
the smallest input for each.

## Size and speed, beside the Rust

This section compares the two implementations, each as a native program and as
WebAssembly. To build the programs and measure them, run these commands at the
root of the repository:

```console
$ nix build .#prodrome-conformance-wasm
$ result/bin/measure
```

The build compiles `check/` to WebAssembly and runs it under `wasmtime` over
every vector file. The measurement prints the tables below in about two
minutes. The package is not a flake check, and no CI job builds it.

The WebAssembly modules do not export the same functions:

- `prodrome-wasm` exports 22 functions and two classes (`Todos` and
  `Declared`), so it does much more than the Haskell modules.
- The Haskell module `todos` exports one function: from the prints of a store
  and an instant, the todos with their values.
- The second Haskell module adds the hash of each term and the series of one
  linked term.
- The Haskell module that does nothing has the runtime of GHC and one string,
  which a Template Haskell splice writes.

Where the two programs answer a question, `result/bin/measure` compares each
answer with the answer of the native Rust program, and prints "answers differ"
in place of a time where they do not agree. All answers agreed. The Rust
`list` answers with a JSON row that holds more than a value for each todo,
and the Haskell `list` answers with the value alone. `prodrome-wasm` exports no
hash of a term, so that cell is "not exported". The stores are generated from
one seed. A run has a bound of 120 s. A time is the best of five runs, and the
memory is the largest of the five.

"Answer" is the time from the text of the store, which is in memory, to the
answer. "From module bytes" adds the instantiation of the module, and the start
of the GHC runtime, to the first answer. The native programs are compiled with
the release profile of cargo and with `-O1` of cabal.

Measured on an Intel Xeon at 2.30 GHz, 4 cores, 16 GB, with GHC 9.12.4
(WebAssembly), GHC 9.12.3 (native), wasmtime 47.0.2, rustc 1.97.1, node
v24.19.0 and wasm-opt 132:

| Module (bytes) | linked | `wasm-opt -Os` | gzip -9 | brotli 11 |
|---|--:|--:|--:|--:|
| Rust, `prodrome-wasm` | 2479775 | 2309913 | 839459 | 609180 |
| Haskell, `todos` | 4149617 | 2378046 | 732168 | 556864 |
| Haskell, `todos`, `hashes`, `series` | 4155589 | 2379437 | 732426 | 558447 |
| Haskell, does nothing | 1384682 | 870276 | 355931 | 284538 |

| events | question | program | answer, ms | from module bytes, ms | peak, MiB |
|--:|---|---|--:|--:|--:|
| 100 | list | Rust native | 2.2 |  | 8 |
| 100 | list | Rust wasm | 27.6 | 32.2 | 74 |
| 100 | list | Haskell native | 5.1 |  | 11 |
| 100 | list | Haskell wasm | 69.4 | 81.3 | 81 |
| 100 | hashes | Rust native | 1.5 |  | 7 |
| 100 | hashes | Rust wasm | not exported | |  |
| 100 | hashes | Haskell native | 7.3 |  | 17 |
| 100 | hashes | Haskell wasm | 73.3 | 85.0 | 84 |
| 100 | series | Rust native | 2.2 |  | 8 |
| 100 | series | Rust wasm | 30.0 | 34.3 | 73 |
| 100 | series | Haskell native | 4.6 |  | 11 |
| 100 | series | Haskell wasm | 63.1 | 74.7 | 81 |
| 1000 | list | Rust native | 18.8 |  | 14 |
| 1000 | list | Rust wasm | 69.0 | 76.5 | 83 |
| 1000 | list | Haskell native | 48.0 |  | 16 |
| 1000 | list | Haskell wasm | 461.1 | 473.4 | 90 |
| 1000 | hashes | Rust native | 10.4 |  | 11 |
| 1000 | hashes | Rust wasm | not exported | |  |
| 1000 | hashes | Haskell native | 55.9 |  | 22 |
| 1000 | hashes | Haskell wasm | 510.9 | 523.1 | 95 |
| 1000 | series | Rust native | 15.9 |  | 14 |
| 1000 | series | Rust wasm | 68.9 | 74.6 | 84 |
| 1000 | series | Haskell native | 39.7 |  | 16 |
| 1000 | series | Haskell wasm | 375.5 | 388.0 | 89 |
| 10000 | list | Rust native | 214.5 |  | 76 |
| 10000 | list | Rust wasm | 431.0 | 435.6 | 150 |
| 10000 | list | Haskell native | 519.4 |  | 60 |
| 10000 | list | Haskell wasm | 3724.3 | 3736.6 | 170 |
| 10000 | hashes | Rust native | 110.7 |  | 48 |
| 10000 | hashes | Rust wasm | not exported | |  |
| 10000 | hashes | Haskell native | 568.0 |  | 60 |
| 10000 | hashes | Haskell wasm | 3991.5 | 4003.8 | 172 |
| 10000 | series | Rust native | 167.0 |  | 73 |
| 10000 | series | Rust wasm | 355.8 | 360.5 | 126 |
| 10000 | series | Haskell native | 405.6 |  | 60 |
| 10000 | series | Haskell wasm | 3087.2 | 3100.1 | 168 |

What this means:

1. A browser downloads about as much for the Haskell module as for the Rust
   one (557 kB and 609 kB with brotli), but the Haskell module does far less,
   and half of its compressed size (285 kB) is the runtime of GHC.
2. The Haskell takes 2.4 to 5.4 times as long as the Rust where both are native
   and the store has 1000 events or more, and 5 to 9 times as long where both
   are WebAssembly.
3. Each size ends well within the bound: the Haskell module lists a store of
   1000 events in about half a second, which can serve to check an answer in a
   browser, and takes about 4 s at 10000 events.

The native Haskell program also profiles one question, `hashes` at the largest
size that ends:

| Cost centre | Time |
|---|--:|
| `Literal.>>=` | 23.6 % |
| `GHC.Classes.==` | 8.6 % |
| `GHC.Internal.Numeric.showIntAtBase` | 6.9 % |
| `GHC.Internal.List.elem` | 5.8 % |
| `ReadP.<\|>` | 2.4 % |

1. `Literal.>>=` is the bind of the parser of prints in `src/Literal.hs`.
2. `==` of `GHC.Classes` is the comparison of the built-in types, which many
   callers share.
3. `showIntAtBase` writes a number in a base, and `sha256` calls it for each byte
   of a digest.
4. `elem` searches a list from its start.
5. `<|>` of `ReadP` is the choice of the parser library of `base`.
