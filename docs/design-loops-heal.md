# Design: a loop of references heals

This note was written before any of its code. It answers issue
[#125](https://github.com/fulfilium/prodrome/issues/125), whose last comment
records the maintainer's decision. For what was implemented, see `SPEC.md`
and `CHANGELOG.md`. This note is stage 0 of
[`design-cli-references.md`](design-cli-references.md).

## Status

This note proposes no code. Its stages (section 9) end with release 0.11.0.
After them, the stages of `design-cli-references.md` can be built.

The review of pull request 128 settled two choices, and the rest of the
note uses them:

- **A reference beneath a constructor that moves time is a moved read.**
  For the question "is this todo on a loop", a moved read counts every
  piece of its target, as today's `link` counts every piece. A reference
  that is read at the instant asked counts only the target's piece in force
  at that instant. For the rule, see section 1.2, and for its reasons,
  section 2. The value of a todo on no loop is exact.
- **A reference to an unknown todo** (`LinkError::Unknown` today) makes the
  row "does not link" only at the instants at which the walk of the row
  meets it (rule (a)). The other rule that was weighed, rule (b), reads it
  as absent, as a `RefIn` to a store that the reader does not hold reads
  today. Rule (b) changes 4 more rows of the frozen vectors (section 6).

## 0. Words in this note

- A **reading** is the answer of `view::entries(nodes, t, policy)`: one row
  per todo, at the instant `t`, under a policy (SPEC §5, §6.7).
- A todo's **function** is its price as a function of time, `flatten`'s
  term for the todo (SPEC §6, item 4). A function is a schedule: a **head**,
  and a **piece** at each instant at which a write changed the todo's spec,
  checklist or state.
- The **piece in force** at an instant `s` is the last piece whose instant
  is at or before `s`, or the head where there is none.
- A **node** is a todo as the link names it: the pair of its prodrome's
  genesis and its key. `Ref(p)` in the prodrome `G` and `RefIn(G, p)` in
  another prodrome name one node. A prodrome with no genesis (a legacy
  chain) names its nodes with no genesis.
- A **same-instant read** is a reference in a piece that no `Shift`,
  `Within`, `After`, `Recur` or `Periodic` encloses within that piece. The
  evaluation reads it at the instant at which it reads the piece.
- A **moved read** is a reference that one of those five constructors
  encloses within its piece. The evaluation reads it at other instants, or
  at an instant that depends on the environment.
- The **reach** of a node is the set of nodes that the references of every
  piece of its function name, and the reach of each of those, again through
  every piece. Today's `link` walks exactly the reach.
- A node is **on a loop** at an instant when its walk at that instant
  comes back to it (section 1.3).
- A **finding** is a loop, with its path, or an unknown node. A link
  returns the findings beside the closed term (section 3).
- **`∅`** is "no value", the value of `Absent` (SPEC §7). A reader prints
  it as `absent`.

## 1. The meaning

### 1.1 What a reading holds

A reading at `t` under a policy `P` holds these values, exactly as today:

- The events that it admits are the events dated at or before `t`. A
  `SpecRevised` and a lifecycle event count only where `P` binds them. A
  record's payload counts whoever wrote it (SPEC §6, items 1 to 3).
- The function `F_x` of each todo `x` is `flatten(t, P)[x]`. Its head is
  the checklist of the todo's EARLIEST spec and checklist: the writes that
  no other write to their register precedes (`fold::earliest`). The head
  extends to the start of the time axis.
- Where a register holds two candidates, the piece is `Least` over the
  WORLDS in force (`todo::worlds`). So a piece of a todo in conflict holds
  the references of every world.
- `env` is the environment at `t` under `P`: the candidate bindings and
  the tendings that `After` and `Recur` read (SPEC §6, item 1).
- A todo that some event mentions and that has no function has the
  function `Absent` (`fold::link_specs`).

The functions are those of the reading's instant `t`. An evaluation at
another instant `s` reads the same functions. So "the piece in force at
`s`" is the piece of `flatten(t, P)[x]` in force at `s`. A piece that a
write dated after `t` would add is not in the reading.

### 1.2 The two kinds of read

`reads(F_x, s)` is the set of what the piece in force of `F_x` at `s`
reads. It is a fold over the term, and it looks at no value and at no
environment:

| Where the reference stands in the term | What it reads at `s` |
|---|---|
| beneath no `Shift`, `Within`, `After`, `Recur` or `Periodic` | the same-instant read `(y, s)`: the node `y` at `s` |
| beneath one of them | the moved read `(y, *)`: the node `y` and its reach |
| beneath a `Piecewise` | what the piece in force at `s` reads, by the two rows above |
| a `RefIn(store, y)` to a member or an entity that the set does not hold | nothing: it reads `∅`, as today |

The rule for `Piecewise` is the diagonal of a schedule of schedules,
`Schedule::join`: at `s`, the inner schedule in force at `s`, read at `s`.
So a spec that is itself a schedule reads only its own piece in force, and
a knot of the spec outside the stretch of its outer piece is never read.
This is the cut that `mk_piecewise` already makes. Every other constructor
(`Conj`, `Least`, `Offset`, `Importance`, `Gate`, `OffsetBy`) reads what its
children read at `s`, all of them, whatever their values.

A moved read does not track the instant at which the evaluation reads its
target. It counts every piece of the target, and every piece of each node
in the target's reach. This is today's rule, kept only behind a moved read.
Both branches of an `After` and of a `Recur` are moved reads, whatever the
environment binds.

### 1.3 A loop at an instant

`x` is **on a loop** at `s` when one of these holds:

1. A chain of same-instant reads at `s` comes back to `x`:
   `x → y₁ → … → yₖ = x`, where each `yᵢ₊₁` is a same-instant read of the
   piece of `yᵢ` in force at `s`.
2. A chain of same-instant reads at `s` leads from `x` to a node `y` (`y`
   can be `x`) whose piece in force at `s` holds a moved read of a node `z`,
   and `x` is `z` or is in the reach of `z`.

Where no reference is read beneath a constructor that moves time, only the
first case applies. Then `x` is on a loop at `s` exactly when `x` is on a
cycle of the graph whose edges are the references of the pieces in force at
`s`. That is the decision's "where the pieces in force at an instant form a
loop".

**The loop is a finite schedule.** Case 2 depends on `s` only through the
pieces in force at `s` of `x` and of the nodes that same-instant reads reach
from `x`. The reach of `z` holds every piece, so it does not depend on `s`.
So the instants at which `x` is on a loop change only at the knots of the
functions of `x` and of the nodes that its same-instant reads reach. A
function has finitely many knots, so the loop of `x` is a schedule with
finitely many knots. No knot is shifted, sampled or repeated with a period.

**The path.** The **loop finding** of `x` at `s` is the path that a
depth-first walk finds first when it takes the references of each term in
the order of the term's children (declaration order, as `TermF::traverse`
gives it), and the pieces of a function in the order of their instants.
Each step of the path is marked **same-instant** or **moved**. Every step
after the first moved step is marked moved too, because the walk then goes
through every piece. The order of the children and of the pieces is a fact
of the stored terms, so the path does not depend on the order in which a
program iterates over a map.

