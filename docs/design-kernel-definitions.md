# Design: definitions by hash over a small kernel

This note was written before any of its code. It answers issue
[#127](https://github.com/fulfilium/prodrome/issues/127), which sets the
direction. It follows issue
[#125](https://github.com/fulfilium/prodrome/issues/125), whose decision is
fixed: a loop of references reads absent at the instants where the pieces in
force form it, in version 0.11.0. A separate note, design-loops-heal.md in
pull request #128, designs that change. That pull request opened while this
note was being written. This note follows it: `link` becomes total and
returns a closed term with its **findings**, the loops and unknown todos in
force at each instant, and the wire gains the key `"loop"`. Where the two
notes differ about linking, the loops note is right. For what was
implemented, see `SPEC.md` and `CHANGELOG.md`.

## Questions for the maintainer

The direction holds three statements that the code does not support as
written. For each, this note gives the counter-example, proposes the
smallest change, and continues with that change. A reviewer can overrule
each choice.

**Q1. The kernel can already write the complement.** The direction states
"the complement is a primitive the kernel lacks (`Conj` is the power mean;
nothing negates)". `Gate` negates its gate: `⟦Gate(g, b)⟧ = max(1 − ⟦g⟧,
⟦b⟧)`. With `Offset(delta=-1.0, term=t)` as the body, the body reads 0 where
`t` has a value and `∅` where `t` is `∅`, because `Offset` takes `∅` to `∅`
(SPEC §7). So

```
Gate(gate=t, body=Offset(delta=-1.0, term=t))
```

reads `1 − ⟦t⟧` where `t` has a value, and `∅` where `t` is `∅`. I checked
this with the evaluator of this repository (section 6): the reading equals
`1 − x` exactly for 101 values of `x`, and it is `∅` for `Absent`. The
claim's price `1 − M_0(1 − s, u)` built from it equals the formula to
2.2e-16 over 441 pairs.

The complement is therefore a definition and not a missing meaning. But
every body that reads as the complement appears to hold its argument at
least twice (section 6 gives an argument and a search), so `k` nested
complements expand to `2^k` copies of the argument. The proposed rule in
section 6 makes a construct a primitive when every body for it copies an
argument and the construct nests. Under that rule `Not` is still a
primitive, for its size and not for its meaning. **Smallest change:**
replace the reason in the direction. The stages in section 11 do not need
`Not` to remove the worked case's outside computation, so `Not` is a
separate, optional stage that the maintainer can take or leave.

**Q2. An expansion can be exponential in the size of the definitions.** The
direction states "every call expands to a plain kernel term, so every reader
that exists keeps working". That is true for the meaning. It is not true for
the size: a definition that uses a parameter twice, called inside a
definition that does the same, `k` levels deep, expands to `2^k` copies. A
term is a tree of boxes (`Term(Box<TermF<Term>>)`), so every reader of today
walks every copy. **Smallest change:** a bound. A definition records the
size of its expansion as a function of its arguments' sizes, which a program
computes from the definition and its callees in one pass. A writer refuses a
call whose expansion holds more than 65,536 nodes, and a reader reads such a
call as `∅` with the reason "too large" (section 3). The number is a
proposal.

**Q3. A definition cannot have a genesis.** The direction stores a
definition "as an object named by its hash", so that one definition has one
name in every store. SPEC §3 states that every object has exactly one
genesis. An object that holds a genesis has a different name in each
prodrome, so a definition must hold none. **Smallest change:** SPEC §3 then
reads "every object except a `Definition` has exactly one genesis", and a
definition is in no prodrome: no fold reads it, and no per-genesis reading
counts it (section 4).

## Words in this note

- A **term** is a value of `Term`, the fixed point of the layer functor
  `TermF` (SPEC §7). A **layer** is one constructor of a term with its
  fields, where each child is a value of a type parameter `A`.
- A **construct** is one constructor of `TermF`, such as `Gate`. The
  **kernel** is the set of constructs that a reader evaluates directly.
- A **fold** is a function that computes a value at each layer from the
  layer's own fields and the values of its children. `Term::cata` is the
  fold of this crate.
- A **definition** is a list of parameter sorts and a body. A **call** is
  the hash of a definition and a list of arguments. A **sort** is the kind
  of value that a parameter takes (section 2).
- To **expand** a term is to replace each call with the body of its
  definition, with the arguments in place of the parameters.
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

- `own(layer)` is the canonical print (SPEC §2) of the layer in which each
  child position holds `None`. For example, the layer `Conj(terms=(a, b),
  p=-4.0)` gives the bytes `Conj(terms=(None, None), p=-4.0)`, and a
  `Piecewise` with one piece gives `Piecewise(head=None,
  pieces=(Piece(at=datetime(2027, 1, 1, 0, 0, 0), term=None),))`. These
  bytes are never parsed. They hold the constructor, every field that is not
  a child, and the number and place of the children.
- `memo::name` is the existing function in `memo/src/lib.rs`. It hashes the
  length of `own`, then `own`, then each child's name, with SHA-256
  (`Hash::of_bytes`). The length prefix and the fixed width of a name make
  the encoding injective, so two different layers give two different byte
  strings.
- "In declaration order" is the order of `TermF::traverse`, which is the
  order in which `schema::fields` lists the children. One table gives the
  order to the print, the parse, the JSON and the hash.

The alternative is `sha256(print(term))`, the rule that gives an object its
name (SPEC §3). I chose the layer form for three reasons:

1. **One pass hashes every subterm.** A memo keyed by hash needs the hash of
   each node. The layer form computes all of them in one fold, in time
   proportional to the size of the term. The whole-print form prints each
   subterm again for each node above it. I measured the bytes on generated
   data (section 1, "What a memo saves"): for the 200 linked functions of
   the smallest run, the whole-print form printed 273,616 bytes, about five
   times the 50,728 bytes of their stored print.
2. **The fold of the memo crate needs it.** `memo::Tree` requires that "the
   name must cover the node: its own content and its children's names, in
   order, as `memo::name` makes one". The layer hash is that name, so
   `memo::fold` (design §6.2, laws 51 to 58) memoises every fold over terms
   with no new code.
3. **An object name and a term hash do not mix.** A term is not an object.
   The name of a `Definition` object is the hash of the print of the whole
   object (§3), and a call holds that object name (section 2). The term hash
   is a value that only memos use. It is never stored, and it is never
   compared with an object name.

### What is canonical

The hash is a function of the canonical print, so it inherits the print's
rules (SPEC §2, law 1):

- **Floats** print as the shortest text that reads back to the same float,
  and `inf` and `nan` cannot be stored. A term parsed from `Flat(value=1)`
  holds `1.0` and prints `Flat(value=1.0)`, so the hash is the hash of the
  canonical form and not of the bytes that a person typed.
- **Instants** print as `datetime(Y, M, D, h, m, s)` with microseconds only
  when they are not zero, and spans print as `timedelta(...)` with only the
  parts that are not zero. A term holds only instants of the years 1 to 9999
  and spans that fit in 64 bits of microseconds (law 92), so every term that
  a smart constructor builds prints.
- **The order of fields** is the declared order. A constructor call prints
  every field, in that order, in keyword form. `Decay(start_date=None)`
  prints `None` and not nothing, so a field that is left out and a field
  that is `None` give one print.
- **The order of members is the term's own.** `Conj` and `Least` keep their
  members in the order that their writer gave. `Least([a, b])` and
  `Least([b, a])` read the same but print, and hash, differently. This is
  correct: the hash identifies syntax. A writer that wants one hash for one
  set sorts the members, as the design of the command line's `--as` proposes
  (`docs/design-cli-references.md`, section 2, rule 2).

### The law, and what "equal" is

**Law 99.** For all terms `a` and `b`: `print(a) == print(b)` implies
`hash(a) == hash(b)`. The converse holds except for a collision of SHA-256.
And `hash(parse(print(t))) == hash(t)` for every term `t`.

"Equal" is equality of canonical prints. It is not Rust's `PartialEq` on
`Term`. The two differ on one value: `mk_flat(-0.0)` is admitted, prints
`Flat(value=-0.0)`, and equals `Flat(value=0.0)` under `PartialEq`, because
`-0.0 == 0.0` for `f64`. I checked this with the code (section 7, "How I
measured"). The two terms read the same at every instant, but they are two
stored prints, so they have two hashes. A stored object that holds `-0.0`
must keep its print (law 1), so the smart constructors cannot map `-0.0` to
`0.0`. The test of law 99 draws `-0.0` on purpose.

### Computed, never stored: where the memo lives

No object holds a term hash. A program computes a hash when it needs it, and
it may keep the hash in a cache (SPEC §6, "A cache is a tabulation of a pure
function"). A term in a stored event is a pure function of the event's
object, so the cache key is `(the name of the layer-hash fold, the object
name)`, and the value is the hash. Memory or a cache file holds it, through
the existing `memo::Holder` (laws 51 to 58). A second process reads the
hashes that the first computed.

A fold over a term then caches its result under `(the fold's name, the term
hash)`. Which folds this serves:

| Fold | Key | Why |
|---|---|---|
| print, parse, the wasm JSON, the words | term hash | a function of the syntax alone |
| expand (section 3) | term hash, with the names of the definitions that it calls in the fold's name | the definitions are objects, and their names are hashes |
| breakpoints and series of a closed, compiled term | term hash | a compiled term reads no environment (§7.1) |
| fulfillment at an instant | term hash and the instant, and the environment's digest | a term reads `now` and the environment |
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
   evaluations of its subterm), and a term argument that a definition uses
   twice (section 6). It does not pay for one evaluation at one instant.

## 2. A definition, as an object

### The meaning first

A definition with parameters of sorts `σ₁ … σₙ` means a function from `n`
arguments to the meaning of a term:

```
⟦Definition(params, body)⟧ : ⟦σ₁⟧ × … × ⟦σₙ⟧ → (Instant × Env → [0, 1] ∪ {∅})
⟦Definition(params, body)⟧(v₁, …, vₙ) = ⟦body⟧ρ   where ρ(i) = vᵢ
```

For a parameter of sort `term`, the argument `vᵢ` is itself a function of
the instant and the environment. So a definition with a term parameter is a
function from functions of time to a function of time, and the body can read
its argument at another instant, as `Shift` and `Within` do. Every construct
of FPL is compositional in this sense: the meaning of a layer is a function
of the meanings of its children as functions of time. This is why the
substitution law of section 3 holds.

### The literal grammar

A definition is one object of the §2 grammar:

```
Definition(params=(<sort>, …), body=<body>)
```

- `params` is a tuple of sort names, as strings: `'term'`, `'unit'`,
  `'real'`, `'instant'`, `'span'` and `'entity'`. The sorts are strings and
  not constructor calls such as `Unit()`, because every constructor name of
  the core is in the one whitelist of a store (§2), and a core name hides a
  host payload's constructor of the same name. This design adds three names
  to the core: `Definition`, `Call` and `Arg`.
- `body` is a term of the body language: the term vocabulary of §7, plus
  `Arg(index=<i>)` at any position whose sort fits parameter `i`, plus
  `Call(...)`.

Example, the complement of section 6:

```
Definition(params=('term',), body=Gate(gate=Arg(index=0), body=Offset(delta=-1.0, term=Arg(index=0))))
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
is text and not an entity, so it is a literal in the body and never a
parameter.

