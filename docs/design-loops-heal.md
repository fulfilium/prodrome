# Design: a loop of references heals

This note was written before any of its code. It answers issue
[#125](https://github.com/fulfilium/prodrome/issues/125), whose last comment
records the maintainer's decision. For what was implemented, see `SPEC.md`
and `CHANGELOG.md`. This note is stage 0 of
[`design-cli-references.md`](design-cli-references.md).

## Questions for the maintainer

The decision has a meaning for every constructor (section 1), but two
points need the maintainer's answer. This note chooses an answer for each,
and the rest of the note uses that answer.

1. **`Periodic` over a reference cannot be gated exactly in one closed
   term.** Under the exact meaning, the instants at which a loop through a
   `Periodic` stands repeat with the period, without end. A counter-example
   is in section 3, "A counter-example". The smallest change to the
   decision: for the question "is this todo on a loop", a `Periodic` reads
   its body at every instant of its one cycle `[anchor, anchor + period)`.
   This rule is conservative: it reads absent on a whole cycle where the
   exact rule reads absent on part of it. It follows the decision's
   sentence "for 0.11 a loop that passes through a shift in time also reads
   absent". The value of a todo that is on no loop does not change.
2. **A reference to an unknown todo.** The decision speaks of loops. Its
   second point, "only the pieces in force at the instant asked count",
   also applies to a `Ref` to a todo that the prodrome does not hold
   (`LinkError::Unknown`). This note chooses rule (a): such a reference
   still makes the row "does not link", but only at the instants at which
   a piece in force reads it. Rule (b) would read it as absent, as a
   `RefIn` to a store that the reader does not hold reads today. Rule (b)
   changes 4 more rows of the frozen vectors (section 6). Rule (a) changes
   no reading that the decision does not ask to change.

## Status

This note proposes no code. Its stages (section 9) end with release 0.11.0.
After them, the stages of `design-cli-references.md` can be built.

## 0. Words in this note

- A **reading** is the answer of `view::entries(nodes, t, policy)`: one row
  per todo, at the instant `t`, under a policy (SPEC §5, §6.7).
- A todo's **function** is its price as a function of time, `flatten`'s
  term for the todo (SPEC §6, item 4). A function is a schedule: a **head**,
  and a **piece** at each instant at which a write changed the todo's spec,
  checklist or state.
- The **piece in force** at an instant `s` is the last piece whose instant
  is at or before `s`, or the head where there is none.
- A term **reads** a reference at an instant when SPEC §7's rule for one of
  the term's constructors uses the value of that reference at that
  instant. Section 1.2 lists the rule for each constructor.
- A **walk** is the sequence of references that an evaluation reads: from
  a todo at one instant, to each todo that its piece in force reads, at the
  instant at which it is read, and on from there.
- A todo is **on a loop** at an instant when a walk from it, at that
  instant, comes back to it (section 1.3).
- A **finding** is a value that `link` returns beside the closed term: a
  loop with its path, or an unknown todo, and the instants at which the
  finding stands (section 3).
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
  WORLDS in force (`todo::worlds`). So a piece of a todo in conflict reads
  the references of every world.
- `env` is the environment at `t` under `P`: the candidate bindings and
  the tendings that `After` and `Recur` read (SPEC §6, item 1).
- A todo that some event mentions and that has no function has the
  function `Absent` (`fold::link_specs`).

The functions are those of the reading's instant `t`. An evaluation at
another instant `s` reads the same functions. So "the piece in force at
`s`" is the piece of `flatten(t, P)[x]` in force at `s`. A piece that a
write dated after `t` would add is not in the reading.

### 1.2 What a term reads at an instant

`reads(term, s)` is the set of pairs `(y, s')`: the term reads the
reference `Ref(y)` at the instant `s'`. It is a fold over the term, one
rule for each constructor of `TermF`. The rule follows SPEC §7's
evaluation, and it does not look at any value. So the walk does not depend
on the values that it would compute.

| Constructor | What it reads at `s` |
|---|---|
| `Ref(y)` | `(y, s)` |
| `RefIn(store, y)` | `(store/y, s)` where the set holds the member and the entity; nothing otherwise |
| `Flat`, `Decay`, `Curve`, `Absent` | nothing |
| `Conj`, `Least` | what each member reads at `s` |
| `Offset`, `Importance` | what the child reads at `s` |
| `Gate` | what the gate and the body read at `s` |
| `OffsetBy` | what the delta and the term read at `s` |
| `Piecewise` | what the piece in force at `s` reads at `s` |
| `Shift(δ, a)` | what `a` reads at `s + δ`, clamped to the time axis |
| `Within(w, p, a)` | what `a` reads at each of the 65 sample instants in `[s, s + w]` |
| `After(e, anchor, term, pending)` | for each candidate binding of `e` as of `s` (`fpl::bound`): unbound, what `pending` reads at `s`; `Completed(τ)`, what `term` reads at `s − (τ − anchor)`; `Cancelled`, nothing |
| `Recur(x, anchor, term, pending)` | with no tending of `x` at or before `s`, what `pending` reads at `s`; else, with the last tending `τ`, what `term` reads at `s − (τ − anchor)` |
| `Periodic(period, anchor, a)` | what `a` reads at every instant of `[anchor, anchor + period)` (question 1) |

The rule for `Piecewise` is the diagonal of a schedule of schedules,
`Schedule::join`: at `s`, the inner schedule in force at `s`, read at `s`.
So a spec that is itself a schedule reads only its own piece in force, and
a knot of the spec outside the stretch of its outer piece is never read.
This is the cut that `mk_piecewise` already makes.

The rule for `Cancelled` reads nothing, because SPEC §7 gives 1.0 "whatever
`term` reads". The rule for `Periodic` is the only rule that reads more than
the evaluator reads. Section 3 explains why.

### 1.3 A loop at an instant

The **walk relation** on pairs is: `(x, s) → (y, s')` when
`(y, s') ∈ reads(F_x, s)`.

`x` is **on a loop** at `s` when there is a sequence
`(x, s) = (y₀, s₀) → (y₁, s₁) → … → (yₖ, sₖ)` with `k ≥ 1`, `yₖ = x`, and
`y₁, …, yₖ₋₁` distinct and different from `x`. The instant `sₖ` can be any
instant: a return to the same todo is a loop, at whatever instant the walk
returns (section 2).

Where no reference is read under a constructor that moves time, every
`sᵢ` is `s`. Then `x` is on a loop at `s` exactly when `x` is on a cycle of
the graph whose edges are the references of the pieces in force at `s`. That is the
decision's "where the pieces in force at an instant form a loop".

The **loop finding** of `x` at `s` is the first such sequence that a
depth-first walk finds when it takes the reads of each term in the order of
the term's children (declaration order, as `TermF::traverse` gives it). It
is reported as the path `y₀ → y₁ → … → yₖ`, which starts and ends at `x`.
The order of the children is part of the stored term, so the path does not
depend on the order in which a program iterates over a map.

### 1.4 The value

`W(y, s)` is what a reference to `y` reads at `s`, and `V(x, s)` is the
value of the row of `x` at `s`:

```
W(y, s) = ∅                                where y is on a loop at s
        = refusal Unknown(y)               where no event names y (rule (a))
        = V(y, s)                          otherwise

V(x, s) = ∅                                where x is on a loop at s
        = ⟦F_x⟧(s), with each Ref(y) read at s' as W(y, s')    otherwise
```

The evaluation reads each reference at the instant that SPEC §7 gives,
which for a `Periodic` is `phase(s)`. The wider set of section 1.2 decides
only which todos are on a loop. Every instant that the evaluation reads is
in that set, so the argument below holds.

Under rule (a), the row of `x` "does not link" at `s` when the evaluation of
`V(x, s)` reads `W(u, s')` for an unknown `u`. The refusal names `u`. In the
closed term of section 3, an unknown reference is `Absent`, and the finding
`Unknown(u)` holds the instants at which it is read.

**The recursion ends.** Along any chain of recursive calls
`V(x, s) → W(y₁, s₁) → W(y₂, s₂) → …`, let `yⱼ` be the first todo that
repeats an earlier `yᵢ`. Then the segment from `yᵢ` to `yⱼ` is a return to
`yᵢ` whose other todos are distinct, so `yᵢ` is on a loop at `sᵢ`, and
`W(yᵢ, sᵢ)` is `∅` with no further call. So every chain of calls visits each
todo at most once, and its depth is at most the number of todos `n`.

**A todo that reaches a loop** reads each reference to a todo on the loop as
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

Yes. `W(y, s)` depends only on `y`, `s`, the functions and the
environment, and not on the place in a term where the reference stands or
on the todo where the walk started. So every reference to `y` at `s` reads
one value, and the value of a term at `s` is a function of the values that
its children have at the instants that its rule reads. That is SPEC §7's
compositional semantics with one more leaf rule, for `Ref`.

A rule that reads only the reference that closes a cycle as `∅` (a "cut")
is not compositional. With `x = Conj([Ref(y), Flat(0.5)], p = −1)` and
`y = Offset(0.5, Ref(x))`, the cut from `x` reads `y` as `∅` and `x` as
0.5; the cut from `y` reads `x` as 0.5 and `y` as 0.75. Then `y` has two
values, one inside `x` and one as its own row. The decision's rule reads
both as `∅`.

**Where the meaning is a least fixed point.** "On a loop" is reachability:
the transitive closure of the walk relation, which is the least fixed point
of one step of the walk. Only this part is a least fixed point.

**Where it is not.** The values are not a fixed point that is chosen among
several. Once the todos on loops read `∅`, the remaining calls form a
well-founded recursion (each chain visits each todo once), so the values
have one solution, by induction. The least fixed point of the price
equations in the information order would be different: it gives `⊥` to a
todo on a loop and to every todo that reaches one, because every
constructor is strict in `⊥`. That is today's "does not link", spread to
every todo upstream. The decision gives `∅`, the identity of `Least` and
`Conj`, instead of `⊥`, which absorbs everything. That choice keeps the
damage of a loop on the loop.

## 2. The constructors that move in time

Five constructors read a child at an instant other than `s`: `Shift`,
`Within`, `After`, `Recur` and `Periodic`. The other constructors, `Gate`,
`Offset` and `OffsetBy` among them, read their children at `s`. For each of
the five, "in force" at the other
instant means: the piece of the referenced todo's function (from the
reading at `t`) whose instant is the last at or before the other instant.

