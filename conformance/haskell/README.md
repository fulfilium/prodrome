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
| `Flow` | the operators for an expression that reads from left to right |
| `Literal` | 2: the values, their print and their parse |
| `Form` | 2: how a Haskell type is written as a literal |
| `Hex` | 2 and 3: bytes in hexadecimal digits, and their SHA-256 |
| `Object` | 3: the shapes of the objects, their names, and what each one rests on |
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
| `Union` | 7: a language as a list of shapes, and an algebra over it |
| `Term` | 7 and 7.4: the shapes of the terms, their forms and their hash |
| `Meaning` | 7: a term as a function of time |
| `Explain` | 7: the value of each node of a term |
| `Series` | 7: the breakpoints, the series and the next change |
| `Window` | 7: the exact value of a `Within` |
| `Chain` | 7.1: the chain compiler, and the normal form |
| `Link` | 7.2: references |
| `Body` | 7.5: bodies, calls and expansion |
| `Plan` | 7.6: the level of a situation, the value of a plan, and a price |
| `Goals` | 7.6: the plan that the todos of some prodromes state |

## How it is written

The terms, the events and the objects follow the method of
[TreeShaping](https://github.com/bmabsout/TreeShaping): each construct of a
language is its own small type, and a language is a sum of them. This section
names the method, and the next author follows it.

1. **A shape** is a functor with one constructor. Its parameter stands for its
   children. The declaration is also its literal form: the name of each field
   is the name in the literal, and the type of each field holds the rule that
   a value of the field must obey.

   ```haskell
   data Offset a = Offset { delta :: Delta, term :: a }

   newtype Delta = Delta Double
   instance Written Delta where form = coerce (within (-1) 1 number)
   ```

2. **A language** is a list of shapes, and a term of it is a `Tree` over the
   list. A closed term has a meaning by itself. A term that a store holds can
   also have references and calls, so its list is longer.

   ```haskell
   type Closed = Tree Kernel
   type Term   = Tree (Call : Ref : RefIn : Kernel)
   ```

3. **An algebra** is a class with one instance for each shape. This class
   combines the values that the children have at one instant, and `Offset`
   moves the value of its child:

   ```haskell
   class Combines f where
     combine :: f Value -> Value

   instance Combines Offset where
     combine (Offset d x) = offset (toRational d) <$> x
   ```

   `Means` is the class of the shapes that mean a function of time. A shape
   that reads its children only at the instant of the reading takes its
   instance of `Means` from `Combines`:

   ```haskell
   deriving via Pointwise Offset instance Means Offset
   ```

4. **A fold** takes the algebra of the list from the algebra of each shape,
   and `cata` of `recursion-schemes` applies it from the leaves up:

   ```haskell
   meaning :: Env -> Closed -> Time -> Value
   meaning env = cata (over @Means (means env))
   ```

   `Call`, `Ref` and `RefIn` have no instance of `Means`. So GHC refuses a
   program that asks for the meaning of an open term, and `meaning` has no
   case for one.

5. **An event** is a statement about one todo. `About` holds what every event
   says, and a payload is a shape whose child is the term that it holds. The
   payloads are a list too, so a question about them is a class, and its
   defaults answer for the payloads that need no instance:

   ```haskell
   data About p = About { todo :: Text, at :: Time, actor :: Text, payload :: p, note :: Text }

   type Event = About (Union Payloads Term)

   instance Writes Completed where binding t _ = Just (Done t)
   ```

6. **An object** of a store is a shape too, and its parameter stands for the
   names that it rests on. So the edges of the graph need no function for each
   constructor: they are what the shape holds.

   ```haskell
   data Change name = Change { genesis :: name, deps :: Names 0 name, event :: Literal }

   type Object = Union Objects Name

   parentsOf :: Object -> [Name]
   parentsOf = foldMap pure &. distinct
   ```

   The number in a type is a rule of the field: `Names 2` holds two names or
   more, sorted and distinct, and `Hex 64` holds 64 digits.

7. **An effect** is in the type of a function only where the function has one.
   A write reads the graph and adds an object to it, or refuses, so `append`
   and `snapshot` are in `Writer`. Every reading of a graph, a log or a term is
   a function of its arguments.

   ```haskell
   type Writer = StateT Dag (Either Why)
   ```

8. **A long expression** reads from left to right, with the operators of
   `Flow`. An expression of one or two steps can stay as Haskell usually writes
   it.

   ```haskell
   states l m x = candidates l m x State & mapMaybe stateOf & distinct
   ```

To add a shape, declare it, put it in the list, and write the instances that
GHC asks for. `Union` holds the general part for any list of shapes, and `Form`
holds the general part that reads a declaration as a literal form.

The directory `check/` holds the checker. A row of a vector file is a record,
and its declaration is its form, as for a shape:

```haskell
data FindingCase = FindingCase
  { why :: Text, _kind :: Text, check :: Text, files :: [File], findings :: [Found] }
  deriving (Generic, Written)
```

So a field of a row that the record does not declare is a failure. The name of
a field that the row has and that no check compares starts with `_`. The
checker also computes the lists of three chapters of `docs/book/`, and the
worked examples of a missed deadline (`check/Deadlines.hs`), because no vector
holds a price.

The directory `compare/` holds the comparison, in this order:

| Module | What it holds |
|---|---|
| `Script` | what the writers of a store do, and the files that they leave |
| `Generate` | how a script is drawn from a seed |
| `Smaller` | the simpler scripts of a script, to print a small one |
| `Case` | the answers of the definition about the store of a script |
| `Known` | the entries of `DIFFERENCES.md`, and the answers that each one explains |
| `Command` | how the command line of the library is asked |
| `Compare` | each question, with what the two programs answer |
| `Laws` | the laws of the definitions |

The directory `kept/` holds a reading that keeps its results for the next one:

| Module | What it holds |
|---|---|
| `Kept` | a function through a table of its results, and `cata` through a table |
| `Again` | the question `list`, asked again with the tables of the last answer |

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

- `prodrome-wasm` exports 19 functions and two classes (`Todos` and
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
| Rust, `prodrome-wasm` | 2534035 | 2358644 | 855222 | 617280 |
| Haskell, `todos` | 5199568 | 2828106 | 843166 | 635056 |
| Haskell, `todos`, `hashes`, `series` | 5212668 | 2829663 | 843330 | 634906 |
| Haskell, does nothing | 1384682 | 870276 | 355931 | 284538 |

| events | question | program | answer, ms | from module bytes, ms | peak, MiB |
|--:|---|---|--:|--:|--:|
| 100 | list | Rust native | 2.5 |  | 8 |
| 100 | list | Rust wasm | 25.2 | 29.1 | 71 |
| 100 | list | Haskell native | 6.7 |  | 13 |
| 100 | list | Haskell wasm | 83.9 | 96.6 | 84 |
| 100 | hashes | Rust native | 1.8 |  | 7 |
| 100 | hashes | Rust wasm | not exported | |  |
| 100 | hashes | Haskell native | 7.6 |  | 17 |
| 100 | hashes | Haskell wasm | 89.6 | 104.7 | 89 |
| 100 | series | Rust native | 2.6 |  | 8 |
| 100 | series | Rust wasm | 28.1 | 34.5 | 71 |
| 100 | series | Haskell native | 4.9 |  | 13 |
| 100 | series | Haskell wasm | 73.3 | 88.3 | 84 |
| 1000 | list | Rust native | 18.9 |  | 14 |
| 1000 | list | Rust wasm | 72.6 | 76.9 | 82 |
| 1000 | list | Haskell native | 67.7 |  | 21 |
| 1000 | list | Haskell wasm | 582.6 | 595.5 | 91 |
| 1000 | hashes | Rust native | 10.5 |  | 11 |
| 1000 | hashes | Rust wasm | not exported | |  |
| 1000 | hashes | Haskell native | 71.9 |  | 24 |
| 1000 | hashes | Haskell wasm | 585.5 | 598.5 | 97 |
| 1000 | series | Rust native | 14.7 |  | 14 |
| 1000 | series | Rust wasm | 68.1 | 75.4 | 80 |
| 1000 | series | Haskell native | 40.6 |  | 18 |
| 1000 | series | Haskell wasm | 401.5 | 414.4 | 90 |
| 10000 | list | Rust native | 205.8 |  | 77 |
| 10000 | list | Rust wasm | 456.3 | 460.3 | 148 |
| 10000 | list | Haskell native | 770.9 |  | 92 |
| 10000 | list | Haskell wasm | 4892.2 | 4905.9 | 176 |
| 10000 | hashes | Rust native | 108.0 |  | 48 |
| 10000 | hashes | Rust wasm | not exported | |  |
| 10000 | hashes | Haskell native | 724.8 |  | 92 |
| 10000 | hashes | Haskell wasm | 4744.3 | 4760.9 | 178 |
| 10000 | series | Rust native | 159.4 |  | 73 |
| 10000 | series | Rust wasm | 388.7 | 392.7 | 125 |
| 10000 | series | Haskell native | 425.7 |  | 63 |
| 10000 | series | Haskell wasm | 2985.2 | 2998.5 | 166 |

What this means:

1. A browser downloads about as much for the Haskell module as for the Rust
   one (635 kB and 617 kB with brotli), but the Haskell module does far less,
   and almost half of its compressed size (285 kB) is the runtime of GHC.
2. The Haskell takes 2.7 to 6.8 times as long as the Rust where both are native
   and the store has 1000 events or more, and 6 to 11 times as long where both
   are WebAssembly.
3. Each size ends well within the bound: the Haskell module lists a store of
   1000 events in about 0.6 s, which can serve to check an answer in a browser,
   and takes about 5 s at 10000 events.

The native Haskell program also profiles one question, `list` at the largest
size that ends:

| Cost centre | Time |
|---|--:|
| `Literal.>>=` | 17.8 % |
| `GHC.Classes.==` | 7.2 % |
| `GHC.Internal.List.elem` | 4.3 % |
| `Union.match` | 3.7 % |
| `Data.SOP.NS.ap_NS` | 3.2 % |

1. `Literal.>>=` is the bind of the parser of prints in `src/Literal.hs`.
2. `==` of `GHC.Classes` is the comparison of the built-in types, which many
   callers share.
3. `elem` searches a list from its start.
4. `match` of `src/Union.hs` tests whether a layer of a term has a given shape.
5. `ap_NS` of the library `sop-core` takes a function for each case of a sum,
   and applies the function for the case that the sum holds.

## The second reading

A program often asks a question again after a small change of the store. This
section measures one such program. It asks for the list of the todos, takes
one more event, and asks again. Between the two readings it keeps results. To
measure it, run these commands at the root of the repository:

```console
$ nix build .#prodrome-conformance-wasm
$ result/bin/measure-again
```

**The definition does not change.** Each object and each node of a term has a
name, which is the hash of its content. A *table* is a set of pairs of a name
and a result. `kept/Kept.hs` holds two functions. `again` applies a function to
some named questions, and takes from a table the results that the table holds.
`kept` is `cata` with a table. It is the scheme `elgot` of `recursion-schemes`:
at each node, the step gives a layer to fold, or a result at once. A node that
the table holds is a result at once.

```haskell
again f table           = fmap f         -- for a table of true pairs of f
fst . kept name f table = cata f         -- for a table of true pairs of cata f
```

**What the program keeps.** The meaning of a todo is a function of time, and a
program cannot put a function in a table that it writes or compares. So the
kept result is the value of a todo at one instant, with the reason where it has
none, and the instant is a part of its name. A series would serve every
instant, but the question asks for one value. A term in normal form still has
to be read. `kept/Again.hs` keeps three tables:

| Table | Name | Result |
|---|---|---|
| `events` | the name of the object | the event that the object holds |
| `mentions` | the todo's own name | the todos that its function mentions |
| `readings` | the todo's full name | its value at the instant |

The own name of a todo covers the instant and the names of its events. The full
name also covers the full names of the todos that it mentions. Todos that
mention each other in a loop have one name together. So a new event changes the
name of its todo and of each todo that depends on it, and no other name.

**The laws.** `compare/Laws.hs` holds two properties. A reader asks after each
event of a random store, at one of two instants, with the tables of the last
answer without some random pairs. Each answer is the answer of `View`. A term
read through a table that also holds the nodes of another term, without some
random pairs, has the value that `meaning` gives.

**The times.** The stores are the generated stores of the first measurement.
The program holds all events but the last, reads the list, takes the last
event, and reads the list again. Each time covers the text of the prints to the
whole answer, and is the best of five runs. The three programs give the same
answers. The machine is an Intel Xeon at 2.80 GHz with 4 cores and 16 GB of
memory, with GHC 9.12.3 (native) and 9.12.4 (wasm), wasmtime 47.0.2,
rustc 1.97.1 and node v24.19.0:

| events | program | first reading, ms | after one more event, ms |
|--:|---|--:|--:|
| 1000 | Haskell native | 151.9 | 12.8 |
| 1000 | Haskell wasm | 1101.6 | 94.2 |
| 1000 | Rust native | 18.7 | 12.7 |
| 10000 | Haskell native | 1563.7 | 231.0 |
| 10000 | Haskell wasm | 8946.3 | 957.2 |
| 10000 | Rust native | 226.0 | 176.9 |

The run before it gave times up to 11% higher, and runs at other hours up to 75%
higher, so a small difference between two rows means nothing. The Rust parses the first store on
several threads, and the Haskell on one.

The Haskell and the Rust keep different things. The Rust keeps the parsed
objects, and computes each row again, as `core/benches/plan_read.rs` does. The
Haskell keeps the parsed objects and the three tables. With the objects and
without the tables, the second Haskell native reading of 10,000 events takes
808 ms, and with the tables 255 ms (best of five).

**The lines.** The counts leave out blank lines, comments and tests:

| Work | Haskell | Rust |
|---|--:|--:|
| a fold through a table | `kept/Kept.hs`: 15 | `fold.rs`, `cache.rs`, `holder.rs` and `lib.rs` of `memo/src/`: 491 |
| the names of the rows, and the list through them | `kept/Again.hs`: 71 | none: the Rust computes each row again |
| the replica between two readings | `measure/Replica.hs`: 20 | none: `Dag::grow` of the library |

The two sides of the first row do not do the same work. The Rust also reports
what each lookup found, removes entries above a capacity, joins two tables and
reports where they differ, and walks a deep tree without the call stack. The
Haskell does none of the first three, and GHC grows its stack on the heap. The
count excludes `file.rs` of `memo/src/` (507 lines), which keeps a table in a
file, and `balance.rs` and `front.rs` (85 lines).

**The verdict.**

1. The hypothesis holds for the algebras: no instance of `Means` and no fold over events changes.
2. It fails for "one function and a table": the rows of `list` form a graph with loops, and their names take 71 lines.
3. In Haskell a fold through a table takes 15 lines, because `elgot` exists and an algebra is a value.
4. Haskell is lazy, so `Again` describes every row and computes only the rows that no table holds.
5. Most of the 491 lines of Rust are work that the Haskell does not do. This measurement cannot split the rest.
6. The second reading is 7 to 12 times faster than the first in native Haskell, and 9 to 12 times in wasm.
7. The Rust is as fast at 1,000 events and 1.3 times faster at 10,000, and it keeps no row.
8. The first native reading costs 7 to 8 times the Rust one, and 5 times in some other runs.
9. A program that is mostly Rust would load a second module of 633 kB (brotli), of which 285 kB is the runtime of GHC.
10. It would also pass each print and each row as text, and hold a second copy of the parsed store.