### 1.4 The value

`W(y, s)` is what a reference to the node `y` reads at `s`, and `V(x, s)`
is the value of the row of `x` at `s`:

```
W(y, s) = ∅          where y is on a loop at s
        = ∅          where no event names y; the finding Unknown(y) records it
        = V(y, s)    otherwise

V(x, s) = ∅          where x is on a loop at s
        = ⟦F_x⟧(s), with each reference to y read at s' as W(y, s')    otherwise
```

The evaluation reads each reference at the instant that SPEC §7 gives: `s`
for a same-instant read, and `s + δ`, each sample of a `Within`, the slid
instant of an `After` or a `Recur`, or `phase(s)` for a moved read. So the
VALUE of a todo on no loop is exact, as today: a moved read evaluates its
target at the instants that the evaluator computes. Only the question "is
this node on a loop" is conservative.

**The findings of a row.** The findings of `x` at `s` are a SET, sorted:

- the loop finding of `x`, where `x` is on a loop at `s`;
- the loop finding of each node on a loop at `s` that a same-instant read
  of the walk reaches, rotated to start at its least node, so that one loop
  is one finding;
- for each moved read of the walk, every finding that its target holds at
  any instant (a finite set, because the target's findings are a finite
  schedule);
- `Unknown(u)` for each node `u` that no event names and that the walk
  reaches, through a same-instant read at `s` or through a moved read.

**"Does not link" comes from the findings.** The row of `x` does not link
at `s` exactly when its findings at `s` hold an `Unknown`. The refusal names
every unknown node of the set, in the set's order. Otherwise the row reads
`V(x, s)`: a number, or `∅`. Where `x` is on a loop and its walk also meets
an unknown node, the row does not link, and its findings hold both. So a
row has one value and one set, and the two cannot disagree: "does not link"
is not a second channel.

**The recursion ends.** Let `x` be on no loop at `s`. Take any chain of
calls `V(x, s) → W(y₁, s₁) → W(y₂, s₂) → …`. Let `yⱼ` be the first node
that repeats an earlier `yᵢ`. If every step from `yᵢ` to `yⱼ` is
same-instant, then `sⱼ = sᵢ`, and `yᵢ` is on a loop at `sᵢ` by case 1. If a
step is moved, take the first moved step from `yᵢ`, from `yₖ` to `yₖ₊₁`.
Every later node of the chain is in the reach of `yₖ₊₁`, and so is `yᵢ`.
Then `yᵢ` is on a loop at `sᵢ` by case 2. Either way `W(yᵢ, sᵢ)` is `∅`
with no further call. So every chain of calls visits each node at most
once, and its depth is at most the number of nodes `n`.

**A todo that reaches a loop** reads each reference to a node on the loop as
`∅`. Each constructor then reads what today's laws give for an absent
child. No constructor needs to change:

| Constructor | With an absent child | The rule |
|---|---|---|
| `Least`, `Conj` | passes over it; `∅` only where every member is `∅` | law 18 (a), law 26 |
| `Offset`, `Shift`, `Importance`, `Periodic` | `∅` | law 18 (a) |
| `Within` | the mean of the samples that have a value; `∅` where none has | SPEC §7 |
| `Gate` | an absent gate is no gate, so the body; an absent body is `∅` | law 18 (a) |
| `OffsetBy` | an absent delta is no offset, so the term; an absent term is `∅` | SPEC §7 |
| `After`, `Recur` | the branch in force; `∅` where that branch reads `∅`; `Cancelled` is 1.0 | SPEC §7 |
| `Piecewise` | `∅` where the piece in force is `∅` | SPEC §7 |

So `checklist(Ref(x), n)`, which is `OffsetBy(Ref(x), Conj(…))`, reads the
checklist alone where `x` is on a loop. But a todo that is itself on the
loop reads `∅`, and not its body with the loop's references read as `∅`.
The frozen vectors hold such rows (section 6).

### 1.5 Is the meaning compositional?

Yes. `W(y, s)` depends only on the node `y`, the instant `s`, the functions
and the environment. It does not depend on the place in a term where the
reference stands, or on the node where the walk started. So every reference
to `y` at `s` reads one value, and the value of a term at `s` is a function
of the values that its children have at the instants that SPEC §7's rule
reads. That is SPEC §7's compositional semantics with one more leaf rule,
for `Ref`.

A rule that reads only the reference that closes a cycle as `∅` (a "cut")
is not compositional. With `x = Conj([Ref(y), Flat(0.5)], p = −1)` and
`y = Offset(0.5, Ref(x))`, the cut from `x` reads `y` as `∅` and `x` as
0.5; the cut from `y` reads `x` as 0.5 and `y` as 0.75. Then `y` has two
values, one inside `x` and one as its own row. The decision's rule reads
both as `∅`.

**Where the meaning is a least fixed point.** "On a loop" is reachability:
the transitive closure of the two kinds of read, which is the least fixed
point of one step of the walk. The reach is a least fixed point too. Only
these parts are least fixed points.

**Where it is not.** The values are not a fixed point that is chosen among
several. Once the nodes on loops read `∅`, the remaining calls form a
well-founded recursion (each chain visits each node once), so the values
have one solution, by induction. The least fixed point of the price
equations in the information order would be different: it gives `⊥` to a
todo on a loop and to every todo that reaches one, because every
constructor is strict in `⊥`. That is today's "does not link", spread to
every todo upstream. The decision gives `∅`, the identity of `Least` and
`Conj`, instead of `⊥`, which absorbs everything. That choice keeps the
damage of a loop on the loop.

## 2. The constructors that move in time

Five constructors read a child at an instant other than `s`: `Shift`,
`Within`, `After`, `Recur` and `Periodic`. A reference beneath any of them
is a moved read (section 1.2). For the loop question, "in force" at the
other instant means "in force at some instant": a moved read counts every
piece of its target and of the target's reach. For the value, the
evaluator reads the target's piece in force at the instant that SPEC §7
computes:

| Constructor | The instants at which the value reads a reference beneath it |
|---|---|
| `Shift(δ, a)` | `s + δ`, clamped to the time axis |
| `Within(w, p, a)` | the 65 samples of `[s, s + w]` |
| `After(e, anchor, term, pending)` | `s` for `pending`; `s − (τ − anchor)` for `term`, for each candidate `Completed(τ)` with `τ ≤ s`; nothing for `Cancelled` |
| `Recur(x, anchor, term, pending)` | `s` for `pending`; `s − (τ − anchor)` for `term`, with `τ` the last tending of `x` at or before `s` |
| `Periodic(period, anchor, a)` | `phase(s)`, an instant of `[anchor, anchor + period)` |

**The one rule for 0.11.** A loop that passes through one of the five
constructors reads absent wherever the piece that holds the moved read is
in force, whatever instants the evaluator would read. Reasons:

- The rule is finite. The instants that a moved read reaches can be
  shifted along a path, sampled 65 times, set by the environment, or
  repeated with a period without end. A schedule of findings with finitely
  many knots cannot hold such sets, and a `Periodic` loop would need a
  closed term with infinitely many knots. Under the rule, the loop of a
  node changes only at knots of functions (section 1.3).
- The rule needs no environment. `link` does not take one, as today, and a
  closed term reads its meaning under every environment. A series that
  reads the history at each knot reads the same gates as a row.
