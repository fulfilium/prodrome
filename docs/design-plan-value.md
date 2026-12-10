# Design: the value of a plan over a tree of todos, and the price of a todo

This note was written with stage 1 of the change, and describes what
stage 1 implements and the stages after it. For what was implemented, see
`SPEC.md` (section 7.6 and laws 146 to 151) and `CHANGELOG.md`. Section 10
compares the form of stage 1 with a second form on generated stores, and
records which form we choose.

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

**A todo** (`Todo`) is done, or it has a course. A done todo carries no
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
tree, the state of each todo (`Todos`), the environment, the instant now,
and the exponent of the mean over the days.

## 3. The value of a plan

The program reads the tree at seven instants: now, and 1, 2, 4, 8, 16 and
32 days after now (`HORIZON`).

**A reference to a todo** reads, at the instant `t`:

1. `∅` at every instant if the todo is done, or if its course answers
   missed now. A reading of `∅` is "not counted": the means of SPEC §7
   leave it out.
2. `∅` if the reference names no todo of the objective. A call that did not
   expand also reads `∅`.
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
`Offset` with a negative `δ`. So laws 147, 149 and 150 hold for a tree in which no todo stands under
the gate of a `Gate`, and in which each course reads a number at every
instant. The test of law 147 fails when its generator puts a todo under a
gate.

## 5. A worked example

Three todos `a`, `b` and `c` have the courses `Open(Flat(0.2))`,
`Open(Flat(0.8))` and `Open(Flat(0.8))`. The tree is
`Conj([Ref(a), Ref(b), Ref(c)], p=-4)`. The exponent over the days is 0.5.
`0.2^-4 = 625` and `0.8^-4 = 2.44140625`.

**The value of the empty plan.** Each day reads
`((625 + 2 × 2.44140625) / 3)^(-1/4) = 209.9609^(-1/4) = 0.26270`. A mean
of equal readings is that reading, so the value is 0.26270.

**The prices under the empty plan.** With every todo done, each day reads
1, so the denominator is 1.

- `a`: `b` and `c` are done, so each day reads
  `((625 + 1 + 1) / 3)^(-1/4) = 209^(-1/4) = 0.26300`. The price of `a` is
  0.26300.
- `b`: each day reads `((1 + 2.44140625 + 1) / 3)^(-1/4) = 0.90657`. The
  price of `b` is 0.90657, and so is the price of `c`.

The todo `a` has the lowest price: it is the urgent todo.

**The plan that does `a` on day 4.** Days 0, 1 and 2 read 0.26270, as
above. Days 4 to 32 read `((1 + 2 × 2.44140625) / 3)^(-1/4) = 0.84505`.
The weights of days 0 to 2 sum to 2.79653, and those of days 4 to 32 sum to
1.72846. The square roots of the two readings are 0.51255 and 0.91927. The
value is

```
((2.79653 × 0.51255 + 1.72846 × 0.91927) / 4.52500)^2 = 0.66790^2 = 0.44610
```

Under this plan the price of `a` is 0.48850: days 0 to 2 read 0.26300 and
days 4 to 32 read 1. The price of `b` stays 0.90657. Each price is at least
0.44610, the value of the plan (law 150).

The test `plan_laws::the_worked_example_of_the_design_note` in
`core/tests/all/plan_laws.rs` checks these numbers.

## 6. The laws

SPEC section 9 states the laws, and `core/tests/all/plan_laws.rs` checks
each one over generated trees, courses, environments and plans:

- Law 146: a course never answers ongoing after it answered missed, and
  its missed reading does not change.
- Law 147: doing a todo that answers ongoing now never lowers the value.
- Law 148: doing a todo after its deadline changes nothing.
- Law 149: every price lies in `[0, 1]`, and a todo that reads 1 has the
  price 1.
- Law 150: every price is at least the value of the plan.
- Law 151: a tree that reads the constant `c` at every instant has the
  value `c` at every exponent.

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

**Stage 2: recurrence as occurrences.** This stage waits until a stored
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

## 10. Two forms of the value, compared

