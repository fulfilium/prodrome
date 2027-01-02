# Design: the value of a plan over a tree of todos, and the price of a todo

This note was written with stage 1 of the change, and describes what
stage 1 implements and the stages after it. Stages 1 and 2 are
implemented. For what was implemented, see `SPEC.md` (section 7.6, the
constructor `Mean` of section 7, and laws 146 to 154) and `CHANGELOG.md`.
Section 10 compares the form of stage 1 with two other forms on generated
stores, and records which form we choose. Section 12 states the later
reading over situations and actions, of which the todo tree of sections 2
to 4 is the case where each todo is a situation and an action that moves
itself. [`design-goal-cost.md`](design-goal-cost.md) replaces the actions of
section 12, and the example `plan_forms` of section 10 is not in the
repository any more.

## 1. The goal

A program reads a tree of todos: a root term whose references name todos,
for example a mean over the todos of a project. Today the program reads the
tree at one instant. It cannot answer two questions:

- How good is a plan? A plan is a day for each todo that is done in it.
- Which todo is urgent? The price of a todo answers this question: it
  compares the best value with the value where only that todo is left as it
  is.

Stage 1 adds the answer to both questions to the kernel, as pure total
functions. It changes no stored format and removes nothing. The code is in
`fpl/src/course.rs`, `fpl/src/plan.rs` and `fpl/src/mean.rs`, and the core
re-exports it as `prodrome::plan`.

## 2. The types

**A todo** is done, or it has a course. A done todo carries no
instant: the history of events records when the todo was done.

**A course** (`Course`) is a function from an instant to an answer. A
course has a closed term (SPEC §7.2), which the evaluator of SPEC §7 reads
at each instant. It has one of two forms:

- `Open(term)` answers ongoing at every instant, with the reading of the
  term at that instant.
- `Missable { term, deadline }` answers ongoing up to and at `deadline`,
  with the reading of the term. After `deadline`, it answers missed, with
  the reading of the term at `deadline`. This reading does not change
  after the deadline.

**An answer** (`Answer`) is `Ongoing(reading)` or `Missed(reading)`. A
reading is a fulfillment in `[0, 1]`, or `∅` where the term has no value
(SPEC §7, `Absent`).

The only form that answers missed is `Missable`, and its constructor takes
the deadline. So a course that answers ongoing after it answered missed
cannot be written (law 146). The kernel term stays the low level: it can
express any function of time. The mark of an instant comes only from the
form of the course.

**A plan** (`Plan`) maps each todo that is done in it to a number of days
after now. **The tree** is an `Expanded` term: a term after the expansion
of its calls (SPEC §7.5). Each reference of the tree names a todo by its
store and its entity (`Key`). **An objective** (`Objective`) holds the
tree, the situations and the actions (section 12), the environment, the instant now,
and the exponent of the mean over the days.

## 3. The value of a plan

The program reads the tree at seven instants: now, and 1, 2, 4, 8, 16 and
32 days after now (`HORIZON`).

**A reference to a todo** reads, at the instant `t`:

1. 1 at every instant if the todo is done. A todo whose course answers
   missed now reads the missed reading of its course at every instant, by
   rules 3 and 4, because the course answers ongoing at no instant from now
   on. (Stage 1 read both as `∅`. Stage 2 changed this rule.)
2. `∅` if the reference names no todo of the objective. A call that did not
   expand also reads `∅`. A reading of `∅` is "not counted": the means of
   SPEC §7 leave it out.
3. 1 if the todo is done in the plan at an instant `s ≤ t`, and the course
   answers ongoing at `s`. So a missed todo cannot be done in a plan, and
   a program that makes a plan must read the deadline of a missable todo.
4. Otherwise the reading of the course's answer at `t`: the live reading
   before the deadline, and the missed reading after it.

**Each layer of the kernel** reads as SPEC §7 defines it. The function
`Objective::read` passes each layer to the evaluator's function for one
layer (`eval_layer` in `fpl/src/fpl.rs`), and reads each child again
through `Objective::read`. There is no second evaluator.

**The value** is the weighted power mean of the seven readings of the root,
with the exponent of the objective. The weight of the reading `d` days
after now is `discount^d`, with `discount = 0.1^(1/32)` per day, so the
reading of day 32 weighs 0.1:

| day | 0 | 1 | 2 | 4 | 8 | 16 | 32 |
|---|---|---|---|---|---|---|---|
| weight | 1 | 0.93057 | 0.86596 | 0.74989 | 0.56234 | 0.31623 | 0.1 |

A day at which the root reads `∅` is not counted. Where no day is counted,
the value is `None`. The default exponent is 0.5 (`PLAN_EXPONENT`). With
exponent 0 the mean is the weighted geometric mean. The value has no
recursion over days, no minimum over days and no termination, and it reads
nothing after day 32.

`weighted_power_mean` is the one power mean of the evaluator. The power
mean of `Conj` and `Within`, `power_mean`, is the weighted mean with every
weight 1, over the values clamped to at least 0.001. With weights of 1 each
product is exact, so the conformance vectors read the same floats.

## 4. The price of a todo

The price of the todo `x` under the plan `P` is a quotient:

- the numerator is the value with every other todo done now (day 0), and
  `x` as it is in `P`;
- the denominator is the value with every todo done now.

A low price means that `x` is urgent. Its negative logarithm is the
unbounded form of the price. That form is infinite where the numerator is
0.