Some fields have narrower bounds than their sort: `Conj.p` is in `[-32, 0]`,
`Decay.start` is at most 0.98, `Importance.w` is positive, a `Decay.lead_up`
is positive, and `Curve` points and `Piecewise` instants strictly increase.
A sort for each bound would make many sorts, and the direction asks for no
others. So the smart constructor of the field checks the bound when a call
expands (section 3).

### Positions, not names

A body refers to a parameter by its position, `Arg(index=0)`, and a
definition stores no parameter names. Two definitions that differ only in
the names that their authors gave to the parameters have one print, so they
have one name. A person's names for the parameters belong with the name of
the definition (section 4), apart from the stored syntax, as names of the
definition itself are.

### What cannot be constructed

`mk_definition(params, body)` admits a definition only when each of these
holds, in this order, and its refusal states the first that fails. The parse
of a `Definition` calls it. So no history holds a definition that it
refuses: a file whose print it refuses is unread (§3), as is any print that
does not parse.

1. Every `Arg(index=i)` has `i < len(params)`. A parameter that is not bound
   cannot occur.
2. Every `Arg(index=i)` stands where its parameter's sort fits: a `term`
   parameter at a child position, a `unit` or `real` parameter at a number
   field, and so on, by the table above.
3. The body holds no entity name. `Ref`, `After.event` and `Recur.todo` take
   an `entity` argument and never a literal, and the body holds no `RefIn`.
   So a definition is closed: its meaning does not depend on the store that
   reads it.