Section 3 gives one form of the value. This section compares it with a
second form on the same generated stores, and records the decision. The
program `core/examples/plan_forms.rs` builds the stores and prints every
table of this section. Run it with
`cargo run --example plan_forms -p prodrome-core`. No stored format and no
public interface changes.

### 10.1 The two forms

**Form A** is stage 1 (sections 2 to 4).

1. A leaf is a course: a function of time that holds both how done the
   todo is and how much it matters. A priority `p` is `Flat(p)`. A
   deadline is the decay of the command line, from 0.55 down to its end
   over the lead-up.
2. A done todo reads `∅`, and a course that is missed now reads `∅`.
3. The program reads the whole tree at each of the seven instants, and
   joins the seven readings of the root.
4. The price of a todo is the value with every other todo done, divided by
   the value with every todo done.

**Form B** separates the state of a todo from its importance.

1. A leaf reads only how well the work on its todo goes: 1 when the todo
   is done, its progress when it has one, and 0 otherwise. A todo with a
   deadline has the builder `due(lead)`, with one parameter: the lead time
   that the work needs. The leaf reads 0.98 until `lead` before the
   deadline, falls in a line to its progress at the deadline, and after the
   deadline it is missed and keeps that reading. A leaf holds no
   importance.
2. Importance is on the edge from a member to its group: a weight, and an
   offset `[x]_d = d + (1 − d)·x`. With the offset `d`, a member cannot
   pull its group below `d`. Offsets nest:
   `[[x]_d]_e = [x]_(1 − (1 − d)(1 − e))`, which the program checks on three
   points. So one offset on a category makes the whole category matter
   less. Each group is a weighted power mean, and its exponent says how
   strict the group is. The offset is the kernel's `Offset` with `δ ≥ 0`.
3. The program reads each leaf over the seven instants first, to one
   number: the weighted mean of its readings with the weights of section 3.
   `B1` takes this mean at exponent 1, and `B½` at exponent 0.5. The tree
   is then a tree of numbers, and the value is `F(read_1, …, read_n)`.
4. The price of a todo is `F(the reads as they are)` divided by `F(the
   same reads with this todo done now)`. A todo whose course is missed now
   keeps its read when it is done, so its price is 1. The program also
   prints the derivatives `∂ ln F / ∂ ln read` and `∂ ln F / ∂ read`, by the
   chain rule down the path of the todo, as the explanation of a price.

In each table, a cell holds the price and, in brackets, the rank. Rank 1
is the most urgent todo. The column `d` is the importance of the todo as
an offset: form A puts it in the leaf (`Offset(d, Flat(progress))`), and
form B puts it on the edge to the parent. The two derivative columns are
for `B1`. The tree of every case is a `Conj` at exponent 0 over its
objectives, unless the case says otherwise. The kernel's `Conj` takes
exponents in `[-32, 0]` only, so the most lenient objective has the
exponent 0, and both forms use the same exponents.

### 10.2 The cases

**Case 1: one open todo under each of five objectives.** The objectives
`open0` to `open4` have the exponents 0, -0.5, -1, -2 and -4. Each holds
three done todos and one open todo at progress 0 and importance 0.3.

| todo | A | B1 | B½ | ∂ln F/∂ln r | ∂ln F/∂r |
|---|---|---|---|---|---|
| open0 (p = 0) | 0.7860 (1) | 0.9416 (5) | 0.9416 (5) | 0.000 | 0.117 |
| open1 (p = -0.5) | 0.7860 (1) | 0.9277 (4) | 0.9277 (4) | 0.000 | 0.177 |
| open2 (p = -1) | 0.7860 (1) | 0.9122 (3) | 0.9122 (3) | 0.000 | 0.246 |
| open3 (p = -2) | 0.7860 (1) | 0.8816 (2) | 0.8816 (2) | 0.000 | 0.367 |
| open4 (p = -4) | 0.7860 (1) | 0.8414 (1) | 0.8414 (1) | 0.000 | 0.456 |

Form A gives the five todos the same price. A done todo reads `∅`, so
each objective counts one member, reads that member, and its exponent has
no effect. Form B reads a done todo as 1, so the strict objective ranks
its open todo first.

