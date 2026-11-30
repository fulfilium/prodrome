# Design: definitions by hash over a small kernel

This note was written before any of its code. It answers issue
[#127](https://github.com/fulfilium/prodrome/issues/127), which sets the
direction. It follows issue
[#125](https://github.com/fulfilium/prodrome/issues/125) and the note that
designs its change, [`design-loops-heal.md`](design-loops-heal.md), as it
was merged in pull request #128 (commit `b54fcab`). From that note, this
note uses:

- `link(node, stores) -> Linked` and `link_term(term, prodrome, stores) ->
  Linked`, both total;
- the sum `Standing = Term(Closed) | OnLoop | Unknown(nodes)`, which a
  `Linked` gives at each instant;
- the wire key `"loop"`, and the laws 93 to 98.

Where the two notes differ about linking, the loops note is right. For what
was implemented, see `SPEC.md` and `CHANGELOG.md`.

## The decisions that this note follows

The maintainer decided these points in the reviews of pull request #129:

- **A definition is an event that gives a name a body. A call holds the hash
  of the body**, and never the name or an object name.
- **A call does not outlive `expand`.** The meaning of a term with calls is
  `link(expand(t))`, and so is the first implementation: `expand` runs over
  every function of every member first, and every reader of today reads the
  expanded term, unchanged.
- **The size of an expansion is limited by the reading's gas**, a part of
  its policy, and not by a rule of the stored format.
- **A call that cannot expand is an error, never a value.** A call whose
  body is not held, that does not fit its body, or that costs more gas than
  the reading's limit makes its row not link, as a reference to a todo that
  the set does not hold does. It never reads `∅`. So no limit and no missing
  body can change a number: a row reads its value, or it does not link.
- **The hash is total**, also for a term whose instants the literal grammar
  cannot print.
- **A body has its own type.** A parameter carries its sort in the type, an
  entity position holds a parameter, and `expand` rebuilds each layer
  through its smart constructor.
- **A todo's key stays `TodoId`.** A definition is outside the todos' key
  space, by type.
- **The store refuses nothing.** A call to a body that the prodrome does not
  hold is stored and synced as any event, whoever wrote it. The reading
  reports it.

One detail remains for the first stage, and it changes no choice of this
note: **the claim's price inherits `Conj`'s floor of 0.001.** `claim(1.0,
0.4)` reads 0.98, and not 1.0, because `not(1.0)` is 0, which `Conj` raises
to 0.001 (section 6). An application that computes the price outside the
store must use the same floor to get the same numbers.

## Words in this note

- A **term** is a value of `Term`, the fixed point of the layer functor
  `TermF` (SPEC §7). A **layer** is one constructor of a term with its
  fields, where each child is a value of a type parameter `A`.
- A **construct** is one constructor of `TermF`, such as `Gate`. The
  **kernel** is the set of constructs that a reader evaluates directly.
- A **fold** is a function that computes a value at each layer from the
  layer's own fields and the values of its children.
- A **body** is a term of the body language, in which some fields hold
  parameters (section 2). A **definition** gives a name to a body. A
  **call** is the hash of a body and a list of arguments. A **sort** is the
  kind of value that a parameter takes.
- To **expand** a term is to replace each call with its body, with the
  arguments in place of the parameters.
- A **register** is the part of an entity's state that one kind of write
  changes (SPEC §6). More than one write in its reading is a **conflict**.
- A **policy** is the host's function that decides whether an event binds or
  is only a claim (SPEC §5).
- `∅` is "no value". `Least` and `Conj` pass over a member that reads `∅`.
- A **memo** is a cache in which a program stores the result of a fold under
  a key (SPEC §6, "A cache is a tabulation of a pure function").

## 1. The hash of a term

### The meaning first

A term means a function from an instant and an environment to `[0, 1] ∪ {∅}`
(SPEC §7). Two terms can mean the same function and differ as syntax, for
example `Least([t])` and `t`. The hash identifies the syntax, not the
function, as the direction asks ("stored syntax"). A program computes it
exactly and in one pass. To decide that two terms mean the same function, a
program would compare them at every instant under every environment.

### Which bytes are hashed

The hash of a term is a fold with one step per layer:

```
hash(term) = memo::name(own(layer), [hash(child) for each child, in declaration order])
```

- `memo::name` (`memo/src/lib.rs`) hashes the length of `own`, then `own`,
  then each child's name, with SHA-256. The length prefix and the fixed
  width of a name make the encoding injective.
- "In declaration order" is the order of `TermF::traverse`, which is the
  order in which `schema::fields` lists the children.
- `own(layer)` is a binary encoding of the layer's constructor and of every
  field that is not a child. It is not the literal print of SPEC §2, because
  the print refuses an instant outside the years 1 to 9999, and
  `Closed::normalize` and `chain::compile` can build such an instant (law 92
  tests those terms). The encoding is total for every term that a program
  can build, through `Term::new` too.

`own(layer)` is the constructor's name, then each field of
`schema::fields(layer)` in declared order, as its name, a tag byte and a
payload:

| Field (`Slot`) | Tag | Payload |
|---|---|---|
| `Real(x)` | `R` | the 8 bytes of `x` in IEEE 754, big-endian, with `-0.0` written as `0.0` |
| `At(t)` | `I` | the whole nanoseconds from `0001-01-01T00:00:00` to `t`, as 16 bytes of two's complement, big-endian |
| `At(t)`, `t` inside a leap second | `J` | the payload of `I` for the instant one second before `t` |
| `Span(d)` | `S` | the whole nanoseconds of `d`, as 16 bytes of two's complement, big-endian |
| `Text(s)` | `T` | the length of the UTF-8 of `s` as 8 bytes, then the UTF-8 |
| `Nothing` | `N` | none |
| `Child(_)` | `C` | none: the child's hash follows in the list of `memo::name` |
| `Children(v)` | `L` | the number of children as 8 bytes |
| `Rows(name, rows)` | `W` | the row constructor's name, the number of rows as 8 bytes, then each row's fields in the same encoding |

SPEC §7.4 is the statement of these bytes, and this section is its reasoning.

A name is its length in one byte and its ASCII bytes. The body language of
section 2 adds two tags: `A`, a parameter, with its index as 2 bytes and its
sort as one byte; and `H`, the 32 bytes of the hash that a call holds.

An `Instant` and a `Delta` hold nanoseconds, and `admit_instant` returns its
instant as it is, so the encoding holds nanoseconds. Every count fits in 16
bytes: an instant of chrono's range is less than 2⁷³ nanoseconds from the
year 1. `schema::fields` is a total function of a layer, so `own` is total.

I chose this form over `sha256(print(term))` for three reasons:

1. **It is total.** The print is partial on instants.
2. **One pass hashes every subterm.** The whole-print form prints each
   subterm again for each node above it. On the generated data below, for
   the 200 linked functions of the smallest run, it printed 273,616 bytes,
   about five times the 50,728 bytes of their stored print.
3. **The fold of the memo crate needs it.** `memo::Tree` requires a name
   that covers "its own content and its children's names, in order, as
   `memo::name` makes one". The layer hash is that name, so `memo::fold`
   memoises a fold over terms with no new code.

A term hash is not an object name. An object's name is the hash of its print
(§3), and no reader compares one with the other.

### What is canonical

- **Floats** are encoded by their bits, so two floats have one encoding
  exactly when they are equal; `-0.0` and `0.0` are equal and are written
  alike. The smart constructors admit no `nan`.
- **Instants and spans** are encoded in nanoseconds, the resolution of their
  types. A term that the parse builds holds whole microseconds.
- **The order of fields** is the declared order, and an unset optional field
  is `N`, as a field that a literal leaves out reads.
- **The order of members is the term's own.** `Least([a, b])` and `Least([b,
  a])` read the same but hash differently. A writer that wants one hash for
  one set sorts the members, as the design of the command line's `--as`
  proposes (`docs/design-cli-references.md`, section 2).

### The law

**Law 99.** For all terms `a` and `b` that a program can build: `a == b`
implies `hash(a) == hash(b)`, where `==` is the derived `PartialEq` of
`Term`. For terms that hold no `nan`, `hash(a) == hash(b)` implies `a == b`,
except for a collision of SHA-256. `hash` is total. `hash(parse(print(t)))
== hash(t)` for every term that prints and whose instants and spans are
whole microseconds, which is every term that the parse builds.

So `Flat(value=-0.0)` and `Flat(value=0.0)` have one hash, although they are
two prints. They are still two objects, because an object's name is the hash
of its print (law 1). The print writes whole microseconds, so the round trip
of a term that a program built with nanoseconds gives another term. That is
a property of the print today, and not of the hash.

### Where the memo lives, and what it saves

No object holds the hash of a term; a call holds the hash of a body (section
3). A term in a stored event is a pure function of its object, so a program
caches its hash under `(the name of the layer-hash fold, the object name)`
in a `memo::Holder`, in memory or in a file (laws 51 to 58).

A fold over a term caches its result under `(the fold's name, the term's
hash)` only for a term with no call: a stored term with no call, or an
expanded term. No memo is keyed by the hash of a body or of a term that
holds a call, because the result of a fold over a call depends on which
bodies the reading holds. So a row with a call whose body arrives does not
link, with its finding, at one reading, and reads its value at the next.

I measured what a memo by hash saves on generated data only (section 7, "How
I measured"). A program generated `n` todos. Each function is a schedule of
1 to 4 pieces. A piece is a `Flat`, a `Decay`, a checklist (`OffsetBy` over
a `Conj` of `Flat(value=0.5)`), or, one time in ten, a `Least` of up to
three references to earlier todos. The program linked each function and
hashed every node of every linked term.

| todos | nodes in the stored functions | nodes in the linked terms | distinct hashes | link | hash every node | evaluate every todo at one instant |
|---|---|---|---|---|---|---|
| 200 | 1,597 | 2,757 | 380 | 0.6 ms | 3.5 ms | 0.08 ms |
| 2,000 | 15,647 | 27,992 | 2,918 | 5.5 ms | 22 ms | 0.6 ms |
| 10,000 | 76,286 | 130,938 | 12,848 | 34 ms | 119 ms | 4.4 ms |

A fold memoised by hash computes about one node in ten here. But hashing
every node costs about 27 times one evaluation of the whole store at one
instant. So a reader computes the hash of a stored term once and caches it
by object name, and a memo by hash pays only for folds that cost more than a
hash per node: breakpoints, series, `next_change`, the chain compiler and a
`Within`.

## 2. A definition, as an event

### The meaning first

A body whose parameters have the sorts `σ₁ … σₙ` means a function:

```
⟦body⟧ : ⟦σ₁⟧ × … × ⟦σₙ⟧ → (Instant × Env → [0, 1] ∪ {∅})
⟦body⟧(v₁, …, vₙ) = ⟦body⟧ρ   where ρ(i) = vᵢ
```

For a parameter of sort `term`, the argument is itself a function of the
instant and the environment, so the body can read it at another instant, as
`Shift` does. Every construct of FPL is compositional in this sense: the
meaning of a layer is a function of the meanings of its children as
functions of time. This is why the substitution law of section 3 holds.

A definition gives a name to a body. The name is for people. The hash of the
body identifies the function.

### Where definitions live

A definition is an event of a schema of its own, `Definitions`:

```
Defined(name, at, actor, body, note)
```

- Its key is `name`, a `Name` (`data/src/event.rs`), such as `or`.
- It writes one register of its entity, `definition`, whose order is
  discrete. A later `Defined` of a name replaces an earlier one that its
  writer saw. Two writers who define one name without seeing each other give
  the register two candidates: a conflict (laws 31 and 37). A policy reads a
  `Defined` as any event: by an actor who is not trusted, it is a claim,
  shown and not bound (§5).

The store is opened at a composed schema, `Both<TodoEvent<P>, Definitions>`.
**`prodrome-data` gains one generic piece**, `Both<A, B>`, a schema whose
events are `A`'s or `B`'s:

- its key is `Side<A::Key, B::Key>`, its registers and its readings are each
  side's, and its vocabulary is the union of the two, whose names `Both`
  checks to be disjoint;
- a fold of `Both` gives one reading for each side, each keyed by its own
  key type.

The key of the todo schema stays `type Key = TodoId`. Every reader of todos
(`view::entries`, `Bind`, the wasm exports of a todo) takes the reading of
the todo side, whose type cannot hold a `Name`. So no reader of todos sees a
definition, by type and not by a filter. An event's print holds no side: the
parse finds the side by the constructor's name. So no stored byte changes,
and a store with no `Defined` reads as before. The first stage checks that
`Schema`'s associated types admit `Both`. Where they do not, the trait gains
what `Both` needs, and that stage states what.

### The bodies of a prodrome

A fold of the definitions side collects every body of every `Defined` of the
prodrome, of every name and every writer, by its hash: a grow-only set,
joined by union. The set is read at no instant and under no policy, as the
deps of an append are (§5, "Naming is structural, belief is not"): a call
holds the exact hash of the syntax that it calls, so neither the writer of
the body nor the date of its event changes what the call means. A policy
decides which body a name reads, and which events that write calls bind.

**The store refuses nothing.** A row whose function calls a body that the
set does not hold does not link, with the finding "definition not held"
(section 3), whoever wrote the call, as a row with a reference to a todo
that the prodrome does not hold does not link today. `receive`, a frontier
pull and a selective `accept` do not change. The command line checks before
it writes, as a courtesy, and refuses a call to a body that its store does
not hold (section 8). To carry a definition into another store, a writer
writes the same body there in a `Defined` event; the body has one hash in
both stores.

**Law 2 gains one exception.** A `Defined` that arrives or is appended
changes the earlier readings of the rows that did not link for "definition
not held", from "does not link" to their readings with the body, at every
instant, also before the `Defined`'s `at`. It changes nothing else, and it
changes no number into another number. This sits beside the exception
that law 2 has for the head's unit.

### The body language

A body is a term with three more constructs:

```
Arg(index=<i>, sort=<sort>)                a parameter, at a field of its sort
Ref(todo=Arg(index=<i>, sort='entity'))    the price of an entity that is an argument
Call(definition=<hash>, args=(…))          a call to another body
```

`sort` is a string, so the core adds only the names `Arg` and `Call` to the
one whitelist of a store (§2), where a core name hides a host payload's
constructor of the same name. Each `Arg` holds its sort, so the body alone
fixes the number of parameters and the sort of each, and the hash covers
both.

### The sorts

| Sort | The fields that take it | Its values |
|---|---|---|
| `term` | every child | a term |
| `unit` | every number field | a finite number in `[0, 1]` |
| `real` | every number field | a finite number |
| `instant` | `Decay.end_date`, `Decay.start_date`, `After.anchor`, `Recur.anchor`, `Periodic.anchor`, `Piece.at`, `CurvePoint.at` | an instant of the years 1 to 9999 |
| `span` | `Decay.lead_up`, `Shift.delta`, `Within.window`, `After.needs`, `Periodic.period` | a span of at most 64 bits of microseconds |
| `entity` | `After.event`, `Recur.todo`, `Ref.todo` | a todo id (`TodoId`'s rule) |

Each sort is a kind of field that a constructor of §7 already takes. A
field's own bound, such as `Conj.p` in `[-32, 0]` or strictly increasing
`Piecewise` instants, is checked by its smart constructor when a call
expands. A qualified reference is passed as a `term` argument, and
`CurvePoint.label` is a literal in the body.

### The type of a body

A parameter carries its sort in the type:

```rust
pub trait Scalars { type Number; type At; type Span; type Entity; }
pub struct Given;    // f64, Instant, Delta, String
pub struct Holed;    // the four types below
pub enum Number { Lit(f64), Unit(Param), Real(Param) }
pub enum At { Lit(Instant), Arg(Param) }
pub enum Span { Lit(Delta), Arg(Param) }
pub struct Param(u16);                   // the entity type of `Holed`: never a literal

