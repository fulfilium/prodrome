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

| Module | Section of `SPEC.md` |
|---|---|
| `Literal` | 2: the values, their print and their parse |
| `Form` | 2: how a Haskell type is written as a literal |
| `Term` | 7 and 7.4: the terms, their normal form and their hash |

The directory `check/` holds the checker: it reads the rows of the vector files and
compares them. A field of a row that no check reads is a failure.

`QUESTIONS.md` lists what the SPEC leaves open, with the reading that this
program takes.