The price is 1 where the denominator is not counted or is 0, and where the
numerator is not counted. In these cases there is no value to compare.

**Where doing a todo never lowers the value**, the price lies in `[0, 1]`,
and it is at least the value of `P`. Proof: a todo done on day 0 reads 1
at each of the seven instants, which is at least what it reads otherwise.
So the numerator is at least the value of `P`, and at most the
denominator. The denominator is at most 1. When the value of `P` is near
1, every price is near 1.

**Where doing a todo can lower the value.** `Gate(gate, body)` reads
`max(1 − gate, body)`, so a gate that becomes done can lower its reading.
And when a reading of `∅` becomes 1, a mean above it can get one more
member, and that member can be lower than the mean, for example under an
`Offset` with a negative `δ`. So law 147 holds for a tree in which no todo stands under
the gate of a `Gate`, and in which each course reads a number at every
instant. The test of law 147 fails when its generator puts a todo under a
gate.

The code prices a todo under a plan, against that plan (section 12.3). The
price of this section, with every other todo done, is the column `C` of
section 10. The example `plan_forms` states it itself to print that column.

## 5. A worked example

Three todos `a`, `b` and `c` have the courses `Open(Flat(0.2))`,
`Open(Flat(0.8))` and `Open(Flat(0.8))`. The tree is
`Conj([Ref(a), Ref(b), Ref(c)], p=-4)`. The exponent over the days is 0.5.
`0.2^-4 = 625` and `0.8^-4 = 2.44140625`.

**The value of the empty plan.** Each day reads
`((625 + 2 × 2.44140625) / 3)^(-1/4) = 209.9609^(-1/4) = 0.26270`. A mean
of equal readings is that reading, so the value is 0.26270.

**The prices under the empty plan.** The price of a todo is the value of the
plan divided by the value of the plan with that todo done now (section 12.3).

- `a`: with `a` done, each day reads
  `((1 + 2 × 2.44140625) / 3)^(-1/4) = 0.84505`, so the value is 0.84505. The
  price of `a` is `0.26270 / 0.84505 = 0.31087`.
- `b`: with `b` done, each day reads `((625 + 1 + 2.44140625) / 3)^(-1/4) =
  0.26285`. The price of `b` is `0.26270 / 0.26285 = 0.99943`, and so is the
  price of `c`.

The todo `a` has the lowest price: it is the urgent todo.

**The plan that does `a` on day 4.** Days 0, 1 and 2 read 0.26270, as
above. Days 4 to 32 read `((1 + 2 × 2.44140625) / 3)^(-1/4) = 0.84505`.
The weights of days 0 to 2 sum to 2.79653, and those of days 4 to 32 sum to
1.72846. The square roots of the two readings are 0.51255 and 0.91927. The
value is

```
((2.79653 × 0.51255 + 1.72846 × 0.91927) / 4.52500)^2 = 0.66790^2 = 0.44610
```

Under this plan the price of `a` is 0.52789: with `a` done now, every day
reads 0.84505, and `0.44610 / 0.84505 = 0.52789`. With `b` done now, days 0
to 2 read 0.26285 and days 4 to 32 read 0.90657, so the value is 0.46315
and the price of `b` is 0.96318.

The test `plan_laws::the_worked_example_of_the_design_note` in
`core/tests/all/plan_laws.rs` checks these numbers.

## 6. The laws

SPEC section 9 states the laws, and `core/tests/all/plan_laws.rs` and
`core/tests/all/mean.rs` check each one over generated trees, courses,
environments and plans:

- Law 146: a course never answers ongoing after it answered missed, and
  its missed reading does not change.
- Law 147: doing a todo that answers ongoing now never lowers the value.
- Law 148: doing a todo after its deadline changes nothing.
- Law 149: every price lies in `[0, 1]`, and a todo that reads 1 has the
  price 1.
- Law 150: every price is at least the value of the plan.
- Law 151: a tree that reads the constant `c` at every instant has the
  value `c` at every exponent.
- Law 152: a `Mean` with every weight 1 reads as `Conj` reads.
- Law 153: scaling every weight of a `Mean` by one factor greater than 0
  does not change its reading.
- Law 154: the translation of a priority and of a deadline (section 10.5)
  reads as the authored term at the seven instants, except 0.98 + 0.02·e in
  place of 0.98 before the lead-up of a deadline with the end `e`.

## 7. What stage 1 changed from the proposed shape

The proposed shape had a carrier of seven readings, one for each instant,
and one fold over the term functor. Stage 1 keeps the seven instants, the
leaves, the means that leave out a member that is not counted, and the
reuse of the existing operators. It changes three points:

1. **The carrier is a function of an instant, not seven samples.**
   `Shift`, `Within`, `After`, `Recur` and `Periodic` read their child at
   other instants than the seven. A carrier of seven samples cannot answer
   them, so a fold over it needs a new error case for these layers. Stage 1
   reads the root at each of the seven instants, and evaluates each layer
   with `eval_layer`, the function that the evaluator and the oracle of
   `fpl/src/standing.rs` use. So every layer of the kernel has its meaning
   of SPEC §7, and there is no second evaluator.
2. **"Not counted" is `∅`.** The kernel already leaves `∅` out of `Conj`,
   `Within` and `Least`, and reads a mean with no member that has a value as
   `∅`. So the reading of a leaf is the type `Option<f64>` of SPEC §7, and
   the value of a plan with no counted day is `None`.