| Constructor | The instants at which a reference beneath it is read | Which pieces count |
|---|---|---|
| `Shift(δ, a)` | `s + δ` | the target's piece in force at `s + δ` |
| `Within(w, p, a)` | the 65 samples of `[s, s + w]` | the target's pieces in force at those samples |
| `After` | `s` for `pending`; `s − (τ − anchor)` for `term`, for each candidate `Completed(τ)` with `τ ≤ s` | the target's pieces in force at those instants; a cancelled binding reads none |
| `Recur` | `s` for `pending`; `s − (τ − anchor)` for `term`, with `τ` the last tending at or before `s` | the same |
| `Periodic` | every instant of `[anchor, anchor + period)` | every piece of the target that is in force at some instant of the cycle |

A walk can pass through several such constructors. The instants then
compose: a `Shift` of one day beneath a `Within` of one week reads at the
65 samples, each moved by one day.

**The one rule for 0.11: a return at any instant is a loop.** A loop that
passes through a strict shift into the past has a meaning in principle. For
example, `a(s) = b(s − 1 day)` and `b(s) = a(s)` define a recurrence that
ends at the first instant at which a piece of `a` or `b` reads no
reference. Release 0.11 does not evaluate such a recurrence. The walk of
section 1.3 calls `a` on a loop as soon as it returns to `a`, at any
instant. Reasons:

- The rule is total and cheap. A walk never expands a todo twice on one
  path, so its depth is at most `n`.
- The rule is the one that the decision states ("for 0.11 a loop that
  passes through a shift in time also reads absent").
- A recurrence has no finite closed term in general. `a(s) = b(s − 1 day)`
  with `b = Ref(a)` under a piece that lasts a year needs one knot for each
  day of the year in the linked term. The time axis has 524,000 years.
- The rule can read `∅` where a recurrence would end at once. With
  `a = After(e, term = Ref(b), pending = Flat(0.3))` and `b = Ref(a)`, once
  `e` completes, the walk from `a` at `s` reads `b` at `s − slip`, and `b`
  reads `a` there. The walk has returned to `a`, so `a` and `b` read `∅`,
  although `a` at `s − slip` may read its `pending` branch and end the
  recursion. This is the cost of the rule, and it is the case that a later
  change would read differently.

**What allowing a recurrence later would cost.** A later rule could accept a
cycle in which every return to a todo is at a strictly earlier instant
(guarded recursion, as in functional reactive programming). Such a rule
needs a constructor or a closed form for the recurrence, because the linked
term must hold it in finitely many knots. It needs a law that every
accepted cycle is guarded, and a test of that law. It changes readings
again: each row that reads `∅` in 0.11 only because of a guarded return
would read a number. So it is another release with changed vectors, but it
changes only those rows. To let a host count them, a loop finding records,
for each step of its path, how far the step moves in time (section 3). A
host can then list the loops whose every return is strictly earlier.

**A bound on the work of one evaluation.** Let `n` be the number of todos
that the walk can reach, and `r` the largest number of reads of one piece
in force: the references that it holds, where a reference beneath a
`Within` counts 65 times, and a reference beneath an `After` counts once
for each candidate binding. A walk visits each todo at most once on each
path, so one evaluation at one instant visits at most
`1 + r + r² + … + rⁿ` pairs. A program can memoise a pair `(todo,
instant)`, so the work is also at most `n` times the number of distinct
instants that the walk computes. Where no reference is read beneath a
constructor that moves time, every pair has the instant `s`, and one
evaluation is a search for the strongly connected components of a graph:
`O(n + e)`, with `e` the number of references in the pieces in force.

## 3. What `link` returns

### One closed term for each todo

`link` can still return one closed term for each todo, with the rule of
question 1 for `Periodic`. So every reader downstream of `link`, the
evaluator, `explain`, the series and the compiler, reads a closed term as
today.

The closed term of a todo `y`, written `V_y`, is built in three steps.

1. **The syntactic graph.** Each todo has an edge to each todo that a
   reference anywhere in its function names, in any piece. This is the graph
   that `link` walks today. Its strongly connected components are found
   once. A todo whose component is a single todo with no edge to itself
   cannot be on a loop at any instant, so nothing changes for it.
2. **The gate.** For each todo `y` in a larger component, `link` computes
   the schedule `L_y` over `y`'s own instant: the instants at which `y` is
   on a loop, with the loop finding. The knots of `L_y` are the knots of
   the functions in the component, moved by the instants of section 2:
   shifted by a `Shift`, by each of the 65 offsets of a `Within`, and by
   the slip of each binding and tending that `After` and `Recur` read. The
   `Periodic` rule of question 1 adds no knot. So `L_y` has finitely many
   knots.
3. **The substitution.** `V_y` is `mk_piecewise` over the knots of `L_y`:
   `Absent` where `y` is on a loop, and elsewhere `F_y` with each `Ref(z)`
   replaced by `V_z`. Where `z` is in `y`'s component, `V_z` is restricted
   to an interval that holds the instants at which that reference is read.
   The gate `L_z` is exact at every instant, so any such interval gives the
   same values where the reference is read. The restriction is
   `Schedule::join` with an outer schedule that holds `V_z` only on those
   instants. It drops the knots that the reference never reads, exactly as
   `mk_piecewise` drops the knots of a spliced schedule outside its
   stretch. A reference to an unknown todo becomes `Absent`, with the
   finding `Unknown`.

The restriction makes the construction end. Without it, `a` (whose head
reads `b`) and `b` (whose later piece reads `a`) would expand into each
other for ever, although no instant has a loop. With it, `a`'s head reads
only `b`'s pieces before the knot of `a`, and those do not read `a`. A
construction that came back to `y` on an instant at which `y` is not on a
loop would be a return to `y`, which section 1.3 calls a loop. So every
chain of the construction visits each todo of a component once.

Gates and restrictions arise only in a component that today's `link`
refuses as a cycle. In every other part of a store, the construction is
today's substitution, so its closed term is today's, byte for byte (law 98).

**The environment.** The gate in step 2 depends on the bindings and the
tendings, where an `After` or a `Recur` lies on a path inside a component.
So `link` takes the environment of the reading. A closed term with such a
gate reads the meaning of section 1 under that environment. A member of a
set of prodromes is linked and compiled against its own environment today
(SPEC §7.2), so a closed term of another member is already specific to an
environment. A consumer that evaluates a closed term under another
environment, such as a series that reads the history at each knot, reads
the gate of the reading's environment. This differs from the open term
only inside a component whose loop passes through an `After` or a `Recur`,
at an instant at which the two environments bind it differently.

### A counter-example

This is why the rule of question 1 is needed. Let a week be `P` and let
`A` be an instant. Let:

- `y = Least([Periodic(P, A, Ref(z)), Ref(w)])`,
- `z = Piecewise(head = Flat(0.2), pieces = [(A + 3 days, Ref(y))])`,
- `w` a `Decay` with no reference.

The `Periodic` reads `z` at `phase(s)`, an instant of `[A, A + P)`. Under
the exact walk, `y` is on a loop at `s` exactly when `phase(s) ≥ A + 3 days`,
on the intervals `[A + 3 days + kP, A + P + kP)` for every integer `k`. On
those intervals `y` must read `∅`, and elsewhere `Least(z at phase(s),
w(s))`. A `Piecewise` holds finitely many knots. A `Periodic` selects
instants only for the term beneath it, and `w` is not periodic. `Least`
and `Conj` read `∅` only where every member reads `∅`, and `Gate` and
`OffsetBy` read `∅` only where one fixed child reads `∅`. So no constructor
reads `∅` where "the cycle condition holds or the body is `∅`", and I know
of no closed term that reads `y`'s exact value at every instant. Under the
rule of question 1, the `Periodic` reads `z` at every instant of the cycle,
and `z`'s piece at `A + 3 days` reads `y`. So `y` is on a loop wherever the
piece of `y` that holds the `Periodic` is in force, and `V_y` is `Absent`
there: one interval, with finitely many knots.

### The order of iteration

`L_y`, the loop findings and `V_y` are functions of the functions, the
environment and the set of stores. The construction keys its memo by the
variable and by the instants of its restriction, and not by the path that
led to it. So a program that visits the todos in another order, or a
`BTreeMap` that iterates in another order, builds the same terms and the
same findings. This differs from today's `Topo` walk, whose refusal names
the first cycle met from the term's root.

### What becomes of the two cycle errors

- **`LinkError::Cycle` is removed.** A loop is the value `Finding::Loop`:
  the path, which starts and ends at the same todo, and, for each step, how
  far the step moves in time. A step moves by nothing, by a span (a
  `Shift`, a sample of a `Within`, the slip of an `After` or a `Recur`), or
  to the cycle of a `Periodic`. A span and not an instant is recorded, so
  one finding holds on a whole interval of the root's instants. A variable of another member is named
  `genesis/entity`, as today. `link` returns the closed term together with
  `findings: Schedule<BTreeSet<Finding>>`, the findings in force at each
  instant of the root's evaluation. `LinkError` keeps the one variant
  `Unknown`, which a row reads at the instants at which an unknown todo is
  read (rule (a)).
- **`ChainError::Cycle` is removed.** `chain_order` draws its graph from
  the `After` nodes of the functions: a loop of waits, not a loop of
  prices. `compile` reads only the environment, so a loop of waits changes
  no reading. Its refusal is permanent today for the same reason (it reads
  the `After` nodes of every piece). It becomes a value of the same kind:
  `chain_order` returns the order and the loops of waits as
  `Schedule<BTreeSet<Finding>>`, built by the same walk with the `After`
  nodes in force as its edges. `compile_chain` returns every compiled term
  and those loops.

### What a reader can show

From the findings, a reader can show, for each row at `t`:

- `absent: on a loop: p → x → p (since 2026-09-03)`. The finding gives the
  path and the knot of `L_p` at which the loop began, and the knot at which
  it ends, if the reading holds a later piece that ends it.
- `absent: waits on a loop: x → y → x` for a row that reads `∅` because a
  reference reads a todo on a loop.
- `does not link: Ref("u") names no known todo`, under rule (a), only at
  instants at which the reference to `u` is read.
- The todos to revise: any one todo on the path, with a `revise` that
  removes its reference from the piece in force. `show` can print each
  step's reference and the piece that holds it.

### The public items that change

- **`prodrome-term`**: none. `TermF`, `Term`, `Schedule` and the smart
  constructors do not change. The restriction uses `Schedule::join`.
- **`prodrome-fpl`**:
  - `fpl::link(term, specs)` becomes `link(term, specs, env) -> Linked`,
    and `link_in(term, specs, stores)` becomes `link_in(term, specs, env,
    stores) -> Linked`. Both are total.
  - New: `fpl::Linked` (the closed term and its findings) and
    `fpl::Finding` (`Loop` with its path, `Unknown` with its todo).
  - `fpl::LinkError::Cycle` is removed.
  - `chain::ChainError` is removed. `chain::chain_order` and
    `chain::compile_chain` return their loops as values.
- **`prodrome-reading`**:
  - `view::entries` links each row as the variable `Ref(key)`, so that a
    todo on a loop reads `∅` (law 14, restated in section 5).
  - `view::Price::linked` becomes `Linked`. `Entry::linked` returns
    `&Closed`, because a link always gives one.
  - `view::Price::value` keeps its type. Its `Err` holds only
    `LinkError::Unknown`.
  - New: `Entry::findings`, the findings in force at the row's instant.
- **`prodrome-wire`**: `json_entry` gains one key, `"loop"`: the path of
  the row's loop finding as text, or `null`. The key `"unlinked"` no longer
  carries a loop. No other key changes.
- **The wasm exports**: `link(term, specs)` becomes `link(term, specs,
  env)` and returns `{term, findings}`; `link_in` gains `env` in the same
  way. `entries` rows gain `"loop"`. `next_changes` links with the new
  `link`. The viewer reads `"loop"` and shows the path beside `∅`.
- **The CLI**: `list` prints `∅` for a row on a loop; `show` prints
  `absent: on a loop: …` or `absent: waits on a loop: …`. `--json` gains
  `"loop"`. The text `does not link:` remains only for an unknown todo.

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

**What is left for a check at write time.** The check is a courtesy. It can
refuse a write that puts the written todo on a loop at the write's own
instant, under the writer's policy, in the stores that the command opens.
It catches none of the six cases above, by their construction. Nothing
depends on it: a loop that it misses reads `∅` at its instants, and an
ordinary `revise` heals it. So the check needs no lock and does not need to
run inside the store's decision (`EventStore::decide`), because a race
between two writers is harmless.

## 5. The laws

Each law below is a property that a test can run. The numbers continue
SPEC §9, whose last law is 92. Law 93 is the law that
`design-cli-references.md` proposes. This note restates it, and stage 3
(section 9) adds it with laws 94 to 98.

### Laws that the change restates

- **§7.2, "Refusals are values."** The sentence "A cycle is refused where
  it is REACHED" becomes: "A loop reads `∅` where and when it is reached:
  a todo on a loop at `s` reads `∅` at `s`, and a loop that no piece in
  force reaches changes no value."
- **§7.2, "A qualified reference."** "A cycle is refused across members as
  within one" becomes: "A loop across members reads `∅` as a loop within
  one member does."
- **§7.1, "Cycles are a value."** A loop of waits is a finding with its
  instants, and `compile_chain` compiles every todo.
- **Law 14, "Linking is bind."** Linking is total: for every term, specs,
  environment and set of stores, `link` returns a closed term and its
  findings. A closed term links to itself with no finding. At an instant at
  which `x` is on no loop, `fulfillment(link(Ref(x)), s)` equals
  `fulfillment(link(specs[x]), s)`. At an instant at which `x` is on a loop,
  `link(Ref(x))` reads `∅`, and `link(specs[x])` reads `x`'s piece with each
  reference to a todo on a loop read as `∅`. So the first clause of law 14
  holds only off the loops: an anonymous term is not a todo, and it cannot
  be on a loop. The linked term is in `mk_piecewise`'s normal form. A loop
  finding is a path that starts and ends at one todo, and each step of it is
  a reference that the walk reads at an instant of the finding's span. On
  `fpl_laws.rs`'s generators, `acyclic_specs()` as today and a new
  `open_specs()` (below); and against `conformance/link.py`.
- **Law 18 (c).** Against a store, the row of `x` reads the variable `x`
  linked: `Absent` where `x` is known and has no function; `x`'s function,
  with the gate of section 3, where it has one. A reference to a todo that no event names reads
  `∅` in the closed term, and the finding `Unknown` holds the instants at
  which it is read. A row's value at `t` is the refusal `Unknown` where such
  a finding holds `t`, and the closed term read at `t` otherwise.
- **Law 41.** The clause on qualified references holds with "a loop across
  members reads `∅` as within one" in place of the refusal.
- **Law 2, the prefix law,** is about the folds, and it does not change.
  Its consequence for prices becomes true: in a reading at `t`, a piece
  whose instant is after `s` changes no value at `s`, except through a
  reference read at a later instant (`Shift` forward, `Within`, an `After`
  or `Recur` read later). Today such a piece, where it closes a loop, makes
  the row "does not link" at `s` as well. Law 96 states this.

### Law 93, restated

93. **A todo priced as another reads it at every instant.** In any store,
    at every instant `t`: (a) where the piece in force of `p`'s function at
    `t` is `Ref(x)` and `p` is on no loop at `t`, `p`'s value at `t` is
    `x`'s value at `t`: the same number, `absent` where `x` reads `absent`
    or is on a loop, and the refusal where `x` reads the refusal; (b) where
    that piece is a `Least` of references, `p`'s value is the least of the
    members' values that are numbers, and `absent` where every member reads
    `absent`; (c) `p` reads `absent` because of a loop exactly when `p` is
    on a loop at `t`, and `p` does not link at `t` exactly when the walk of
    `p` at `t` reads a `Ref` to a todo that the prodrome holding the `Ref`
    does not hold. A piece that is not in force at an instant that the walk
    reads decides nothing. The generator draws histories of `x` and `p` with
    revisions, completions, cancellations, reopenings, conflicts, and
    earlier pieces that loop or name an unknown todo. Tests:
    `fold_laws.rs::a_todo_priced_as_another_reads_its_row`,
    `fold_laws.rs::an_earlier_piece_decides_nothing`.

### New laws

94. **A link reads what the walk reads.** For all specs, environments and
    instants `s`, the closed term that `link` gives for `Ref(x)` reads, at
    `s`, `V(x, s)` of section 1.4, to 1e-9, and its findings at `s` are the
    loops and unknown todos that the walk from `(x, s)` meets. The test
    holds a direct implementation of the walk of section 1, which evaluates
    `V(x, s)` by recursion with no closed term, as the oracle. Generator:
    `open_specs()`, specs over the generator's todos whose terms draw `Ref`
    beneath every constructor, and `Piecewise` with knots on the grid, so
    that loops stand at some instants and not at others; and `an_env()`.
    Test: `fpl_laws.rs::a_link_reads_what_the_walk_reads`.
95. **A loop heals.** After a write at `r` that gives a todo `x` a term with
    no reference, and that descends from every spec write of `x` that the
    store holds, no loop finding at any instant `s ≥ r + b` holds `x`. Here
    `b` is the longest span by which a reference that the walk reads at
    `s` lies before `s`; `b` is 0 where no reference is read beneath a
    constructor that moves time. Every other todo then reads by its own
    function. Generator: `a_log_with_loops()`, which is `a_log_with_absence`
    with references drawn more often and beneath `Shift`, `Within`,
    `After` and `Periodic`, followed by `a_repair()`, a `revise` of one todo
    on a loop dated after every event. Also on `two_writers()` with loops
    drawn on both sides, synced, then repaired. Test:
    `fold_laws.rs::a_revise_that_removes_the_reference_heals_the_loop`.
    This law is over sequences, so it runs once at 20,000 cases before its
    stage is ready.
96. **A reading is local in time.** Replace a piece of a todo's function by
    any term, where the piece is in force at no instant that the walk from
    any row at `t` reads: every row's value at `t` and every finding at `t`
    stay the same. In particular, in a reading at `t`, a piece whose instant
    is after `s` changes no value at `s` where no reference is read at a
    later instant. Generator:
    `open_specs()` and a splice that replaces the piece of one todo on an
    interval that holds no instant that the walk reads; and, for stores,
    `a_log_with_loops()` with a pair of revisions appended inside such an
    interval. Test: `fpl_laws.rs::a_piece_that_no_walk_reads_decides_nothing`.
97. **Readers agree.** Two readers who hold the same objects read, under
    the same policy and at the same instant, the same rows, the same closed
    terms and the same findings, whatever the order in which the objects
    arrived. Generator: `two_writers()` and `clones()` with
    `a_log_with_loops()`'s specs, united in both orders, and any linear
    extension of the DAG (law 25). Test:
    `fold_laws.rs::readers_of_one_object_set_read_one_loop`. This law is over
    sequences, so it runs once at 20,000 cases before its stage is ready.
98. **A store with no loop reads as before.** Where the `link` of release
    0.10 links a term (no loop and no unknown todo in any piece of any
    function that it reaches), the `link` of 0.11 returns the same closed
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
checked that the tree reads the frozen value of each row. Then, at each
asked instant `s`, it cut each function down to its piece in force at `s`
(nested schedules too), built the graph of references of those pieces,
called a todo on a loop when it reaches itself, and replaced each reference
to a todo on a loop, or to an unknown todo, by `Absent`. It linked the cut
functions with today's `link`, which then cannot meet a cycle, and read
them at `s`. A row on a loop reads `absent`. Under rule (a), a row whose
walk reaches an unknown todo reads "does not link". The test also counted
the rows whose pieces in force hold a reference beneath a constructor that
moves time, where this cut is not exact: there are none. So the result is
the meaning of section 1 for these rows.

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
  `x → y → x` at every instant.
- `Ref(todo='z')`: `z` is unknown. The row still does not link, under rule
  (a). The form of the case changes: `linked` is `Absent()`, and the
  findings hold `Unknown('z')` at every instant.

The form of the case grammar changes (`refused` becomes `findings`), so
stage 3 rewrites the file by hand, from the laws, as it was written.

**Unchanged:** both files of `conformance/view/` (600 rows; the same
measurement, no row changes, and no event holds a `Ref`),
`conformance/recur.py` (it holds `Recur(todo=…)`, which reads the tendings
of a todo from the environment and is no reference), `conformance/fpl.py`,
`conformance/series.py`, `conformance/axis.py`, `conformance/absent/fpl.py`
and `conformance/absent/series.py` (closed terms), and
`wasm/conformance/term-json.json` (no `ref` kind). The other vectors hold no
term that a reading links.

Stage 3 regenerates `conformance/absent/view.py` with
`core/examples/generate_absent_vectors.rs`, by hand. The generator draws the
same logs from the same seeds, so the diff must show exactly the 12 values
above and nothing else. A new file, `conformance/loop.py`, written by hand,
holds the six cases of section 4.

## 7. Cost

Let `n` be the number of todos that a link reaches, `e` the number of
references in their functions, and `K` the number of knots.

- **Today.** `link` walks each function that it reaches once, with a memo
  for each variable (`Topo::settle`): `O(n + e)` steps, plus the size of
  the substituted term.
- **0.11, outside a component with a cycle.** The same walk, plus one
  search for strongly connected components, `O(n + e)`. The output is the
  same term.
- **0.11, inside a component `S`.** For each elementary interval of the
  component's knots (`K_S` of them), one search on the graph of the pieces
  in force: `O(K_S · (|S| + e_S))`. Each constructor that moves time
  multiplies the knots: a `Shift`, an `After` or a `Recur` moves them, which
  can double them, and a `Within` multiplies them by up to 65. The
  restricted substitution copies, for each member, only the knots of the
  intervals that its references read, so the output is at most `K_S` times
  the size of the component's functions. In the worst case, through nested
  `Within`, the work grows with `65^d` for a depth `d` of nesting, as the
  evaluation of today's linked term already does at each instant.

A component with a cycle is rare: today such a store does not link at all.
So the cost of 0.11 for a store that links today is one more search of the
graph.

**A memo keyed by the hash of a term, later.** The hash of a term is a fold
over the layer functor (`Layer<Hash> → Hash`), computed and never stored
(issue 125). A memo of `V_y` would sit where the link memoises a variable
today, in `fpl`'s `resolved`, keyed by the hash of `y`'s function, the
hashes of the functions of `y`'s component, the instants of the
restriction, and the part of the environment that the component's `After`
and `Recur` nodes read. Under SPEC §6's cache, the function name covers the
code of `link`, and the argument name is the hash of that tuple. A reading
at a later instant that adds no event to the component then reuses `V_y`.
Nothing in this design blocks that memo.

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
by more than 1e-9, or whose "does not link" differs, with the row's loop
finding from 0.11. The instants to check are the instants that the host
reads: the present, and the instants that its screens or reports ask for.
Where the host wants every instant, the knots suffice for the set of loops
and refusals: the instants at which an event of the store is dated, moved
by the spans of section 2.

Every row that differs is a row that 0.10 reads as "does not link". So a
host that holds no such row at any instant that it reads sees no
difference, by law 98.

**The check with the command line.** A host that uses the command line runs
`list --json --at T` with each release and compares, for each row, the keys
`value` and `unlinked`. `list` shows only the open todos. For a closed todo,
run `show --json <id> --at T` with each release.

## 9. Stages

Each stage is one pull request, and each leaves the tree releasable.

1. **The walk.** A function in `prodrome-fpl`, private to the crate, that
   gives the reads of a term at an instant (section 1.2) as a fold over
   `TermF`, and the loop schedule of a set of functions (section 1.3). It is
   used by no reading yet. Its tests check that the reads are what the
   evaluator reads: over acyclic specs, linked with today's `link`, replace
   every reference that the walk does not read at `s` by any closed term,
   and the value at `s` does not change. The test
   oracle of law 94 goes into `core/tests/common/`. No reading changes.
2. **Loops of waits as values.** `chain_order` and `compile_chain` return
   their loops as findings, through the walk of stage 1, and `ChainError`
   is removed. SPEC §7.1, "Cycles are a value", is restated, and the tests
   of `chain.rs` check the findings. `CHANGELOG.md` lists the change under
   "Unreleased", as a change of the API. No reading changes.
3. **A loop heals.** `link` and `link_in` become total (section 3), and
   `LinkError::Cycle` is removed. `view::entries` links each row as its
   variable. `prodrome-wire`, the wasm exports and the CLI carry the key
   `"loop"`. SPEC §7.2 and laws 14, 18 (c) and 41 are restated, and laws 93
   to 98 are added with their tests, the two laws over sequences run once
   at 20,000 cases. The tests that pin the old refusal are restated with
   their laws: `fpl_laws.rs::a_cycle_is_refused_and_named`,
   `fpl_laws.rs::a_todo_that_references_itself_is_a_cycle_of_one`,
   `sets.rs::a_loop_across_prodromes_is_a_cycle` and `link_vectors.rs`.
   `conformance/absent/view.py` is regenerated by hand, and the diff holds
   exactly the 12 values of section 6. `conformance/link.py` is rewritten
   by hand, and `conformance/loop.py` is added. `CHANGELOG.md` lists, under
   "Unreleased", each reading that changes and the vectors that were
   regenerated.
4. **The readers show the loop.** `show` prints `absent: on a loop: …` and
   `absent: waits on a loop: …`; the viewer shows the path beside `∅`. The
   stage adds to the help text of `show` and `list` a sentence on what `∅`
   means on a loop.
5. **Release 0.11.0.** The workspace version becomes 0.11.0. The
   `CHANGELOG.md` section `[0.11.0]` holds the entries of stages 2 to 4,
   with the readings that change, the regenerated vectors, and the check of
   section 8 for a host. `docs/guide.md` gains the check as a section.

**What the stages of `design-cli-references.md` become.**

- Its stage 0 is this note and its stages 1 to 5.
- Its section 1, "A loop is permanent", and the repair by cancelling are
  replaced by a pointer to this note. The message `(through an earlier
  piece; a revise cannot repair it)` is not printed. Its table row "any
  piece … reaches a loop" becomes "the piece in force reaches a loop at
  `t`: `absent`, on a loop".
- Its stage 1 no longer adds law 93, which stage 3 of this note adds. The
  loop check of its section 3 is a courtesy that refuses a loop at the
  write's own instant, and it runs outside the store's decision.
- Its stage 4 corrects the reading of two `--with` directories of one
  genesis, which are read last-wins today and not as one member, as the
  review of pull request 124 found (issue 125).
- Its `waits on` lines name a loop from the findings.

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