pub enum KernelF<A, S: Scalars = Given> { Flat { value: S::Number }, …, Absent }
pub enum BodyF<A> {
    Kernel(KernelF<A, Holed>),
    Ref { todo: Param },
    Call { definition: Hash, args: Vec<BodyArg<A>> },
    Arg(Param),                          // a parameter of sort `term`, at a child
}
```

`Schedule` and `CurvePoint` take the same parameter `S`, so a `Piece.at` and
a `CurvePoint.at` hold an `At`, and a `CurvePoint.value` holds a `Number`.

So `Offset(delta=Arg(index=0, sort='unit'), term=…)` is `Offset { delta:
Number::Unit(Param(0)), … }`, and `Offset(delta=Arg(index=0, sort='real'),
term=…)` is `Offset { delta: Number::Real(Param(0)), … }`: two values, whose
encodings differ in the sort byte of tag `A`, so two hashes. `mk_call`
refuses the argument `-0.5` for the first, because the sort `unit` admits
only `[0, 1]`, and admits it for the second, because `Offset.delta` admits
`[-1, 1]`.

### What cannot be constructed

`mk_body(body)` admits a body only when each of these holds, in this order,
and its refusal states the first that fails. The parse of a `Defined` calls
it, so a file whose body it refuses is unread (§3).

1. The indices of the `Arg`s are `0 … n − 1`, each used, each with one sort.
2. Every `Arg` stands at a field of its sort.
3. An entity position holds a parameter and never a literal name, and the
   body holds no `RefIn`. So a body is closed: its meaning does not depend
   on the store that reads it.

A body refers to a parameter by its position, so two definitions that differ
only in the names that people give the parameters have one hash. A person's
names for the parameters belong in the `note`.

A call is built in one of two ways. **At a writer's edge**, `mk_call(body,
args)` takes a body that the writer holds, refuses a wrong count, sort or
value, and expands the call once to check the fields' bounds. **At a
reader's edge**, the parse reads `Call(definition='<hash>', args=(…))` with
no body at hand and checks only the literal form of each argument; section 3
gives how a reader reads a call that does not fit. This follows "parse,
don't validate" (AGENTS.md, rule 2): another implementation may have written
the bytes.

## 3. A call, and its meaning

### The meaning first

```
⟦Call(h, a₁ … aₙ)⟧ = ⟦bodies[h]⟧(⟦a₁⟧, …, ⟦aₙ⟧)
⟦body[a₁ … aₙ / Arg(0) … Arg(n−1)]⟧ = ⟦body⟧ρ   where ρ(i) = ⟦aᵢ⟧
```

A call reads as its body applied to the meanings of its arguments, and,
because the body's meaning is compositional, as its body with the arguments
written in place of the parameters. So expansion, which is syntax, agrees
with application, which is meaning.

`Call(definition, args)` is a new constructor of the stored term language.
`definition` is a body's hash, 64 lowercase hex characters. Each argument is
the literal of its sort. No existing object holds a `Call`, so no stored
byte moves (SPEC §1).

### `expand`, and nothing after it

```
expand(term, bodies : hash → body, limit) : (Expanded, findings)
```

`expand` replaces each call with its body, with each expanded argument in
place of its parameter, and rebuilds each layer through its smart
constructor, so a `Piecewise` that a call brings into a piece is spliced by
`mk_piecewise`. Its result is a term with no `Call`. Where a call cannot
expand, `expand` marks its place with a leaf that holds a finding with the
call's hash, and that only linking reads:

- `Undefined(hash)`, shown as "definition not held";
- `Unfit(hash, why)`: a wrong count or sort, or a value that a field's smart
  constructor refuses;
- `TooLarge(hash, cost)`: the call costs more gas than the reading's limit
  (below).

**A call that cannot expand is an error, never a value.** Linking treats the
leaf exactly as it treats a reference to a todo that the set does not hold
(the loops note, section 1.2): the walk steps to it and stops there, and the
standing of a row whose walk reaches it is the standing that does not link,
which holds the finding beside the nodes that are not held. The precedence
is the loops note's: on a loop first, then does not link, then the value.
So the error spreads as an unknown reference does. A todo that reads the row
at the same instant does not link where the piece in force holds the call,
and a todo that reads it at a moved instant does not link where any piece
holds it. No `Closed` term holds the leaf, so no reader after linking sees
it.

The leaf does not read `∅`, because `∅` is a value: `Least` and `Conj` pass
over a member that reads it. With `Least([Call(h, …), Flat(0.5)])`, a reader
that lacks the body of `h`, or whose limit is lower, would read 0.5 where
another reader reads 0.2: two numbers for one row. With an error, to receive
the body or to raise the limit can only turn "does not link" into a value.
It never turns one number into another.

The meaning of the stores is their linking after every function of every
member is expanded, each with the bodies of its own prodrome:

```
⟦x⟧ = link(x, expand(stores))
```

A call in the prodrome `G` calls the bodies of `G`, also when another store
reads `G` through a `RefIn`. `Closed` stays the kernel without `Call`, as
today. `normalize`, the breakpoints, the series, `next_change`,
`chain::compile`, `explain` and the wasm exports read the expanded term and
do not change. Linking reads the expanded term and gains one rule, for the
leaf of a call that cannot expand (above). Nothing reads a call except
`expand`, the gas fold below, the
print and the wire. A row that does not link for a call shows the call's
finding.

**Recursion cannot be written.** A call holds the hash of a body, and a body
cannot hold its own hash, because the hash covers the body's encoding and so
every hash that the body holds. A body can call only a body that exists
before it. This is a consequence of calling by hash, and no program checks
it. So the bodies that a call reaches form a DAG, and `expand` ends.

### What it costs, and gas

Finding 6 of the review gives `d0 = not` and `d_{k+1}(x) = d_k(d_k(x))`.
Each body is under 200 bytes, and the expansion of `d_k` on an argument of
one node has this many nodes:

| k | 0 | 1 | 2 | 3 | 4 | 5 | 6 |
|---|---|---|---|---|---|---|---|
| nodes | 4 | 10 | 46 | 766 | 196,606 | about 1.3·10¹⁰ | about 5.5·10¹⁹ |

It grows as `2^(2^k)`, so a store of a few hundred bytes can ask a reader
for unbounded work. So a reading has a limit, and it is the reading's, not
the stored format's.

**What is counted.** The **gas** of a term is the number of nodes of its
PLAIN expansion: the substitution of each call's body, with no smart
constructor applied, so that no normal form, and no step of any program, is
part of the count. It is a function of the term and of the bodies that the
reading holds. A call whose body is not held, or that does not fit, costs
one node, the leaf that marks it.

The gas is a fold that composes, so a program computes it over the calls
without building the expansion. The gas of a body is an affine function of
the gas of its `term` arguments: `cost(b)(c₁ … cₙ) = k_b + Σ nᵢ·cᵢ`, where
`k_b` is the number of the body's own nodes in its plain expansion, and `nᵢ`
is the number of times that parameter `i` occurs in it. A call inside a body
composes the callee's function with the gas of its arguments, which are
affine in the body's parameters, so `(k_b, n₁ … nₙ)` is computed from the
callees' pairs, once for each body hash in one reading. For `d0`, `k = 2`
and `n = 2`, and `d_{k+1}` has `k + n·k` and `n²`: the family is priced in
`k` steps, and `d6` costs 55,340,232,221,128,654,846 nodes. The arithmetic
saturates at the largest count that the finding can hold, and only a
comparison with the limit reads it.

This is the one fold over unexpanded calls that is sound. The count of nodes
is additive under substitution: the plain expansion of `b[a / params]` has
exactly `k_b + Σ nᵢ·|aᵢ|` nodes. The other folds are not functions of a
body's result and its arguments' results: `normalize` distributes over a
`Piecewise`, the breakpoints sample and look for crossings, `observe::range`
moves a span from the top down, linking depends on the stretch, and
`chain::compile` reads instants, spans and terms. The pairs depend on which
bodies the reading holds, so no memo holds them past the reading.

**Where the limit lives.** The limit is a part of the reading's policy,
beside the standing of §5, with a default that SPEC states. So two readers
of the same events at the same instant under the same policy read the same
(law 97), and a later implementation that shares subterms reports the same
gas, because the gas counts the plain expansion and not what a program
builds. `expand` computes the gas of a call before it expands it. A call
that costs more than the limit does not expand: its finding is
`TooLarge(hash, cost)`, and each row whose walk reaches it does not link.
So the limit is not a part of any number: under a lower limit a row reads
the same value or it does not link. Nothing is refused at a write, and the
stored bytes stay valid.

**The default limit is 49,150 nodes, measured.** On generated stores, in
release builds, on the machine of this note:

- `prodrome list` of a store of 1,000 todos took 29 to 33 ms, in six runs.
- Building an expansion through the smart constructors and evaluating it
  once took 6 to 8 ms for 49,150 nodes (14 nested complements), 19 to 49 ms
  for 98,302 nodes (15), and 46 to 76 ms for 196,606 nodes (`d4`). A wide
  `Conj` of 250,000 leaves took about 25 ms.

So 49,150 nodes is the largest deep expansion that finished within the time
of one `list` in every run. A wide term of five times as many nodes fits in
the same time. The first stage repeats this measure on its own build and
writes the number that it finds into SPEC.

**Sharing is a later stage, and this note does not design it.** An expansion
that holds each equal subterm once, with folds memoised by the hash of the
EXPANDED subterm, is sound where a memo over calls is not: a result is a
function of an expanded subterm alone, and of no set of bodies. One law
judges it: it equals the plain expansion. It costs the same gas.

### The laws

**Law 100.** For every body `b` with hash `h` and every list of arguments
`a` that fits `b`: `expand(Call(h, a))` equals `expand(b[a / params])`,
where the substitution rebuilds each layer through its smart constructor.
`expand(t)` is in the normal form of `mk_piecewise`. For a term `t` with no
call that the smart constructors built, `expand(t) == t`. The readings of
`Call(h, a)` and of `expand(b[a / params])` are equal at every instant under
every environment.

**Law 101.** The gas of a term, computed over its calls, equals the number
of nodes of its plain expansion. Two readings under policies that differ
only in their limit read the same value at every row that links under both.
The rows that link under the larger limit and not under the smaller are the
rows whose walk reaches a call whose gas lies between the two, and they show
`TooLarge`. A limit never changes a number.

## 4. Names, and what `show` prints

The map from names to bodies is the reading of the `definition` registers of
the definitions side, so there is no other store of names. A call holds the
hash of its body, so a `Defined` that gives a name a new body changes no
call written before. A writer that wants a todo to follow the new body
writes a new call.

`show` prints the term with each call written by name, and the JSON holds
the canonical print. The names of a body are the names whose reading holds
it:

| The body's names | `show` prints |
|---|---|
| one name, `or` | `or(0.7, not(0.4))` |
| two names, `either` and `or` | `either(0.7, not(0.4))`, and the line `also named: or` |
| one name in conflict | `or?(0.7, not(0.4))`, and the line `or: 2 definitions: 0d8901be…, 5e0c9b1d…` |
| no name now | `#0d8901be(0.7, not(0.4))`, and the line `0d8901be… was or until 2027-02-01` |
| no `Defined` of this body | `#0d8901be(0.7, 0.4)`, and the line `does not link: definition not held: 0d8901be…` |