3. **The guard is in the type.** The proposed shape had a general low level
   and builders as the guard. Stage 1 has two forms of a course, and only
   `Missable`, which takes the deadline, answers missed. A general form that
   can return from missed has no user yet, so stage 1 does not add it.

Stage 1 also reads the tree and every course against one environment. A
tree whose todos are in several prodromes needs an environment for each
prodrome. That is a later change, when an application needs it.

## 8. The stages after this one

**Stage 2: leaves of own state, and weighted groups (form C of section
10).** This stage changes the stored format and the meaning of a
reference in a plan. Stage 2 is implemented: the constructor is
`Mean(members, p)`, each member the row `Member(weight, term)`, and the
module `plan` holds `progress`, `due` and `translate`. The program
`core/examples/plan_forms.rs` computes form C with these pieces.

1. The kernel gets a new constructor for a weighted power mean: a list of
   members, each a weight and a term, and an exponent in `[-32, 0]`. Each
   weight is finite and greater than 0. It reads as `Conj` does, with the
   weights of `weighted_power_mean`, and it leaves `∅` out. A law states
   that with every weight 1 it reads as `Conj` reads. `Conj` stays, and no
   stored constructor changes. The offset of a member is the existing
   `Offset` with `δ ≥ 0`.
2. In a plan, a reference to a done todo reads 1, not `∅`. A reference to
   a todo whose course is missed now reads the missed reading of its
   course. Section 3, rule 1, and SPEC §7.6 change with it.
3. The module `plan` gets two builders of a course that holds only the
   todo's own state: `progress(f)`, which is `Open(Flat(f))`, and
   `due(deadline, lead)`, which is `Missable` over `Decay(0.98, 0,
   deadline, lead)`.
4. A program translates the authored terms as section 10.5 shows. A
   priority `p` is `Offset(p, Flat(0))`. A deadline that decays from `s` to
   `e` over the lead-up `L` is `Offset(e, Decay((s − e)/(1 − e), 0, D,
   L))`. It reads as before, except 0.981 in place of 0.980 before the
   lead-up.
5. The price does not change.

Before an application moves to this stage, it counts the stored trees
that the stage changes: the trees in which a reference to a todo that can
be done stands under a mean (their value changes, because a done todo
reads 1 and not `∅`), the trees with a todo under the gate of a `Gate`,
and the prices of todos that are not a priority or a deadline (`--as`,
`--call`, `--term`), which section 10.5 does not translate.

**Stage 3: recurrence as occurrences.** This stage waits until a stored
recurring todo has a deadline. A todo with one deadline does not need it:
the `Missable { term, deadline }` course of stage 1 holds that deadline, and
an application can use it now. A recurring todo becomes a rule
that yields one-shot occurrences. Each occurrence is a `Missable` course
with its own deadline, and its own end, after which the occurrence leaves
the tree. The kernel's `Recur` and `Periodic` are the older model: one
reading that repeats. They move as follows:

- `Periodic(period, anchor, term)` yields the occurrence `k` on
  `[anchor + k·period, anchor + (k+1)·period)`. Its term is `term` moved by
  `k·period`, and its deadline is the end of its cycle.
- `Recur(todo, anchor, term, pending)` yields its next occurrence when the
  todo is tended. The term of the occurrence is `term` moved to the last
  tending, as `Recur` moves it today. Before the first tending, the
  occurrence reads `pending`.

Stage 1 does not remove `Recur` or `Periodic`. How many stored terms change
in a move is a question for each application, not for the kernel.

## 9. Out of scope

The best order of the todos over the days is not part of this design. The
value of a plan is not a sum over days of a cost of one day, so no exact
dynamic program finds the best plan. A program can compare plans with
`Objective::value`, and it can choose the next todo by its price.

The kernel does not share work between prices, and it does not add
machinery for very large stores. The plain evaluation, with a cost
quadratic in the number of open todos in a store, is the design.

## 10. Three forms of the value, compared

This section compares the form of stage 1 with two other forms on the same
generated stores, and records the decision. The program
`core/examples/plan_forms.rs` prints every table. Run it with
`cargo run --example plan_forms -p prodrome-core`.

### 10.1 The forms

**Form A** is stage 1. (A1) A leaf is a course that holds both how done
the todo is and how much it matters: a priority `p` is `Flat(p)`, and a
deadline is the decay of the command line. (A2) A done todo and a todo
that is missed now read `∅`. (A3) The program reads the tree at each of
the seven instants, and joins the seven readings of the root (section 3).
(A4) The price of a todo is the value with every other todo done, divided
by the value with every todo done.

**Form B** changes each step:

1. A leaf reads only the todo's own state: 1 when it is done, its progress
   when it has one, and 0 otherwise. The builder `due(lead)` reads 0.98
   until `lead` before the deadline, falls in a line to the progress at
   the deadline, and after the deadline it is missed and keeps that
   reading. A done todo reads 1, and a missed todo keeps its reading.
2. Importance is on the edge from a member to its group: a weight, and an
   offset `[x]_d = d + (1 − d)·x`, the kernel's `Offset` with `δ ≥ 0`. With
   the offset `d`, a member cannot pull its group below `d`. Offsets nest:
   `[[x]_d]_e = [x]_(1 − (1 − d)(1 − e))`, which the program checks. So one
   offset on a category makes the category matter less.