4. The size of the expansion, as a function of the arguments' sizes, is
   below the bound of Q2 for arguments of size one.

A call inside a body must also fit its callee. The parse cannot check this,
because the callee is another object. At a writer's edge, `mk_definition`
takes the callees and checks it. At a reader's edge, a body whose inner call
does not fit expands as any call that does not fit: to `∅`, with the reason
`Unfit` (section 3).

A call is built in one of two ways:

- **At a writer's edge**, `mk_call(definition, args)` takes the definition
  that the writer holds. It refuses a call with the wrong number of
  arguments, an argument of the wrong sort, an argument that a field's bound
  refuses when the call expands, and a call whose expansion is too large. To
  check the bounds it expands the call once. So a call that `mk_call`
  returns always expands.
- **At a reader's edge**, the parse reads `Call(definition='<hash>',
  args=(…))` with no definition at hand, because a stored term is parsed
  before any other object is looked up. The parse checks only the literal
  form of each argument. The reading of section 3 handles a call that does
  not fit.

This split follows "parse, don't validate" (AGENTS.md, style rule 2): the
writer's edge returns a call that is correct by construction, and the
reader's edge reads any stored bytes totally, with a reason where they do
not fit. The reader cannot do more, because another implementation may have
written the bytes.

### The body language as a type

A body is not a `Term`. A field of a term holds a value, and a field of a
body holds a value or a parameter. In Rust, the layer functor becomes
generic over the types of its fields as well as its children:

```rust
pub trait Scalars {
    type Real;
    type At;
    type Span;
    type Entity;
}
pub struct Given;                  // f64, Instant, Delta, String
pub struct Holed;                  // Hole<f64>, Hole<Instant>, …
pub enum Hole<T> { Lit(T), Arg(u16) }