## 5. References and 0.11.0

A `term` argument can be any term, `Ref(x)` and `RefIn(store, entity)`
included. An `entity` argument fills `After.event`, `Recur.todo` or
`Ref.todo` in the body, with an entity of the term's own prodrome. After
expansion, every reference is one that a writer wrote in an argument, or a
`Ref` of a body whose entity a writer gave as an argument. Linking reads the
expanded term, so the loops note's kind of each read, same-instant or moved,
is the kind in the expanded term, and a loop through a call reads as the
same loop written without the call.

**A snapshot** refers to one function as it was, and never follows later
writes. It is the EXPANDED term of a todo: its function, expanded, linked in
its member and compiled against that member's environment (§7.1), written as
a term with no call and no reference. So it never loops, it needs no body in
the store that takes it, and it reads its value when the other store is
absent, where a `RefIn` to an absent store reads `∅`. A stored event must
print, and `chain::compile` normalises its result, which can move an instant
outside the years that the grammar prints. So the writer of a snapshot
compiles without the final normalisation, or refuses a term that does not
print.

## 6. A primitive or a definition

### The rule

A construct is a **definition** when some body over the kernel reads as it
reads at every instant, under every environment, `∅` included. It is a
**primitive** only when no body does. A reader that is exact on some
constructs and samples the rest, such as the breakpoints, is no reason for a
primitive: the reader can learn the composition, as it learned `Least`.