- The rule is the one that the decision states ("for 0.11 a loop that
  passes through a shift in time also reads absent"), and it is today's
  rule, kept only behind a moved read.

**What the rule costs.** A todo on a loop through a moved read reads `∅`
where the exact walk would find no loop. Two kinds of case:

- The moved read reaches an earlier piece. With `a = Shift(−1 day, Ref(b))`
  and `b`'s head `Ref(a)` followed by `Flat(0.5)` from `d4`, `a` is on a
  loop at `d10`, although `a` at `d10` reads `b` at `d9`, priced 0.5.
- The recursion would end at once. With
  `a = After(e, term = Ref(b), pending = Flat(0.3))` and `b = Ref(a)`, `a`
  and `b` are on a loop wherever these pieces are in force, also before `e`
  completes, when `a` reads only its `pending` branch.

**How such a loop heals.** A todo that reads another through a moved read
still reads the other's earlier pieces. So a `revise` of the TARGET does
not heal it. A `revise` of the todo that HOLDS the moved read, which
removes the read from its piece in force, heals it from the revise's
instant on. A `revise` of a todo on a same-instant step heals the loop as
before. The loop finding marks each step same-instant or moved, so a reader
can name the todos whose revise heals the loop: every todo of the path up
to and including the holder of the first moved step (section 3, "What a
reader can show").

**What allowing a recurrence later would cost.** A loop that passes through
a strict shift into the past has a meaning in principle: `a(s) = b(s − 1
day)` with `b(s) = a(s)` defines a recurrence. A later rule could track the
instants of moved reads and accept a cycle in which every return to a node
is at a strictly earlier instant (guarded recursion, as in functional
reactive programming). It would need a constructor or a closed form for the
recurrence, because a closed term must hold it in finitely many knots; a
law that every accepted cycle is guarded, with its test; and finite
representations of shifted, sampled and periodic sets of instants, which
are the reason for the rule of 0.11. It changes readings again: each row
that reads `∅` in 0.11 only because of a moved read would read a number. So
it is another release with changed vectors, but it changes only those rows.
A host can count them from 0.11's findings: they are the rows whose every
loop finding holds a moved step.

**A bound on the work of one evaluation.** Let `n` be the number of nodes
and `e` the number of references in all the functions. The reach of every
node comes from one search for the strongly connected components of the
graph of all references, `O(n + e)`. At one instant, the loop question for
every node is a search on the graph of same-instant reads of the pieces in
force, with an edge from each moved read to its target's component:
`O(n + e)`. The value then evaluates each reached node at most once per
instant that the evaluator computes, as today's evaluator of a linked term
does, because a chain of calls visits each node at most once.

## 3. What `link` returns

### One result for each node

`link` returns one value of the type `Linked` for each node that it links.
`Linked` has private fields: the closed term and its findings, a schedule
with finitely many knots of sets of findings, over the instant at which the
term is read. No function gives the closed term without its findings. The
readers of a closed term that a reading uses, the evaluator, `explain`, the
series and `next_change`, take a `Linked` and give, at each instant, the
value and the set of findings together: "does not link" where the set holds
an `Unknown`, and otherwise the number or `∅`.

### The node of the walk

A node is `(genesis, key)`. `link_in` learns the home prodrome's genesis
from a new argument, `home: Option<&Hash>`: `view::entries` passes the
genesis of the prodrome whose rows it links, and `None` for a legacy chain.
Then `Ref(p)` in the prodrome `G` and `RefIn(G, p)` from a member of the
set are one node, and a loop across members comes back to the node where it
started. A member's functions are read from the set's member of that
genesis, as today.

An entry is linked from its function, by its key: `link_entity(key, home,
specs, stores)` links the node `(home, key)` whose function is
`specs[key]`. The function does not build a `Ref` term, so a schema whose
keys are not `TodoId`s links too. `link(term, specs)` and `link_in(term,
home, specs, stores)` link an anonymous term: a term that is no node's
function. An anonymous term cannot be on a loop, so its value is its body
with the loops' references read as `∅` (law 14, restated in section 5).

### How the closed term is built

The closed term of a node `y`, written `V_y`, is built in this order.

1. **The components.** One search finds the strongly connected components
   of the graph whose edges are all the references of all the pieces of all
   the functions. This is the graph that `link` walks today. A node whose
   component is one node with no edge to itself is on no loop at any
   instant, and its closed term is today's.
2. **The components in order.** The components are built from the bottom
   up: each component after every component that its references reach.
   A reference into a lower component reads that component's closed terms,
   which are complete.
3. **The gate of a component.** Inside a component `S`, the knots of the
   members' functions cut the time axis into finitely many stretches. On
   each stretch, every member's piece in force is fixed. A moved read from
   a member to another member of `S` puts the reader on a loop on that
   stretch, because each member of `S` is in the reach of each other member.
   The search of section 1.3 on the same-instant reads gives the members on
   a loop, with their paths. So each member `y` has its gate `L_y`: a
   schedule over the stretches of where `y` is on a loop, with the loop
   finding.
4. **The terms of a component.** On each stretch, the members on no loop
   form an acyclic graph of same-instant reads, because a cycle would be a
   loop. They are built in a topological order of that graph. `V_y` is
   `mk_piecewise` over `y`'s stretches: `Absent` where `y` is on a loop,
   and elsewhere `y`'s piece with each reference replaced: a same-instant
   reference to a member `z` of `S` by `V_z` restricted to the stretch, a
   moved reference to a node of a lower component by that node's whole
   closed term, and a reference to an unknown node by `Absent`, with the
   finding `Unknown`. A moved reference to a member of `S` occurs only on a
   stretch where its reader is on a loop, so it is never expanded. The
   restriction is `Schedule::join` with an outer schedule that holds `V_z`
   on the stretch, and it drops the knots that the stretch never reads, as
   `mk_piecewise` drops the knots of a spliced schedule outside its stretch.

The construction ends: the components are finite and built once each, the
stretches of a component are finite, and on each stretch the members are
built once in a topological order. Nothing in the construction reads the
environment.

Gates and restrictions arise only in a component with a cycle, which
today's `link` refuses. Every node outside such a component gets today's
closed term, byte for byte, with no finding (law 98).

### The order of iteration

The components, the stretches, the gates, the findings and the closed terms
are functions of the functions and the set of stores. A topological order
of an acyclic graph is not unique, but each `V_y` is the same term in every
such order, because it depends only on the terms of the nodes that it reads.
So a program that visits the nodes in another order, or a `BTreeMap` that
iterates in another order, builds the same terms and the same findings.
This differs from today's `Topo` walk, whose refusal names the first cycle
met from the term's root.

### What becomes of the cycle errors

- **`LinkError` is removed, with its variant `Cycle`.** A loop is the
  value `Finding::Loop`: the path, which starts and ends at one node, with
  each step marked same-instant or moved. A node of another member is named
  `genesis/entity` in a reader's text, as today. An unknown node is the
  value `Finding::Unknown`, which replaces `LinkError::Unknown`. "Does not
  link" is the set of `Unknown` findings at an instant.
- **`ChainError::Cycle` stays as it is in 0.11.** `chain_order` and
  `compile_chain` order the WAITS of `After` nodes, the completions that a
  term waits for, and not references to prices. A loop of waits changes no
  reading, because `compile` reads only the environment. The decision is
  about references, so this note leaves them alone.

### What a reader can show

From the findings, a reader can show, for each row at `t`:

- `absent: on a loop: p → x → p (since 2026-09-03)`. The finding gives the
  path, and the gate gives the knot at which the loop began, and the knot at
  which it ends where the reading holds a later piece that ends it.
- `absent: waits on a loop: x → y → x` for a row that reads `∅` because a
  reference reads a node on a loop.
- `does not link: Ref("u") names no known todo`, under rule (a), only at
  instants at which the walk meets `u`.
- **The todos to revise.** Each step of the path is marked. A `revise`
  that removes the reference of a same-instant step from its todo's piece
  in force heals the loop. For a moved step, only a `revise` of the todo
  that holds the moved read heals it, and the steps after it go through
  earlier pieces, which no `revise` changes. So `show` names the todos of
  the path up to and including the holder of the first moved step.

### The public items that change

- **`prodrome-term`**: none. `TermF`, `Term`, `Schedule` and the smart
  constructors do not change. The restriction uses `Schedule::join`.
- **`prodrome-fpl`**:
  - `fpl::link(term, specs) -> Linked`, total.
  - `fpl::link_in(term, specs, stores)` becomes `link_in(term, home, specs,
    stores) -> Linked`, total.
  - New: `fpl::link_entity(key, home, specs, stores) -> Linked`;
    `fpl::Linked`, with private fields; `fpl::Finding` (`Loop`, `Unknown`),
    ordered so that a set of findings is sorted; `fpl::Step` (same-instant
    or moved).
  - `fpl::fulfillment`, `fpl::explained` and `observe::next_change` gain
    forms that take a `Linked` and give the value with the findings. The
    forms over `Closed` stay for terms that hold no reference
    (`Closed::of`) and for the compiler.
  - `fpl::LinkError` is removed.
  - `chain::ChainError` and `chain::chain_order` do not change.
- **`prodrome-reading`**:
  - `view::entries` links each row with `link_entity`, with its genesis.
  - `view::Price` holds the function and one `Linked`, with private
    fields. `Price::value` and `Entry::value` give, at the row's instant,
    the value with the findings. `Entry::linked` returns `&Linked`.
    `Entry::unlinked` is the set of `Unknown` findings at the row's instant.
- **`prodrome-wire`**: `json_entry` gains one key, `"findings"`: the loop
  paths and unknown nodes at the row's instant, as text, sorted. The key
  `"unlinked"` is derived from the same set and no longer carries a loop.
  No other key changes.
- **The wasm exports**: `link` and `link_in` return `{term, findings}`;
  `link_in` gains `home`; a new `link_entity` links a node by its key.
  `fulfillment`, `explain`, `series_knots` and `next_changes` take the
  linked object, and refuse an open term as today. `entries` rows gain
  `"findings"`.
- **The CLI**: `list` prints `∅` for a row on a loop; `show` prints
  `absent: on a loop: …` or `absent: waits on a loop: …`. `--json` gains
  `"findings"`. The text `does not link:` remains only for an unknown todo.

**The call sites that change.** Each one links the way an entry does, with
`link_entity` and its genesis:

- `reading/src/view.rs`, `entries` (today `fpl::link_in(&spec, &specs,
  &set)`);
- `wasm/exports/src/lib.rs`, `next_changes` (today `fpl::link(&spec,
  &linkable)`), and the rows that it prints with `unlinked`;
- `wasm/src/reference.rs`, the exports `link` and `link_in`, and its test of
  a qualified reference;
- `wasm/src/snapshot.rs`, the two calls of `crate::link`;
- `wasm/exports/src/wire.rs`, the test that links with `fpl::link`;
- `wire/src/entry.rs`, `json_entry`, which prints `value` and `unlinked`;
- `viewer/src/view.ts`, the loop over `fold.functions` that calls
  `core.link_in` on each todo's function and then `marksOf` and
  `core.explain`: it calls `core.link_entity` with the todo's key, and its
  marks and series read the linked object; `viewer/src/stores.ts` reads
  `findings`;
- `cli/src/render.rs`, which prints `does not link: …`;
- `core/src/lib.rs`, the example in the crate's documentation.

## 4. The cases that showed the problem

Each case below gives a reading at `t` under one policy, for `t` during the
loop and for `t` after a repairing `revise`. "Today" is release 0.10.1.
The actors are `ada` and `bo`. The days are days of September 2026, and
`dN` is day `N` at noon.

**Case 1. A closed todo hides its spec, and `reopen` reveals it.**
`d1`: `add p --priority 30`. `d2`: `done p`. `d3`: `revise p --as p`; `p`
is completed, so its piece is `Flat(1.0)`, and a check at write time sees
no loop. `d4`: `reopen p`; the piece is `Ref(p)`. `d6`: `revise p
--priority 40`.

| `t` | Today | 0.11 |
|---|---|---|
| `d5` | `p` does not link: `p → p` | `p` absent, on a loop `p → p` |
| `d7` | `p` does not link | `p` 0.4 |

A reading at `d7` also reads `p` at `d2.5` as 1.0, where today it gives no
value at any instant.

**Case 2. Dates out of order.** `d1`: `add a --priority 20`, `add b
--priority 50`. On `d9`, with the clock at `d9`: `revise b --as a --at d2`,
`revise b --priority 50 --at d4`, `revise a --as b --at d3`. A check that
folds at `d9` sees `b` priced 0.5 and passes. The loop stands on
`[d3, d4)`.

| `t` | Today | 0.11 |
|---|---|---|
| `d2.5` | `a` 0.2, `b` 0.2 (the reading at `d2.5` admits neither `a`'s piece nor `b`'s second piece) | `a` 0.2, `b` 0.2 |
| `d3.5` | `a`, `b` do not link | `a`, `b` absent, on a loop `a → b → a` |
| `d5` | `a`, `b` do not link | `a` 0.5, `b` 0.5 |

No repair write is necessary: `b`'s piece at `d4` already removes the
reference.

**Case 3. A policy that binds more writes.** `d1`: `ada` writes `add x
--priority 30` and `add p --as x`. `d2`: `bo` writes `done x`. `d3`: `ada`
writes `revise x --as p`; under a policy that binds `bo`, `x` is completed,
and the check sees no loop. `d5`: `ada` writes `revise p --priority 40`.

| `t` | Policy | Today | 0.11 |
|---|---|---|---|
| `d4` | binds everything | `x` 1.0, `p` 1.0 | `x` 1.0, `p` 1.0 |
| `d4` | `--untrusted bo` | `x`, `p` do not link | `x`, `p` absent, on a loop `p → x → p` |
| `d6` | binds everything | `x` 1.0, `p` 0.4 | `x` 1.0, `p` 0.4 |
| `d6` | `--untrusted bo` | `x`, `p` do not link | `p` 0.4, `x` 0.4 |

**Case 4. Two processes on one store.** `d1`: `add p --priority 30`, `add
x --priority 60`. `d2`: process A runs `revise p --as x` and process B runs
`revise x --as p`. Each check runs before either append, so both pass, and
both appends land. `d4`: `revise x --priority 60`.

| `t` | Today | 0.11 |
|---|---|---|
| `d3` | `p`, `x` do not link | `p`, `x` absent, on a loop `p → x → p` |
| `d5` | `p`, `x` do not link | `x` 0.6, `p` 0.6 |

**Case 5. A loop across two stores.** Store `C` holds `c`; store `P` holds
`p` and `a`. `d1`: in `C`, `add c --priority 50`; in `P`, `add a --as
../C/c` (the check opens `C`, and `c` holds no reference), `add p
--priority 30`. `d2`: in `C`, `revise c --as ../P/p` (the check opens `P`,
and `p` holds no reference). `d3`: in `P`, `revise p --as a`; the words open
no other store, so the check cannot follow `a`'s reference into `C`. From
`d3`, `C/c → P/p → P/a → C/c`. `d5`: in `P`, `revise p --priority 30`. In
a finding, a todo of another store is named `genesis/entity`; the table
writes `C/c` for the todo `c` under the genesis of `C`.

| `t` | Reader | Today | 0.11 |
|---|---|---|---|
| `d4` | `P` and `C` | `p`, `a`, `c` do not link | `p`, `a`, `c` absent, on a loop `p → a → C/c → p` |
| `d4` | `P` alone | `a` absent (`C` not held), `p` absent | the same |
| `d4` | `C` alone | `c` absent (`P` not held) | the same |
| `d6` | `P` and `C` | `p`, `a`, `c` do not link | `p` 0.3, `c` 0.3, `a` 0.3 |

**Case 6. Two replicas that write offline.** Replicas `R1` and `R2` share
`d1`: `add p --priority 30`, `add x --priority 60`. `d2`: `R1` writes
`revise p --as x`, and `R2` writes `revise x --as p`. `d3`: the replicas
sync. `d4`: `R1` writes `revise p --priority 40` and syncs.

| `t` | Reader | Today | 0.11 |
|---|---|---|---|
| `d2.5` | `R1` alone | `p` 0.6, `x` 0.6 | the same |
| `d2.5` | `R2` alone | `x` 0.3, `p` 0.3 | the same |
| `d3.5` | after the sync | `p`, `x` do not link | `p`, `x` absent, on a loop `p → x → p` |
| `d5` | after the repair | `p`, `x` do not link | `p` 0.4, `x` 0.4 |

If `R2` writes `revise p --as x` at `d4` while `R1` writes `revise p
--priority 40`, the two writes are a conflict in `p`'s spec. `p`'s piece is
then `Least([Flat(0.4), Ref(x)])`, which still reads `x`, so `p` and `x`
stay on the loop until a write that has seen both settles the conflict (law
37).

**Case 7. A loop through a moved read.** `d1`: `add b --priority 50`,
`add a --priority 20`. `d2`: `revise b --as a`. `d3`: a program writes
`a`'s spec as `Shift(−1 day, Ref(b))`, so `a` reads `b` one day earlier.
`d5`: `revise b --priority 50`. `d7`: `revise a --as b`.

| `t` | Today | 0.11 |
|---|---|---|
| `d4` | `a`, `b` do not link | `a`, `b` absent, on a loop `a → b → a` (the first step moved) |
| `d6` | `a`, `b` do not link | `b` 0.5; `a` absent, on a loop `a → b → a` (the first step moved) |
| `d8` | `a`, `b` do not link | `a` 0.5, `b` 0.5 |

At `d6`, `b`'s piece in force holds no reference, so `b` is on no loop.
`a`'s piece in force holds a moved read of `b`, and `b`'s earlier piece
reads `a`, so `a` stays on the loop. The exact walk would read `a` at `d6`
as `b` at `d5`, 0.5: this is the cost of the rule of section 2. The
`revise` of `b` at `d5` does not heal `a`; the `revise` of `a` at `d7`,
which removes the moved read from `a`'s piece in force, heals it. `show a`
at `d6` names `a` as the todo to revise, because `a` holds the first moved
step.

**What is left for a check at write time.** The check is a courtesy. It can
refuse a write that puts the written todo on a loop at the write's own
instant, under the writer's policy, in the stores that the command opens.
It catches none of the seven cases above, by their construction. Nothing
depends on it: a loop that it misses reads `∅` at its instants, and an
ordinary `revise` heals it. So the check needs no lock and does not need to
run inside the store's decision (`EventStore::decide`), because a race
between two writers is harmless.

## 5. The laws

Each law below is a property that a test can run. The numbers continue
SPEC §9, whose last law is 92. Law 93 is the law that
`design-cli-references.md` proposes. This note restates it, and stage 2
(section 9) adds it with laws 94 to 98.

### The type that the laws read

A reading of a row at `t` is one value of one type: a number, `∅`, or
"does not link", together with the SET of findings at `t`. "Does not link"
holds exactly when the set holds an `Unknown`. The laws below state each
property on this pair, so that no law can read the value and the findings
apart.

### Laws that the change restates

- **§7.2, "Refusals are values."** The sentence "A cycle is refused where
  it is REACHED" becomes: "A loop reads `∅` where and when it is reached:
  a todo on a loop at `s` reads `∅` at `s`, and a loop that no read of a
  row reaches changes nothing that the row reads."
- **§7.2, "A qualified reference."** "A cycle is refused across members as
  within one" becomes: "A loop across members reads `∅` as a loop within
  one member does. A node is its genesis and its key, so a loop that leaves
  a member and comes back to it returns to the node where it started."
- **Law 14, "Linking is bind."** Linking is total: for every term, specs
  and set of stores, `link` returns a `Linked`, and never refuses. A closed
  term links to itself with no finding. For a node `x` and an instant `s`
  at which `x` is on no loop, `link_entity(x)` and the anonymous
  `link(specs[x])` read the same value and the same findings at `s`. At an
  instant at which `x` is on a loop, `link_entity(x)` reads `∅` and holds
  `x`'s loop, and `link(specs[x])` reads `x`'s piece with each reference to
  a node on a loop read as `∅`. So the first clause of today's law 14 holds
  only off the loops: an anonymous term is no node, and it cannot be on a
  loop. The linked term is in `mk_piecewise`'s normal form. A loop finding
  is a path that starts and ends at one node; each same-instant step is a
  reference of a piece in force at the finding's instant, and each moved
  step is a reference of some piece of the reach. On `fpl_laws.rs`'s
  generators, `acyclic_specs()` as today and `open_specs()` (below); and
  against `conformance/link.py`.
- **Law 18 (c).** Against a store, the row of `x` is `link_entity` of `x`:
  `Absent` where `x` is known and has no function, and `x`'s function, with
  its gate, where it has one. A reference to a node that no event names
  reads `∅` in the closed term and adds `Unknown` to the findings at every
  instant at which the walk meets it. The row at `t` does not link exactly
  where its findings at `t` hold an `Unknown`; otherwise it reads its linked
  term at `t`. Where both a loop and an unknown node are met at `t`, the
  row does not link, and its findings hold both.
- **Law 41.** The clause on qualified references holds with "a loop across
  members reads `∅` as within one" in place of the refusal.
- **Law 2, the prefix law,** is about the folds, and it does not change.
  Its consequence for prices becomes true for same-instant reads: in a
  reading at `t`, a piece whose instant is after `s`, of a node that only
  same-instant reads reach, changes nothing at `s`. Today such a piece,
  where it closes a loop, makes the row "does not link" at `s` as well. Law
  96 states this.

### Law 93, restated

93. **A todo priced as another reads it at every instant.** In any store,
    at every instant `t` at which `p` is on no loop and its findings hold
    no `Unknown`: (a) where the piece in force of `p`'s function at `t` is
    `Ref(x)`, `p` reads at `t` what `x` reads: the same number, or `∅`
    where `x` reads `∅` or is on a loop; (b) where that piece is a `Least`
    of references, `p` reads the least of the members' values that are
    numbers, and `∅` where no member reads a number. (c) `p` reads `∅`
    because of its own loop exactly when its findings at `t` hold a loop
    that starts at `p`, and `p` does not link at `t` exactly when its
    findings at `t` hold an `Unknown`. A piece that no same-instant read
    reaches at `t`, of a node that no moved read reaches, decides nothing.
    The generator draws histories of `x` and `p` with revisions,
    completions, cancellations, reopenings, conflicts, and earlier pieces
    that loop or name an unknown todo. Tests:
    `fold_laws.rs::a_todo_priced_as_another_reads_its_row`,
    `fold_laws.rs::an_earlier_piece_decides_nothing`.

### New laws

94. **A link reads what the walk reads.** For all specs, environments and
    instants `s`, `link_entity(x)` reads, at `s`, the value `V(x, s)` of
    section 1.4, to 1e-9, and the findings of section 1.4. The test holds a
    direct implementation of section 1 as its oracle: it decides the loop
    question by a search over the pieces in force at `s` and the reach of
    each moved read, and it evaluates `V(x, s)` by recursion, with no closed
    term. Generator: `open_specs()`, specs over the generator's todos whose
    terms draw `Ref` beneath every constructor, `Piecewise` with knots on
    the grid, and references to an unknown todo, so that loops stand at some
    instants and not at others; and `an_env()`. Test:
    `fpl_laws.rs::a_link_reads_what_the_walk_reads`.
95. **A loop heals by a revise.** Take a loop finding of a todo at an
    instant `s₀`, and a todo `y` of its path up to and including the holder
    of its first moved step (every todo of the path where no step is moved).
    After a write at `r` that gives `y` a term with no reference, and that
    descends from every spec write of `y` that the store holds, that finding
    is held by no row at any instant `s ≥ r`. In particular, `y` is on no
    loop at any `s ≥ r`. A `revise` of a todo after the first moved step
    need not heal the loop, because the moved read still reaches the todo's
    earlier pieces. Generator: `a_log_with_loops()`, which is
    `a_log_with_absence` with references drawn more often, and drawn beneath
    `Shift`, `Within`, `After`, `Recur` and `Periodic`; then `a_repair()`,
    which picks a finding at the last instant of the log and a todo `y` of
    its healing part, and appends a `revise` of `y` dated after every event.
    Also on `two_writers()` with loops drawn on both sides, synced, then
    repaired. Test:
    `fold_laws.rs::a_revise_of_a_todo_on_the_path_heals_the_loop`. This law
    is over sequences, so it runs once at 20,000 cases before its stage is
    ready.
96. **A reading is local in time.** Replace a piece of a node `y`'s
    function by any term, where no same-instant read of the walk from a row
    at `t` reaches that piece, and no moved read of that walk reaches `y`:
    the row's value and findings at `t` stay the same. Generator:
    `open_specs()` and a splice that replaces one piece of one node on an
    interval that the walk does not reach; and, for stores,
    `a_log_with_loops()` with a pair of revisions appended inside such an
    interval. Test:
    `fpl_laws.rs::a_piece_that_no_walk_reaches_decides_nothing`.
97. **Readers agree.** Two readers who hold the same objects read, under
    the same policy and at the same instant, the same rows, the same closed
    terms and the same findings, whatever the order in which the objects
    arrived. Generator: `two_writers()` and `clones()` with
    `a_log_with_loops()`'s specs, united in both orders, and any linear
    extension of the DAG (law 25). Test:
    `fold_laws.rs::readers_of_one_object_set_read_one_loop`. This law is
    over sequences, so it runs once at 20,000 cases before its stage is
    ready.
98. **A store with no loop reads as before.** Where the `link` of release
    0.10 links a term (no loop and no unknown todo in any piece of any
    function that it reaches), the `link` of 0.11 gives the same closed
    term, byte for byte, with no finding, and every row reads as in 0.10.
    The test keeps the substitution of 0.10, about ten lines over
    `Term::try_cata`, as its oracle. Generator: `acyclic_specs()`,
    `a_log()` and `a_log_with_absence()` where the oracle links. Test:
    `fold_laws.rs::a_store_with_no_loop_reads_as_before`.

The two laws over sequences, 95 and 97, keep the count of `cases.rs` in the
tree, and they run once at 20,000 cases before the stage that adds them is
ready. A failing seed goes into the regressions file.

## 6. The vectors

**How I measured.** A test in a scratch copy of the tree, not in this pull
request, replayed each case of the view vectors with today's code and
checked that the tree reads the frozen value of each row (to 1e-9). Then,
at each asked instant `s`, it cut each function down to its piece in force
at `s` (nested schedules too), built the graph of references of those
pieces, called a todo on a loop when it reaches itself, and replaced each
reference to a todo on a loop, or to an unknown todo, by `Absent`. It
linked the cut functions with today's `link`, which then cannot meet a
cycle, and read them at `s`. A row on a loop reads `absent`. Under rule (a),
a row whose walk reaches an unknown todo reads "does not link".

The test also counted the pieces in force, of every todo of every asked
instant, that hold a reference beneath `Shift`, `Within`, `After`, `Recur`
or `Periodic`, that is, a moved read. There are none. So at every asked
instant, the walk of every row has only same-instant reads, the rule of
section 1.2 and the earlier rule that tracked exact instants give the same
loops, and the measurement is the meaning of this note for these rows. I
ran the test again for this revision of the note, and it gives the same
rows.

**`conformance/absent/view.py`** (304 rows). Under rule (a), 12 rows in 6
seeds change. All 12 read `value=None` today.

| Seed | Instants | Todo | Today | 0.11 | Why |
|---|---|---|---|---|---|
| 5 | 2026-10-17 18:50:42, 2026-10-17 20:52:59, 2029-12-14 | `alpha` | `None` | `'absent'` | the piece in force is `OffsetBy(delta=Ref(alpha), …)`: a loop of one |
| 12 | 2026-10-26 10:37:53, 2029-12-14 | `beta` | `None` | `'absent'` | the piece in force is `OffsetBy(delta=Ref(beta), …)`: a loop of one |
| 13 | 2029-12-14 | `alpha` | `None` | `1.0` | completed; the piece in force is `Flat(1.0)`; the earlier pieces name `delta`, which no event names, and `alpha` itself |
| 16 | 2026-10-22 12:01:34, 2029-12-14 | `alpha` | `None` | `1.0` | completed; the piece in force is `Flat(1.0)`; the head names `alpha` |
| 20 | 2026-10-25 09:36:53, 2029-12-14 | `gamma` | `None` | `'absent'` | the piece in force is `OffsetBy(delta=Conj((Absent(), Ref(gamma), Absent())), …)`: a loop of one |
| 23 | 2026-10-24 10:52:24, 2029-12-14 | `alpha` | `None` | `'absent'` | the piece in force is `OffsetBy(delta=Ref(alpha), …)`: a loop of one |

The heads of `alpha` in seeds 5, 16 and 23 hold a `Recur`, but no `Ref`
beneath it, so the `Recur` is no moved read.

Seed 13 at `2029-12-14` is the row that `design-cli-references.md` names.
Its change needs both parts of the rule: the earlier piece with `Ref(alpha)`
is a loop, and the earlier pieces with `Ref(delta)` name an unknown todo.
If only loops became local in time, the row would still read `None`.

One kind of change can surprise a reader: in seeds 5, 12, 20 and 23, a todo
whose own checklist would read 0.5 reads `absent`. The todo's spec refers to
the todo itself, through the delta of its checklist. `OffsetBy` passes over
an absent delta, so a cut rule would read the checklist. The decision reads
a todo on a loop as `absent` whole, and section 1.5 shows why the cut rule
is not compositional. So these rows follow the rule, and the rule is not
wrong.

Under rule (b), 4 more rows change: seed 13 at 2026-09-13 19:17:23
(`None` to `0.5`), at 2026-10-03 03:52:23 and at 2026-10-06 19:34:10
(`None` to `'absent'`), and seed 28 at 2029-12-14 (`None` to `0.5`). In each,
the piece in force reads `Ref(delta)`.

**`conformance/link.py`** (written by hand). Two cases change:

- `Ref(todo='x')`: `x` and `y` read each other at every instant. Today:
  `refused=Refused(kind='cycle', todos=('x', 'y', 'x'))`. In 0.11: `linked`
  is `Absent()`, every sample reads `∅`, and the findings hold the loop
  `x → y → x`, both steps same-instant, at every instant.
- `Ref(todo='z')`: `z` is unknown. The case still does not link, under rule
  (a). Its form changes: `linked` is `Absent()`, and the findings hold
  `Unknown('z')` at every instant.

The form of the case grammar changes (`refused` becomes `findings`), so
stage 2 rewrites the file by hand, from the laws, as it was written.

**Unchanged:** both files of `conformance/view/` (600 rows; the same
measurement, no row changes, and no event holds a `Ref`),
`conformance/recur.py` (it holds `Recur(todo=…)`, which reads the tendings
of a todo from the environment and is no reference), `conformance/fpl.py`,
`conformance/series.py`, `conformance/axis.py`, `conformance/absent/fpl.py`
and `conformance/absent/series.py` (closed terms), and
`wasm/conformance/term-json.json` (no `ref` kind). The other vectors hold no
term that a reading links.

Stage 2 regenerates `conformance/absent/view.py` with
`core/examples/generate_absent_vectors.rs`, by hand. The generator draws the
same logs from the same seeds, so the diff must show exactly the 12 values
above and nothing else. The rows of the view vectors keep their ten fields,
so no other row of any file changes form. A new file, `conformance/loop.py`,
written by hand, holds the seven cases of section 4 with their findings.

## 7. Cost

Let `n` be the number of nodes that a link reaches, `e` the number of
references in their functions, and `K_S` the number of knots of the
functions of a component `S`.

- **Today.** `link` walks each function that it reaches once, with a memo
  for each variable (`Topo::settle`): `O(n + e)` steps, plus the size of
  the substituted term.
- **0.11, outside a component with a cycle.** The same walk, plus one
  search for strongly connected components, `O(n + e)`. The output is the
  same term.
- **0.11, inside a component `S`.** The knots of `S` cut the axis into at
  most `K_S + 1` stretches. On each stretch, one search on the graph of the
  members' same-instant reads, with an edge for each moved read:
  `O(|S| + e_S)`. So the gates cost `O(K_S · (|S| + e_S))`. A constructor
  that moves time adds no knot and no stretch, because a moved read does
  not track instants. The closed term of a member holds, for each stretch,
  its piece with the restricted terms of the members that it reads, so the
  output is at most `K_S + 1` times the size of the component's functions.
- **The evaluation of a closed term** costs what it costs today for the
  same term: the gates are `Piecewise` nodes, read in `O(log K)` each.

A component with a cycle is rare: today such a store does not link at all.
So the cost of 0.11 for a store that links today is one more search of the
graph.

**A memo keyed by the hash of a term, later.** The hash of a term is a fold
over the layer functor (`Layer<Hash> → Hash`), computed and never stored
(issue 125). A memo of a component's closed terms would sit where the link
memoises a variable today, in `fpl`'s `resolved`, keyed by the hashes of
the functions of the component and of the closed terms of the lower
components that it reads. The link reads no environment, so the key holds
none. Under SPEC §6's cache, the function name covers the code of `link`,
and the argument name is the hash of that tuple. A reading at a later
instant that adds no event to the component then reuses its terms. Nothing
in this design blocks that memo.

## 8. What a host does

No stored byte changes, so a host migrates nothing. The readings of some
rows change. A host can list those rows before it upgrades.

**The check, as a program.** Build this program outside the repository. It
depends on both releases under two names:

```toml
[dependencies]
before = { package = "prodrome-core", version = "=0.10.1" }
after = { package = "prodrome-core", version = "=0.11.0" }
```

For each store, it opens the store with each release
(`store::EventStore::new(dir, policy)`, `dag()`, `nodes()`), with the
host's own policy and payload. For each instant to check, it calls
`view::entries` with each release, and prints each row whose value differs
by more than 1e-9, or whose "does not link" differs, with the row's
findings from 0.11. The instants to check are the instants that the host
reads: the present, and the instants that its screens or reports ask for.
Where the host wants every instant, the knots suffice for the set of loops
and refusals: the instants at which an event of the store is dated, and
the knots of the specs that the events hold.

Every row that differs is a row that 0.10 reads as "does not link". So a
host that holds no such row at any instant that it reads sees no
difference, by law 98.

**The check with the command line.** A host that uses the command line runs
`list --json --at T` with each release and compares, for each row, the keys
`value` and `unlinked`. `list` shows only the open todos. For a closed todo,
run `show --json <id> --at T` with each release.

## 9. Stages

Each stage is one pull request, and each leaves the tree releasable.

1. **The walk.** Functions in `prodrome-fpl`, private to the crate: the two
   kinds of read of a term at an instant (section 1.2), as a fold over
   `TermF`; the components and the reach of a set of functions; and the
   gates of a component (section 1.3). No reading uses them yet. Their
   tests check that the reads are what the evaluator reads: over acyclic
   specs, linked with today's `link`, replace every reference that the walk
   from `s` does not reach by any closed term, and the value at `s` does not
   change. The oracle of law 94 goes into `core/tests/common/`. No reading
   changes.
2. **A loop heals.** `link`, `link_in` and the new `link_entity` return a
   `Linked` (section 3), and `LinkError` is removed. Every call site of
   section 3 links as an entry does. `prodrome-wire`, the wasm exports and
   the CLI carry the key `"findings"`. SPEC §7.2 and laws 14, 18 (c) and 41
   are restated, and laws 93 to 98 are added with their tests; the two laws
   over sequences run once at 20,000 cases. The tests that pin the old
   refusal are restated with their laws:
   `fpl_laws.rs::a_cycle_is_refused_and_named`,
   `fpl_laws.rs::a_todo_that_references_itself_is_a_cycle_of_one`,
   `sets.rs::a_loop_across_prodromes_is_a_cycle` and `link_vectors.rs`.
   `conformance/absent/view.py` is regenerated by hand, and the diff holds
   exactly the 12 values of section 6. `conformance/link.py` is rewritten
   by hand, and `conformance/loop.py` is added. `CHANGELOG.md` lists, under
   "Unreleased", each reading that changes and the vectors that were
   regenerated.
3. **The readers show the loop.** `show` prints `absent: on a loop: …`,
   `absent: waits on a loop: …` and the todos to revise; the viewer shows
   the path beside `∅`. The stage adds to the help text of `show` and
   `list` a sentence on what `∅` means on a loop.
4. **Release 0.11.0.** The workspace version becomes 0.11.0. The
   `CHANGELOG.md` section `[0.11.0]` holds the entries of stages 2 and 3,
   with the readings that change, the regenerated vectors, and the check of
   section 8 for a host. `docs/guide.md` gains the check as a section.

**What the stages of `design-cli-references.md` become.**

- Its stage 0 is this note and its stages 1 to 4.
- Its section 1, "A loop is permanent", and the repair by cancelling are
  replaced by a pointer to this note. The message `(through an earlier
  piece; a revise cannot repair it)` is not printed. Its table row "any
  piece … reaches a loop" becomes "the piece in force reaches a loop at
  `t`: `absent`, on a loop".
- Its stage 1 no longer adds law 93, which stage 2 of this note adds. The
  loop check of its section 3 is a courtesy that refuses a loop at the
  write's own instant, and it runs outside the store's decision.
- Its stage 4 corrects the reading of two `--with` directories of one
  genesis, which are read last-wins today and not as one member, as the
  review of pull request 124 found (issue 125).
- Its `waits on` lines name a loop and the todos to revise from the
  findings.

## 10. What this design does not do

Each item was weighed on issue 125 and is not chosen:

- **An event that retires an earlier piece.** The decision repairs a loop
  by an ordinary `revise`, so a new stored event is not needed (issue 125).
- **A reference by hash with an update step.** The step writes an event
  only because another event exists, which the store does not do (issue
  125).
- **A reference that also stores the events its writer saw.** It changes
  law 21, and the decision repairs a loop without it (issue 125).
- **A group of mutually recursive functions.** A price is a function of the
  instant alone, so a group has a meaning only for a guarded recurrence,
  which section 2 leaves for later (issue 125).
- **A snapshot constructor and the hash of a term.** A constructor that
  refers to one function by its hash never follows and never loops, and the
  hash of a term is a fold computed and never stored. Both come later and
  nothing here blocks them: `link` treats a reference by hash as a closed
  term. For the place of the memo, see section 7 (issue 125).
- **A loop of waits.** `chain_order` and `ChainError::Cycle` order the
  completions that `After` nodes wait for, not references to prices, and
  they change no reading. They stay as they are in 0.11 (issue 125's
  decision is about references).
