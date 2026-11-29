# Design: a loop of references heals

This note was written before any of its code. It answers issue
[#125](https://github.com/fulfilium/prodrome/issues/125), whose last comment
records the maintainer's decision. For what was implemented, see `SPEC.md`
and `CHANGELOG.md`. This note is stage 0 of
[`design-cli-references.md`](design-cli-references.md).

## Status

This note proposes no code. Its stages (section 9) end with release 0.11.0.
After them, the stages of `design-cli-references.md` can be built.

Section 1 DEFINES the meaning: a function that gives the standing of one
todo at one instant. Section 3 SKETCHES how a program can build a schedule
of standings over all time. Where the two disagree, section 1 decides, and
law 94 is the test that judges the construction against it.

The reviews of pull request 128 settled these choices, and the note uses
them:

- **Two kinds of read.** For the question "is this todo on a loop", a
  reference beneath `Shift`, `Within`, `After`, `Recur` or `Periodic` (a
  moved read) reaches every piece of its target, as today's `link` reaches
  every piece. Any other reference reaches only the target's piece in force
  at the instant asked. The value of a todo on no loop is exact. For the
  reasons, see section 2.
- **A reference to an unknown todo** makes the reading "does not link"
  only at the instants at which the walk of section 1 meets it (rule (a)).
  The other rule that was weighed, rule (b), reads it as absent, as a
  `RefIn` to a store that the reader does not hold reads today. Rule (b)
  changes 4 more rows of the frozen vectors (section 6).
- **One precedence.** A todo on a loop reads absent. Otherwise a todo
  whose walk meets an unknown todo does not link. Otherwise it reads its
  value.

## 0. Words in this note

- A **reading** is the answer of `view::entries(nodes, t, policy)`: one row
  per todo, at the instant `t`, under a policy (SPEC §5, §6.7).
- A todo's **function** is its price as a function of time, `flatten`'s
  term for the todo (SPEC §6, item 4). A function is a schedule: a **head**,
  and a **piece** at each instant at which a write changed the todo's spec,
  checklist or state.
- The **piece in force** at an instant `s` is the last piece whose instant
  is at or before `s`, or the head where there is none.
- A **node** is a todo as the link names it: the pair of a prodrome and a
  key. A prodrome is named by its genesis, or is the legacy chain, which has
  no genesis and which no `RefIn` can name. `Ref(p)` in the prodrome `G` and
  `RefIn(G, p)` in another prodrome name one node.
- A **set of stores** is the one input of a link: each prodrome of the
  reading, with the function of each of its keys and its environment. The
  home prodrome of a row is a member of the set like every other.
- A **moved read** is a reference beneath `Shift`, `Within`, `Periodic`,
  or the `term` branch of `After` or `Recur`, where the evaluation reads at
  another instant. A **same-instant read** is any other reference. The
  `pending` branch of `After` and `Recur` moves no time itself, so a
  reference in it takes the kind of what is above it: same-instant at the
  top of a piece, moved beneath one of the constructors just named
  (section 1.2 decides, and its walk keeps the parent's mode there).
- A **standing** is what a todo reads at one instant: `OnLoop`, `Unknown`
  with a set of nodes, or a value (a number or `∅`).
- **`∅`** is "no value", the value of `Absent` (SPEC §7). A reader prints
  it as `absent`.

## 1. The meaning

### 1.1 What a reading holds

A reading at `t` under a policy `P` holds these values, exactly as today:

- The events that it admits are the events dated at or before `t`. A
  `SpecRevised` and a lifecycle event count only where `P` binds them. A
  record's payload counts whoever wrote it (SPEC §6, items 1 to 3).
- The function `F(n)` of each node `n` is `flatten(t, P)` of the node's
  prodrome at its key. Its head is the checklist of the todo's EARLIEST spec
  and checklist: the writes that no other write to their register precedes
  (`fold::earliest`). The head extends to the start of the time axis. A key
  that some event mentions and that has no function has the function
  `Absent` (`fold::link_specs`).
- Where a register holds two candidates, the piece is `Least` over the
  WORLDS in force (`todo::worlds`). A checklist is `OffsetBy(spec, …)`. So
  a piece can hold a nested `Piecewise`: the spec of a world, inside a
  `Least` or an `OffsetBy`.
- `env(n)` is the environment of the node's prodrome at `t` under `P`: the
  candidate bindings and the tendings that `After` and `Recur` read (SPEC
  §6, item 1).

The functions are those of the reading's instant `t`. An evaluation at
another instant `s` reads the same functions. A piece that a write dated
after `t` would add is not in the reading.

### 1.2 The definition

The definition is four functions over one instant `s`. None of them holds
an interval. The walk has two modes: **at `s`**, and **every piece**.

```
-- The steps that a term takes, read in a mode.
walk(term, mode, s, seen, stop):
  for each child c of term, in declaration order:
    Piecewise in mode at s:          only the branch in force at s
    Piecewise in mode every piece:   every branch
    Shift, Within, Periodic, and the term branch of After and Recur:
                                     the children in mode every piece
    the pending branch of After and Recur, and every other child:
                                     the children in the same mode
    Ref(y), or RefIn(g, y) where the set holds g and y:
      step to y in this mode;
      if y is in stop at s (mode at s only): do not enter y
      else enter F(y) in this mode
    RefIn(g, y) where the set does not hold g or y:
      no step                                       -- it reads ∅ (law 41)
  seen holds (node, mode) pairs; a pair already in seen is a step, and the
  walk does not enter it again. A node that the set does not hold has no
  function: the walk steps to it and stops there.

-- Is x on a loop at s: does the walk come back to x?
returns(x, s) = walk(F(x), at s, s, {}, stop = {}) steps to x

-- The standing of the node x at s.
standing(x, s):
  if x's prodrome or key is not in the set:    Unknown({x})
  if returns(x, s):                            OnLoop
  let met = the steps of walk(F(x), at s, s, {}, stop = R), where R is the
            set of nodes y with returns(y, s)
  if met holds nodes that the set does not hold:
                                               Unknown(those nodes)
  otherwise:                                   Value(eval(F(x), s, env(x)))

-- The evaluation of SPEC §7, with one leaf rule.
eval(term, s, env):
  as fpl::eval, with each Ref(y), or RefIn(g, y) where the set holds g and
  y, read at the instant s' that SPEC §7 gives (s, s + δ, a sample of a
  Within, the slid instant of an After or a Recur, phase(s) for a Periodic)
  as:
    ∅                          where returns(y, s')
    eval(F(y), s', env(y))     otherwise
  and each RefIn(g, y) where the set does not hold g or y as ∅
```

The mode **every piece** starts at the constructor, not at a reference.
Beneath `Shift`, `Within`, `Periodic`, and the `term` branch of `After` and
of `Recur`, every branch of every nested `Piecewise` counts and every
reference is a moved read, whether or not the walk has met a reference yet.
The `pending` branch of `After` and of `Recur` is read at `s`, so it stays
in the mode of its parent. A **same-instant read** is a step in mode at
`s`, and a **moved read** is a step in mode every piece.

An unqualified `Ref(y)` to a key that its prodrome does not hold is a step
to a node that the set does not hold. A `RefIn(g, y)` to a prodrome or an
entity that the set does not hold is no step and reads `∅`, as today (law
41). A node of another prodrome is evaluated in its own environment
`env(y)`, as `link_in` does today when it compiles a member's term against
the member's environment (SPEC §7.2).

**One precedence.** `OnLoop` comes first, then `Unknown`, then the value.
`OnLoop` is a value, `∅`, that a constructor consumes: `Least` passes over
it, and the other constructors read it as SPEC §7 reads an absent child.
`Unknown` makes the row "does not link", as today. A todo on a loop whose
walk also meets an unknown node reads `OnLoop`.

**What a todo on a loop reads is not its reader's business.** In the walk
of `standing`, a same-instant read of a node `y` that is on a loop at `s`
is a step to `y`, and the walk does not enter `y`. So a todo that reads `y`
at `s` reads `∅` for it, whatever `y`'s own piece names. With
`y₁ = Conj([Ref(y₁), Ref(u)])`, `u` unknown, and `y₂ = Ref(y₂)`, the todos
`z₁ = Ref(y₁)` and `z₂ = Ref(y₂)` both read `∅`. A moved read stays
conservative here, as it is for unknown nodes: in mode every piece the walk
enters every node, a node on a loop too, so a moved read of `y₁` meets `u`,
and its reader does not link.

**The walk and the evaluation agree.** The walk of `standing(x, s)` steps
to every node that `eval` of `x` at `s` can read: at `s`, through the
branch that `eval` takes, `pending` included; beneath a constructor that
moves time, through every branch. It enters every such node except the
nodes on a loop at `s`, which `eval` reads as `∅` and does not evaluate. So
where `standing(x, s)` is a value, `eval` never reads a node that the set
does not hold, and never evaluates a node `y` at `s'` whose own walk meets
one: the walk of `x` entered `y`, in the mode that covers `s'`, and
everything that `y` reaches from there. So inside `eval`, every reference
reads `∅` (for a node on a loop) or a value.

**Why the moved read is conservative for unknown nodes too.** A moved read
reaches every piece of its target, so it meets an unknown node in an
earlier piece, and the row does not link wherever the piece that holds the
moved read is in force. The exact rule would make the row "does not link"
on a set of instants that a `Periodic` repeats without end, and section
3's schedule has finitely many knots. The rule is today's rule, kept only
behind a moved read.

### 1.3 The definition ends

The walk keeps the pairs `(node, mode)` that it has entered, and it enters
each pair at most once. So each walk takes at most `2n` entries, where `n`
is the number of nodes. `returns` and `standing` each run a fixed number of
walks for each node.

`eval` can call itself through references. Take a chain of calls
`eval(F(x), s) → eval(F(y₁), s₁) → eval(F(y₂), s₂) → …`, and let `yⱼ` be
the first node of the chain that repeats an earlier `yᵢ` (`y₀ = x`). The
call for `yᵢ` at `sᵢ` was made because `returns(yᵢ, sᵢ)` is false. Each
call of the chain after `yᵢ` reads a reference that `eval` reads: either in
the branch in force at the instant of the call, with no constructor that
moves time above it, which the walk of `yᵢ` at `sᵢ` takes in mode at `sᵢ`,
or beneath such a constructor, where the walk is in mode every piece and
takes every branch. Once the walk is in mode every piece, it stays there and
takes every reference of every piece. So the walk of `yᵢ` at `sᵢ` steps to
every node of the chain after `yᵢ`, and to `yⱼ = yᵢ`. Then `returns(yᵢ, sᵢ)`
is true: a contradiction. So a chain of calls visits each node at most
once, and its depth is at most `n`. Each call evaluates one term, which
reads finitely many instants (at most 65 for a `Within`). So `standing` is
total.

The two inputs of the third review's first finding check this proof:

- `F(a) = Shift(+1 day, Piecewise(Flat(0.5), [(d5, Shift(−1 day, Ref(a)))]))`
  at `s = d4.5`. The walk enters the `Shift` in mode every piece, takes both
  branches of the `Piecewise`, and steps to `a`. So `a` is `OnLoop` at
  `d4.5`, and `eval` is never called.
- `F(a) = Shift(+1 day, Piecewise(Flat(0.5), [(d5, Ref(u))]))`, `u` unknown,
  at `s = d4.5`. The walk takes both branches in mode every piece and steps
  to `u`. So `a` is `Unknown({u})` at `d4.5`, and `eval` is never called.

### 1.4 The path of a loop

The path that a person sees is computed on demand, and `Linked` does not
hold it. `loop_path(x, s)` is the walk of `returns(x, s)`, depth first in
declaration order of the children and in the order of the instants of a
function's pieces, stopped at its first step back to `x`. The path is the
ACTIVE chain of that walk at that moment: the nodes that the walk has
entered and not yet left, from `x`, and the step back to `x`. A branch that
the walk entered and left before it returned is not in the path. Each step
carries its own kind: **same-instant** for a step in mode at `s`, and
**moved** for a step in mode every piece. With `F(a) = Conj([Shift(−1 day,
Ref(c)), Ref(b)])`, `F(c) = Flat(0.5)` and `F(b) = Ref(a)`, the walk enters
`c` and leaves it, and the path is `a → b → a`, both steps same-instant.

The order of the children and of the pieces is a fact of the stored terms,
so the path does not depend on the order in which a program iterates over
a map. `loop_path(x, s)` starts at `x`, so two todos on one loop show the
loop from their own starts. The path names one loop. A store can hold
several loops through one todo, and a `revise` that removes one of them can
leave another.

### 1.5 A todo that reaches a loop

A reference to a todo on a loop reads `∅`. Each constructor then reads what
today's laws give for an absent child. No constructor needs to change:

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

### 1.6 Is the meaning compositional?

Yes. `standing(y, s)` depends only on the node `y`, the instant `s`, the
functions and the environments. It does not depend on the place in a term
where the reference stands, or on the node where an evaluation started. So
every reference to `y` at `s` reads one value, and the value of a term at
`s` is a function of the values that its children have at the instants
that SPEC §7's rule reads. That is SPEC §7's compositional semantics with
one more leaf rule, for a reference.

A rule that reads only the reference that closes a cycle as `∅` (a "cut")
is not compositional. With `x = Conj([Ref(y), Flat(0.5)], p = −1)` and
`y = Offset(0.5, Ref(x))`, the cut from `x` reads `y` as `∅` and `x` as
0.5; the cut from `y` reads `x` as 0.5 and `y` as 0.75. Then `y` has two
values, one inside `x` and one as its own row. The decision's rule reads
both as `∅`.

**Where the meaning is a least fixed point.** The walk is reachability: the
least fixed point of one step of the two kinds of read. Only this part is a
least fixed point.

**Where it is not.** The values are not a fixed point that is chosen among
several. Once the nodes on loops read `∅`, the remaining calls form a
well-founded recursion (section 1.3), so the values have one solution, by
induction. The least fixed point of the price equations in the information
order would be different: it gives `⊥` to a todo on a loop and to every
todo that reaches one, because every constructor is strict in `⊥`. That is
today's "does not link", spread to every todo upstream. The decision gives
`∅`, the identity of `Least` and `Conj`, instead of `⊥`, which absorbs
everything. That choice keeps the damage of a loop on the loop.

## 2. The constructors that move in time

Five constructors read a child at an instant other than `s`: `Shift`,
`Within`, `After`, `Recur` and `Periodic`. A reference beneath any of them,
except in the `pending` branch of `After` and `Recur`, is a moved read. A
`pending` branch is read at the instant of its `After` or `Recur`, so a
reference in it keeps the kind of what is above: moved when that `After`
or `Recur` is itself beneath a constructor that moves time. For the walk, a moved read reaches every piece of its
target and of everything the target reaches. For the value, `eval` reads
the target's piece in force at the instant that SPEC §7 computes:

| Constructor | The instants at which `eval` reads a reference beneath it |
|---|---|
| `Shift(δ, a)` | `s + δ`, clamped to the time axis |
| `Within(w, p, a)` | the 65 samples of `[s, s + w]` |
| `After(e, anchor, term, pending)` | `s` for `pending`; `s − (τ − anchor)` for `term`, for each candidate `Completed(τ)` with `τ ≤ s`; nothing for `Cancelled` |
| `Recur(x, anchor, term, pending)` | `s` for `pending`; `s − (τ − anchor)` for `term`, with `τ` the last tending of `x` at or before `s` |
| `Periodic(period, anchor, a)` | `phase(s)`, an instant of `[anchor, anchor + period)` |

**The one rule for 0.11.** A loop that passes through one of the five
constructors reads absent wherever the piece that holds the moved read is
in force, whatever instants `eval` would read. Reasons:

- The rule is finite. The instants that a moved read reaches can be
  shifted along a path, sampled 65 times, set by the environment, or
  repeated with a period without end. A schedule with finitely many knots
  cannot hold such sets. Under the rule, the standing of a node changes
  only at knots of the functions that its same-instant reads reach
  (section 3).
- The walk needs no environment. Only `eval` reads one.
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
still reaches the other's earlier pieces. So a `revise` of the TARGET does
not remove that loop. A `revise` of the todo that HOLDS the moved read,
which removes the read from its piece in force, removes it from the
revise's instant on. A `revise` of a todo on a same-instant step removes
the loop through that step. `loop_path` marks each step with its kind, so
a reader can see which writes remove the loop that the path shows. The path
shows one loop, and another loop through the same todo can remain (law 95
gives what is true after a revise).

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
A host can count them in 0.11: they are the rows on a loop whose
`loop_path` holds a moved step.

**A bound on the work of one standing.** Let `n` be the number of nodes and
`e` the number of references in all the functions. One walk enters each
node at most twice, so it costs `O(n + e)`. The evaluation then evaluates
each node at most once on each chain of calls (section 1.3), at the
instants that SPEC §7 computes, as today's evaluator of a linked term does;
each node it reads costs one more walk, or a lookup where a program
memoises the walk of a node at an instant.

## 3. What `link` returns (a sketch)

This section sketches how a program can build, for each node, a schedule
of standings over all time. It is not the definition. Law 94 judges it:
for generated stores, the schedule read at `s` equals `standing(x, s)` of
section 1.

### The result

`link(node, stores)` returns a `Linked`: a schedule over the time axis, with
finitely many knots, of one sum:

```
Standing = Term(Closed) | OnLoop | Unknown(BTreeSet<Node>)
```

`Linked` has private fields. A consumer reads it by matching the sum at an
instant, or over each stretch of the schedule. So no consumer takes a closed
term without the case that the term belongs to, and the knots at which the
standing changes are knots of the schedule. `Linked` holds no path.

A row of a reading is at ONE instant. So an `Entry` holds the standing of
its todo at the reading's instant, and, where that standing is `OnLoop`,
the path of `loop_path` at that instant, computed when the reading is made,
where the set of stores and the instant are at hand. `json_entry`, `Rows`
and the command line read the path from the `Entry`, and need no stores.

`link` takes ONE input beside the node: the set of stores, in which the
node's own prodrome is a member. A caller with one store passes a set of
one. A node whose prodrome or key the set does not hold links to `Unknown`
of that node at every instant. `link_term(term, prodrome, stores)` links an
anonymous term, a term that is no node's function, as if it were the
function of a node of `prodrome` that nothing refers to. An anonymous term
cannot be on a loop.

### The knots

The walk of `x` at `s` depends on `s` only through the pieces in force at
`s` of `x` and of the nodes that its same-instant reads reach, nested
`Piecewise` included. A moved read reaches every piece, which does not
depend on `s`. So the standing of `x` can change only at the knots of those
functions, nested knots included. These knots cut the axis into finitely
many stretches, and on each stretch the walk, and so `OnLoop` and `Unknown`,
is the same.

### A construction

1. **The components.** One search finds the strongly connected components
   of the graph whose edges are all the references of all the pieces, in
   every branch, of all the functions of the set. This is the graph that
   `link` walks today. A node whose reach holds no cycle and no node that
   the set does not hold gets today's closed term, as one `Term` stretch.
2. **The components in order.** The components are built from the bottom
   up, each after every component that its references reach.
3. **The stretches of a node.** For a node `x` of a component with a cycle,
   or whose reach meets an unknown node, the knots of the functions that
   its same-instant reads can reach cut the axis into stretches. On each
   stretch, the walk at any instant of the stretch gives `OnLoop`,
   `Unknown` or neither.
4. **The term on a stretch.** On a stretch where the standing is neither,
   the term of `x` is its piece in force on the stretch, with each nested
   `Piecewise` at a same-instant position cut to its branch in force on the
   stretch, and each reference replaced: a same-instant reference to `y` by
   `y`'s schedule restricted to the stretch, read as a term (`OnLoop` as
   `Absent`); a moved reference to `y` by `y`'s whole schedule read as a
   term. A moved reference to a member of `x`'s own component cannot occur
   on such a stretch, because it would put `x` on a loop there. `y`'s whole
   schedule holds no `Unknown`, because `x`'s walk reaches all of it. The
   restriction is `Schedule::join` with an outer schedule that holds `y`'s
   schedule on the stretch. The members of a component that are on no loop
   on a stretch form an acyclic graph of same-instant reads, and they are
   built in a topological order of that graph.
5. **Another prodrome.** A node of another member is built in that member,
   and its terms are compiled against that member's environment
   (`chain::compile`), as `link_in` does today, so that its `After` and
   `Recur` nodes read their own history. A node of the home prodrome is not
   compiled, as today.

The construction ends: each component is built once, its stretches are
finite, and on each stretch the members are built once. The schedule of
each node depends only on the schedules of the nodes that it reads, so
every topological order gives the same terms.

The reviews of pull request 128 found these inputs, which the construction
must meet and which law 94 names as cases: a `Within` whose samples miss
another node's stretch; a loop across two stores that returns to its home
node; a checklist or a conflict whose nested `Piecewise` holds the moved
read in a branch that is not in force; a `Periodic` over a todo whose
earlier piece names an unknown todo; a node whose only reference to an
unknown todo is in an earlier piece; a reference from another store to a
home node that holds an `After`; a `Piecewise` beneath a `Shift` whose
branch not in force holds a reference back to the todo, or to an unknown
todo; a same-instant read of a todo on a loop whose own piece names an
unknown todo; `x = Conj([Ref(y), Shift(−1 day, Ref(y))])` with `y =
Ref(x)`, revised at `y`; and a walk that enters and leaves a branch under a
moved read before it returns.

### What becomes of the cycle errors

- **`LinkError` is removed, with its variant `Cycle`.** A loop is the
  standing `OnLoop`, and its path is `loop_path`. An unknown node is the
  standing `Unknown`, which replaces `LinkError::Unknown`. "Does not link"
  is the standing `Unknown` at an instant.
- **`ChainError::Cycle` stays as it is in 0.11.** `chain_order` and
  `compile_chain` order the WAITS of `After` nodes, the completions that a
  term waits for, and not references to prices. A loop of waits changes no
  reading, because `compile` reads only the environment. The decision is
  about references, so this note leaves them alone.

### What a reader can show

For a row at `t`, a reader matches the standing at `t`:

- `OnLoop`: `absent: on a loop: p → x → p`, the path that the `Entry`
  holds, each step with its kind.
- `Unknown`: `does not link: Ref("u") names no known todo`, one line for each
  node of the set, only at instants at which the walk meets `u`.

`show` gives one loop's path and promises nothing more. A `revise` of a todo
of the path can remove that loop and leave another: with `x = Conj([Ref(y),
Shift(−1 day, Ref(y))])` and `y = Ref(x)`, the path from `x` is `x → y → x`,
both steps same-instant, and a `revise` of `y` leaves `x` on the loop
through the moved read, which still reaches `y`'s earlier piece. Then the
next reading shows that loop's path. This input is a named case of law 94.

### The public items that change

- **`prodrome-term`**: none. `TermF`, `Term`, `Schedule` and the smart
  constructors do not change. The restriction uses `Schedule::join`.
- **`prodrome-fpl`**:
  - `fpl::link(term, specs)` and `fpl::link_in(term, specs, stores)` are
    replaced by `link(node, stores) -> Linked` and `link_term(term,
    prodrome, stores) -> Linked`. Both are total.
  - New: `fpl::Linked`, with private fields, and its sum `fpl::Standing`;
    `fpl::Node` (a prodrome and a key); `fpl::loop_path(node, s, stores)`
    and its `fpl::Step` (same-instant or moved).
  - `fpl::Stores` holds the home prodrome as a member: its key is a
    prodrome, a genesis or the legacy chain, and no longer only a genesis.
  - `fpl::LinkError` is removed.
  - `chain::ChainError`, `chain::chain_order` and `chain::compile_chain` do
    not change.
- **`prodrome-reading`**:
  - `view::entries` links each row with `link(node, stores)`, where
    `stores` is `fold::stores` of the reading with the legacy prodrome as a
    member, and computes `loop_path` for each row that is `OnLoop`.
  - `view::Price` holds the function, one `Linked`, and the standing at the
    row's instant with its path where it is `OnLoop`, with private fields.
    `Entry::value` and `Entry::unlinked` read that standing, and
    `Entry::linked` returns `&Linked`.
  - `fold::stores` gives the legacy prodrome as a member.
- **`prodrome-wire`**: `json_entry` gains one key, `"loop"`: the path that
  the `Entry` holds where the row is `OnLoop`, else `null`.
  `"unlinked"` comes from the standing `Unknown`. No other key changes.

**Every function that takes `&Closed` today**, and what it takes after.
The functions over `Closed` stay, because a term with no reference
(`Closed::of`) and a compiled term are closed. A consumer of a link reaches
them only by matching a `Term` stretch of a `Linked`:

| Function | Today | After |
|---|---|---|
| `fpl::fulfillment` (`fpl/src/fpl.rs`) | `&Closed` | the same; `Linked::at(s)` matches the standing and calls it on a `Term` |
| `fpl::explained` (`fpl/src/fpl.rs`) | `&Closed` | the same; the explanation of a `Linked` at `s` is the standing, with an explanation for a `Term` |
| `observe::next_change` (`fpl/src/observe.rs`) | `&Closed` | the same, and a form over `&Linked`: the earlier of the next knot of the schedule at which the standing changes and the next change of the `Term` in force, inside its stretch |
| `breaks::series_knots` (`fpl/src/breaks.rs`) | `&Closed` | the same, and a form over `&Linked`: the knots of each `Term` stretch, a knot `∅` on each `OnLoop` stretch, and each `Unknown` stretch marked as a span with no line |
| `chain::compile` (`fpl/src/chain.rs`) | `&Closed` | the same; a `Linked` is compiled by mapping `compile` over its `Term` stretches |
| `chain::chain_order` (`fpl/src/chain.rs`) | a map of `Closed` | the same |
| `Closed::of`, `Closed::normalize` (`fpl/src/fpl.rs`) | | the same |
| `view::Entry::linked` (`reading/src/view.rs`) | gives `Option<&Closed>` | gives `&Linked` |
| `json::explain` (`wasm/exports/src/json.rs`) | `&Closed` | the same, called on a `Term` stretch |
| `wire::parse_closed` (`wasm/exports/src/wire.rs`) | gives `Closed` | the same, and a parse of the JSON of a `Linked` |

**The wasm exports** (`wasm/src/reference.rs`):

- `link(term, specs)` and `link_in(term, specs, stores)` give the JSON of a
  `Linked` (its knots and standings); `link_in` reads `stores` with the home
  member in it. A new export, `link_node(genesis, key, stores)`, links a node.
- `fulfillment`, `next_change`, `explain`, `compile` and `series_knots`
  accept a closed term, as today, or the JSON of a `Linked`. For a `Linked`,
  `fulfillment` and `explain` give the standing at the instant, and
  `series_knots` and `next_change` read the schedule's knots.
- In `wasm/exports/src/lib.rs`, the second `json_entry`, which
  `Todos::entries` prints, comes from the standing as `wire/src/entry.rs`
  does; `next_changes` links each key with `link(node, stores)` over
  `fold::stores`, so that it reads a qualified reference as `entries` does.
- In `wasm/src/snapshot.rs`, the two calls of `crate::link` link nodes with
  `link_node`, and the anonymous terms `composite` and `least` with `link`.

**The viewer.** `fold`'s answer gains the genesis of each prodrome. In
`viewer/src/view.ts`, the loop over `fold.functions` calls
`core.link_node(genesis, todo, stores)` with the home member in `stores`,
and `marksOf` and `core.explain` read the linked JSON. `viewer/src/stores.ts`
reads the key `"loop"`.

**The CLI.** `cli/src/render.rs` prints `absent: on a loop: …` and `does
not link:` from the standing. `cli/src/price.rs` evaluates a term with no
reference, and does not change. `--json` gains `"loop"`.

`core/src/lib.rs`, the example of the crate's documentation, links a node.

## 4. The cases that showed the problem

Each case below gives a reading at `t` under one policy, for `t` during the
loop and for `t` after a repairing `revise`. "Today" is release 0.10.1.
The actors are `ada` and `bo`. The days are days of September 2026, and
`dN` is day `N` at noon. A path shown is `loop_path` of the first todo
that the cell names; for another todo of the loop, the path starts at that
todo.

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
a path, a todo of another store is named `genesis/entity`; the table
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
| `d4` | `a`, `b` do not link | `a` absent, on the loop `a → b → a` (both steps moved); `b` absent, on the loop `b → a → b` (the first step same-instant, the second moved) |
| `d6` | `a`, `b` do not link | `b` 0.5; `a` absent, on the loop `a → b → a` (both steps moved) |
| `d8` | `a`, `b` do not link | `a` 0.5, `b` 0.5 |

At `d6`, `b`'s piece in force holds no reference, so `b` is on no loop.
`a`'s piece in force holds a moved read of `b`, and `b`'s earlier piece
reads `a`, so `a` stays on the loop. The exact walk would read `a` at `d6`
as `b` at `d5`, 0.5: this is the cost of the rule of section 2. The
`revise` of `b` at `d5` does not heal `a`; the `revise` of `a` at `d7`,
which removes the moved read from `a`'s piece in force, heals it. `show a`
at `d6` gives the path `a → b → a`, which starts at `a`. Both of its steps
are moved, because the walk stays in mode every piece after the `Shift`.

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

Every law reads a row's STANDING at an instant: `OnLoop`, `Unknown` with
its set of nodes, or a value. One value of one type holds the answer, so no
law can read a value and a refusal that disagree.

### Laws that the change restates

- **§7.2, "Refusals are values."** The sentence "A cycle is refused where
  it is REACHED" becomes: "A loop reads `∅` where and when it is reached:
  a todo whose walk at `s` returns to it reads `∅` at `s`, and a loop that
  the walk of a row does not reach changes nothing that the row reads."
- **§7.2, "A qualified reference."** "A cycle is refused across members as
  within one" becomes: "A loop across members reads `∅` as a loop within
  one member does. A node is its prodrome and its key, so a loop that
  leaves a member and comes back to it returns to the node where it
  started." A member's terms are still compiled against the member's own
  environment.
- **Law 14, "Linking is bind."** Linking is total: for every node, term
  and set of stores, `link` and `link_term` return a `Linked`, and never
  refuse. A closed term links to itself, as one `Term` stretch. At an
  instant `s` at which the node `x` is not `OnLoop`, `link(x)` and the
  anonymous `link_term(F(x))` read the same standing at `s`. At an instant
  at which `x` is `OnLoop`, `link(x)` reads `OnLoop`, and `link_term(F(x))`
  reads `x`'s piece with each reference to a node on a loop read as `∅`. So
  the first clause of today's law 14 holds only off the loops: an anonymous
  term is no node, and it cannot be on a loop. Each `Term` stretch is in
  `mk_piecewise`'s normal form. On `fpl_laws.rs`'s generators,
  `acyclic_specs()` as today and `open_specs()` (below); and against
  `conformance/link.py`.
- **Law 18 (c).** Against a store, the row of `x` is `link(x)`: `Absent`
  where `x` is known and has no function, and `standing(x, t)` of section 1
  where it has one. A reference to a key that its prodrome does not hold
  makes the standing `Unknown` at every instant at which the walk meets it,
  and the row does not link there. The row's value at `t` is the value of
  its standing at `t`: a number or `∅` for a value, `∅` for `OnLoop`.
- **Law 41.** The clause on qualified references holds with "a loop across
  members reads `∅` as within one" in place of the refusal.
- **Law 2, the prefix law,** is about the folds, and it does not change.
  Its consequence for prices becomes true for same-instant reads: in a
  reading at `t`, a piece whose instant is after `s`, of a node that the
  walk at `s` reaches only by same-instant reads, changes nothing at `s`.
  Today such a piece, where it closes a loop, makes the row "does not link"
  at `s` as well. Law 96 states this.

### Law 93, restated

93. **A todo priced as another reads it at every instant.** In any store, at
    every instant `t`: (a) where `p`'s standing at `t` is a value and the
    piece in force of `p`'s function at `t` is `Ref(x)`, `p` reads at `t`
    what `x` reads: the same number, or `∅` where `x` reads `∅` or is
    `OnLoop`; (b) where `p`'s standing at `t` is a value and that piece is a
    `Least` of references, `p` reads the least of the members' values that
    are numbers, and `∅` where no member reads a number; (c) `p`'s standing
    at `t` is `OnLoop` exactly when `returns(p, t)`; it is `Unknown` exactly
    when `returns(p, t)` is false and the walk of `standing`, which does not
    enter a node on a loop at `t` by a same-instant read, meets a node that
    the set does not hold; and it is a value otherwise. A piece
    that the walk of `p` at `t` does not reach decides nothing. The
    generator draws histories of `x` and `p` with revisions, completions,
    cancellations, reopenings, conflicts, and earlier pieces that loop or
    name an unknown todo. Tests:
    `fold_laws.rs::a_todo_priced_as_another_reads_its_row`,
    `fold_laws.rs::an_earlier_piece_decides_nothing`.

### New laws

94. **The schedule is the definition.** For every generated set of stores,
    every node `x` and every instant `s`, `link(x)` read at `s` equals
    `standing(x, s)` of section 1: the same case, the same set of unknown
    nodes, and, for a value, the same number to 1e-9 or `∅`. The test holds
    section 1 as its oracle, written as in section 1.2: a walk and a
    recursive evaluation at one instant, with no schedule. Generator:
    `a_set_with_loops()`, two stores with different environments, each
    with todos whose functions hold checklists and conflicts (nested
    `Piecewise`), references beneath each of `Shift`, `Within`, `After`,
    `Recur` and `Periodic`, qualified references between the two stores,
    and references to keys that no event names, with knots on the grid so
    that loops stand at some instants and not at others; the instants `s`
    drawn on and between the knots. The inputs of both reviews of pull
    request 128 (section 3) are named cases. Test:
    `fpl_laws.rs::a_link_reads_the_standing_at_every_instant`. The
    generator draws whole histories, so the law runs at 20,000 cases before
    its stage is ready.
95. **A loop heals by a revise.** Two statements, each true whatever else
    the store holds. (i) Let a write at `r` give a todo `y` a spec that
    holds no reference, and descend from every spec write of `y` that the
    store holds. Then `y` is not `OnLoop` at any instant `s ≥ r` before the
    next write that changes `y`'s spec: its piece in force at `s` holds no
    reference, so its walk takes no step. (ii) A todo that is not `OnLoop`
    at `s` reads the evaluation of its piece in force at `s`, by section 1:
    with a checklist, a completion or a conflict, it reads what those give,
    and not the number of its new spec; and it does not link where its walk
    meets an unknown node. Generator: `a_log_with_loops()`, which is
    `a_log_with_absence` with references drawn more often, and drawn beneath
    `Shift`, `Within`, `After`, `Recur` and `Periodic`, with checklists,
    completions and conflicts; then `a_repair()`, which appends a `revise`
    of one todo to a spec with no reference, dated after every event. Also
    on `two_writers()` with loops drawn on both sides, synced, then
    repaired. Test: `fold_laws.rs::a_revise_with_no_reference_leaves_no_loop`.
    This law is over sequences, so it runs once at 20,000 cases before its
    stage is ready.
96. **A reading is local in time.** Replace a piece of a node `y`'s
    function by any term, where the walk of a row at `t` does not reach
    that piece (neither at `t` by same-instant reads nor behind a moved
    read): the row's standing at `t` stays the same. Generator:
    `open_specs()` and a splice that replaces one piece of one node on an
    interval that the walk does not reach; and, for stores,
    `a_log_with_loops()` with a pair of revisions appended inside such an
    interval. Test:
    `fpl_laws.rs::a_piece_that_no_walk_reaches_decides_nothing`.
97. **Readers agree.** Two readers who hold the same objects read, under
    the same policy and at the same instant, the same standings and the same
    `loop_path`s, whatever the order in which the objects arrived.
    Generator: `two_writers()` and `clones()` with `a_log_with_loops()`'s
    specs, united in both orders, and any linear extension of the DAG (law
    25). Test: `fold_laws.rs::readers_of_one_object_set_read_one_loop`. This
    law is over sequences, so it runs once at 20,000 cases before its stage
    is ready.
98. **A store with no loop reads as before.** Where the `link` of release
    0.10 links a term (no loop and no unknown todo in any piece of any
    function that it reaches), the `link` of 0.11 gives one `Term` stretch
    with the same closed term, byte for byte, and every row reads as in
    0.10. The test keeps the substitution of 0.10, about ten lines over
    `Term::try_cata`, as its oracle. Generator: `acyclic_specs()`,
    `a_log()` and `a_log_with_absence()` where the oracle links. Test:
    `fold_laws.rs::a_store_with_no_loop_reads_as_before`.

The three laws over whole histories, 94, 95 and 97, keep the count of
`cases.rs` in the tree, and they run once at 20,000 cases before the stage
that adds them is ready. A failing seed goes into the regressions file.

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
instant, the walk of every row has only same-instant reads, and the
measurement is `standing` of section 1 for these rows, for the loops and
for the unknown todos. I ran the test again for this revision of the note,
and it gives the same rows.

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
  `refused=Refused(kind='cycle', todos=('x', 'y', 'x'))`. In 0.11, the
  term is anonymous, so it is not on the loop: it reads `Ref(x)`, and `x`
  is `OnLoop` at every instant, so the term reads `∅`. `loop_path` from `x`
  is `x → y → x`, both steps same-instant.
- `Ref(todo='z')`: `z` is unknown. The case still does not link, under rule
  (a): its standing is `Unknown({z})` at every instant.

The case grammar changes (`linked` and `refused` become a schedule of
standings), so stage 2 rewrites the file by hand, from the laws, as it was
written.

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
so no other row of any file changes form. A new vector file in
`conformance/`, written by hand, holds the seven cases of section 4 with
their standings and their loop paths.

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
- **0.11, inside a component `S`, or for a node whose reach meets an
  unknown node.** The knots of the functions that same-instant reads can
  reach cut the axis into at most `K_S + 1` stretches. On each stretch, one
  walk for each member: `O(|S| + e_S)`. So the standings cost
  `O(K_S · (|S| + e_S))`. A constructor that moves time adds no knot and no
  stretch, because a moved read does not track instants. The term of a
  member on a stretch holds its piece with the restricted terms of the
  members that it reads, so the output is at most `K_S + 1` times the size
  of the component's functions.
- **The evaluation of a `Linked`** costs what today's evaluation of the
  same closed term costs, plus one search for the stretch in force,
  `O(log K)`.
- **`loop_path`** is one walk, `O(n + e)`, run only where a reader shows a
  loop.

A component with a cycle is rare: today such a store does not link at all.
So the cost of 0.11 for a store that links today is one more search of the
graph.

**A memo keyed by the hash of a term, later.** The hash of a term is a fold
over the layer functor (`Layer<Hash> → Hash`), computed and never stored
(issue 125). A memo of a component's closed terms would sit where the link
memoises a variable today, in `fpl`'s `resolved`, keyed by the hashes of
the functions of the component, of the terms of the lower components that
it reads, and of the environment of each other member whose terms it
compiles. The walk reads no environment, but step 5 of section 3 compiles a
member's terms against its own environment, and a `Tended` event changes
that environment without a new piece (law 15), so the key holds it. Under SPEC §6's cache, the function name covers the code of `link`,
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
standing and `loop_path` from 0.11. The instants to check are the instants that the host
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

1. **The definition.** Functions in `prodrome-fpl`, private to the crate:
   `walk` and `standing` of section 1.2 at one instant, and `loop_path`.
   No reading uses them yet. Their tests check that the walk reaches what
   the evaluator reads: over acyclic specs, linked with today's `link`,
   replace every reference that the walk from `s` does not reach by any
   closed term, and the value at `s` does not change. The oracle of law 94
   is this code, used from `core/tests/common/`. No reading changes.
2. **A loop heals.** `link(node, stores)` and `link_term` return a `Linked`
   (section 3), `fpl::Stores` holds the home prodrome, and `LinkError` is
   removed. Every function and call site of section 3 changes as its table
   and lists give. `prodrome-wire`, the wasm exports and the CLI carry the
   key `"loop"`. SPEC §7.2 and laws 14, 18 (c) and 41 are restated, and
   laws 93 to 98 are added with their tests; the three laws over whole
   histories run once at 20,000 cases. The tests that pin the old refusal
   are restated with their laws:
   `fpl_laws.rs::a_cycle_is_refused_and_named`,
   `fpl_laws.rs::a_todo_that_references_itself_is_a_cycle_of_one`,
   `sets.rs::a_loop_across_prodromes_is_a_cycle` and `link_vectors.rs`.
   `conformance/absent/view.py` is regenerated by hand, and the diff holds
   exactly the 12 values of section 6. `conformance/link.py` is rewritten
   by hand, and the vector file of section 4's cases is added.
   `CHANGELOG.md` lists, under "Unreleased", each reading that changes and
   the vectors that were regenerated.
3. **The readers show the loop.** `show` prints `absent: on a loop: …`
   with the path and the kind of each step; the viewer shows the path beside
   `∅`. The stage adds to the help text of `show` and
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
- Its `waits on` lines show the row's own loop from the path that the
  `Entry` holds.

## Known gaps for the implementation stages

The reviews of pull request 128 left these points for the code. The first
implementation pull request (stage 2) settles each with a test.

- **The wasm `link_in` and the home member.** `link_in(term, specs,
  stores)` must name which member of `stores` is the home prodrome, and
  `specs` must not hold a second copy of that member's functions. Today
  `parse_stores` (`wasm/exports/src/wire.rs`) skips a member whose genesis
  is `null`, so a legacy chain cannot be a member. The stage gives the
  export one argument that names the home member, and lets `parse_stores`
  read a legacy chain.
- **The return types of the wasm `fulfillment` and `compile`.**
  `fulfillment` returns a number or nothing, and cannot tell `OnLoop`,
  `Unknown` and `∅` apart. `compile` returns one print and its links, and
  cannot hold a schedule with `OnLoop` and `Unknown` stretches. In Rust,
  mapping `chain::compile` over the `Term` stretches of a `Linked` must keep
  each stretch's `Compiled::links`, so that a moot link is still reported
  (SPEC §7.1). The stage defines the answer of each for a `Linked`.
- **The table of functions that take `&Closed`.** It omits
  `observe::observed` (`fpl/src/observe.rs`) and `chain::compile_chain`
  (`fpl/src/chain.rs`). `next_change` over a `Linked` must report only a
  change that the observation can see, by law 38: a knot of the schedule at
  which the standing changes but the observed value does not is not a
  change. `series_knots` over a `Linked` must give a right-edge knot before
  each jump to `∅` at a knot of the schedule, so that a line is drawn up to
  it, and `breaks::Series` must gain a way to mark a span that does not link.
- **The environment of a home node that another store reads.** Step 5 of
  section 3 compiles a node of another member against that member's
  environment and leaves a home node uncompiled. A home node that a node of
  another store reads, such as `q = After(e, …)` read through `c =
  RefIn(GP, q)`, must still read `env_P` and not `env_C`: the sketch must
  compile each node's terms against its own member's environment before
  another member substitutes them. Law 94 names this input.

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