### The worked case

**The kernel has a complement.** `Gate` negates its gate: `⟦Gate(g, b)⟧ =
max(1 − ⟦g⟧, ⟦b⟧)`, and `Offset(delta=-1.0, term=t)` reads 0 where `t` has a
value and `∅` where `t` is `∅`. So

```
Gate(gate=t, body=Offset(delta=-1.0, term=t))
```

reads `1 − ⟦t⟧` where `t` has a value, and `∅` where `t` is `∅`. The
evaluator of this repository reads it as exactly `1 − x` for 101 values of
`x`, and as `∅` for `Absent`. The direction states that the complement is a
primitive that the kernel lacks. It is a definition.

The body holds `t` twice, and one occurrence is not enough. For the body
`Gate(gate=t, body=B)` with `B` free of `t`: if `B` reads `∅`, so does the
`Gate`; otherwise the `Gate` reads `⟦B⟧` both at `t = ∅` and at `t = 1.0`,
where the complement reads `∅` and 0. A search of the 112,945 bodies of
depth at most 3 that hold `t` once, over `Gate`, `Offset`, `OffsetBy`,
`Conj`, `Least` and `Importance` with constant leaves, found none that reads
as the complement. The copy is a cost of the expansion, which the reading's
gas covers, and not a reason for a primitive.