pub enum KernelF<A, S: Scalars = Given> { Flat { value: S::Real }, … }
```

Rust cannot pass a type constructor such as `Hole` as a type parameter, so
the family of field types is a trait with associated types. A stored term
uses `Given`, and a body uses `Holed`. A child position of a body that holds
a parameter is the child `Arg`, so `A` for a body is itself a sum of a body
and a parameter. The print, the parse, the JSON and the hash read both
through the one table in `term/src/term/schema.rs`, which gains a slot
`Slot::Arg(index)`.

## 3. A call, and its meaning

### The meaning first

```
⟦Call(h, a₁ … aₙ)⟧ = ⟦definitions[h]⟧(⟦a₁⟧, …, ⟦aₙ⟧)
```

A call reads as the function of its definition applied to the meanings of
its arguments. Because the body's meaning is compositional (section 2), the
substitution law holds: the body with each argument written in place of its
parameter has the same meaning,

```
⟦body[a₁ … aₙ / Arg(0) … Arg(n−1)]⟧ = ⟦body⟧ρ   where ρ(i) = ⟦aᵢ⟧
```

So expansion, which is syntax, agrees with application, which is meaning.

### One more constructor of the stored language

`Call(definition, args)` is a new constructor of the stored term language.
`definition` is the object name of a `Definition`, 64 lowercase hex
characters. `args` is a tuple in which each argument is the literal of its
sort: a term, a float, a `datetime`, a `timedelta` or a string. No stored
byte of an existing object changes, because no existing object holds a
`Call` (SPEC §1, "add kinds").

### `expand`

```
expand(term, definitions : hash → Definition) : Expanded
Unexpanded = Undefined(hash) | Unfit(hash, why) | TooLarge(hash, size)
```

`expand` is a fold. At a `Call` layer whose arguments are already expanded,
it looks up the definition, expands its body (memoised by the definition's
hash, because a body's expansion does not depend on the arguments), and
writes each argument in place of its parameter through the smart
constructors. Every other layer it rebuilds unchanged. It is total:

- **The definitions form a DAG.** A body holds the hash of the print of each
  definition that it calls. A cycle `h₁ → h₂ → h₁` needs `h₁` to be the hash
  of bytes that hold `h₂`, and `h₂` the hash of bytes that hold `h₁`: a
  fixed point of SHA-256, which nobody knows how to find. And the store
  refuses a cycle anyway: a definition rests on the definitions that its
  body calls (section 4), and the linearisation refuses a cycle (§3). So the
  recursion of `expand` descends the DAG and stops.
- **A call that cannot expand reads `∅`.** Where `definitions` holds no `h`,
  or the arguments do not fit (the wrong number, the wrong sort, or a value
  that a field's smart constructor refuses), or the expansion is larger than
  the bound, `expand` writes a leaf `Unexpanded(reason)` in place of the
  call. Linking reads that leaf as `Absent`, and it adds the reason to its
  findings at the instants at which the leaf is read, as the loops note's
  linking adds `Unknown` for a reference to an unknown todo. `∅` is the
  identity of composition (law 18), so a call that cannot expand changes no
  `Least` or `Conj` that holds it. A reader shows each finding with the row,
  as it shows a loop under 0.11.0. The store still reads, and every other
  row reads as before. A call in an earlier piece that is no longer in force
  gives no finding, as a reference in such a piece gives none under 0.11.0.

**Every reader is defined through `expand`.** Each function over terms that
exists today reads the expanded term and is unchanged:

| Reader | Defined as |
|---|---|
| fulfillment, explain | `fulfillment(link(expand(t), specs, env).closed, now, env)` |
| breakpoints, series, `next_change` | the same functions on the closed term of `link(expand(t), specs, env)` |
| the references of a term | the references of `expand(t)`; a body has none, so they are the references in the arguments |
| linking | `link(expand(t), specs, env)`, the loops note's total `link`; section 5 |
| the chain compiler | `compile(link(expand(t), specs, env).closed, env)` |
| the words (the Typst package's `_says`) | the words of the explanation of `expand(t)` |
| print, parse, the wasm JSON | the term itself, with its calls: these read syntax |

A later stage can let `explain` mark the root of each expansion with the
call that it came from, so that the words read "or of …". That is a
decoration of the expanded tree (SPEC §1), and it is not needed for the
meaning.

### No recursion

A body can call only a definition that exists when the body is written,
because the call holds the hash of the callee's print. So a definition can
never call itself or a later definition, and there is no recursion. A
recursive or mutually recursive group, as in issue #125's discussion of
Unison, is out of scope (section 10).

### The law

**Law 100.** For every definition `d` with hash `h` and every list of
arguments `a` that fits `d`: `expand(Call(h, a))` prints exactly as
`expand(body_d[a / params])`, and `fulfillment` of the two is equal at every
instant under every environment. `expand` is the identity on a term with no
call. `expand` commutes with every constructor: `expand(Term::new(layer)) ==
Term::new(layer.map(expand))` for every layer that is not a call.

## 4. Where definitions live and how they travel

### A new kind of object, and not an event

I compared the two carriers against the SPEC:

| Question | A new object `Definition(params, body)` | An event `Defined(…)` in a schema |
|---|---|---|
| Its name | `sha256(print)`, one name in every store (§3) | the `Change` that carries it holds its genesis and deps, so each store has another object name; the definition needs a second name, the hash of its literal, as `event_id` identifies an event |
| Which schemas can call it | every schema that has a price (§6), because an object is outside every schema | only the schema that has the event; a declared schema has no events of the core |
| Standing | none: a definition binds nothing, so no policy reads it | a policy reads it, so a definition would mean something only where its writer is trusted |
| Closure under calls between definitions | structural: a definition rests on its callees, so the interior holds a definition only with its callees (§3, law 40) | none: `deps` never leave an entity (law 21) |
| `verify` | reports a missing callee as a missing parent, which it does today | needs a new finding for each missing definition |
| What changes in the code | a variant of `Envelope`: 19 source files name its variants today, in 125 lines, and `data/src/event.rs` holds 56 of them | one more kind in one schema |

I chose the object. A definition is a value, and its meaning must not depend
on a policy or a schema. Trust belongs to the choice of a definition, which
is the name (below) and the event that writes a call. This is SPEC §5's
rule, "naming is structural, belief is not", applied to definitions.

**What the object needs from the SPEC:**

- Q3: a `Definition` holds no genesis. It is in no prodrome, no fold reads
  it, and every per-genesis reading (a snapshot's tips, a todo's heads, an
  entry) leaves it out.
- `parents_of(Definition)` is the set of definitions that its body calls,
  sorted and distinct. A definition whose callee the store does not hold
  waits outside the history, as every object with a missing parent does.
- A definition that no other definition calls is a tip of the store. So
  `sync`, which sends the tips, sends it, and the record of heads counts it.
- An old binary that meets a `Definition` holds the file as unread, and
  refuses to write until it is upgraded (§3, "A read is total; a write is
  not"). That is what an old binary does today with any new constructor, a
  `Call` in an event included.

### The law of closure

A `Change` does not rest on the definitions that its event calls, because
its `deps` are writes to its own entity (law 21) and its fields are frozen.
So closure under calls from events is a law of the writes and of the
receipts, and not of the parents:

- **An append refuses** an event whose terms call a definition that the
  history does not hold, before any object carries it. This is the pattern
  of law 70 for a write below an inflationary reading.
- **A receipt takes** such a change all the same, because a receipt refuses
  no valid object (§3). `verify` reports it as `Finding::Undefined { object,
  definition }`, and the call reads `∅` with the reason `Undefined` (section
  3).
- **A transfer carries the definitions.** `receive`, `accept`, `adopt` and
  an overlay's flush walk a second relation beside the parents: the
  definitions that an object's event calls. The schema gives them
  (`Schema::calls(&event) -> Vec<Hash>`, empty by default; the todo schema
  answers the calls in a spec and in a record's spec). The causal order, the
  tips and the linearisation still read `parents_of` alone.

**Law 101.** In every store that only appends, syncs, accepts and adoptions
wrote, the definition of every held call is held, and so is every definition
that a held definition calls. In every store, `verify` reports `Undefined`
exactly for the calls whose definition the history lacks.

### Names

A name is a map from a text to a definition hash. It is the one part of this
design that changes, so it is kept as events.

- **The schema.** Names are events of a schema of their own, the names
  schema, declared in the §2 grammar (SPEC §6, "A schema may be declared"):

  ```
  Schema(key='name', events=(Event(name='Named', fields=(Field(name='name', type=Text()), Field(name='at', type=Instant()), Field(name='actor', type=Text()), Field(name='definition', type=Reference()))),), registers=(Register(name='definition', order=Discrete(), inflationary=False, writes=(Write(event='Named', field='definition'),)),))
  ```

  I checked that `Declaration::admit` of the crate `prodrome-declared`
  admits this text as it is.
- **The entity** is the name, for example `or`. Its one register,
  `definition`, holds the hash. A later `Named` replaces an earlier one that
  its writer saw.
- **Where it lives.** One store has one schema (SPEC §8), so names are in a
  prodrome of their own, in a store beside the store of todos. The command
  line keeps it in the directory `<store>/names/`, which is a store with its
  own `objects/`. The todo store reads nothing of it. I chose this over a
  new kind of the todo schema, because §6.7 makes one row for each entity of
  any event, so a name would be listed as a todo.
- **Two writers who give one name two hashes** write two `Named` events that
  do not see each other. The register holds both: a conflict, as any
  register holds one (laws 31 and 37). A reader shows both, and the next
  `Named` that sees both settles it. Under a policy, a `Named` by an actor
  who is not trusted is a claim, shown and not bound (§5).

**What `show` prints for a call.** `show` prints the term with each call
written by name and arguments, and the canonical print stays in JSON:

| The definition's names | `show` prints |
|---|---|
| one name, `or` | `or(0.7, not(0.4))` |
| two names, `either` and `or` | `either(0.7, not(0.4))`, the least name in name order, and the line `also named: or` |
| one name in conflict: the register of `or` holds this hash and another | `or?(0.7, not(0.4))`, and the line `or: 2 definitions: 0d8901be…, 5e0c9b1d…` |
| no name | `#0d8901be(0.7, #1dd38593(0.4))`: `#` and the first 8 characters of the hash |
| the store does not hold the definition | `#0d8901be(0.7, 0.4)`, and the line `absent: 0d8901be… is not in this store` |