3. The program reads each leaf over the seven instants first, to one
   number, and the value is a function of these numbers. `B1` takes the
   mean over the days at exponent 1, and `B½` at exponent 0.5.
4. The price is marginal: the value as it is, divided by the value with
   this todo done now. A todo that is missed now keeps its reading when it
   is done, so its price is 1. The program also prints `∂ ln F / ∂ ln read`
   and `∂ ln F / ∂ read` for `B1`, by the chain rule down the path.

**Form C** takes steps 1 and 2 of form B, and steps A3 and A4 of form A.
The tables print the marginal price of form C as a second column, without
a rank.

In each table, a cell holds the price and, in brackets, the rank; rank 1
is the most urgent. The column `d` is the importance as an offset: form A
puts it in the leaf, and forms B and C put it on the edge. Every tree is a
`Conj` at exponent 0 over its objectives unless a case says otherwise. The
kernel's `Conj` takes exponents in `[-32, 0]` only, so every form uses
exponents in that range.

### 10.2 The cases

**Case 1: one open todo under each of five objectives** with the exponents
0, -0.5, -1, -2 and -4. Each objective holds three done todos and one open
todo at progress 0 and importance 0.3.

| todo | A | B½ | C | C marginal |
|---|---|---|---|---|
| open0 (p = 0) | 0.7860 (1) | 0.9416 (5) | 0.9416 (5) | 0.9416 |
| open2 (p = -1) | 0.7860 (1) | 0.9122 (3) | 0.9122 (3) | 0.9122 |
| open4 (p = -4) | 0.7860 (1) | 0.8414 (1) | 0.8414 (1) | 0.8414 |

In form A each objective counts only its open todo, because a done todo
reads `∅`, so the exponent has no effect. Forms B and C rank the todo of
the strictest objective first.

**Case 2: the crossover between a strict and a lenient objective.** A
strict objective (-4) and a lenient one (0) each hold three open todos at
progress 0.9 and one todo under study, at progress 0 in the lenient one. In
every form the lenient todo ranks first once the strict todo passes a
progress between 0.1 and 0.2.

**Case 3: a bad todo alone, and among 30 good siblings.** The two bad todos
are at progress 0.1, and the siblings at 0.9. In every form the lone todo
ranks first (0.3162). Among the siblings, the bad todo costs 0.9635 at
objective exponent 0, and at exponent -4 it costs 0.4856 (A and C) or
0.5110 (B).

**Case 4: a crowded and a sparse objective** (20 and 2 open todos, each
objective at exponent -1). In every form a sparse todo ranks first (A and
C: 0.6794 against 0.9463; B: 0.8062 against 0.9823).

**Case 5: lowering one leaf.** As the progress of `x` falls from 1 to 0
under an objective at exponent -2, its price falls in every form: from 1 to
0.3333 in A and C, and to 0.4994 in B.

**Case 6: doing the first-ranked todo, and pricing again.** The objective
`work` (-2) holds `ada`, `bob` and `cyd`, and `home` (0) holds `dot` and
`eve`.

| todo | own state, d | A | B½ | C | C marginal | C after `ada` |
|---|---|---|---|---|---|---|
| ada | open 0, 0 | 0.0416 (1) | 0.0548 (1) | 0.0416 (1) | 0.0548 | done |
| bob | open 0.5, 0 | 0.8409 (4) | 1.0000 (4) | 0.8409 (4) | 1.0000 | 0.8409 (3) |
| cyd | open 0, 0.5 | 0.8409 (4) | 1.0000 (4) | 0.8409 (4) | 1.0000 | 0.8409 (3) |
| dot | open 0, 0.2 | 0.6687 (2) | 0.6687 (2) | 0.6687 (2) | 0.6687 | 0.6687 (1) |
| eve | open 0.3, 0 | 0.7401 (3) | 0.7401 (3) | 0.7401 (3) | 0.7401 | 0.7401 (2) |

The ranks agree. A marginal price is 1 for `bob` and `cyd` while `ada` is
at 0: under the exponent -2 the worst member decides the objective. The
price of form C does not depend on the state of `ada`, so it does not move
when `ada` is done. In form A it moves to 0.7953, because the done `ada`
leaves the mean.

**Case 7: a wish, and a todo of the same importance due in 8 days.** The
todo `due` has a lead time of 3 days. Both todos have the importance 0.3
and progress 0, beside one open todo at progress 0.5.

| day | wish, every form | A due | B1 due | B½ due | C due |
|---|---|---|---|---|---|
| 0 | 0.6694 (1) | 0.9179 (3) | 0.9427 (3) | 0.8969 (3) | 0.9194 (3) |
| 3 | 0.6694 (1) | 0.8402 (2) | 0.9133 (3) | 0.8660 (2) | 0.8884 (3) |
| 4 | 0.6694 (1) | 0.7876 (2) | 0.8795 (3) | 0.8108 (2) | 0.8480 (2) |
| 5 | 0.6694 (1) | 0.7341 (2) | 0.8384 (2) | 0.7781 (2) | 0.8126 (2) |
| 7 | 0.6694 (1) | 0.6818 (2) | 0.7051 (2) | 0.6776 (2) | 0.6991 (2) |
| 8 | 0.6694 (1) | 0.6694 (1) | 0.6694 (1) | 0.6694 (1) | 0.6694 (1) |
| 9 | A: 0.5477 (1); B, C: 0.6694 (1) | 1.0000 (3) | 1.0000 (3) | 1.0000 (3) | 1.0000 (3) |