`not(t)` reads `∅` where `t` reads `∅`, and `1 − x` where `t` reads `x`. A
complement that read 1 or 0 at `∅` would give an unpriced claim a price.

**The first three definitions**, as their events print:

```
Defined(name='not', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term'))), note='')

Defined(name='or', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Call(definition='<not>', args=(Conj(terms=(Call(definition='<not>', args=(Arg(index=0, sort='term'),)), Call(definition='<not>', args=(Arg(index=1, sort='term'),))), p=0.0),)), note='')

Defined(name='claim', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Call(definition='<or>', args=(Flat(value=Arg(index=0, sort='unit')), Call(definition='<not>', args=(Flat(value=Arg(index=1, sort='unit')),)))), note='surety, usefulness')
```

`<not>` and `<or>` stand for the hashes of those bodies by the encoding of
section 1; the vector of stage 3 holds them (section 9). `or(a, b) =
not(Conj([not(a), not(b)], p=0))`, so `claim(s, u) = or(s, not(u)) = 1 −
M_0(1 − s, u)`, the issue's formula. The expansion of `claim(s, u)` has 32
nodes. The evaluator reads it as:

| s | u | the expansion reads | `1 − M_0(1 − s, u)` with `Conj`'s floor |
|---|---|---|---|
| 0.7 | 0.4 | 0.6535898384862245 | the same, bit for bit |
| 0.8 | 0.4 | 0.717157287525381 | the same, bit for bit |
| 1.0 | 0.4 | 0.98 | the same; without the floor, 1.0 |