## 5. References and 0.11.0

### References in a call's arguments

- A `term` argument can be any term, `Ref(x)` and `RefIn(store, entity)`
  included. A body holds no reference of its own, so after expansion every
  reference of a term is a reference that a writer wrote in an argument.
- An `entity` argument fills `After.event`, `Recur.todo` or `Ref.todo` in
  the body. Its value is an entity of the term's own prodrome, as the value
  of these fields always is. A qualified reference is passed as a `term`
  argument.

### Linking meets `expand`

`expand` reads no instant, no environment and no other entity: it needs only
the definitions. Linking under 0.11.0 reads the pieces in force at each
instant, and it takes the environment. So a reader expands first and links
second:

```
value(t, now) = fulfillment(link(expand(t), specs, env).closed, now, env)
```

Linking the arguments of a call and then expanding the call, or expanding
the call and then linking the result, give one term. A body holds no
reference of its own, so linking finds the same references in both orders,
and the substitution of section 3 moves them without change. So the order of
`expand` and `link` does not change a reading, and a cached expansion is
valid for every set of specs.

**Law 102.** `link(expand(t), specs, env)` reads, at every instant, as
`expand` applied after linking the arguments, and has the same findings, for
every term, every set of definitions and every set of specs. A loop that
runs through a call's arguments reads absent at the instants that the loops
note gives, exactly as the same loop written without the call.

A term argument that a body uses twice is linked twice. The loops note's
rule is about entities and instants, not about the number of occurrences, so
the copy changes no reading.

### The snapshot

A **snapshot** refers to one function by its hash. It never follows later
writes and it never loops. I chose a **call with no arguments** over a new
constructor:

```
Call(definition='<h>', args=())
```

where `h` is the name of `Definition(params=(), body=<f>)`, and `f` is the
function of the other entity as of one instant, linked in its member and
compiled against that member's environment (§7.1). Why a call:

- A body is closed (section 2, rule 3 of "What cannot be constructed"). A
  linked and compiled term holds no `Ref`, no `After` and no `Recur`, so it
  is a valid body. A call with no arguments is then exactly "this one
  function".
- It reads no other store. The definition is an object of the store that
  holds the call, and law 101 holds it there. So **a snapshot reads its
  value when the other store is absent**, where a `RefIn` to an absent store
  reads `∅`. That is the difference that a snapshot exists for.
- A new constructor would add a third variable kind beside `Ref` and
  `RefIn`, and every reader would handle it. A call adds nothing to the
  readers.

A writer of a snapshot must check one more thing: `chain::compile`
normalises its result, and a shift can move an instant outside the years
that the grammar prints (the documentation of `Closed::normalize` states
this). A body must print. So the writer of a snapshot refuses a compiled
term that does not print, or compiles without the final normalisation.

## 6. A primitive or a definition

### The rule

A construct is a **definition** when some body over the kernel reads as it
reads at every instant, under every environment, `∅` included. A construct
is a **primitive** in two cases only:

1. No body reads as it reads.
2. Every body that reads as it reads holds an argument at least twice, and
   the construct nests, so that `k` nested uses expand to `2^k` copies (Q2).

A third reason is weaker: a reader of today, such as the breakpoints, is
exact on some constructs and samples the rest. That reason does not make a
primitive. The reader can learn the composition instead, as the breakpoints
learned `Least`.

### The worked case

**The kernel has a complement, and it holds its argument twice.** I read
every constructor's meaning in SPEC §7 and in `fpl::eval`. Each
constructor's reading does not decrease when a child's reading grows, with
one exception: the gate of `Gate`, where `max(1 − g, b)` falls as `g` grows.
So a complement passes its argument through a gate. Two facts show that one
occurrence of the argument is not enough:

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

I have no proof for bodies of every size, so the statement "every body of
the complement holds its argument at least twice" is a conjecture that the
search supports. The body of Q1 holds it twice.

