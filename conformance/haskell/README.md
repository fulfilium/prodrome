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

The terms follow the method of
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

To add a shape, declare it, put it in the list, and write the instances that
GHC asks for. `Union` holds the general part for any list of shapes, and `Form`
holds the general part that reads a declaration as a literal form.

The directory `check/` holds the checker: it reads the rows of the vector files and
compares them. A field of a row that no check reads is a failure. It also
computes the lists of three chapters of `docs/book/`, because no vector holds
a price.

The directory `compare/` holds the comparison: `Generate` draws a store,
`Compare` asks both programs, and `Laws` states laws of the definitions.

`QUESTIONS.md` lists what the SPEC leaves open, with the reading that this
program takes. `DIFFERENCES.md` lists where the two programs disagree, with
the smallest input for each.