**Case 2: the crossover between a strict and a lenient objective.** A
strict objective (exponent -4) and a lenient one (exponent 0) each hold
three open todos at progress 0.9 and one todo under study. The lenient
todo is at progress 0, and the strict todo is at the progress of the first
column. A cell holds the price of the strict todo, the price of the
lenient todo, and the todo that ranks first.

| progress of strict | A | B1 | B½ |
|---|---|---|---|
| 0 | 0.0376 / 0.4217: strict | 0.0392 / 0.4217: strict | 0.0392 / 0.4217: strict |
| 0.1 | 0.3760 / 0.4217: strict | 0.3920 / 0.4217: strict | 0.3920 / 0.4217: strict |
| 0.2 | 0.5315 / 0.4217: lenient | 0.5538 / 0.4217: lenient | 0.5538 / 0.4217: lenient |
| 0.5 | 0.8230 / 0.4217: lenient | 0.8494 / 0.4217: lenient | 0.8494 / 0.4217: lenient |

The two forms cross at the same point, between the progresses 0.1 and
0.2.

**Case 3: a bad todo alone, and among 30 good siblings.** One objective
holds one todo at progress 0.1. A second objective holds a todo at
progress 0.1 and 30 open todos at progress 0.9.

| objective exponent | todo | A | B1 | B½ |
|---|---|---|---|---|
| 0 | alone | 0.3162 (1) | 0.3162 (1) | 0.3162 (1) |
| 0 | among | 0.9635 (2) | 0.9635 (2) | 0.9635 (2) |
| 0 | good01 | 0.9983 (3) | 0.9983 (3) | 0.9983 (3) |
| -4 | alone | 0.3162 (1) | 0.3162 (1) | 0.3162 (1) |
| -4 | among | 0.4856 (2) | 0.5110 (2) | 0.5110 (2) |
| -4 | good01 | 0.9979 (3) | 1.0000 (3) | 1.0000 (3) |

The forms agree. At exponent 0 the 30 siblings dilute the bad todo, and at
exponent -4 they do not.

**Case 4: a crowded and a sparse objective.** One objective holds 20 open
todos and the other holds 2, all at progress 0 and importance 0.3, each
objective at exponent -1. In both forms a sparse todo ranks first (A:
0.6794 against 0.9463; B: 0.8062 against 0.9823).

**Case 5: lowering one leaf.** The todo `x` stands beside two siblings
under an objective at exponent -2. The program lowers its progress:

| progress of x | A | B1 | B½ |
|---|---|---|---|
| 1 | 1.0000 | 1.0000 | 1.0000 |
| 0.8 | 0.9370 | 0.9748 | 0.9748 |
| 0.6 | 0.8489 | 0.9342 | 0.9342 |
| 0.4 | 0.7256 | 0.8644 | 0.8644 |
| 0.2 | 0.5557 | 0.7367 | 0.7367 |
| 0 | 0.3333 | 0.4994 | 0.4994 |

In both forms the price never rises as the leaf falls.

**Case 6: doing the first-ranked todo, and pricing again.** The objective
`work` (exponent -2) holds `ada`, `bob` and `cyd`, and the objective
`home` (exponent 0) holds `dot` and `eve`.

| todo | own state, d | A | B1 = B½ | A after `ada` | B after `ada` |
|---|---|---|---|---|---|
| ada | open 0, 0 | 0.0416 (1) | 0.0548 (1) | done | done |
| bob | open 0.5, 0 | 0.8409 (4) | 1.0000 (4) | 0.7953 (3) | 0.9036 (3) |
| cyd | open 0, 0.5 | 0.8409 (4) | 1.0000 (4) | 0.7953 (3) | 0.9036 (3) |
| dot | open 0, 0.2 | 0.6687 (2) | 0.6687 (2) | 0.6687 (1) | 0.6687 (1) |
| eve | open 0.3, 0 | 0.7401 (3) | 0.7401 (3) | 0.7401 (2) | 0.7401 (2) |

The ranks agree before and after. In form B, `bob` and `cyd` have the
price 1 while `ada` is at 0: under the exponent -2, the worst member
decides the objective, so doing another member changes the value by less
than 0.00005. Their derivatives are 0 too. Form A gives them a price that does not depend on
the state of `ada`.