It agrees with the formula to 2.2e-16 over 441 pairs. Both parameters have
the sort `unit`, so neither can be `∅`. A claim whose surety or usefulness
is a function of time takes `term` parameters, and `or` then passes over an
argument that reads `∅`.

**The stored events when a claim's evidence changes.** The store `claims`
has the genesis `G`. The writer `ada` writes the three `Defined` events
once, a price for each claim, and a new price when the evidence changes:

```
Change(genesis='G', deps=(), event=Defined(name='not', …))
Change(genesis='G', deps=(), event=Defined(name='or', …))
Change(genesis='G', deps=(), event=Defined(name='claim', …))
Change(genesis='G', deps=(<earlier writes to claim-9>), event=SpecRevised(todo='claim-9', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', spec=Call(definition='<claim>', args=(0.7, 0.4)), note=''))
Change(genesis='G', deps=('<the change above>',), event=SpecRevised(todo='claim-9', at=datetime(2027, 2, 1, 9, 0, 0), actor='ada', spec=Call(definition='<claim>', args=(0.8, 0.4)), note=''))
```

`claim-9` reads `0.6535898384862245` from 4 January and `0.717157287525381`
from 1 February. No definition is written again.

**An item priced at the least of three claims in another store.** The store
`items`, genesis `H`, writes one event, and never writes again for it:

```
Change(genesis='H', deps=(), event=SpecRevised(todo='item-3', at=datetime(2027, 1, 5, 9, 0, 0), actor='ada', spec=Least(terms=(RefIn(store='G', entity='claim-1'), RefIn(store='G', entity='claim-4'), RefIn(store='G', entity='claim-9'))), note=''))
```

A reader that holds both stores expands the functions of `G` with the bodies
of `G`, links each `RefIn` in `G`, and reads the least of the three claims.
`items` holds no call, so it needs no `Defined`. When `claim-9`'s evidence
changes, `claims` gets one change and `items` none. A reader that holds only
`items` reads `∅` for the three references (§7.2). A snapshot of `claim-9`
in `items` would be the 32-node expanded term, with no call, so it too needs
no `Defined` in `items`. Today an application computes each price outside
the store, writes it as a constant, and writes it again in both stores when
a claim moves.

### Which of the 17 constructors would be definitions today

A body has a fixed number of arguments and does no arithmetic on them: it
cannot compute `end_date − lead_up` or take a list of any length.

| Constructor | Definition? | Why |
|---|---|---|
| `Flat`, `Curve`, `Absent` | no | leaves |
| `Decay` | no | its window starts at `end_date − lead_up`, and `start_date` may be `None` |
| `Conj`, `Least` | no | a list of any length; `Least` of two is `not(Gate(a, not(b)))` only where `b` has a value |
| `Offset` | no | `OffsetBy(Flat(δ), t)` reads as it only for `δ ≥ 0` |
| `OffsetBy` | no | a product is not in the kernel |
| `Gate`, `Shift`, `Within`, `Importance`, `Periodic`, `Piecewise` | no | each reads its children in its own way |
| `After`, `Recur` | no | they read the environment |
| `Ref` (`Ref` and `RefIn`) | no | variables, bound by linking |

So no constructor would be a definition, and nothing moves. A stored
constructor is never removed; "move" could only mean that the library's own
writers write a call in its place while readers read both. `checklist` in
`term/src/fpl/construct.rs` is a composition today, but a call in its place
would change the print of every function that `flatten` computes, and so the
frozen view vectors. It is not proposed.

## 7. Shaping the kernel: measure first

### How I measured

- **Matches**: `grep` and `awk` over the tree at commit `893a86d`, counting
  the lines that name `TermF::` in each function.
- **The prototype**: a throw-away cargo workspace with a proc-macro of 48
  lines, a crate `shaped` with three constructs as their own types, and a
  crate `mono` with the same constructs as one enum. A benchmark checks that
  the two give the same print, hash and value for 200 generated terms.
- **Wasm size**: `cargo build --release --target wasm32-unknown-unknown`
  inside `nix develop`, with `opt-level = "s"`, LTO and one codegen unit.
- **The hash measure, the complement, the claim and the gas limit**: scratch
  programs that depend on the crates of this repository by path and read
  only generated terms and stores. The family `d_k` and the search for a
  complement are Python programs that implement the meaning of SPEC §7 for
  the constructs they use, checked against the evaluator.
- **The public face**: `scripts/face.py`, as `docs/design-core-face.md`
  describes.

### The places that match on `TermF` today

`term` has 90 lines that name `TermF::` in 4 files, `fpl` 74 in 4 files, and
the tests of `core` 19 in 2 files; no other crate has one. Nine functions
list every constructor: `TermF::traverse` and `TermF::kind`
(`term/src/term/functor.rs`), `schema::fields` and `schema::builders`
(`term/src/term/schema.rs`), `normalize`, `eval` and `explain`
(`fpl/src/fpl.rs`), `local` (`fpl/src/breaks.rs`) and `range`
(`fpl/src/observe.rs`). The wasm JSON has no match of its own: it reads
`schema::fields` and `schema::build`. The words are in `typst/lib.typ`, in
`_says` and `_parts`, keyed by the kind string, and **`_says` has no case
for `least` or `refIn`**. The conformance generators draw from
`core/tests/common/terms.rs`, which calls 23 smart constructors.

`Least` was the last new variant of `TermF`, in commit `5646732`. Its pull
request, #10, touched 20 files, because it also added `Genesis`, `Change`
and `Snapshot`. `RefIn` was the last new stored constructor, in commit
`7c00904`. The paths are as they were at each commit:

```text
5646732, Least (11 files)       7c00904, RefIn (12 files)
core/src/breaks.rs              CHANGELOG.md
core/src/fpl.rs                 SPEC.md
core/src/term/functor.rs        core/src/fpl.rs
core/src/term/normalize.rs      core/src/observe.rs
core/src/term/schema.rs         core/src/term/functor.rs
core/tests/common/terms.rs      core/src/term/schema.rs
core/tests/events.rs            core/tests/all/events.rs
core/tests/fpl_laws.rs          core/tests/all/fpl_laws.rs
wasm/snapshots/dag-1.txt        core/tests/all/main.rs
wasm/src/json.rs                core/tests/all/sets.rs
wasm/src/snapshot.rs            core/tests/common/terms.rs
                                wasm/exports/src/json.rs
```

Neither touched `typst/lib.typ`. A new constructor today touches the nine
functions, the generators, the Typst words and the SPEC.

### The prototype: three constructs as their own types

`Flat`, `Conj` and `Shift` are three structs, generic in the child type,
with a trait for each function over terms, and a derive writes the
collecting type `enum Layer<A> { Flat(Flat), Conj(Conj<A>), Shift(Shift<A>)
}`. What Rust needed:

- **A third trait, the functor.** Rust has no higher-kinded types, so "the
  same construct at another child type" is a generic associated type, `type
  Of<B>`.
- **A lifetime bound**, `where A: 'a`, on `traverse`, which lends its
  children.
- **Open recursion for evaluation.** `Shift` reads its child at another
  instant, so evaluation is not a fold over values: `Eval::eval` takes the
  evaluator of the children as an argument, as `fpl::eval` recurses by hand.
- **A derive of generic types.** `derive/src/lib.rs` refuses them today; the
  prototype's derive is 48 lines.
- **Lines.** For three constructs, `shaped` has 89 lines of code and the
  derive 48; `mono` has 48.

No `dyn` appears, so evaluation has no dynamic dispatch. Over 200 terms of
depth 12 at 200 instants, the best of 15 runs was 9.63 to 9.69 ms for
`shaped` and 9.53 to 9.77 ms for `mono`: equal within the noise.
`shaped.wasm` is 96,049 bytes and `mono.wasm` 94,388: 1.8 % more. The module
`prodrome_wasm.wasm` (profile `wasm-release`, before `wasm-opt`) is
1,666,048 bytes. `scripts/face.py` counts 3,731 tokens for `prodrome-term`;
shaping every construct adds about 37 public items to it.

### The choice, by the bar

The bar: a new construct touches fewer places, no unit's reading set grows,
and nothing that a reader does today gets slower.

**Shaping every construct** passes the first and the last, and fails the
second: the evaluator, one function of about 80 lines today, becomes 17
impls in 17 files, and the face of `prodrome-term` grows by about 37 items.

**Shaping the stages** splits `TermF` by what each stage of a term may hold,
and keeps the constructs as variants of one kernel functor:

```rust
pub enum KernelF<A, S: Scalars = Given> { Flat { … }, …, Absent }   // 16 constructs
pub enum TermF<A>     { Kernel(KernelF<A>), Ref { store, entity }, Call { definition, args } }
pub enum BodyF<A>     { Kernel(KernelF<A, Holed>), Ref { todo: Param }, Call { … }, Arg(Param) }
pub enum ExpandedF<A> { Kernel(KernelF<A>), Ref { store, entity } }

pub struct Term(Box<TermF<Term>>);             // what a store holds
pub struct Body(Box<BodyF<Body>>);             // what a `Defined` holds
pub struct Expanded(Box<ExpandedF<Expanded>>); // after `expand`: no call
pub struct Closed(Box<KernelF<Closed>>);       // after `link`: no reference, no call
pub struct Hashed<F> { hash: Hash, layer: Box<F> }   // the hash at each node, over any stage
```

- *Fewer places:* yes for a construct of a stage: `Call` touches print,
  parse, the hash, the JSON and `expand`, and no reader of `Closed`. A new
  kernel construct touches the same nine places as today.
- *No reading set grows:* yes. `eval` reads `KernelF` with no `Ref`, so its
  `unreachable!` goes away (AGENTS.md, rule 3). The body language needs
  `KernelF` to be generic over its fields under any choice, and the split
  adds that parameter once.
- *Nothing slower:* yes. `link` rebuilds the tree into `Closed`, and
  `link_in` today already clones a closed term whole.

**Recommendation: shape before definitions, and shape only the stages.** Do
not give each construct its own type. If the kernel later grows by several
primitives, measure again. Under the other choices, `Expanded` and `Closed`
would be newtypes over `Term` with a check, and a body would need a second
copy of the term functor with holes.

## 8. The command line and the wire

```
prodrome define <NAME> '<a body>'        writes Defined(name, at, actor, body); prints the body's hash
prodrome add <ID> --call <NAME|HASH> --arg <V> …
prodrome revise <ID> --call <NAME|HASH> --arg <V> …
```

- `define` admits the body through `mk_body` and writes one `Defined`.
- `--call` joins the price group, so clap refuses it with `--priority` or
  `--deadline`. A name reads the body that its register reads under the
  command's policy; a name in conflict is refused, with its hashes. The call
  holds the hash, so a later `define` of the name changes no call.
- Each `--arg` is read by its parameter's sort: a number for `unit` and
  `real`, an ISO date for `instant`, days with `d` or hours with `h` for
  `span`, a todo id for `entity`. For `term`, a number writes `Flat`, a todo
  id `Ref`, and `<store>/<todo>` `RefIn`, by
  `docs/design-cli-references.md`.
- **The courtesy check.** The command line builds the call with `mk_call`
  against the bodies of its store, and refuses a call to a body that the
  store does not hold, or that does not fit, before it writes. The store
  itself refuses nothing (section 2), and the help text of the command line
  states this.

`list --json` and `show --json` keep every key of 0.11.0, and `spec` stays
the canonical print, with its calls. A row gains `"calls"`, each body that
its function calls with its names, and `"unexpanded"`, the findings of
`expand` at the row's instant as text (`definition not held: <hash>`), or
`null`. The answer of `list --json` gains `"definitions"`: each name with
the hashes that its register reads. `prodrome-wire`, a published crate, adds
these keys in its next version after 0.11.0, and `json_entry` takes the
names as an argument: a minor version of a 0.x crate. A program that reads
0.11.0's keys reads the new JSON.

## 9. Laws and vectors

