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