**Case 7: a wish, and a todo of the same importance due in 8 days.** The
wish has no deadline. The todo `due` has its deadline on day 8 and a lead
time of 3 days. Both have the importance 0.3 and progress 0, beside one
open todo at progress 0.5. Form A writes `due` as the decay of the command
line from 0.55 to 0.3. The program prices on each day from day 0 to day 9:

| day | A wish | A due | B1 wish | B1 due | B½ wish | B½ due |
|---|---|---|---|---|---|---|
| 0 | 0.6694 (1) | 0.9179 (3) | 0.6694 (1) | 0.9427 (3) | 0.6694 (1) | 0.8969 (3) |
| 2 | 0.6694 (1) | 0.8814 (3) | 0.6694 (1) | 0.9282 (3) | 0.6694 (1) | 0.8834 (3) |
| 3 | 0.6694 (1) | 0.8402 (2) | 0.6694 (1) | 0.9133 (3) | 0.6694 (1) | 0.8660 (2) |
| 4 | 0.6694 (1) | 0.7876 (2) | 0.6694 (1) | 0.8795 (3) | 0.6694 (1) | 0.8108 (2) |
| 5 | 0.6694 (1) | 0.7341 (2) | 0.6694 (1) | 0.8384 (2) | 0.6694 (1) | 0.7781 (2) |
| 6 | 0.6694 (1) | 0.7040 (2) | 0.6694 (1) | 0.7652 (2) | 0.6694 (1) | 0.7123 (2) |
| 7 | 0.6694 (1) | 0.6818 (2) | 0.6694 (1) | 0.7051 (2) | 0.6694 (1) | 0.6776 (2) |
| 8 | 0.6694 (1) | 0.6694 (1) | 0.6694 (1) | 0.6694 (1) | 0.6694 (1) | 0.6694 (1) |
| 9 | 0.5477 (1) | 1.0000 (3) | 0.6694 (1) | 1.0000 (3) | 0.6694 (1) | 1.0000 (3) |

The price of `due` falls in every form as its day nears, and its rank rises
from 3 to 2 to 1. Form A and `B½` move it to rank 2 on day 3; `B1` moves
it on day 5, the first day of the lead time. In no form does `due` pass the
wish before the deadline day. The wish costs at each of the seven instants.
`due` costs little until its lead time begins, and costs fully only from
its deadline. Is that right when there is time for both? Form A can value two
orders of the work with `Objective::value`:

| day | wish now, due tomorrow | due now, wish tomorrow |
|---|---|---|
| 0 | 0.8650 | 0.7980 |
| 5 | 0.8303 | 0.7980 |
| 7 | 0.8106 | 0.7980 |

While both todos fit before the deadline, the wish first is the better
order, so the price ranks them in an order that the plan supports. Neither
form knows how long a todo takes. The order is wrong when the work on `due`
takes longer than the time that is left after the wish, and only a plan
that holds durations can see that.

On day 9 `due` is missed. Form A reads it as `∅`, so the objective counts
one member less, and the price of the wish falls from 0.6694 to 0.5477.
Form B keeps the missed reading in the tree. The value stays lower, and the
price of the wish does not move.

**Case 8: one todo split in two.** The todo `whole` (progress 0,
importance 0.2) stands beside three siblings under an objective at exponent
-1. Then the same work is split into `half1` and `half2`.

| todo | whole: A | whole: B | split: A | split, weight 1: B | split, weight 1/2: B |
|---|---|---|---|---|---|
| sib1 | 0.8000 (3) | 0.9189 (3) | 0.8333 (4) | 0.9423 (4) | 0.9189 (4) |
| sib3 | 0.6316 (2) | 0.8108 (2) | 0.6818 (3) | 0.8654 (3) | 0.8108 (1) |
| whole | 0.5000 (1) | 0.6757 (1) | | | |
| half1 | | | 0.5556 (1) | 0.7692 (1) | 0.8378 (2) |

