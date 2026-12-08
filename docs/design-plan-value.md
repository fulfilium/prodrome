# Design: the value of a plan over a tree of todos, and the price of a todo

This note was written with stage 1 of the change, and describes what
stage 1 implements and the stages after it. For what was implemented, see
`SPEC.md` (section 7.6 and laws 146 to 151) and `CHANGELOG.md`.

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

**Stage 2: recurrence as occurrences.** A recurring todo becomes a rule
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

**Stage 3, only if a measurement asks for it: shared work between prices.**
The prices of `n` todos read the tree about `2n` times, at seven instants
each. A program can keep, at each mean, the weighted sum of the powers of
its members. Then a change of one leaf updates the sums on the path from
the leaf to the root, and does not read the rest of the tree again. Stage 1
does not do this, because no measurement shows that the plain evaluation is
too slow.

## 9. Out of scope

The best order of the todos over the days is not part of this design. The
value of a plan is not a sum over days of a cost of one day, so no exact
dynamic program finds the best plan. A program can compare plans with
`Objective::value`, and it can choose the next todo by its price.