**The complement's meaning.** `not(t)` reads `∅` where `t` reads `∅`, and `1
− x` where `t` reads `x`. With `∅` as the identity of composition, a
complement that read 1 or 0 at `∅` would give an unpriced claim a price.

**`Or` and the claim's price, in the proposed grammar.** The three
definitions below are exact prints, and the names are the SHA-256 of these
prints, as a store would name them:

```
not = 1dd38593347908fbdcc77ab90726f8c74b1e6736a970f7f7c7a6aa7d29efdd58
Definition(params=('term',), body=Gate(gate=Arg(index=0), body=Offset(delta=-1.0, term=Arg(index=0))))

or = 0d8901beb1775ef3334207bacfcbd26518c934aecf2eb20a30070e65765451f1
Definition(params=('term', 'term'), body=Call(definition='1dd38593347908fbdcc77ab90726f8c74b1e6736a970f7f7c7a6aa7d29efdd58', args=(Conj(terms=(Call(definition='1dd38593347908fbdcc77ab90726f8c74b1e6736a970f7f7c7a6aa7d29efdd58', args=(Arg(index=0),)), Call(definition='1dd38593347908fbdcc77ab90726f8c74b1e6736a970f7f7c7a6aa7d29efdd58', args=(Arg(index=1),))), p=0.0),)))

claim = f77ff1bb714b4cbb6ac5034d6f12db16dac7f808f2637e2367f71dcda189ff1e
Definition(params=('unit', 'unit'), body=Call(definition='0d8901beb1775ef3334207bacfcbd26518c934aecf2eb20a30070e65765451f1', args=(Flat(value=Arg(index=0)), Call(definition='1dd38593347908fbdcc77ab90726f8c74b1e6736a970f7f7c7a6aa7d29efdd58', args=(Flat(value=Arg(index=1)),)))))
```

`or(a, b) = not(Conj([not(a), not(b)], p=0))`, so `claim(s, u) = or(s,
not(u)) = 1 − M_0(1 − s, u)`, the issue's formula. `Conj` clamps each member
to at least 0.001, so a usefulness of 0 reads as 0.001, as the issue's
formula reads today through `Conj`. The expansion of `Call(claim, (0.7,
0.4))` has 32 nodes, reads `0.6535898384862245`, and equals `1 − M_0(0.3,
0.4)` bit for bit. Where `u` reads `∅`, the claim reads `s` (within one
rounding: 0.3 reads `0.30000000000000004`), because `Conj` passes over the
`∅` member.

**The stored events when a claim's evidence changes.** The store `claims`
has the genesis `G`. The writer `ada` defines the three definitions once,
writes a price for each claim, and writes a new price when the evidence
changes:

```
objects/1dd38593….py   Definition(params=('term',), body=…)                    rests on nothing
objects/0d8901be….py   Definition(params=('term', 'term'), body=…)             rests on 1dd38593…
objects/f77ff1bb….py   Definition(params=('unit', 'unit'), body=…)             rests on 0d8901be…, 1dd38593…
objects/<c1>.py        Change(genesis='G', deps=(<the earlier writes to claim-9>), event=SpecRevised(todo='claim-9', at=datetime(2027, 1, 4, 9, 0, 0), actor='ada', spec=Call(definition='f77ff1bb…', args=(0.7, 0.4)), note=''))
```

New evidence moves the surety to 0.8. That is one write, the same definition
with new arguments:

```
objects/<c2>.py        Change(genesis='G', deps=('<c1>',), event=SpecRevised(todo='claim-9', at=datetime(2027, 2, 1, 9, 0, 0), actor='ada', spec=Call(definition='f77ff1bb…', args=(0.8, 0.4)), note=''))
```

`claim-9` reads `0.6535898384862245` from 4 January and `0.717157287525381`
from 1 February. No definition is written again.

**An item priced at the least of three claims in another store.** The store
`items` writes one event and never writes again for this price:

```
Change(genesis='H', deps=(), event=SpecRevised(todo='item-3', at=datetime(2027, 1, 5, 9, 0, 0), actor='ada', spec=Least(terms=(RefIn(store='G', entity='claim-1'), RefIn(store='G', entity='claim-4'), RefIn(store='G', entity='claim-9'))), note=''))
```

A reader that holds both stores links each `RefIn` in `G`, where `G`'s calls
expand with `G`'s definitions, and reads the least of the three claims at
each instant. When `claim-9`'s evidence changes, the store `claims` gets one
change, and `items` gets none. A reader that holds only `items` reads `∅`
for the three references, by §7.2. Today an application computes each price
outside the store, writes it as a constant, and writes it again in both
stores when a claim moves.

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
| `OffsetBy` | no | it is `1 − (1 − x)(1 − d)`; a product is not in the kernel, and `Conj` with `Importance` writes it only with the 0.001 clamp and the wrong `∅` |
| `Gate`, `Shift`, `Within`, `Importance`, `Periodic`, `Piecewise` | no | each reads its children in a way that no other constructor does |
| `After`, `Recur` | no | they read the environment |
| `Ref` (`Ref` and `RefIn`) | no | variables, bound by linking |

So no constructor of today would be a definition. Two come close and fail on
part of their domain: `Offset` for negative offsets, and `Least` at `∅`.
What the library already writes as a composition is `checklist(own, n)`,
which is a function in `term/src/fpl/construct.rs` and not a constructor.

**What "move" could mean.** A stored constructor is never removed, because
stored objects hold it. "Move" could only mean that the library's own
writers stop writing the constructor and write a call to a definition
instead, while every reader keeps reading both. No constructor qualifies, so
nothing moves. `checklist` could move later: `flatten` would write a call to
a stored `checklist` definition. That changes the print of every todo
function that `flatten` computes, so it changes the frozen view vectors, and
it is not proposed.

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
- **The hash measure and the complement** are a scratch program that depends
  on `prodrome-fpl`, `prodrome-term`, `prodrome-data` and `prodrome-memo` by
  path and reads only generated terms.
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

**Shaping the stages (three functors, not seventeen).** Split `TermF` by
what each stage of a term may hold, and keep the constructs as variants:

```rust
pub enum KernelF<A, S: Scalars = Given> { Flat { … }, …, Absent }   // 16 constructs
pub enum TermF<A>    { Kernel(KernelF<A>), Ref { store, entity }, Call { definition, args } }
pub enum ExpandedF<A> { Kernel(KernelF<A>), Ref { store, entity }, Unexpanded(Unexpanded) }