(B is `B1`; `B½` gives the same numbers here, because every leaf is
constant in time.) A `Conj` has no weights, so in form A the split makes
every sibling less urgent. In form B, the weight 1/2 on each half keeps the
price of every sibling exactly as it was, and each half is less urgent than
the whole todo. A maintainer wants this: splitting a todo is a change of
bookkeeping, and it must not move the other todos.

**Case 9: a category made unimportant by one offset.** The categories `a`,
`b` and `c` (each at exponent -1) hold the same three todos: progress 0 and
importance 0; progress 0 and importance 0.3; progress 0.5 and importance
0. The category `c` has the offset 0.7.

| todo | A | B1 = B½ |
|---|---|---|
| a1, b1 | 0.1441 (1) | 0.1847 (1) |
| a2, b2 | 0.8255 (3) | 0.9992 (4) |
| a3, b3 | 0.9086 (6) | 0.9997 (6) |
| c1 | 0.8883 (5) | 0.9407 (3) |
| c2 | 0.9542 (8) | 1.0000 (8) |
| c3 | 0.9743 (9) | 1.0000 (9) |

In every form, each todo of `c` ranks below the todos of `a` and `b` with
the same own state. The forms order `c1` and `a2` differently. Form B puts
`c1` before `a2`, because `a1` decides the category `a` while it is at 0, as in
case 6.

### 10.3 Where the forms order differently

The forms order differently in cases 1, 8, 9 and on day 9 of case 7.

- Case 1: a maintainer wants the order of B. The open todo of the strict
  objective is the one whose objective suffers most.
- Case 8: a maintainer wants the order of B with weights. A split must not
  change the price of a sibling.
- Case 7, day 9: a maintainer wants B. A missed deadline must not make the
  other todos of the objective more urgent.
- Case 9: we could not settle which order a maintainer wants. Form B ranks
  the next step: while `a1` is at 0, the work on `a2` does not raise the
  value. Form A ranks each todo as if every other todo were done.

The leaves of cases 1 to 6, 8 and 9 are constant in time. For a constant
leaf, the read over the seven instants is the constant, so the order of the
reads (step 3) has no effect in these cases. The differences in these cases
come from steps 1, 2 and 4 of form B: a done or missed todo reads a number,
a group has weights, and the price is marginal.

If every mean had the exponent 1, the two orders of step 3 would give the
same value, because a weighted mean commutes with an offset and with
another weighted mean. The exponents of the objectives are at most 0, so
the two orders differ.

### 10.4 Which form is simpler

**To state.** In form B, the meaning of a todo is one number, and the
meaning of a tree is a function of those numbers. In form A, the meaning
of a todo is a function of time, and the meaning of a tree is that function
read instant by instant and then over the days. Both are compositional.
The meaning of form B is smaller.

**To implement.** Count the arms of the matches that read a tree:

| | form A | form B |
|---|---|---|
| the tree | 3 (`Kernel`, `Ref`, `Unexpanded`) and the 16 layers of `eval_layer` | 2 (a todo, a group) |
| a todo | 2 (`Done`, `Live`) and 3 for the answer of a course, and 2 for the plan (done in it, or not) | 2 (`Done`, `Live`) and 3 for the answer of a course |
| the terms of a leaf | any closed term | `Flat` and `Decay` |

Form A adds no evaluator: it reuses `eval_layer`. Form B needs its own
small evaluator, because the kernel's `Conj` has no weights. To store a
tree of form B, the kernel needs a new constructor for a weighted mean,
which is a change of the stored format. The derivatives of form B come from
the chain rule over at most two arms. In form A, a derivative is a sum over
the seven instants of a chain rule through every layer.

### 10.5 What form B loses

**Two todos bad on the same day, against on different days.** Each todo
reads 0 on one day and 1 half a day before and after it:

| root exponent | bad days | A value | B1 value | B½ value |
|---|---|---|---|---|
| 0 | 1 and 1 | 0.6414 | 0.7943 | 0.6310 |
| 0 | 1 and 2 | 0.4537 | 0.8015 | 0.6423 |
| -4 | 1 and 1 | 0.6414 | 0.7943 | 0.6310 |
| -4 | 1 and 2 | 0.3803 | 0.8013 | 0.6419 |

