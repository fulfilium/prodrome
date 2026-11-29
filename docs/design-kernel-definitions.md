# Design: definitions by hash over a small kernel

This note was written before any of its code. It answers issue
[#127](https://github.com/fulfilium/prodrome/issues/127), which sets the
direction. It follows issue
[#125](https://github.com/fulfilium/prodrome/issues/125), whose decision is
fixed: a loop of references reads absent at the instants where the pieces in
force form it, in version 0.11.0. The note design-loops-heal.md, in pull
request #128, designs that change. This note uses the interface of linking
from that pull request as it stands at commit `9973002`:

- `link(term, specs) -> Linked`, `link_in(term, home, specs, stores) ->
  Linked` and `link_entity(key, home, specs, stores) -> Linked` are total.
- A `Linked` holds the closed term and its **findings**: `Finding::Loop`,
  with its path, and `Finding::Unknown`, for a reference to an unknown todo,
  each in force at the instants where a reading meets it.
- The wire gains one key, `"findings"`.
- Its laws are 93 to 98.

Where the two notes differ about linking, the loops note is right. For what
was implemented, see `SPEC.md` and `CHANGELOG.md`.

## The decisions that this note follows

The first version of this note asked the maintainer three questions, and a
panel reviewed it. The maintainer answered in the review of pull request
#129 with five decisions. This note follows them:

- **A. A definition is an event.** The schema that owns terms gains an event
  that defines a name as a body. A call holds the hash of the body, and
  never the name or an object name. A writer refuses a call to a body that
  its store does not hold, and a reader reads such a call as `∅` with the
  reason "definition not held". So `receive`, a frontier pull and a
  selective `accept` do not change.
- **B. Expand first.** The meaning of a term with calls is the meaning of
  `link(expand(t))`, with every function of every store expanded before
  linking.
- **C. Size is not a rule of the stored format.** Evaluation and every other
  fold run over the term with its calls, memoised by the hash of a
  definition and the hashes of its arguments. No cap on the size of an
  expansion is stored or checked.
- **D. The hash is total.** It is defined for every term that a program can
  build, also for a term whose instants the literal grammar cannot print.
- **E. A body has its own type.** A body is a term over parameters in which
  `Ref` and `Call` can appear. An entity position holds a parameter, never a
  literal name. `expand` rebuilds each layer through its smart constructor.

Two details remain for the first stage that implements this note (section
11). They change no choice of this note:

1. **The work of a call can grow as `2^k`.** With the memo of decision C,
   the family `d0 … d6` of the review evaluates 127 calls for `d6`, where
   its expansion has about 5.5·10¹⁹ nodes (section 3). The work grows with
   the number of applications that the definitions make, which is `2^k` for
   this family, and not with the depth `k`. The kernel of today has the same
   property: `k` nested `Within` make `65^k` evaluations. The first stage
   decides whether a reader bounds its work, as a reader of today does not.
2. **The claim's price inherits `Conj`'s floor of 0.001.** `claim(1.0, 0.4)`
   reads 0.98, and not 1.0, because `not(1.0)` is 0, which `Conj` raises to
   0.001 (section 6). An application that computes the price outside the
   store today must use the same floor to get the same numbers.

## Words in this note

- A **term** is a value of `Term`, the fixed point of the layer functor
  `TermF` (SPEC §7). A **layer** is one constructor of a term with its
  fields, where each child is a value of a type parameter `A`.
- A **construct** is one constructor of `TermF`, such as `Gate`. The
  **kernel** is the set of constructs that a reader evaluates directly.
- A **fold** is a function that computes a value at each layer from the
  layer's own fields and the values of its children. `Term::cata` is the
  fold of this crate.
- A **body** is a term of the body language: a term in which some fields
  hold parameters (section 2). A **definition** gives a name to a body. A
  **call** is the hash of a body and a list of arguments. A **sort** is the
  kind of value that a parameter takes.
- To **expand** a term is to replace each call with its body, with the
  arguments in place of the parameters.
- A **register** is the part of an entity's state that one kind of write
  changes (SPEC §6). Its reading is the set of writes that no later write
  replaces. More than one write in the reading is a **conflict**.
- A **policy** is the host's function that decides whether an event binds or
  is only a claim (SPEC §5).
- `∅` is "no value". A term reads `∅` at an instant where it has no claim on
  attention. `Least` and `Conj` pass over a member that reads `∅`.
- A **reader** is a program that reads stores at an instant under a policy.
- A **memo** is a cache in which a program stores the result of a fold under
  a key, so that the program computes the result once (SPEC §6, "A cache is
  a tabulation of a pure function").
- An **annotated tree** is the tree of a term with one more value at each
  node, such as a hash. In the notation of SPEC §7 it is `Cofree TermF X`,
  as an explanation is `Cofree TermF Annotation`.

## 1. The hash of a term

### The meaning first

A term means a function from an instant and an environment to `[0, 1] ∪ {∅}`
(SPEC §7). Two terms can mean the same function and differ as syntax, for
example `Least([t])` and `t`. The hash identifies the syntax, not the
function. This is the choice of the direction ("stored syntax"). It is also
the choice that a program computes exactly and in one pass: to decide that
two terms mean the same function, a program would compare them at every
instant under every environment, and no function of this repository does
that.

### Which bytes are hashed

The hash of a term is a fold with one step per layer:

```
hash(term) = memo::name(own(layer), [hash(child) for each child, in declaration order])
```

- `memo::name` is the existing function in `memo/src/lib.rs`. It hashes the
  length of `own`, then `own`, then each child's name, with SHA-256
  (`Hash::of_bytes`). The length prefix and the fixed width of a name make
  the encoding injective, so two different layers give two different byte
  strings.
- "In declaration order" is the order of `TermF::traverse`, which is the
  order in which `schema::fields` lists the children.
- `own(layer)` is a binary encoding of the layer's constructor and of every
  field that is not a child. It is not the literal print of SPEC §2, because
  the print is not total: it refuses an instant outside the years 1 to 9999,
  and `Closed::normalize` and `chain::compile` can build such an instant
  (finding 4 of the review; law 92 tests those terms). The encoding is total
  for every term that a program can build, through `Term::new` as well as
  through the smart constructors.

`own(layer)` is the constructor's name, then each field of
`schema::fields(layer)` in declared order, as one tag byte and a payload:

| Field (`Slot`) | Tag | Payload |
|---|---|---|
| `Real(x)` | `R` | the 8 bytes of `x` in IEEE 754, big-endian, with `-0.0` written as `0.0` |
| `At(t)` | `I` | the whole nanoseconds from `0001-01-01T00:00:00` to `t`, as 16 bytes of two's complement, big-endian |
| `Span(d)` | `S` | the whole nanoseconds of `d`, as 16 bytes of two's complement, big-endian |
| `Text(s)` | `T` | the length of the UTF-8 of `s` as 4 bytes, then the UTF-8 |
| `Nothing` | `N` | none |
| `Child(_)` | `C` | none: the child's hash follows in the list of `memo::name` |
| `Children(v)` | `L` | the number of children as 4 bytes |
| `Rows(name, rows)` | `W` | the row constructor's name, the number of rows as 4 bytes, then each row's fields in the same encoding |

A name of a constructor or a field is written as its length in one byte and
its ASCII bytes. The field names are written before each field, so the
encoding of each layer holds the same information as its print. The body
language of section 2 adds two tags: `A`, a parameter, with its index as 2
bytes and its sort as one byte; and `H`, the 32 bytes of the hash of a body
that a call holds.

Every count of nanoseconds fits in 16 bytes. An `Instant` and a `Delta` hold
nanoseconds, and the smart constructors do not round them to whole
microseconds: `admit_instant` returns its instant as it is. So the encoding
holds nanoseconds, and two terms that differ by 500 nanoseconds have two
hashes, as they are two values under `PartialEq`. An instant of chrono's
range is less than 2⁷³ nanoseconds from the year 1. `schema::fields` is a
total function of a layer, so `own` is total.

I chose this form, and not `sha256(print(term))`, for four reasons:

1. **It is total** (decision D). The print is partial on instants.
2. **One pass hashes every subterm.** A memo keyed by hash needs the hash of
   each node. The layer form computes all of them in one fold, in time
   proportional to the size of the term. The whole-print form prints each
   subterm again for each node above it. On generated data (below), for the
   200 linked functions of the smallest run, the whole-print form printed
   273,616 bytes, about five times the 50,728 bytes of their stored print.
3. **The fold of the memo crate needs it.** `memo::Tree` requires that "the
   name must cover the node: its own content and its children's names, in
   order, as `memo::name` makes one". The layer hash is that name, so
   `memo::fold` (design §6.2, laws 51 to 58) memoises every fold over terms
   with no new code.
4. **A term hash is not an object name.** An object's name is the hash of
   its print (§3). The term hash is a value that calls and memos use. No
   reader compares one with the other.

### What is canonical

- **Floats** are encoded by their bits, so two floats have one encoding
  exactly when they are equal, except that `-0.0` and `0.0` are equal and
  are written alike. The smart constructors admit no `nan`.
- **Instants and spans** are encoded as whole nanoseconds, the resolution of
  the types that hold them. A term that the literal grammar parses holds
  whole microseconds, so its encoding ends in three zeros of nanoseconds.
- **The order of fields** is the declared order, and an unset optional field
  is `N`. So a field that a literal leaves out and a field that it sets to
  `None` give one encoding, as they give one print.
- **The order of members is the term's own.** `Conj` and `Least` keep their
  members in the order that their writer gave. `Least([a, b])` and
  `Least([b, a])` read the same but hash differently. A writer that wants
  one hash for one set sorts the members, as the design of the command
  line's `--as` proposes (`docs/design-cli-references.md`, section 2, rule
  2).

### The law

**Law 99.** For all terms `a` and `b` that a program can build: `a == b`
implies `hash(a) == hash(b)`, where `==` is the derived `PartialEq` of
`Term`. For terms that hold no `nan`, `hash(a) == hash(b)` implies `a == b`,
except for a collision of SHA-256. `hash` is total. `hash(parse(print(t)))
== hash(t)` for every term `t` that prints and whose instants and spans are
whole microseconds, which is every term that the parse builds.

The print writes whole microseconds, so it loses the nanoseconds of a term
that a program built with them, and the round trip of such a term gives
another term with another hash. This is a property of the print today, and
not of the hash: such a term is also not equal under `PartialEq` to the term
that its print parses to.

The equality of the law is Rust's `PartialEq`, so `Flat(value=-0.0)` and
`Flat(value=0.0)` have one hash, although they are two prints. Their
readings are equal at every instant. A stored object holds its print (law
1), and its object name is the hash of that print, so the two are still two
objects.

### Computed, never stored: where the memo lives

No object holds the hash of a term, except that a call holds the hash of a
body (section 3). A program computes a hash when it needs it, and it may
keep the hash in a cache (SPEC §6, "A cache is a tabulation of a pure
function"). A term in a stored event is a pure function of the event's
object, so the cache key is `(the name of the layer-hash fold, the object
name)`, and the value is the hash. Memory or a cache file holds it, through
the existing `memo::Holder` (laws 51 to 58). A second process reads the
hashes that the first computed.

A fold over a term then caches its result under `(the fold's name, the term
hash)`, and a fold over a call under `(the fold's name, the body's hash, the
arguments' hashes)` (section 3). Which folds this serves:

| Fold | Key | Why |
|---|---|---|
| print, the wasm JSON, the words | term hash | a function of the syntax alone |
| a call, in every fold below | body hash and argument hashes, with the fold's own instant and environment | the body is fixed by its hash |
| breakpoints and series of a compiled term | term hash | a compiled term reads no environment (§7.1) |
| fulfillment at an instant | term hash, the instant, and the environment's digest | a term reads `now` and the environment |
| link | not by term hash alone | it reads the functions of other entities |

### What a memo saves on generated data

I measured this on generated data only (section 7, "How I measured"). A
program generated `n` todos. Each todo's function is a schedule of 1 to 4
pieces. A piece is a `Flat`, a `Decay`, a checklist (`OffsetBy` over a
`Conj` of `Flat(value=0.5)`), or, one time in ten, a `Least` of up to three
references to earlier todos. The program linked each function and computed
the layer hash of every node of every linked term.

| todos | nodes in the stored functions | nodes in the linked terms | distinct hashes | link | hash every node | evaluate every todo at one instant |
|---|---|---|---|---|---|---|
| 200 | 1,597 | 2,757 | 380 | 0.6 ms | 3.5 ms | 0.08 ms |
| 2,000 | 15,647 | 27,992 | 2,918 | 5.5 ms | 22 ms | 0.6 ms |
| 10,000 | 76,286 | 130,938 | 12,848 | 34 ms | 119 ms | 4.4 ms |

A fold memoised by hash computes about one node in ten on this data: a
linked term repeats the functions that it references, and checklists repeat
their leaves. But hashing every node costs about 27 times one evaluation of
the whole store at one instant. The prototype formats each layer with Rust's
`Debug` before it hashes, so a real implementation is faster, but SHA-256
over each node still costs more than one evaluation of a node.

Two conclusions follow:

1. A reader computes the hash of a stored term once, and keeps it in the
   cache keyed by the object name. A reader that recomputes hashes at every
   reading is slower than a reader with no memo.
2. A memo by hash pays for the folds that cost more than a hash per node:
   breakpoints, series, `next_change`, the chain compiler, a `Within` (65
   evaluations of its subterm), and every call (section 3). It does not pay
   for one evaluation of a term with no call at one instant.

## 2. A definition, as an event

### The meaning first

A body whose parameters have the sorts `σ₁ … σₙ` means a function from `n`
arguments to the meaning of a term:

```
⟦body⟧ : ⟦σ₁⟧ × … × ⟦σₙ⟧ → (Instant × Env → [0, 1] ∪ {∅})
⟦body⟧(v₁, …, vₙ) = ⟦body⟧ρ   where ρ(i) = vᵢ
```

For a parameter of sort `term`, the argument `vᵢ` is itself a function of
the instant and the environment. So a body with a term parameter is a
function from functions of time to a function of time, and it can read its
argument at another instant, as `Shift` and `Within` do. Every construct of
FPL is compositional in this sense: the meaning of a layer is a function of
the meanings of its children as functions of time. This is why the
substitution law of section 3 holds.

A definition gives a name to a body. The name is for people. The body is the
function, and the hash of the body identifies it.

### The event

The schema that owns terms gains one event. For the todo schema:

```
Defined(name, at, actor, body, note)
```

- `name` is a `Name` (`data/src/event.rs`): an identifier, such as `or`.
- `body` is a term of the body language (below).
- The entity of the event is the name. The todo schema's key becomes a sum,
  `Key::Todo(TodoId) | Key::Name(Name)`, so that a name and a todo id never
  name one entity (AGENTS.md, rule 1). A row of §6.7 is a `Key::Todo`
  entity, so a definition is never listed as a todo.
- The event writes one register of its entity, `definition`. Its order is
  discrete. A later `Defined` of a name replaces an earlier one that its
  writer saw. Two writers who define one name, each without seeing the
  other, give the register two candidates: a conflict, as any register has
  one (laws 31 and 37). The policy reads the event as it reads any event:
  under a policy, a `Defined` by an actor who is not trusted is a claim,
  shown and not bound (§5).
- A new kind of event adds no field to a stored constructor (SPEC §1). An
  old binary reads a store that holds a `Defined` as it reads any print that
  it cannot parse: the file is unread, and the old binary writes nothing
  until it is upgraded (§3, "A read is total; a write is not").

### The bodies of a prodrome

A fold collects every body that any `Defined` event of the prodrome holds,
of every name and of every writer, by its hash: a grow-only set, joined by
union. The set is read at no instant and under no policy, as the deps of an
append are read (§5, "Naming is structural, belief is not"): a body is a
value, and a `Defined` dated after `t` holds the same body at `t` as after.
So the set is a function of the object set alone (law 33), and a reading at
an earlier instant reads every call whose body the store holds. The set
holds the bodies that later events replaced too, because a call that holds
an earlier body's hash still calls that body. The policy does not filter the
set: a call holds the exact hash of the syntax that it calls, so the trust
of the writer of the body does not change what the call means. A policy
decides which body a name reads, and which events that write calls bind.

**What a writer and a reader do.**

- **A writer refuses** an event whose terms call a body that the bodies of
  its prodrome do not hold, before any object carries it. This is the
  pattern of law 70.
- **A reader reads** a call whose body it does not hold as `∅`, with the
  finding `Finding::Undefined(hash)`, which a reader shows as "definition
  not held". The store still reads. This is how a reference to an unknown
  todo is a value under 0.11.0.
- **A transfer changes nothing.** A `Change` that holds a call rests on its
  own entity's writes, as every change does (law 21). `receive`, a frontier
  pull (law 47) and a selective `accept` (law 39) are unchanged. A replica
  that holds the call and not the `Defined` reads the call as "definition
  not held" until the `Defined` arrives. Then the call reads its body at
  every instant, also at instants before the `Defined`'s `at`.
- **The prefix law gains one exception.** A `Defined` can also make the body
  held by an append: a writer that carries a definition into a store that
  already received a call to it (below). That append changes the earlier
  readings of the call. So law 2 gains one exception, beside the one that it
  has for the head's unit: an appended `Defined` changes an earlier moment's
  reading only of a call that read "definition not held", from `∅` to the
  reading of its body, and it changes nothing else. In a store that only
  appends wrote, no call ever reads "definition not held", because a writer
  refuses one, so law 2 holds there as it is today.
- **To carry a definition into another store**, a writer writes the same
  body there in a `Defined` event. The body has the same hash in both
  stores, so a call reads the same in both.

### The body language

A body is a term of a language with three more constructs than the stored
term language:

```
Arg(index=<i>, sort=<sort>)                a parameter, at a field of its sort
Ref(todo=Arg(index=<i>, sort='entity'))    the price of an entity that is an argument
Call(definition=<hash>, args=(…))          a call to another body
```

`sort` is a string: `'term'`, `'unit'`, `'real'`, `'instant'`, `'span'` or
`'entity'`. A sort is a string and not a constructor such as `Unit()`,
because every constructor name of the core is in the one whitelist of a
store (§2), and a core name hides a host payload's constructor of the same
name. This design adds two names to the core: `Arg` and `Call`, and the
event `Defined` in the todo schema.

Each `Arg` holds its sort, so the body alone fixes the function: its number
of parameters and the sort of each. Two bodies that differ only in their
parameters' sorts are two functions and have two hashes.

Example, the complement of section 6:

```
Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))
```

### The sorts

A parameter has one of six sorts. Each is a kind of field that a constructor
of §7 already takes, and there are no others:

| Sort | The fields that take it | Its values |
|---|---|---|
| `term` | every child: `Conj.terms`, `Gate.gate`, `Shift.term`, … | a term |
| `unit` | every number field; at `Flat.value`, `Decay.end`, `CurvePoint.value`, `Offset.delta` and `Within.p`, every value of the sort fits | a finite number in `[0, 1]` |
| `real` | every number field; `Conj.p`, `Importance.w` and `Decay.start` check their own bounds when the call expands | a finite number |
| `instant` | `Decay.end_date`, `Decay.start_date`, `After.anchor`, `Recur.anchor`, `Periodic.anchor`, `Piece.at`, `CurvePoint.at` | an instant of the years 1 to 9999 |
| `span` | `Decay.lead_up`, `Shift.delta`, `Within.window`, `After.needs`, `Periodic.period` | a span of at most 64 bits of microseconds |
| `entity` | `After.event`, `Recur.todo`, `Ref.todo` | a todo id (`TodoId`'s rule) |

A qualified reference is not an `entity` argument. A caller passes
`RefIn(store, entity)` as a `term` argument (section 5). `CurvePoint.label`
is text and not an entity, so it is a literal in the body.

Some fields have narrower bounds than their sort: `Conj.p` is in `[-32, 0]`,
`Decay.start` is at most 0.98, `Importance.w` is positive, a `Decay.lead_up`
is positive, and `Curve` points and `Piecewise` instants strictly increase.
A sort for each bound would make many sorts, and the direction asks for no
others. So the smart constructor of the field checks the bound when a call
expands (section 3).

### Positions, not names

A body refers to a parameter by its position, `Arg(index=0, …)`, and it
stores no parameter names. Two definitions that differ only in the names
that their authors gave to the parameters have one body, so they have one
hash. A person's names for the parameters belong in the definition's `note`,
apart from the body.

### What cannot be constructed

`mk_body(body)` admits a body only when each of these holds, in this order,
and its refusal states the first that fails. The parse of a `Defined` event
calls it, so a store holds no body that it refuses: a file whose print it
refuses is unread (§3), as is any print that does not parse.

1. The indices of the `Arg`s are `0 … n − 1`, each used at least once, and
   each index has one sort. A parameter that is not bound, or a gap in the
   indices, cannot occur.
2. Every `Arg` stands at a field of its sort, by the table above: a `term`
   parameter at a child, a `unit` or `real` parameter at a number field, and
   so on.
3. An entity position holds a parameter and never a literal name. `Ref`,
   `After.event` and `Recur.todo` take an `entity` parameter, and the body
   holds no `RefIn`. So a body is closed: its meaning does not depend on the
   store that reads it.

A call inside a body must also fit its callee: the right number of
arguments, each of the callee's sort. The parse cannot check this, because
the callee is another event's body. At a writer's edge, `mk_body` takes the
bodies of the prodrome and checks it, and refuses a body that calls a body
that the prodrome does not hold. At a reader's edge, an inner call that does
not fit, or whose body the reader does not hold, reads as any such call
reads (section 3).

No rule bounds the size of an expansion (decision C).

A call is built in one of two ways:

- **At a writer's edge**, `mk_call(body, args)` takes a body that the store
  holds. It refuses a call with the wrong number of arguments, an argument
  of the wrong sort, and an argument that a field's bound refuses. To check
  the bounds it expands the call once, through the memo of section 3. So a
  call that `mk_call` returns always expands.
- **At a reader's edge**, the parse reads `Call(definition='<hash>',
  args=(…))` with no body at hand, because a stored term is parsed before a
  fold collects the bodies. The parse checks only the literal form of each
  argument. Section 3 gives how a reader reads a call that does not fit.

This split follows "parse, don't validate" (AGENTS.md, style rule 2): the
writer's edge returns a call that is correct by construction, and the
reader's edge reads any stored bytes totally, with a finding where they do
not fit. The reader cannot do more, because another implementation may have
written the bytes.

### The body language as a type

A field of a term holds a value, and a field of a body holds a value or a
parameter. In Rust, the kernel's layer functor becomes generic over the
types of its fields as well as its children:

```rust
pub trait Scalars {
    type Real;
    type At;
    type Span;
    type Entity;
}
pub struct Given;                  // f64, Instant, Delta, String
pub struct Holed;                  // Hole<f64>, Hole<Instant>, Hole<Delta>, Param
pub enum Hole<T> { Lit(T), Arg(Param) }
pub struct Param(u16);             // an index; its sort is the field's

pub enum KernelF<A, S: Scalars = Given> { Flat { value: S::Real }, …, Absent }

pub enum BodyF<A> {
    Kernel(KernelF<A, Holed>),
    Ref { todo: Param },           // an entity position: a parameter, never a literal
    Call { definition: Hash, args: Vec<BodyArg<A>> },
    Arg(Param),                    // a parameter of sort `term`, at a child
}
```

`Holed::Entity` is `Param`, so the type cannot hold a literal entity name in
`After.event` or `Recur.todo`, and `BodyF::Ref` holds only a parameter. A
`BodyArg` is an argument of a call inside a body: a child, a scalar or a
parameter. Rust cannot pass a type constructor such as `Hole` as a type
parameter, so the family of field types is a trait with associated types.
The print, the parse, the JSON and the hash read every stage through the one
table in `term/src/term/schema.rs`, which gains a slot `Slot::Arg(index,
sort)`.

## 3. A call, and its meaning

### The meaning first

```
⟦Call(h, a₁ … aₙ)⟧ = ⟦bodies[h]⟧(⟦a₁⟧, …, ⟦aₙ⟧)
```

A call reads as the function of its body applied to the meanings of its
arguments. Because the body's meaning is compositional (section 2), the
substitution law holds: the body with each argument written in place of its
parameter has the same meaning,

```
⟦body[a₁ … aₙ / Arg(0) … Arg(n−1)]⟧ = ⟦body⟧ρ   where ρ(i) = ⟦aᵢ⟧
```

So expansion, which is syntax, agrees with application, which is meaning.

### One more constructor of the stored language

`Call(definition, args)` is a new constructor of the stored term language.
`definition` is the hash of a body (section 1), 64 lowercase hex characters.
`args` is a tuple in which each argument is the literal of its sort: a term,
a float, a `datetime`, a `timedelta` or a string. No stored byte of an
existing object changes, because no existing object holds a `Call` (SPEC §1,
"add kinds").

### `expand`

```
expand(term, bodies : hash → body) : Expanded
```

`expand` is a fold. At a `Call` layer, it looks up the body by its hash,
expands it, writes each expanded argument in place of its parameter, and
rebuilds each layer through its smart constructor. So a `Piecewise` that a
call brings into a piece is spliced by `mk_piecewise`, and an expanded term
is in the normal form of SPEC §7 (finding 7 of the review). Where a call
cannot expand, `expand` writes a leaf in its place:

```
Unexpanded = Undefined(hash) | Unfit(hash, why)
```

- `Undefined(hash)`: `bodies` holds no body with this hash.
- `Unfit(hash, why)`: the arguments do not fit: the wrong number, the wrong
  sort, or a value that a field's smart constructor refuses.

Linking reads an `Unexpanded` leaf as `Absent`, and it adds the finding
`Undefined` or `Unfit` at the instants at which the walk of the loops note
reaches the leaf, as it adds `Unknown` for a reference to an unknown todo.
`∅` is the identity of composition (law 18), so a call that cannot expand
changes no `Least` or `Conj` that holds it. A call in an earlier piece that
is no longer in force gives no finding, as a reference in such a piece gives
none under 0.11.0.

**`expand` is total.** A body holds the hash of each body that it calls. A
cycle `h₁ → h₂ → h₁` needs `h₁` to be the hash of an encoding that holds
`h₂`, and `h₂` the hash of an encoding that holds `h₁`: a fixed point of
SHA-256. The store relies on SHA-256 in the same way for its object names.
So the recursion of `expand` descends a DAG of bodies, and it stops. There
is no recursion in the language: a body can call only a body that exists
when it is written. A recursive group, as in issue #125's discussion of
Unison, is out of scope (section 10).

### Expand first, always

The meaning of a term with calls is the meaning of its expansion, linked
(decision B):

```
⟦t⟧ = ⟦link_entity(key, home, expand(specs), expand(stores))⟧
```

`expand(specs)` expands every function of the prodrome, and `expand(stores)`
expands every function of every member of the set of stores, each with the
bodies of its own prodrome. A call in the prodrome `G` calls the bodies of
`G`, also when another store reads `G` through a `RefIn`.

Linking reads the expanded term. So the loops note's question for each
reference, "is it read at the same instant or at a moved instant", is
answered on the expanded term. A `Shift` inside a body moves the read of its
argument, and a `Ref(todo=Arg(…))` inside a body is a reference to the
entity that the argument holds. Linking the arguments of a call before
expanding it does not give the same answer, and this note does not claim
that it does (finding 1 of the review gives three counter-examples).

### The law

**Law 100.** For every body `b` with hash `h` and every list of arguments
`a` that fits `b`: `expand(Call(h, a))` equals `expand(b[a / params])`,
where the substitution rebuilds each layer through its smart constructor.
`expand(t)` is in the normal form of `mk_piecewise`. For a term `t` with no
call that the smart constructors built, `expand(t) == t`. `expand` of an
expanded term, read as a `Term`, is that term. The readings of `Call(h, a)`
and of `expand(b[a / params])` are equal at every instant under every
environment, and their findings are equal.

### Every fold runs over the calls

The meaning is the expansion, but no reader builds it (decision C).
Evaluation and every other fold run over the term with its calls. At a call,
a fold computes the body's result for these arguments once, and keeps it
under the key `(the fold's name, the body's hash, the arguments' hashes)`,
with the instant where the fold reads one, and the digest of the environment
where the fold reads the environment. A body can read the environment
through an `After` or a `Recur` of an `entity` parameter, so a key of
fulfillment without the environment would replay a pending value after the
entity's completion. A body that uses an argument twice reads it once at
each instant, because the second read is a hit.

**Law 101.** For every term with calls and every set of bodies, each fold
over the term with its calls (fulfillment, `explain`'s values, the
breakpoints, `next_change`, the knots and findings of linking) equals the
same fold over `expand(t)`.

**The family of the review, measured.** Finding 6 gives `d0 = not`, and
`d_{k+1}(x) = d_k(d_k(x))`, a body that calls `d_k` twice. Each body is
under 200 bytes. A scratch program evaluated `d_k(Flat(0.3))` over its
calls, with a memo keyed by the body, the argument terms and the instant,
and compared each answer with the evaluation of the expansion for `k ≤ 3`:

| k | nodes of the expansion | calls computed | memo lookups | value |
|---|---|---|---|---|
| 0 | 4 | 1 | 1 | 0.7 |
| 1 | 10 | 3 | 4 | 0.3 |
| 2 | 46 | 7 | 10 | 0.3 |
| 3 | 766 | 15 | 22 | 0.3 |
| 4 | 196,606 | 31 | 46 | 0.3 |
| 5 | about 1.29·10¹⁰ | 63 | 94 | 0.3 |
| 6 | about 5.53·10¹⁹ | 127 | 190 | 0.3 |

The expansion grows as `2^(2^k)`, and the work over the calls as `2^(k+1) −
1` calls. The work does not grow with the depth `k` alone: `d_k(x)` calls
`d_{k−1}` on `x` and on `d_{k−1}(x)`, two different argument terms, so the
memo has nothing to share between them. The work is proportional to the
number of applications that the definitions make, which the definitions fix.
A memo keyed by the values of the arguments at the instant would make this
family linear in `k`, because `not(not(x))` has the value of `x`, but that
holds for this family and not in general, and it is not proposed. The first
open detail at the top of this note follows from this table.

**No reader must hold the expanded tree.** I checked each reader of today:

| Reader | Over calls |
|---|---|
| fulfillment | a call evaluates its body under its arguments, memoised |
| `explain` | a call is one node of the explanation, with its value; its parts are its arguments. A reader that wants the body's explanation asks for that call alone |
| breakpoints, series, `next_change` | folds; a call's result is a function of its body and its arguments' results, memoised |
| linking | the loops note's construction reads the knots and the reads of each function, which are folds, memoised at each call. It replaces each reference by a closed term: a reference in an argument inside the argument, and a `Ref(todo=Arg(i))` inside a body by binding the call's entity argument `i` to that entity's closed term. The closed term holds the call |
| `chain::compile` | it resolves `After` and `Recur`. A body that holds one reads an `entity` argument, so `compile` compiles the body once for each list of entity arguments, as a new body in memory with its own hash, and keeps the `term` arguments as parameters |
| `normalize` | it leaves a call in place, as it leaves a `Within` |
| print, the wasm JSON, the words | they read the syntax, with its calls |

So this note drops the cap of 65,536 nodes, and the rule on size, of its
first version.

## 4. Where definitions live and how they travel

### An event, and not a new kind of object

The first version of this note made a definition a new kind of object. The
review found three faults in that choice, and the maintainer chose the event
(decision A):

- A variant of `Envelope` in `prodrome-data` that holds a parsed body needs
  the types of `prodrome-term`, which depends on `prodrome-data`: a cycle of
  crates (finding 2).
- An object that holds no genesis collides with `Genesis = Option<Hash>`,
  where `None` already means a legacy prodrome (finding 5).
- A closure law for transfers contradicts `receive`, frontier pulls and a
  selective `accept` (finding 3).

As an event, a definition is a write like any other: it has a genesis, an
entity, deps, a policy's standing and a register. The schema that owns terms
owns it, so `prodrome-data` and every crate that does not know terms are
unchanged. A schema that has a price and is not the todo schema gains the
same event in the same way. A declared schema has no price (§6), so it has
no definitions.

### Names

A name is the entity of a `Defined` event, so the map from names to bodies
is the reading of the `definition` registers, and there is no other store of
names. A call holds the hash of its body, never the name, so a `Defined`
that gives a name a new body changes no call that was written before. A
writer that wants a todo to follow the new body writes a new call.

**What `show` prints for a call.** `show` prints the term with each call
written by name and arguments, and the canonical print stays in JSON. The
names of a body are the names whose reading holds a `Defined` of that body:

| The body's names | `show` prints |
|---|---|
| one name, `or` | `or(0.7, not(0.4))` |
| two names, `either` and `or` | `either(0.7, not(0.4))`, the least name in name order, and the line `also named: or` |
| one name in conflict: the reading of `or` holds this body and another | `or?(0.7, not(0.4))`, and the line `or: 2 definitions: 0d8901be…, 5e0c9b1d…` |
| no name now: `or` was defined as this body and later as another | `#0d8901be(0.7, not(0.4))`, and the line `0d8901be… was or until 2027-02-01` |
| no `Defined` of this body in the reading | `#0d8901be(0.7, 0.4)`, and the line `absent: definition not held: 0d8901be…` |

`#` and the first 8 characters of the hash write a body with no name.

## 5. References and 0.11.0

### References in a call's arguments

- A `term` argument can be any term, `Ref(x)` and `RefIn(store, entity)`
  included.
- An `entity` argument fills `After.event`, `Recur.todo` or `Ref.todo` in
  the body. Its value is an entity of the term's own prodrome, as the value
  of these fields always is. A qualified reference is passed as a `term`
  argument.

After expansion, every reference of a term is a reference that a writer
wrote in an argument, or a `Ref` of a body whose entity a writer gave as an
argument. Linking under 0.11.0 reads the expanded term (section 3), so a
loop that runs through a call reads absent at the instants that the loops
note gives, exactly as the same loop written without the call.

### The snapshot

A **snapshot** refers to one function by its hash. It never follows later
writes, and it never loops. It is a **call with no arguments**:

```
Call(definition='<h>', args=())
```

where `h` is the hash of a body with no parameter, and that body is the
function of the other entity as of one instant, linked in its member and
compiled against that member's environment (§7.1). Why a call, and not a new
constructor:

- A linked and compiled term holds no `Ref`, no `After` and no `Recur`, so
  it is a body with no parameter. A call with no arguments is then exactly
  "this one function".
- It reads no other store. The writer writes the body in a `Defined` event
  of its own store, and it refuses a call to a body that the store does not
  hold. So **a snapshot reads its value when the other store is absent**,
  where a `RefIn` to an absent store reads `∅`.
- A new constructor would add a third kind of variable beside `Ref` and
  `RefIn`, and every reader would handle it. A call adds nothing to the
  readers.

A `Defined` event must print, and `chain::compile` normalises its result,
which can move an instant outside the years that the grammar prints. So the
writer of a snapshot compiles without the final normalisation, or refuses a
compiled term that does not print. The hash of such a term exists (law 99);
only its event cannot be stored.

## 6. A primitive or a definition

### The rule

A construct is a **definition** when some body over the kernel reads as it
reads at every instant, under every environment, `∅` included. A construct
is a **primitive** only when no body reads as it reads.

The first version of this note gave a second case: a body that copies an
argument, nested, expands to `2^k` copies. With decision C no reader builds
the copies, and a second read of an argument is a hit in the memo, so that
case is gone. A reader of today that is exact on some constructs and samples
the rest, such as the breakpoints, is no reason for a primitive either: the
reader can learn the composition, as the breakpoints learned `Least`.

### The worked case

**The kernel has a complement.** `Gate` negates its gate: `⟦Gate(g, b)⟧ =
max(1 − ⟦g⟧, ⟦b⟧)`. With `Offset(delta=-1.0, term=t)` as the body, the body
reads 0 where `t` has a value and `∅` where `t` is `∅`, because `Offset`
takes `∅` to `∅` (SPEC §7). So

```
Gate(gate=t, body=Offset(delta=-1.0, term=t))
```

reads `1 − ⟦t⟧` where `t` has a value, and `∅` where `t` is `∅`. I checked
this with the evaluator of this repository: the reading equals `1 − x`
exactly for 101 values of `x`, and it is `∅` for `Absent`. The direction
states that the complement is a primitive that the kernel lacks. It is a
definition.

The body holds `t` twice. Two facts show that one occurrence is not enough:

- **The simplest case, by argument.** Let the body be `Gate(gate=t,
  body=B)`, where `B` does not hold `t`. If `B` reads `∅`, the `Gate` reads
  `∅` whatever `t` reads. So `B` has a value. A gate that reads `∅` is no
  gate, so at `t = ∅` the `Gate` reads `⟦B⟧`, and at `t = 1.0` it reads
  `max(0, ⟦B⟧) = ⟦B⟧` too. The complement reads `∅` at `∅` and 0 at `1.0`,
  so this body is not the complement.
- **Every small body, by search.** A scratch program enumerated the 112,945
  bodies of depth at most 3 that hold `t` once, over `Gate`, `Offset`,
  `OffsetBy`, `Conj` and `Least` of two members, and `Importance`, with the
  other leaves drawn from 0, 0.25, 0.5, 0.75, 1.0 and `Absent`. None reads
  `∅` at `∅` and `1 − x` at seven values of `x`.

With the memo of section 3, the second occurrence costs one lookup at each
instant, so it is no reason for a primitive.

**The complement's meaning.** `not(t)` reads `∅` where `t` reads `∅`, and `1
− x` where `t` reads `x`. With `∅` as the identity of composition, a
complement that read 1 or 0 at `∅` would give an unpriced claim a price.

**The first three definitions.** `not`, `or` and the claim's price are the
first three definitions. Their bodies, as `Defined` events print them:

```
Defined(name='not', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term'))), note='')

Defined(name='or', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Call(definition='<not>', args=(Conj(terms=(Call(definition='<not>', args=(Arg(index=0, sort='term'),)), Call(definition='<not>', args=(Arg(index=1, sort='term'),))), p=0.0),)), note='')

Defined(name='claim', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', body=Call(definition='<or>', args=(Flat(value=Arg(index=0, sort='unit')), Call(definition='<not>', args=(Flat(value=Arg(index=1, sort='unit')),)))), note='surety, usefulness')
```

`<not>` and `<or>` stand for the 64 hex characters of the hashes of those
bodies, by the encoding of section 1. The conformance vector of stage 3
holds the exact hashes (section 9). The note of `claim` holds the names of
its parameters for people (section 2, "Positions, not names").

`or(a, b) = not(Conj([not(a), not(b)], p=0))`, so `claim(s, u) = or(s,
not(u)) = 1 − M_0(1 − s, u)`, the issue's formula. I checked the expansion
with the evaluator of this repository:

| s | u | the expansion reads | `1 − M_0(1 − s, u)` with `Conj`'s floor |
|---|---|---|---|
| 0.7 | 0.4 | 0.6535898384862245 | the same, bit for bit |
| 0.8 | 0.4 | 0.717157287525381 | the same, bit for bit |
| 1.0 | 0.4 | 0.98 | the same; without the floor, 1.0 |

The expansion of `claim(s, u)` has 32 nodes, and it agrees with the formula
to 2.2e-16 over 441 pairs. `Conj` raises each member to at least 0.001, so
at `s = 1.0` the member `not(1.0) = 0` reads 0.001, and the claim reads `1 −
√(0.001 · u)`, not 1.0. This is the second open detail at the top of this
note. Both parameters have the sort `unit`, so neither can be `∅`. A claim
whose surety or usefulness is itself a function of time takes `term`
parameters instead, and then `or` passes over an argument that reads `∅`.

**The stored events when a claim's evidence changes.** The store `claims`
has the genesis `G`. The writer `ada` writes the three `Defined` events
once, writes a price for each claim, and writes a new price when the
evidence changes:

```
objects/<d1>.py   Change(genesis='G', deps=(), event=Defined(name='not', …))
objects/<d2>.py   Change(genesis='G', deps=(), event=Defined(name='or', …))
objects/<d3>.py   Change(genesis='G', deps=(), event=Defined(name='claim', …))
objects/<c1>.py   Change(genesis='G', deps=(<the earlier writes to claim-9>), event=SpecRevised(todo='claim-9', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', spec=Call(definition='<claim>', args=(0.7, 0.4)), note=''))
```

Each `Defined` is the first write to its name, so its deps are empty. New
evidence moves the surety to 0.8. That is one write, the same body with new
arguments:

```
objects/<c2>.py   Change(genesis='G', deps=('<c1>',), event=SpecRevised(todo='claim-9', at=datetime(2027, 2, 1, 9, 0, 0), actor='ada', spec=Call(definition='<claim>', args=(0.8, 0.4)), note=''))
```

`claim-9` reads `0.6535898384862245` from 4 January and `0.717157287525381`
from 1 February. No definition is written again.

**An item priced at the least of three claims in another store.** The store
`items` writes one event, and it never writes again for this price:

```
Change(genesis='H', deps=(), event=SpecRevised(todo='item-3', at=datetime(2027, 1, 5, 9, 0, 0), actor='ada', spec=Least(terms=(RefIn(store='G', entity='claim-1'), RefIn(store='G', entity='claim-4'), RefIn(store='G', entity='claim-9'))), note=''))
```

A reader that holds both stores expands the functions of `G` with the bodies
of `G`, links each `RefIn` in `G`, and reads the least of the three claims
at each instant. The store `items` holds no call, so it needs no `Defined`.
When `claim-9`'s evidence changes, the store `claims` gets one change, and
`items` gets none. A reader that holds only `items` reads `∅` for the three
references, by §7.2. Today an application computes each price outside the
store, writes it as a constant, and writes it again in both stores when a
claim moves.

### Which of the 17 constructors would be definitions today

I applied the rule to each constructor of `TermF`. A body has a fixed number
of arguments and does no arithmetic on its arguments: it cannot compute
`end_date − lead_up`, and it cannot take a list of any length.

| Constructor | Definition? | Why |
|---|---|---|
| `Flat`, `Curve`, `Absent` | no | leaves; no body without them |
| `Decay` | no | its window starts at `end_date − lead_up`, and a body cannot compute an instant from two arguments; `start_date` may be `None`, and no sort is optional |
| `Conj`, `Least` | no | they take a list of any length. `Least` of two values is `not(Gate(a, not(b)))`, but that reads `∅` where `b` is `∅`, and `Least` reads `a` there |
| `Offset` | no | `OffsetBy(Flat(δ), t)` reads as `Offset(δ, t)` only for `δ ≥ 0`, because `Flat` takes no negative value |
| `OffsetBy` | no | it is `1 − (1 − x)(1 − d)`; a product is not in the kernel, and `Conj` with `Importance` writes it only with the 0.001 floor and the wrong `∅` |
| `Gate`, `Shift`, `Within`, `Importance`, `Periodic`, `Piecewise` | no | each reads its children in a way that no other constructor does |
| `After`, `Recur` | no | they read the environment |
| `Ref` (`Ref` and `RefIn`) | no | variables, bound by linking |

So no constructor of today would be a definition. Two come close and fail on
part of their domain: `Offset` for negative offsets, and `Least` at `∅`.
What the library already writes as a composition is `checklist(own, n)`,
which is a function in `term/src/fpl/construct.rs` and not a constructor.

**What "move" could mean.** A stored constructor is never removed, because
stored objects hold it. "Move" could only mean that the library's own
writers stop writing the constructor and write a call instead, while every
reader keeps reading both. No constructor qualifies, so nothing moves.
`checklist` could move later: `flatten` would write a call to a `checklist`
body. That changes the print of every todo function that `flatten` computes,
so it changes the frozen view vectors, and it is not proposed.

## 7. Shaping the kernel: measure first

### How I measured

- **Matches** were counted with `grep` and `awk` over the tree at commit
  `893a86d` (`main`), counting the lines that name `TermF::` in each
  function.
- **The prototype** is a throw-away cargo workspace in a scratch directory:
  a proc-macro of 48 lines, a crate `shaped` with three constructs as their
  own types, and a crate `mono` with the same three constructs as one enum
  with a match in each function. A benchmark checks that the two give the
  same print, hash and value for 200 generated terms, then times them.
- **Wasm size** comes from `cargo build --release --target
  wasm32-unknown-unknown` of each prototype crate inside `nix develop`, with
  `opt-level = "s"`, LTO and one codegen unit.
- **The hash measure, the complement and the claim** are a scratch program
  that depends on `prodrome-fpl`, `prodrome-term`, `prodrome-data` and
  `prodrome-memo` by path and reads only generated terms.
- **The family `d0 … d6` and the search for a complement** are two Python
  programs that implement the meaning of `Flat`, `Gate`, `Offset`,
  `OffsetBy`, `Conj`, `Least` and `Importance` from SPEC §7, at one instant.
  The first checks its values against the evaluation of the expansion.
- **The public face** comes from `scripts/face.py` over the rustdoc JSON of
  `prodrome-term` and `prodrome-fpl`, as `docs/design-core-face.md`
  describes.

### The places that match on `TermF` today

| Crate | Lines that name `TermF::` | Files |
|---|---|---|
| `term` | 90 | 4 (`functor.rs`, `schema.rs`, `normalize.rs`, `construct.rs`) |
| `fpl` | 74 | 4 (`fpl.rs`, `breaks.rs`, `observe.rs`, `chain.rs`) |
| `core` (tests) | 19 | 2 (`fpl_laws.rs`, `chain.rs`) |
| every other crate | 0 | 0 |

The functions that list every constructor:

| Function | File | What it is |
|---|---|---|
| `TermF::traverse` | `term/src/term/functor.rs` | the functor; `map`, `cata`, `try_cata`, `para` derive from it |
| `TermF::kind` | `term/src/term/functor.rs` | the wasm JSON's kind tag |
| `schema::fields` | `term/src/term/schema.rs` | the one field table: print, JSON, explain's notes |
| `schema::builders` | `term/src/term/schema.rs` | the parse of the print and of the JSON, by name, through `mk_*` |
| `normalize` | `term/src/term/normalize.rs` | the normal form |
| `eval` | `fpl/src/fpl.rs` | fulfillment |
| `explain` | `fpl/src/fpl.rs` | the explanation |
| `local` | `fpl/src/breaks.rs` | breakpoints (with a `_ =>` arm for the sampled rest) |
| `range` | `fpl/src/observe.rs` | the enclosure of `next_change` |

Other functions over terms name only some constructors: `chain::resolve`
(`After`, `Recur`), `fpl::linked` (`Ref`, `Piecewise`), `is_closed`,
`holds_absent`, `opened`. The wasm JSON (`wasm/exports/src/json.rs`) has no
match of its own: it reads `schema::fields` and `schema::build`. The words
are in Typst, `typst/lib.typ`, in two functions keyed by the kind string,
`_says` and `_parts`. **`_says` has no case for `least` or `refIn`**, so the
words of an explanation are empty for those two nodes today. The conformance
generators (`core/examples/generate_absent_vectors.rs`,
`generate_view_vectors.rs`) draw from the shared generators in
`core/tests/common/terms.rs`, which call 23 smart constructors.

**The last constructors that were added.** `Least` was the last new variant
of `TermF`, in commit `5646732` ("Add Least, the minimum over the members
that have a value"). Its pull request, #10, touched 20 files, because it
also added the objects `Genesis`, `Change` and `Snapshot`. `RefIn` was the
last new stored constructor, in commit `7c00904`, as a second field of the
variant `Ref`. The lists below give the paths as they were at each commit.
Most of these files have since moved to the crates `term`, `fpl` and
`wasm/exports`.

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

Neither commit touched `typst/lib.typ`. So a new constructor today touches
the nine functions above, the generators, the Typst words and the SPEC.

### The prototype: three constructs as their own types

The prototype has `Flat`, `Conj` and `Shift` as three structs, generic in
the child type, and two traits for two functions over terms, evaluate and
print. A derive writes the collecting type's impls:

```rust
#[derive(Language)]
pub enum Layer<A> { Flat(Flat), Conj(Conj<A>), Shift(Shift<A>) }
pub struct Term(pub Box<Layer<Term>>);
```

What Rust needed:

- **A third trait.** The hash and every fold need the functor, so the
  prototype has `Functor` beside `Eval` and `Print`. Rust has no
  higher-kinded types, so the functor expresses "the same construct at
  another child type" with a generic associated type, `type Of<B>`, and each
  construct writes `type Of<B> = Conj<B>`.
- **A lifetime bound.** `traverse` lends its children, as `TermF::traverse`
  does, and the compiler refused it until the trait and each impl carried
  `where A: 'a`.
- **Open recursion for evaluation.** Evaluation is not a fold over values:
  `Shift` reads its child at another instant. So `Eval::eval` takes the
  evaluator of the children as an argument, `child: &mut impl FnMut(&A,
  Instant) -> Option<f64>`, and `Term::eval` passes itself as that argument.
  For the same reason, `fpl::eval` recurses by hand and does not call
  `cata`.
- **The derive refuses generic types today.** `derive/src/lib.rs` refuses "a
  generic type", so the collecting type needs a derive of its own or an
  extension. The prototype's derive is 48 lines: one match per trait, each
  arm a call to the variant's construct.
- **The lines.** For three constructs, `shaped` has 89 lines of code (not
  counting blank lines, comments and the generator) and the derive 48;
  `mono` has 48. Each construct costs three impl blocks, about 15 lines,
  where `mono` costs one arm in each of three matches, about 6 lines.

**Dispatch.** No `dyn` appears. The derive writes a `match`, and each arm
calls a function that the compiler specialises to its types
(monomorphisation), so evaluation has no dynamic dispatch.

**Speed.** Over 200 generated terms of depth 12 at 200 instants, the best of
15 runs was 9.63 to 9.69 ms for `shaped` and 9.53 to 9.77 ms for `mono`, in
three runs of the benchmark: equal within the noise. Hashing every subterm
took 3.6 ms for each.

**Wasm size.** `shaped.wasm` is 96,049 bytes and `mono.wasm` is 94,388
bytes: 1,661 bytes, or 1.8 %, more for three constructs. For scale, the
module that the flake builds, `prodrome_wasm.wasm` in the profile
`wasm-release` before `wasm-opt`, is 1,666,048 bytes.

**The public face.** `scripts/face.py` counts 3,731 tokens for
`prodrome-term` (224 items) and 4,063 for `prodrome-fpl`. One struct per
construct, a variant per construct in the collecting type, and the traits
add about 37 public items to `prodrome-term`, and every unit that depends on
it reads them.

### The choice, by the bar

The bar: a new construct touches fewer places, no unit's reading set grows,
and nothing that a reader does today gets slower.

**Shaping every construct (17 types, a trait per function, a derived
language).**

- *Fewer places:* yes. A new construct is one file and one line in the
  language.
- *No reading set grows:* no. The evaluator is one function of about 80
  lines in `fpl/src/fpl.rs`. Shaped, it is 17 impls in 17 files, and a
  person who changes the evaluator reads all of them. The face of
  `prodrome-term` grows by about 37 items.
- *Nothing slower:* yes, measured.

It fails the bar.

**Shaping the stages (a few small functors, not seventeen).** Split `TermF`
by what each stage of a term may hold, and keep the constructs as variants
of one kernel functor:

```rust
pub enum KernelF<A, S: Scalars = Given> { Flat { … }, …, Absent }    // 16 constructs
pub enum TermF<A>     { Kernel(KernelF<A>), Ref { store, entity }, Call { definition, args } }
pub enum BodyF<A>     { Kernel(KernelF<A, Holed>), Ref { todo: Param }, Call { … }, Arg(Param) }
pub enum ExpandedF<A> { Kernel(KernelF<A>), Ref { store, entity }, Unexpanded(Unexpanded) }
pub enum ClosedF<A>   { Kernel(KernelF<A>), Call { definition, args } }

pub struct Term(Box<TermF<Term>>);             // authored: what a store holds
pub struct Body(Box<BodyF<Body>>);             // what a `Defined` event holds
pub struct Expanded(Box<ExpandedF<Expanded>>); // the meaning: no call
pub struct Closed(Box<ClosedF<Closed>>);       // after `link`: no reference; calls stay
pub struct Hashed<F> { hash: Hash, layer: Box<F> }   // Cofree F Hash, over any stage
```

The calls of a closed term have closed arguments, and the entity arguments
that a body reads with `Ref` are bound to closed terms (section 3). The hash
is one fold through the field table, so it serves every stage, and `Hashed`
annotates any of them.

- *Fewer places:* yes for a construct of a stage. `Ref` and `Unexpanded`
  touch only the stages that hold them, and a new kernel construct touches
  the same nine places as today: no more. `Call` touches the folds over
  `Closed`, because decision C runs them over calls, under either choice.
- *No reading set grows:* yes. `eval` reads `ClosedF`, whose only variant
  beyond the kernel is `Call`, which it really evaluates; the `unreachable!`
  for `Ref` in `fpl::eval` goes away (AGENTS.md, rule 3). The body language
  needs `KernelF` to be generic over its fields under every choice, and the
  split is where that parameter is added once.
- *Nothing slower:* yes. `link` rebuilds the tree into `Closed`. Today
  `link_in` already clones the whole term when it is closed
  (`Closed::of(term.clone())` in `fpl/src/fpl.rs`), so the rebuild costs the
  allocation that the clone costs today.

**Recommendation: shape before definitions, and shape only the stages.**
Split `TermF` into the kernel and the stages first, with no stored byte and
no reading changed, and add `Call`, `Body` and `Expanded` after. Do not give
each construct its own type: by the measures above, that costs every reader
of the evaluator more than it saves a writer of a construct. If the kernel
later grows by several primitives, measure again.

**The stages under each choice:**

| Stage | Shape before (recommended) | Shape after | Not at all |
|---|---|---|---|
| authored, with references and calls | `Term` = `Fix TermF` | `Term` with a `Call` variant | `Term` with a `Call` variant |
| body | `Body` = `Fix BodyF` | a second copy of the term functor with holes | the same as "after" |
| expanded, the meaning | `Expanded`, its own type | a newtype over `Term`, with a check | a `Term`, with the rule only in a doc comment |
| linked, no reference | `Closed` = `Fix ClosedF` | `Closed`, a newtype with a check, as today | `Closed`, as today |
| hashed | `Hashed<F>` = `Cofree F Hash` | the same, over the one `TermF` | the same, over the one `TermF` |

## 8. The command line and the wire

### The smallest words

```
prodrome define <NAME> '<a body>'             writes Defined(name, at, actor, body); prints the body's hash
prodrome add <ID> --call <NAME|HASH> --arg <V> …
prodrome revise <ID> --call <NAME|HASH> --arg <V> …
```

- `define` reads the body in the literal grammar of section 2, admits it
  through `mk_body` with the bodies of the store, writes one `Defined`
  event, and prints the hash. The event gives the body its name, so the
  command line needs no other word for names.
- `--call` joins the price group, so clap refuses it with `--priority` or
  `--deadline`, and with `--as` once the design of references is built. A
  name reads the body that the name's register reads under the command's
  policy; a name in conflict is refused, and the refusal lists the hashes.
  The call holds the hash, so a later `define` of the name changes no call.
- Each `--arg` is read by the sort of its parameter: a number for `unit` and
  `real`; an ISO date for `instant`; a number of days with `d` or hours with
  `h` for `span`; a todo id for `entity`. For `term`, a number writes
  `Flat`, a todo id writes `Ref`, and `<store>/<todo>` writes `RefIn`, by
  the rules of `docs/design-cli-references.md`. The command line builds the
  call with `mk_call`, so a wrong count, sort or value is refused before any
  write.

The worked case, in words:

```console
$ prodrome define not "Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))"
<the hash of not>
$ prodrome define or "Call(definition='<the hash of not>', args=(…))"
<the hash of or>
$ prodrome define claim "Call(definition='<the hash of or>', args=(…))"
<the hash of claim>
$ prodrome revise claim-9 --call claim --arg 0.7 --arg 0.4
```

### What `list --json` and `show --json` carry

Each row has every key that it has under 0.11.0. `spec` stays the canonical
print, so it holds `Call(definition='…', args=(…))`. A `Key::Name` entity is
never a row. Each row gains one key, and the loops note's key holds more
findings:

- `"calls"`: for each body that the row's function calls, at any depth, its
  hash, with its names and whether the store holds it: `{"<hash>": {"names":
  ["claim"], "held": true}}`. `{}` where the function calls nothing.
- `"findings"`, the key of the loops note (commit `9973002`), also holds the
  findings `Undefined` and `Unfit` in force at the row's instant, as text:
  `definition not held: <hash>` and `call does not fit: <hash>: <why>`.

The answer of `list --json` gains one key beside its rows, `"definitions"`:
each name, with the hashes that its register reads. A program then reads the
names without a second store.

`prodrome-wire` is a published crate. Its next version after 0.11.0 adds
`"calls"` and `"definitions"`, and `json_entry` takes the names as a second
argument. In a 0.x crate, a changed signature is a minor version: the
version of the stage that adds the words (section 11). The JSON is a
superset of the JSON of 0.11.0, so a program that reads 0.11.0's keys reads
the new JSON.

## 9. Laws and vectors

The loops note adds laws 93 to 98. This note's laws take the next numbers,
99 to 104. If the numbers of the loops note change when it lands, these move
with them.

| Law | Statement | Generator | Kind |
|---|---|---|---|
| 99, the hash | `hash` is total; `a == b` implies equal hashes; equal hashes imply `a == b` for terms with no `nan`; `hash ∘ parse ∘ print = hash` | `a_term()` of `core/tests/common/terms.rs`, extended to draw `-0.0`, a member list in two orders, and instants and spans with nanoseconds, and the terms of law 92 in `core/tests/all/total.rs` whose instants leave the printable years | one value of a small shape: default count |
| 100, expand | a call expands to its body with the arguments in place, rebuilt through the smart constructors; an expanded term is in normal form; `expand` is the identity on a term with no call that the smart constructors built, and on an expanded term; the readings and findings are equal | a new `a_bodies()`: a DAG of bodies over `a_term()` with `Arg` leaves of fitting sorts, `Ref` of entity parameters and inner calls, and calls with fitting arguments, among them bodies that hold a `Piecewise` | one value: default count |
| 101, folds over calls | every fold over a term with its calls equals the fold over its expansion | `a_bodies()`, and the family `d0 … d4` | one value: default count |
| 102, writers and readers | in a store that only appends and syncs wrote, every call's body is held; a receipt of a call whose body is not held reads `∅` with `Undefined`, and every other row reads as before; a later `Defined` of that body changes the earlier readings of that call and of nothing else (the exception to law 2); two replicas that hold one object set read every call alike | the script law's machine (law 68), extended with `Defined` and with an append of a call, and two replicas that diverge and join | a sequence: run once at 20,000 cases before the code is ready, and keep a failing seed in the regressions file |
| 103, admission | `mk_body` admits exactly the bodies whose `Arg` indices are `0 … n − 1` with one sort each, every `Arg` at a field of its sort, and no literal entity name | `a_bodies()` and a mutation of one field of a body | one value: default count |
| 104, the snapshot | a snapshot's reading at every instant does not change under any later write to the entity that it was taken from, and it reads its value when the other store is absent | the view generator `a_log`, a snapshot taken at a drawn instant, then more writes | a sequence: 20,000 cases once, as law 102 |

**Conformance vectors.** One new file in `conformance/`, define.py, written
by hand from the laws, as `conformance/link.py` is. It holds the three
bodies of section 6 with their exact prints and hashes in the encoding of
section 1; the encoding and hash of a few terms, one of them with an instant
in the year 10000; calls with their expanded prints and readings at a few
instants; a call whose body the vector does not hold, reading `∅` with
`Undefined`; and a call with a wrong sort, reading `∅` with `Unfit`. The
vector vocabulary (§2) gains `Defines` and `DefineCase`. **No existing
vector changes because of this note.** The change of the frozen vectors in
0.11.0 is the loops note's.

## 10. Not in scope

- **Parameters that are functions.** A sort `term → term` would make a
  definition of a higher order. The sorts are a closed list of strings, so a
  later sort is one more string, and no stored body changes.
- **Recursion.** A body holds only hashes of bodies that exist, so no body
  can call itself. A later group of mutually recursive bodies, guarded by a
  shift into the past as issue #125 describes, would be a new construct of
  the body language, with its own law.
- **Opaque code as a primitive.** A body is syntax over the kernel, so every
  reader can read it. A primitive of opaque code would be a new construct of
  the kernel with its own readers, and the rule of section 6 would decide
  it.
- **Definitions for a schema's fold or a page's step.** A definition here
  means a price. The event of another schema can carry another body
  language, and the hash of section 1 serves any layer functor.

## 11. Stages

Each stage is one pull request that leaves the tree releasable. Every stage
comes after 0.11.0.

| Stage | What it adds | Stored bytes and readings | Version |
|---|---|---|---|
| 1. The hash | the encoding of section 1, `Term::hash`, cached by object name through `memo`; law 99 | no change | 0.12.0 |
| 2. The stages | `KernelF` generic over its fields, `TermF` as the kernel plus `Ref`, `Closed` as the kernel's fixed point; `eval` loses its `unreachable!` | no change; the API of `prodrome-term` and `prodrome-fpl` breaks | 0.12.0 |
| 3. Definitions and calls | the event `Defined`, the todo schema's key as a sum, the body language and `Body`, `mk_body`, the term `Call`, `mk_call`, `expand` and `Expanded`, `Call` in `Closed`, every fold over calls with its memo, the writer's refusal, the findings `Undefined` and `Unfit`; laws 100 to 103; the vector define.py in `conformance/`; SPEC §4, §6, §7 and §9, law 2's exception included | new constructors and a new event only; no existing byte or reading changes | 0.13.0 |
| 4. The words | `define` and `--call`, `show`'s names, the keys `"calls"` and `"definitions"` of `prodrome-wire`, the findings in `"findings"` | no change | 0.14.0 |
| 5. The snapshot | the call with no arguments to a compiled function, its words, law 104 | new events only | 0.14.0 or later |

The first open detail at the top of this note, a bound on a reader's work,
is decided in stage 3, which first runs folds over calls.

**Stage 3 first lets the worked case drop its outside computation.** From
stage 3, an application writes the three `Defined` events once through the
Rust API, writes `Call(<claim>, (s, u))` for each claim, and writes nothing
for an item that follows its claims by `RefIn`, which 0.11.0 makes safe. The
claim's price uses the complement of section 6 and needs no new primitive.
Stage 4 gives the same to a person at the command line.