In every form the price of `due` falls as its day nears, and its rank rises
from 3 to 2 to 1. It reaches rank 2 on day 3 (A, `B½`), day 4 (C) or day 5
(`B1`). The builder `due(3)` of forms B and C reads 0.98 up to the lead
time, where the decay of form A drops to 0.55 (section 10.5). In no form does `due` pass the wish before the deadline
day: the wish costs at each of the seven instants, and `due` costs fully
only from its deadline. While both todos fit before the deadline, this
order is right. The value of form A prefers the wish first on each day that the
program prints, 0 and 4 to 7 (for example 0.8650 against 0.7980 on day 0). The order is wrong
when the work on `due` takes longer than the time left after the wish, and
no form knows how long a todo takes. On day 9 `due` is missed. Form A
leaves it out of the mean, so the wish becomes more urgent. Forms B and C
keep its reading in the tree.

**Case 8: one todo split in two.** The todo `whole` (progress 0,
importance 0.2) stands beside three siblings under an objective at
exponent -1. Then the same work is split into two halves, each with the
weight 1/2 in forms B and C.

| todo | whole: A | whole: C | split: A | split: B½ | split: C |
|---|---|---|---|---|---|
| sib1 | 0.8000 (3) | 0.8000 (3) | 0.8333 (4) | 0.9189 (4) | 0.8000 (4) |
| sib3 | 0.6316 (2) | 0.6316 (2) | 0.6818 (3) | 0.8108 (1) | 0.6316 (1) |
| whole | 0.5000 (1) | 0.5000 (1) | | | |
| half1 | | | 0.5556 (1) | 0.8378 (2) | 0.6667 (2) |

A `Conj` has no weights, so in form A the split makes every sibling less
urgent. With the weights, forms B and C keep the price of every sibling
exactly as it was (B½: 0.9189 and 0.8108 before and after).

**Case 9: a category made unimportant by one offset.** The categories `a`,
`b` and `c` (each at exponent -1) hold the same three todos; `c` has the
offset 0.7. In every form, each todo of `c` ranks below the todos of `a`
and `b` with the same own state. Forms A and C give the same prices. Form B
ranks `c1` (0.9407) before `a2` (0.9992), because a marginal price of `a2`
is near 1 while `a1` is at 0, as in case 6.

### 10.3 Where the forms differ, and why

| difference | the step that causes it | the order a maintainer wants |
|---|---|---|
| case 1 | a done todo reads 1 (step 1) | B and C |
| case 7, day 9 | a missed todo keeps its reading (step 1) | B and C |
| case 8 | weights on the edges (step 2) | B and C |
| cases 6 and 9 | the marginal price (step 4) | not settled; C prints both prices |

The leaves of cases 1 to 6, 8 and 9 are constant in time, so in these cases
the reading of each leaf over time first (step 3) has no effect. Every
order that a maintainer clearly wants comes from steps 1 and 2, which forms
B and C share.

### 10.4 What each form loses

**Two todos bad on the same day, against on different days.** Each todo
reads 0 on one day, and 1 half a day before and after it:

| root exponent | bad days | A value | B1 value | B½ value | C value |
|---|---|---|---|---|---|
| 0 | 1 and 1 | 0.6414 | 0.7943 | 0.6310 | 0.6414 |
| 0 | 1 and 2 | 0.4537 | 0.8015 | 0.6423 | 0.4537 |
| -4 | 1 and 1 | 0.6414 | 0.7943 | 0.6310 | 0.6414 |
| -4 | 1 and 2 | 0.3803 | 0.8013 | 0.6419 | 0.3803 |