Form A sees one bad day against two, and the difference grows with the
strictness of the root. Form B reads each todo alone, so it sees almost no
difference; the small difference comes from the weights of days 1 and 2.
For a list of separate tasks, the indifference of form B is acceptable.
For an objective that needs a joint state at one instant (for example
"every part is ready on the day of a release"), form A is right and form B
is wrong.

**The layers that read another instant.** `Shift`, `Within`, `After`,
`Recur` and `Periodic` read their child at other instants. In form A, such
a layer above a reference has its meaning of SPEC §7. Form B reads time
only in a leaf, so a tree of form B cannot hold such a layer above a todo.
`Gate` with a todo as its gate has no meaning in form B either.

**A price that does not depend on the other todos.** The marginal price of
form B is 1 for each member of a strict group except the worst (cases 6
and 9). The ranks stay usable, but the price no longer tells how much a
todo matters once the worst member is done.

**The start of a deadline's lead-up.** The decay of the command line has
three numbers: a start, an end and a lead-up. The builder `due(lead)` keeps
the lead-up, and the offset on the edge keeps the end. It drops the start:

| form | day 0 | 4 | 5 | 6 | 7 | 8 | 16 |
|---|---|---|---|---|---|---|---|
| A `--deadline` day 8, end 5, lead-up 3 | 0.980 | 0.980 | 0.550 | 0.383 | 0.217 | 0.050 | 0.050 |
| B `due(3)` with the offset 0.05 | 0.981 | 0.981 | 0.981 | 0.671 | 0.360 | 0.050 | 0.050 |

At the seven instants that a plan reads from day 0, the two rows agree to
within 0.001. They differ only inside the lead-up.

Form B keeps the value of a plan. A plan sets a todo done on a day, so the
leaf reads 1 from that day, and the read over the seven instants takes it
in.

### 10.6 The authored terms in form B

- A priority `p` on an open todo is the offset `p` on a leaf at 0:
  `[0]_p = p` at every instant, as `Flat(p)` reads. The table above shows
  the two rows for `p = 0.3`.
- A deadline with the end `e` and the lead-up `L` is `due(L)` with the
  offset `e`. The start of the lead-up is lost (section 10.5).
- A progress `f` with a priority `p` is the offset `p` on a leaf at `f`.
  Form A has no separate progress; an author writes `Offset(p, Flat(f))`.

### 10.7 The decision

We choose form B, with the read over the seven instants at exponent 0.5
(`B½`), and with weights and offsets on the edges of the tree.

The reasons:

1. Where the forms order differently and the right order is clear (case 1,
   case 8 and day 9 of case 7), form B gives the order that a maintainer
   wants. In the other cases the two forms agree.
2. Form B has one meaning for a todo, its own state, and puts importance in
   one place, the edge to its parent. A category matters less by one
   offset, and a split keeps its siblings by one weight.
3. The value is a function of one number for each todo, so the explanation
   of a price is a derivative along one path.
4. `B½` raises the deadline in case 7 on the same day as form A (day 3),
   which is two days before the lead time begins. `B1` waits until day 5.

Form B does not win on every count. It loses the joint reading of the tree
at one instant (section 10.5), and with it the layers above a reference
that read another instant. So this note proposes no stage. No public
interface and no stored format changes.

### 10.8 What we could not settle

- **Step 3 of form B.** The differences that favour form B come from steps
  1, 2 and 4, and none comes from step 3 (section 10.3). Step 3 causes the
  one loss of form B. A form that keeps the leaves, the weights, the
  offsets and the price of form B, and reads the tree instant by instant as
  form A does, keeps the joint reading. That form needs the tree to be
  evaluated seven times, and its explanation is a sum over the instants.
  The program does not measure that form.
- **The order of case 9.** We do not know whether a maintainer wants the
  next step (form B) or the importance of each todo alone (form A).
- **Durations.** In case 7, the order of a wish and a todo due later is
  right only while the work fits before the deadline. Neither form knows
  how long a todo takes.
- **Stored trees.** We did not count the stored trees that put `Shift`,
  `Within`, `After`, `Recur`, `Periodic` or a gate on a todo above a
  reference. A stage that moves to form B needs that count first.