The loops note adds laws 93 to 98, so this note's laws are 99 to 104, and
one more. Stage 3's term-level half (pull request #151) took the numbers
100 to 103 as the table gives them, with the admission of a body in law
103. Other pull requests add laws to SPEC §9 too, so the law of held
bodies, which stage 3 adds with the store's events, takes the next free
number when the third pull request is written. The table calls it "held
bodies".

| Law | Statement | Generator | Kind |
|---|---|---|---|
| 99, the hash | section 1 | `a_term()` of `core/tests/common/terms.rs`, extended to draw `-0.0`, a member list in two orders, and nanoseconds, and the terms of law 92 in `core/tests/all/total.rs` | one value: default count |
| 100, expand | section 3 | a new `a_bodies()`: a DAG of bodies over `a_term()` with `Arg` leaves of fitting sorts, `Ref` of entity parameters, inner calls and `Piecewise`, and calls with fitting arguments | one value: default count |
| 101, gas | section 3 | `a_bodies()`, whose plain expansion a test builds and counts, and the family `d0 … d6`, read under two limits | one value: default count |
| 102, the order of the bodies | two sets that hold the same bodies, given in any two orders, expand every term alike, and the links of every term in them are equal | the generator of law 100, with the bodies in a drawn order | a sequence: run once at 20,000 cases before the code is ready |
| 103, a hash names one body | the print of a body parses to the body, with its hash; two bodies have one hash exactly when they are equal, and two bodies that differ only in the sort of one parameter have two hashes; `mk_body` admits exactly the bodies whose `Arg` indices are `0 … n − 1` with one sort each, at fields of their sorts, with no literal entity name, and its refusal names the first rule that fails | the generator of law 100, and a mutation of one parameter of a body | one value: default count |
| 104, the snapshot | a snapshot's reading at every instant does not change under any later write to the entity that it was taken from, and it reads its value when the other store is absent | the view generator `a_log`, a snapshot at a drawn instant, then more writes | a sequence: 20,000 cases once, as the law of held bodies |
| held bodies (the next free number when the third pull request is written) | a row whose walk reaches a call whose body the reading does not hold does not link, with `Undefined`, whoever wrote the call, and every other row reads as before; a later `Defined` of the body changes the earlier readings of those rows and of nothing else, and no row reads one number before it and another after; two replicas that hold one object set read every call alike | the script law's machine (law 68), extended with `Defined` and calls, and two replicas that diverge and join | a sequence: run once at 20,000 cases before the code is ready, and keep a failing seed in the regressions file |

**Conformance vectors.** One new file in `conformance/`, define.py, written
by hand from the laws, as `conformance/link.py` is: the three bodies of
section 6 with their exact prints and hashes; the encoding and hash of a few
terms, one with an instant in the year 10000; calls with their expanded
prints and readings; a call whose body the vector does not hold, whose row
does not link with `Undefined`; a call of a wrong sort, whose row does not
link with `Unfit`; and `Least` of such a call and a `Flat`, which does not
link either. The
vector vocabulary (§2) gains `Defines` and `DefineCase`. **No existing
vector changes because of this note.**

## 10. Not in scope

- **Parameters that are functions.** A later sort is one more string, and no
  stored body changes.
- **Recursion.** A body cannot hold its own hash (section 3). A body that
  calls itself would need a marker for "this body", so that its hash has no
  cycle. It would need no new rule of safety, because gas already makes
  every reading total: its meaning would be its unrolling up to the limit of
  the reading, and a row with a call past the limit does not link, with
  `TooLarge`. So a
  recursion that is meant to stop at a depth would hold that depth as an
  argument. A group of mutually recursive bodies, guarded by a shift into
  the past as issue #125 describes, is the same case. This note does not
  design it, because no use asks for it yet.
- **Sharing in the expansion.** Section 3 gives the law that judges it.
- **Opaque code as a primitive.** It would be a construct of the kernel with
  its own readers, and the rule of section 6 would decide it.
- **Definitions for a schema's fold or a page's step.** Another schema can
  carry another body language under `Both`, and the hash serves any layer
  functor.

## 11. Stages

Each stage is one pull request that leaves the tree releasable, after
0.11.0.

| Stage | What it adds | Stored bytes and readings | Version |
|---|---|---|---|
| 1. The hash | the encoding of section 1 and `Term::hash`, cached by object name; law 99 | no change | 0.11.0 |
| 2. The stages | `KernelF` generic over its fields, `Schedule` and `CurvePoint` with it, `TermF` as the kernel plus `Ref`, `Closed` over the kernel; `eval` loses its `unreachable!` | no change; the API of `prodrome-term` and `prodrome-fpl` breaks | 0.11.0 |
| 3. Definitions and calls | `Both` and `Side` in `prodrome-data`, the schema `Definitions`, `Body` and `mk_body`, the term `Call` and `mk_call`, `expand` with its findings before every link, the gas fold and the limit in the reading's policy; laws 100 to 103 and the law of held bodies; define.py; SPEC §4, §6, §7 and §9, law 2's exception included | new constructors and events only; no existing byte or reading changes | 0.12.0 |
| 4. The words | `define`, `--call` and its courtesy check, `show`'s names, the keys of `prodrome-wire` | no change | 0.12.0 |
| 5. The snapshot | the expanded term of a todo, written with no call, its words, law 104 | no new constructor or event | 0.12.0 |

**Status.** All five stages are merged and released. Stage 1 is pull
request 141, and stage 2 is pull request 147. Release 0.11.0 holds them.
Stage 3 is in three pull requests: 151 (bodies, calls and `expand`), 159
(definitions as events) and 163 (the WebAssembly module and the viewer
read a store with its definitions). Stage 4 is pull request 166, and stage 5
is pull request 167. Release 0.12.0 holds stages 3 to 5. The section
`[0.12.0]` of `CHANGELOG.md` lists what changed, and section 14 of
`docs/guide.md` is the check that a host runs to list the rows of its
stores that change between 0.11.0 and 0.12.0.

**Stage 3 first lets the worked case drop its outside computation.** From
it, an application writes the three `Defined` events once, writes
`Call(<claim>, (s, u))` for each claim, and writes nothing for an item that
follows its claims by `RefIn`, which 0.11.0 makes safe. Stage 4 gives the
same to a person at the command line.