pub struct Term(Box<TermF<Term>>);             // authored: what a store holds
pub struct Expanded(Box<ExpandedF<Expanded>>); // after `expand`: no call
pub struct Closed(Box<KernelF<Closed>>);       // after `link`: no reference
pub struct Hashed { hash: Hash, layer: Box<TermF<Hashed>> }   // Cofree TermF Hash
```

- *Fewer places:* yes for a construct of a stage. `Call` touches the
  functor, the print, the parse, the hash, `expand` and the JSON, and not
  `eval`, `explain`, `normalize`, `local` or `range`, because those take
  `Closed`. With today's shape, `Call` would be an 18th variant of `TermF`,
  and each of those five functions would gain an arm that cannot be reached,
  as `eval` has for `Ref` today. A new kernel construct touches the same
  nine places as today: no more.
- *No reading set grows:* yes. `eval` reads `KernelF`, which has one variant
  fewer than `TermF` today, and the `unreachable!` for `Ref` in `fpl::eval`
  goes away (AGENTS.md, rule 3). The face gains about four items: `KernelF`,
  `ExpandedF`, `Expanded` and the variant `Kernel`.
- *Nothing slower:* yes. `link` rebuilds the tree into `Closed`. Today
  `link_in` already clones the whole term when it is closed
  (`Closed::of(term.clone())` in `fpl/src/fpl.rs`), so the rebuild costs the
  allocation that the clone costs today.

**Recommendation: shape before definitions, and shape only the stages.**
Split `TermF` into the kernel and the stages first, with no stored byte and
no reading changed, and add `Call` to the authored stage after. Do not give
each construct its own type: by the measures above, that costs every reader
of the evaluator more than it saves a writer of a construct. If the kernel
later grows by several primitives, measure again.

**The stages under each choice:**

| Stage | Shape before (recommended) | Shape after | Not at all |
|---|---|---|---|
| authored, with references and calls | `Term` = `Fix TermF` | `Term` with a `Call` variant | `Term` with a `Call` variant |
| expanded, no call | `Expanded`, its own type | a newtype over `Term`, with a check | a `Term`, with the rule only in a doc comment |
| linked, no reference | `Closed` = `Fix KernelF` | `Closed`, a newtype with a check, as today | `Closed`, as today |
| hashed | `Hashed` = `Cofree TermF Hash` | the same, over the one `TermF` | the same, over the one `TermF` |

## 8. The command line and the wire

### The smallest words

```
prodrome define '<a Definition literal>'      writes the object; prints its hash
prodrome name <NAME> <HASH>                   writes Named(name, at, actor, definition) in names/
prodrome add <ID> --call <NAME|HASH> --arg <V> …
prodrome revise <ID> --call <NAME|HASH> --arg <V> …
```

- `define` reads the literal of section 2, admits it through
  `mk_definition`, writes it with the definitions it calls (they must be in
  the store), and prints the hash. Writing it twice writes nothing, because
  the object has one name.
- `name` writes one `Named` event. A name is only for people: no stored term
  holds a name.
- `--call` joins the price group, so clap refuses it with `--priority` or
  `--deadline`, and with `--as` once the design of references is built. Each
  `--arg` is read by the sort of its parameter: a number for `unit` and
  `real`; an ISO date for `instant`; a number of days with `d` or hours with
  `h` for `span`; a todo id for `entity`. For `term`, a number writes
  `Flat`, a todo id writes `Ref`, and `<store>/<todo>` writes `RefIn`, by
  the rules of `docs/design-cli-references.md`. The command line builds the
  call with `mk_call`, so a wrong count, sort or value is refused before any
  write.

The worked case, in words:

```console
$ prodrome define "Definition(params=('term',), body=Gate(gate=Arg(index=0), body=Offset(delta=-1.0, term=Arg(index=0))))"
1dd38593347908fbdcc77ab90726f8c74b1e6736a970f7f7c7a6aa7d29efdd58
$ prodrome name not 1dd38593347908fbdcc77ab90726f8c74b1e6736a970f7f7c7a6aa7d29efdd58
$ prodrome define "Definition(params=('term', 'term'), body=…)"
0d8901beb1775ef3334207bacfcbd26518c934aecf2eb20a30070e65765451f1
$ prodrome define "Definition(params=('unit', 'unit'), body=…)"
f77ff1bb714b4cbb6ac5034d6f12db16dac7f808f2637e2367f71dcda189ff1e
$ prodrome name claim f77ff1bb714b4cbb6ac5034d6f12db16dac7f808f2637e2367f71dcda189ff1e
$ prodrome revise claim-9 --call claim --arg 0.7 --arg 0.4
```

### What `list --json` and `show --json` carry

Each row has every key that it has today. `spec` stays the canonical print,
so it holds `Call(definition='…', args=(…))`. Each row gains:

- `"calls"`: for each definition that the row's function calls, at any
  depth, its hash with its names and whether the store holds it:
  `{"f77ff1bb…": {"names": ["claim"], "held": true}}`. `{}` where the
  function calls nothing.
- `"unexpanded"`: the findings of kind `Undefined`, `Unfit` and `TooLarge`
  in force at the row's instant, as a list of `{"kind": …, "definition":
  …}`, or `null`. The loops note gives a loop finding its own key, `"loop"`,
  and keeps `"unlinked"` for an unknown todo, so this note gives its
  findings a key of their own in the same way.

`prodrome-wire` is a published crate. Its next version after 0.11.0 adds
both keys, and `json_entry` takes the names as a second argument. In a 0.x
crate, a changed signature is a minor version: 0.12.0 or the version of the
stage that adds the words (section 11). The JSON is a superset of the JSON
of 0.11.0, so a program that reads 0.11.0's keys reads the new JSON.

## 9. Laws and vectors

The loops note adds laws 93 to 98. This note's laws take the next numbers,
99 to 104. If the numbers of the loops note change when it lands, these move
with them.

| Law | Statement | Generator | Kind |
|---|---|---|---|
| 99, the hash | equal prints have equal hashes; `hash ∘ parse ∘ print = hash`; the fold equals `memo::name` over the layer bytes | `a_term()` of `core/tests/common/terms.rs`, extended to draw `-0.0` and a member list in two orders | one value of a small shape: default count |
| 100, expand | a call expands to its body with the arguments in place, and reads as it at every instant under every environment; `expand` is the identity on a term with no call and commutes with every other constructor | a new `a_definitions()`: a DAG of definitions whose bodies are `a_term()` with `Arg` leaves of fitting sorts, and calls with fitting arguments | one value: default count |
| 101, closure | in a store that appends, syncs, accepts and adoptions wrote, every held call's definition is held, with its callees; `verify` reports `Undefined` exactly for the others | the script law's machine (law 68), extended with `define` and with an append of a call | a sequence: run once at 20,000 cases before the code is ready, keep a failing seed in the regressions file |
| 102, two replicas and linking | two replicas that hold one object set read every call alike; a definition copied to another store has the same name and the same expansion; `link ∘ expand` reads as linking the arguments first, with the same findings | two replicas of the script machine that diverge and join, and `an_env()` with specs that reference across calls | a sequence: 20,000 cases once, as law 101 |
| 103, admission | `mk_definition` admits exactly the bodies with no unbound `Arg`, every `Arg` at a slot of its sort, and no entity name; an admitted definition is its own print | `a_definitions()` and a mutation of one field of a body | one value: default count |
| 104, the snapshot | a snapshot's reading at every instant does not change under any later write to the entity that it was taken from, and it reads its value when the other store is absent | the view generator `a_log`, a snapshot taken at a drawn instant, then more writes | a sequence: 20,000 cases once |

The names schema adds no law of its own: it is a declared schema, so law 40
covers it, and its conflicts are laws 31 and 37.

**Conformance vectors.** One new file in `conformance/`, define.py, written
by hand from the laws, as `conformance/link.py` is. It holds the three
definitions of section 6 with their exact prints and names; calls with their
expanded prints and readings at a few instants; a call to a definition that
the vector does not hold, reading `∅` with `Undefined`; a call with a wrong
sort, reading `∅` with `Unfit`; and the layer hash of a few terms. The
vector vocabulary (§2) gains `Defines` and `DefineCase`. **No existing
vector changes because of this note.** The change of the frozen vectors in
0.11.0 is the loops note's.

## 10. Not in scope

- **Parameters that are functions.** A sort `term → term` would make a
  definition of a higher order. The sorts are a closed list of strings, so a
  later sort is one more string, and no stored definition changes.
- **Recursion.** A body holds only an existing hash, so no definition can
  call itself. A later group of mutually recursive definitions, guarded by a
  shift into the past as issue #125 describes, would be a new object kind
  beside `Definition`, with its own law.
- **Opaque code as a primitive.** A body is syntax over the kernel, so every
  reader can read it. A primitive of opaque code would be a new construct of
  the kernel with its own readers, and the rule of section 6 would decide
  it.
- **Definitions for a schema's fold or a page's step.** A definition here
  means a price. The object carries its sorts, so a later kind of definition
  can carry another sort list and body language under another constructor,
  and the hash of section 1 serves any layer functor.

## 11. Stages

Each stage is one pull request that leaves the tree releasable. Every stage
comes after 0.11.0.

| Stage | What it adds | Stored bytes and readings | Version |
|---|---|---|---|
| 1. The hash | `Term::hash`, the layer fold of section 1, cached by object name through `memo`; law 99 | no change | 0.12.0 |
| 2. The stages | `KernelF`, `TermF` as the kernel plus `Ref`, `Closed` as the kernel's fixed point; `eval` loses its `unreachable!` | no change; the API of `prodrome-term` and `prodrome-fpl` breaks | 0.12.0 |
| 3. Definitions and calls | the object `Definition`, the term `Call`, the body language, `mk_definition`, `mk_call`, `expand`, every reader through `expand`, the append's refusal, `Finding::Undefined`, the transfer of definitions; laws 100 to 103; the vector define.py in `conformance/`; SPEC §3, §7, §9 | new constructors only; no existing byte or reading changes | 0.13.0 |
| 4. Names and words | the names schema, the store `<store>/names/`, the words `define`, `name` and `--call`, `show`'s names, the keys of `prodrome-wire` | new events in a new prodrome | 0.14.0 |
| 5. The snapshot | the zero-argument call from a compiled function, its words, law 104 | new objects only | 0.14.0 or later |
| 6. `Not`, optional (Q1) | a primitive complement, if the maintainer chooses the size rule | a new constructor | when chosen |

**Stage 3 first lets the worked case drop its outside computation.** From
stage 3, an application writes the three definitions once through the Rust
API, writes `Call(claim, (s, u))` for each claim, and writes nothing for an
item that follows its claims by `RefIn`, which 0.11.0 makes safe. The
claim's price uses the complement of Q1 and needs no new primitive. Stage 4
gives the same to a person at the command line.