Forms A and C read the tree at one instant, and see one bad day against
two. Form B reads each todo alone and sees almost no difference. For an
objective that needs a joint state at one instant (for example "every part
is ready on the day of a release"), forms A and C are right and form B is
wrong.

**The layers that read another instant.** `Shift`, `Within`, `After`,
`Recur` and `Periodic` read their child at other instants. Forms A and C
read the tree instant by instant, so such a layer above a reference keeps
its meaning of SPEC §7. Form B reads time only in a leaf, so its tree
cannot hold such a layer above a todo.

**A price for each todo alone.** The marginal price of form B is 1 for each
member of a strict group except the worst (cases 6 and 9). Forms A and C
give each todo a price that does not depend on the other todos.

**The start of a deadline's lead-up.** See section 10.5.

### 10.5 The authored terms in forms B and C

A priority `p` on an open todo is the offset `p` on a leaf at 0, and reads
`p` at every instant, as `Flat(p)` does. A deadline of the command line
decays from the start `s` to the end `e` over the lead-up:

| leaf | day 0 | 4 | 5 | 6 | 7 | 8 | 16 |
|---|---|---|---|---|---|---|---|
| A: `--deadline` day 8, end 5, lead-up 3 | 0.980 | 0.980 | 0.550 | 0.383 | 0.217 | 0.050 | 0.050 |
| B and C: `due(3)` with the offset 0.05 | 0.981 | 0.981 | 0.981 | 0.671 | 0.360 | 0.050 | 0.050 |
| C: `Decay(0.5263, 0)` with the offset 0.05 | 0.981 | 0.981 | 0.550 | 0.383 | 0.217 | 0.050 | 0.050 |

The builder `due(lead)` has one parameter, so it drops the start. A stored
deadline keeps its meaning as the leaf `Decay((s − e)/(1 − e), 0, D, L)`
under the offset `e`, because `[(s − e)/(1 − e)]_e = s`. That leaf reads as
the stored decay, except 0.981 in place of 0.980 before the lead-up. The
builder `due(lead)` is for a new todo; the translation is for a stored one.
The function `plan::translate` computes the translation (law 154).

### 10.6 Which form is simpler

Form B is the simplest to state and to evaluate. Its tree has 2 cases (a
todo, a group), its value is a function of one number for each todo, and
the explanation of a price is a derivative along one path. Form C reads
the tree at the seven instants, as form A does, so a derivative is a sum
over the instants. If the weighted group is a constructor of the kernel,
form C needs no new evaluator: `eval_layer` reads the group, and the 16
layers of the kernel keep their meaning. Form A needs no new constructor,
but it cannot weight a member.

### 10.7 The decision

We choose form C. It keeps every order of section 10.3 that a maintainer
clearly wants, because these orders come from steps 1 and 2. It loses
nothing in section 10.4 that form A keeps: it keeps the joint reading at
one instant, the layers that read another instant, and a price for each
todo alone. The start of a lead-up is kept by the translation of section
10.5. Form B is simpler, but step 3 causes its one loss of meaning and
gains no order in the cases, and step 4 causes the prices of 1 in cases 6
and 9. Section 8 gives the next stage: stage 2 moves the plan to form C.

### 10.8 What we could not settle

- **Cases 6 and 9.** We do not know whether a maintainer wants the next
  step (the marginal price) or the importance of each todo alone (the
  price of form A). Form C keeps the second, and a program can compute the
  first with `Objective::value`.
- **Durations.** In case 7, the order of a wish and a todo due later is
  right only while the work fits before the deadline. No form knows how
  long a todo takes.
- **The count of stored trees.** Section 8 lists the trees to count before
  stage 2.

## 11. Groups of todos, and the root

The todo schema stores a group as an ordinary todo whose spec is a `Mean`
over references to its members. The weight of a member is the weight of its
row, and the offset of a member is an `Offset` around its reference, with
`δ` in `[0, 1]`. The exponent −4 is the default, and it reads as "all of":
the weakest member counts most. The exponent 0 reads as "most of". The
module `prodrome::group` builds this term, reads it back, and writes the
rule of the group in words (law 158).

The root of a store is the one group that no group names. The module
`prodrome::groups` replaces each reference to a group in the tree of the
root by the term of that group, so that the references that remain name the
todos that are not groups. It reads each todo that is not open as done, and
each open todo as the function that the fold links for it. Then it calls
`Objective::price_of` once for each open todo. The price of a group is the
price of the todos below it together (law 157). The module adds no
evaluator.

**Any of.** The module does not build "any of". Its definition is the De
Morgan dual of "all of":

```
any(x₁ … xₙ) = 1 − all(1 − x₁ … 1 − xₙ)
```

with the same weights and offsets. The kernel has no constructor that reads
`1 − x`, so a program cannot write this term yet.

## 12. Situations and actions

Sections 2 to 4 read a tree whose references name todos, and they price a
todo against a plan in which every other todo is done. Section 12.3 gives the
price that the code computes. An application can
need a more general reading. Its leaves are facts that have a level, such
as "the backlog is at 0.5", and the things that get done are steps that
change those facts. This section states that reading. A tree of todos is
one case of it (section 12.2).

### 12.1 The meaning

**A situation** `s` has a course `L_s`. The course is a function from an
instant to a level in `[0, 1]`, or to `∅`. In the code it is a `Course`, as
in section 2. A reference of the tree names a situation. The tree, and its
reading by the evaluator of SPEC §7, do not change.

**An action** `a` has moves. A move names one situation, and it gives a
bound and a likelihood `p(a, s)` in `(0, 1]`. The bound is `AtLeast(done(a,
s))`, a gain: doing `a` holds `s` at or above the level. Or it is
`AtMost(done(a, s))`, a cost: doing `a` holds `s` at or below the level. An
action that has a deadline `D_a` also gives, for each move, a level
`missed(a, s)`. For a gain, `missed(a, s) ≤ done(a, s)`. For a cost, the two
levels have no order. The types `Move`, `Bound`, `Outcome` and `Likelihood`
are the types of `prodrome-data` that the todo schema stores, and `plan`
re-exports them. In the code, an action is `Open(moves)` or `Due { deadline,
moves }`.

**A plan** `P` maps some actions to a day after now. The action `a` is done
in `P` by the instant `t` where `P(a) = k`, `now + k ≤ t`, and `now + k ≤
D_a` if `a` has a deadline. An action that is done after its deadline is not
done for any reading.

**A world** `ω` says, for each move of each action, whether the move holds.
A move that holds gives its bound. A move that fails reads as if its action
were not done: the situation keeps the course that the plan without that
action gives it, its missed level included. The moves of one action fail
together. Each action has one draw `u_a`, uniform on `[0, 1)`, and its move to
`s` holds where `u_a < p(a, s)`. Let `q_1 > … > q_k` be the distinct
likelihoods of the moves of `a`, with `q_0 = 1` and `q_{k+1} = 0`. The action
has `k + 1` nested worlds. The world 0 holds no move, and it has the weight
`q_0 − q_1`. For `j` in `1..=k`, the world `j` holds the moves with a
likelihood of at least `q_j`, and it has the weight `q_j − q_{j+1}`. A world
of weight 0 is not read. In the code, `World` names, for some actions, which
moves hold (`Holds`), and `World::mix` lists the worlds of some actions with
their weights.

The level of a situation `s` at the instant `t` under `P` in a world starts
from the course `L_s(t)`. Each event since the latest judgment of `s` changes
it, in the order of the instants. A gain that is done multiplies the shortfall
`1 − level` by the factor of its link. A cost that is done takes the level
down to `done(a, s)`. A deadline that passes with the action not done takes it
down to `missed(a, s)`. SPEC §7.6 defines the fold and the factor.

A situation that no action moves reads its course. A reference to a situation
reads its level. The value of a plan in a world does not change: it is the
mean over the days of the horizon, as in section 3, of the readings of the
tree.

The factor of a gain is the part of the shortfall of `s` that the action
leaves open, compared with the level at the instant at which its link was
stated. Two gains of one situation multiply what they leave, so each closes
its part of the shortfall. A cost and a miss hold the situation down until a
later gain raises it.

### 12.2 A tree of todos is a case

A tree of todos reads as situations and actions. Each todo is a situation. A
todo that is done has the course `Open(Flat(1))`, and a todo that is not
done has its own course. Each todo that is not done is also an action that
moves itself, with the bound `AtLeast(1)` and the likelihood 1. A todo whose
course is `Missable` has an action with the deadline `D_a` of its course,
and it moves itself with the missed level 1. The miss of that action takes
the level down to at most 1, which does not change the reading of the course, and the course
already holds the missed reading.

The reading of section 3 counts a day at which a todo is done only where
the course answers ongoing there. A `Missable` course answers ongoing up to
and at its deadline, so `D_a` is the deadline of the course, and a day at
the deadline counts. Every likelihood is 1, so each action has one world of
weight 1, and the mix adds no rounding.

The library has no function that builds this reading. A store states its
situations and actions with the effects of its todos (section 12.5), and the
tests and the example `plan_forms` build the reading of a tree of todos with
`core/tests/common/todos.rs`.

### 12.3 The price

The price of an action `x` under `P` is a quotient:

```
E(x)     = Σ_j  (q_j − q_{j+1}) · value_{ω_j}(P with x done now)
price(x) = value(P) / E(x)
```

where `ω_j` holds every move of the actions of `P` and the moves of `x` in
its world `j`. The mix is per action: it mixes the worlds of `x` alone, and
the dividend is the value in the world where every move holds. The price of
a set of actions is the same quotient, with the product of their worlds. In
the code, the function `Objective::expected` is `E`. With the empty plan the
price is `value(∅) / E(x)`.

The base of the price is the plan as it is, so that actions can be
substitutes. Two actions that raise the same situation to the same level are
the case: each has the gain of doing it next. A price against a plan in
which every other action is done would give both the price 1, and neither
would surface in a ranking, although doing one of them gains.

A low price means that doing `x` gains much. A price above 1 means that
doing `x` now costs value: `E(x) < value(P)`.

**Where the mix of one action is exact.** Against a plan whose moves all have
the likelihood 1, the plan has one world, and the mix of the worlds of `x` is
the full mix. That covers the empty plan in the instance of section 12.2. Against a plan that holds an action with a
likelihood below 1, the full mix also weighs the worlds of that action, and
the price differs. The mix of one action reads that other action as holding,
and so it hides the risk of a substitute that fails. Where every action
raises, and no situation sits under the gate of a `Gate`, the price lies in
`[value(∅), 1]`.

### 12.4 The laws

SPEC section 9 states these laws, and `core/tests/all/plan_laws.rs` checks
each one over generated trees, situations, actions, bounds, likelihoods,
worlds and plans:

- **Law 160, retired.** The law stated that the situations and actions of a
  function `leaves` give the readings, values and prices of section 3. The
  function is deleted, and a store states its situations and actions with law
  173.
- **Law 161, doing a gain never lowers a level.** Adding an action whose
  moves all raise, on a day not past its deadline, never lowers the level of
  a situation at any instant, in any world, so it never lowers the value of a
  tree with no situation under a `Gate`, and `E(x)` is at least the value of
  the plan. This extends law 147. It needs a course that reads a number:
  where a course reads `∅`, a mean leaves the situation out, and a gain gives
  it a number that the mean counts, which can lower the mean. The law holds for gains only: a cost can
  lower a level.
- **Law 162, late changes nothing.** Doing an action after its deadline
  changes no level, in any world, for any bound and likelihood. This extends
  law 148.
- **Law 163, order does not matter.** The level is a function of the set of
  pairs of an action and a day, and of the world.
- **Law 164, no move, no price.** An action that moves no situation that the
  tree names has the price 1, for every likelihood.
- **Law 165, bounds of a gain.** Where every move of an action raises, and
  doing never lowers the value, the price of an action that the plan does not
  do lies in `[value(P), 1]`, for every likelihood. Laws 149 and 150 are
  retired, because this law holds the same bounds. If the plan holds the action with the likelihood
  below 1, the world where its moves fail can read below the plan, and the
  price can be above 1.
- **Law 166, a miss holds until a later gain.** An action that is not done by
  its deadline, or whose move fails, holds each situation that it moves at or
  below its missed level after the deadline, until a gain that is done later.
- **Law 169, bounds of any action.** The price lies in
  `[value(P), 1 / E(x)]` where `E(x) > 0`.
- **Law 170, a cost holds until a later gain.** An action that is done on day
  `k` holds each situation that it lowers, where the move holds, at or below
  its done level from `now + k` on, until a gain that is done later.
- **Law 171, doing moves only what it moves.** Adding an action leaves
  unchanged the level of each situation that it does not move.
- **Law 172, a likelihood never raises the price of a gain.** Raising the
  likelihood of a move of a gain never raises its price, and where the moves
  share one likelihood `p`, `E(x) = p · value(P with x done now) + (1 − p) ·
  value(P)`.
- **Law 173, a store.** The price of each open todo of a store that is not a
  situation is the price of the kernel over the effects in force.

### 12.5 What this stage changes

The stage changes no stored byte. The kernel's own type `Outcome` and its
constructor `Outcome::new` are removed. `Action::Open` holds a `Move` for each
situation, and `Action::Due` holds an `Outcome` for each situation, both
from `prodrome-data`, so the kernel and the store have one type for each
concept. `plan` re-exports `Move`, `Bound`, `Outcome`, `mk_outcome`, `Level`
and `Likelihood`. `Objective` gains `value_in`, `level_in`, `reading_in` and
`expected`, which take a `World`. `Objective::price` and `price_of` take no
base: the price is always against the plan. The reader `groups::Plan::read` takes the
set of the todos that are situations, and `groups::moved` gives the set of the
todos that the effects in force of a store move. The todos in the set are
the situations, and the actions are the other open todos, with the effects in
force of their register. A todo with several candidate effects prices as the
least price over its candidates, and the other actions read their first
candidate meanwhile.

### 12.6 A worked example

The kernel numbers are the weighted power mean with each member at least
0.001, and the seven days at exponent 0.5. The root is "all of" (exponent
−4) over two components. The component `system` has offset 0 and is "all of"
over the situations `backlog` (level 0.5) and `gate` (level 0.8). The
component `paperwork` has offset 0.5 and holds the situation `filing` (level
0.6). The actions are:

| action | moves | price |
|---|---|---|
| `a` | `backlog` → 0.9 | 0.80561 |
| `b` | `backlog` → 0.6, `gate` → 1.0 | 0.88553 |
| `f` | due in 4 days: `filing` → 1.0, missed 0.1 | 0.94011 |
| `n` | nothing | 1 |

The empty plan reads 0.64352 on days 0 to 4 and 0.56130 on days 8 to 32,
because the missed `filing` holds `paperwork` at 0.55. Its value is
0.62526. If the deadline of `f` is in 30, 10, 4 and 1 days, its price
is 0.96473, 0.95583, 0.94011 and 0.89564. After `b` is
done, the price of `a` is 0.87196, and that of `f` is
0.90334. With `a` and `b` done, `backlog` reads `1 − 0.5 × 0.8 × 0.2 =
0.92`, because each closes its part of the shortfall. A copy `a2` of `a` has the price 0.80561, as `a` has. The test
`plan_laws::the_worked_example_of_situations` pins these numbers to the
fifth digit.

### 12.7 A worked example of a cost

Add `c` to the store above, with no deadline: "hire a filing service". It
raises `filing` to 1.0 with the likelihood 1, and it lowers `gate` to 0.5
with the likelihood 0.3.

- The likelihoods of `c` are 1 and 0.3, so it has three worlds. The world 0
  has the weight `1 − 1 = 0` and is not read. The world 1, with the weight
  0.7, holds the gain alone: `filing` is at 1.0 until the deadline of `f`,
  and at 0.1 after it, because `f` is not done and no gain follows its
  deadline. Its value is 0.64191. The world 2, with the weight 0.3, holds
  both moves: `gate` is at 0.5, so `system` falls. Its value is 0.57159.
- `E(c) = 0.7 × 0.64191 + 0.3 × 0.57159 = 0.62081`, and the price is
  `0.62526 / 0.62081 = 1.00717`: doing `c` now would cost value, and `c`
  ranks after `f`.
- With the likelihood 1 for the cost, `c` has one world, and its price is
  `0.62526 / 0.57159 = 1.09390`, so the trade is worse.
- An action `k` that only lowers `gate` to 0.5 with the likelihood 0.3 has
  `E(k) = 0.7 × 0.62526 + 0.3 × 0.56245 = 0.60642` and the price 1.03108,
  which is inside `[0.62526, 1 / 0.60642]`.

The test `plan_laws::the_worked_example_of_a_cost` pins these numbers.

## 13. The account of a level

A program can ask why the level of a todo is what it is.
`Plan::account_with` answers with the reading of the course of a situation,
and then each action that was done, was missed or recurs and changed the
level, with the level after it. The account of a group holds the account of
each member.

1. **Meaning.** The level is the last value of a fold over the events since
   the judgment. The account is the same fold with its intermediate values.
2. **Already there.** The fold has the order of the events. The branch that
   makes an event knows its action and its cause, so the event carries both.
3. **Law.** For each todo and each group, the level of the account is the
   level that the plan reads (law 257).
4. **By construction.** One function, `after` in `fpl/src/timeline.rs`, applies
   the events and the factors. The level passes it an observer that does
   nothing and allocates no list of steps. The account passes it an observer
   that keeps the steps that change the level. A change to the order or to a
   step changes both.
5. **What goes.** The second copy of the last step of the level, the
   `match recurring(&gifts)` after the call of `after` in `Timeline::level`.
   The history before now has no factors, so `Timeline::new` passes none.
