# A goal is its reading, and each open todo costs it something

This design note is written before its change is made. `SPEC.md` §7.6 still
describes the present form. The note proposes the text that replaces it.

The model in three sentences:

1. A goal has a level between 0 and 1, which a person reads and writes down.
2. Each todo that is not done leaves the goal only a part of the level that it
   would have without that todo, and a person says which part.
3. When the todo is done, its cost is gone, so the goal rises.

```
level of a goal = R · m1 · m2 · …        m = c + (1 − c) · f
```

- `R` is the level that the goal has with every cost gone. Nobody writes it.
  The program computes it from the last reading.
- `c` is the part that one todo *leaves* of the goal while nothing of the todo
  is done. A cost is *small* where `c` is near 1.
- `f` is the *fulfillment* of the todo: how much of it is done, from 0 to 1.
- `m` is what the todo leaves of the goal at this instant.

## A worked example: a move of house

Ada has two goals. The new flat is hardly fit to live in, so she reads it at
0.20. The old flat is nearly ready to hand back, so she reads it at 0.80. The
root is the mean of the two with the exponent −4 ("all of"), and it reads 0.238.

She links two todos to each goal. For each todo she says what the goal is now,
and what it would be with this todo done. All four lacks are in her readings
already, so the goals stay where they are.

| Goal | Now | Todo | She says: done | Stored: left | Price at the root |
|---|---|---|---|---|---|
| the new flat | 0.20 | mend the heating | 0.40 | 0.20 / 0.40 = 0.500 | 0.507 |
| | | carry up the bed | 0.30 | 0.20 / 0.30 = 0.667 | 0.669 |
| the old flat | 0.80 | clean the rooms | 0.90 | 0.80 / 0.90 = 0.889 | 0.9996 |
| | | fill the holes in the wall | 0.88 | 0.80 / 0.88 = 0.909 | 0.9997 |

| Goal | Now | One todo done | Both done, which is `R` | Both done, present form |
|---|---|---|---|---|
| the new flat | 0.20 | 0.40 or 0.30 | 0.20 / (0.500 · 0.667) = 0.60 | 0.475 |
| the old flat | 0.80 | 0.90 or 0.88 | 0.80 / (0.889 · 0.909) = 0.99 | 0.94 |

The prices are the prices of the present form, because Ada says the same levels.
The two forms differ where more than one todo of a goal is done. In the new
form, the new flat with both done reads 0.60. So 0.40 is missing from it that no
todo explains, and Ada can see that her list for this goal is not complete.

Three more steps show the rules:

- Ada finds that the front door does not lock. She says that the new flat is
  0.15 now, and that it is 0.20 with a new lock. This lack is new, so the goal
  falls to 0.15, and `R` stays 0.60.
- Instead, she mends the heating. The new flat reads 0.40. She writes nothing on
  the goal.
- Instead, she sleeps there one night and reads the new flat at 0.50 with both
  todos open. The two costs leave 0.333, and 0.50 is more than that. So the
  costs were too big. `R` becomes 1, and the program makes both costs smaller:
  the heating now leaves 0.646, and the bed 0.774. The command prints both
  changes.

## The proposed section 7.6, beside the present one

This table pairs each part of the present section with its replacement. A part
that is not in the table stays as it is: groups, the root, a set of stores, the
mean over the days, and the exponent and the horizon.

| Present §7.6 | Proposed §7.6 |
|---|---|
| The level starts from the course, and a fold applies each event since the judgment, in the order of their instants | The level is one product. It needs no order and no instant of a judgment |
| A move has a bound (`Closes`, `AtLeast`, `AtMost`) and a likelihood | A cost has one number, `left` |
| `factor(c, φ, f) = (1 − c f) / (1 − c φ)` | `m(c, f) = c + (1 − c) f` |
| The writer stores `(D − L) / ((1 − L) − φ (1 − D))` | The writer stores `now / done`, for a todo with `f = 0` |
| A missed deadline takes the goal to a stored level | The todo's own course falls to its end, so the goal pays the whole cost |
| A todo that is done after its deadline is not done | A todo that is done is done, on any day |
| A world for each likelihood, and an expected value | One value |
| The price can be above 1 | The price is between the value of the plan and 1 |
| The action reads one candidate of its effects, and its price is the least over the candidates | Each cost is one register, which reads the least of its candidates |

The text that replaces the paragraphs from "A SITUATION is a fact" to "does not
count" for a level, and the table of facts:

> A GOAL is a todo that a cost names and that is not a group. A COST is a number
> `c(a, g)` in `(0, 1]`: what the todo `a` leaves of the level of the goal `g`
> while nothing of `a` is done. A pair that nobody wrote has the cost 1, which
> changes nothing. A cost that names a group is not read.
>
> The FULFILLMENT `f_a(t)` of a todo is in `[0, 1]`. It is 1 where the todo is
> completed, and from the instant at which a plan does it. Otherwise, where the
> term that the link of the todo (§7.2) holds at the instant of the plan is a
> `Decay` or a `Recur`, it is the reading of the link at `t`. In each other case, and
> where that reading is `∅`, it is 0. A cancelled todo is not done, so it has the
> fulfillment that it has open.
>
> What `a` LEAVES of `g` at `t` is `m_a(t) = c(a, g) + (1 − c(a, g)) · f_a(t)`.
>
> A READING of a goal is a term `r` with a map `over` from todos to levels in
> `(0, 1)`. The term is what somebody saw. The map holds what each todo left of
> the goal at that instant. The goal without its costs is
>
> ```
> R(t) = min(1, max(0.001, r(t)) / Π over)
> ```
>
> and it is `∅` where `r(t)` is `∅`. The number 0.001 is the floor that a `Mean`
> puts under each of its members (§7).
>
> The LEVEL of an open goal is `R(t) · Π m_a(t)`, over every todo `a`. A goal
> that is completed or cancelled reads 1. A todo that no cost names is done by
> doing it: it reads 1 from there, and its own function before.
>
> The functions of a plan are these. Each one reads the two registers and stores
> nothing.
>
> - The level of the goal now.
> - The level with `a` done: the same product without `m_a`.
> - The UNEXPLAINED part: `1 − R · Π m_a` over the cancelled todos alone. It is
>   what is still missing when every open todo is done.
> - The PRICE of `a` at the root: the value of the plan, divided by the value of
>   the plan with `a` done now.
>
> | Fact | Register |
> |---|---|
> | what somebody saw of a goal, and what each todo left of it then | the spec of the goal |
> | the parts of a group, under an exponent | the spec of the group |
> | what a todo leaves of a goal | the cost of the pair (todo, goal) |
> | the deadline or the recurrence of a todo | the spec of the todo |
> | the level of a goal, and `R` | none: the plan computes them |

The costs of a goal multiply. The parts of a group compose with the power mean.
These are two operations: work changes one level, and parts compose a whole. The
kernel gets no term for the product, so no person can write a mean of costs.

Three readings keep their job and get a shorter definition:

- The *account* of a level is `R` and the list of the factors `m_a`, each with
  its todo. It has no order. Their product is the level.
- The *pull* of a goal is the value with the goal raised by the step, divided by
  the value. The raise multiplies the level by `to / L`, and a level stays at
  most 1. The *cover* is the part of the step that the open todos explain:
  `clamp((R · Π m_cancelled − L) / step, 0, 1)`.
- The *series* of a level stays exact where at most one factor moves between two
  knots. The product of two lines is not a line, so the series is sampled where
  two factors move, and it says so, as it does now for a sampled term.

## What is stored

Two new event kinds take the place of `EffectsRevised`. Both are about a todo.

```
CostRevised(todo, at, actor, goal, left, note)     left in (0, 1]
GoalRead(todo, at, actor, spec, over, note)        over = (('bed', 0.667), ('heating', 0.5))
```

- `CostRevised` writes the register of the pair `(todo, goal)`. `EntryRevised`
  already writes one register for each pair of a todo and an entry, so this
  kind of register exists. To take a cost away, write `left=1.0`. The number 1 is
  the unit of the product, so no second state says "no cost".
- `GoalRead` writes the spec register of the goal. The tuple `over` is sorted,
  each todo occurs once, and it is not empty. The parse refuses the rest. A
  `SpecRevised` is the same reading with nothing in `over`, so every stored
  `SpecRevised` and `Created` keeps its meaning. Each meaning has one print. An
  application that writes a level of a goal with open todos must call the writer
  of rule 1. A bare `SpecRevised` says the level that the goal has with every
  cost gone.
- The number `left` cannot be 0, and the parse refuses it. So `R` never divides
  by 0. No type holds a negative cost or a cost that raises a goal.

Where two concurrent writes stand in a register, a reader joins them. A cost
reads the least `left`. A reading joins to the `Least` of the terms, as a spec
does now, and to the union of the maps, with the lesser level where both maps
hold a todo. Both joins are commutative, associative and idempotent. The row
still shows the conflict.

## The four rules

**1. A new reading.** The writer takes the level `r` that a person says. It
writes `GoalRead` with `r` and with what each todo leaves now. Nothing else is
needed while `r ≤ Π m`. Where `r > Π m`, the costs were too big. The writer then
raises each `m` to the power `k = ln r / ln Π m`, so that their product is `r`,
and solves `c` from `m`. It writes a `CostRevised` for each cost that changed, and
it returns them beside the reading, so the command prints them. The same power
for each todo keeps their order and the proportion of their logarithms. A reading
of 1 gives `k = 0`: every cost becomes 1, because nothing is missing.

**2. A new cost.** The writer takes two levels, `now` and `done`, with
`now < done`. It shows a person the present level `L` in both places, and the
person changes one.

- It stores `m = now / done`, solved for `c`.
- Where `done` is still `L`, the lack is new. It writes the cost alone, and the
  goal falls to `now`.
- Where `done` is not `L`, the writer first corrects `R`: it applies rule 1 to
  the level `done` over the other costs. It then writes the reading `now`, with
  the new todo in `over`.

So one function holds both cases, and it stores no mark for "known". Where the
other costs become smaller, both levels that the person just said still hold.

**3. A cancel.** A cancelled todo keeps its fulfillment, so a bare `Cancelled`
changes no level. This is "nobody will do it": the cost counts as unexplained,
because no open todo holds it. For "there was no fault", the writer also writes
`left=1.0` for each goal, and the goal rises. The command asks which of the two
it is, and refuses a cancel of a todo with a cost where the answer is absent.

**4. A goal that is read at 0.** The level has the floor 0.001. Every group
already reads 0 as 0.001, so no value and no price changes. Without the floor,
`R` would be 0, and no work could raise the goal. With it, a person can say "0
now, 0.50 with the keys": the cost leaves 0.002.

## What two devices do apart

`R` is not stored. A goal stores what somebody saw and what was open then. The
ordinary acts decide this:

| Act | What it writes | What stays |
|---|---|---|
| confirm the present level | the reading | `R`, every cost, every later level |
| do a todo, or take that back | the state of the todo | `R` and the costs |
| move a deadline | the spec of the todo | `R` and the costs. The level follows the course |
| link the todo to another goal | the cost of another pair | this goal entirely |
| cancel a todo, or take that back | the state of the todo | the level and `R` |
| say a cost again | that cost, and the reading if `done` changes | the other costs, except by rule 1 |

The numbers in `over` are levels and not references to the costs. If they were
references, a person who changes a cost would also change what an old reading
means.

| Two devices, apart | After the join |
|---|---|
| One finishes the heating. The other reads the new flat at 0.25 with it open. | The reading holds 0.5 for the heating, so the goal reads 0.50, as both meant |
| Each adds a *known* lack that leaves 0.5, to a goal at 0.20. | `over` holds both, so the goal reads 0.20, as both meant |
| Each adds a *new* lack that leaves 0.5, to a goal at 0.80. | The costs are two registers, so the goal reads 0.20, as both meant |
| One adds a new lack. The other reads the goal without it. | The reading, times the new cost |
| Each reads the goal, at 0.3 and at 0.4, with the same todos open. | 0.3, and the row shows the conflict |
| One cancels a todo, "nobody will do it". The other reads the goal. | The reading, because the cancel changes no level |
| Each adds a *known* lack, and together they are more than what is missing: 0.5 and 0.5, for a goal at 0.40. | `R` stops at 1 and the goal reads 0.25, which is below what both said. The row shows the conflict, and the next reading makes the costs smaller |
| One finishes a todo and then reads 0.7. The other reads 0.4 with the todo open, where it leaves 0.5. | 0.8, which is what the second device believes without the todo. The row shows the conflict |

The last two rows do not say what both meant. In the first of them, no number
satisfies both devices. In the second, the two people disagree by 0.1. In both,
the next reading settles the goal.

## The laws

The letters are names for this note only. A law gets its number in `SPEC.md`
when we write its test.

**New:**

- **A. A cost is the unit or it lowers.** An event with `left` or a level of
  `over` outside its range does not parse, and each event prints and parses back.
- **B. Too big is made smaller, together.** For any reading, `R ≤ 1` after the
  writer, no cost becomes bigger, and the logarithms of what the todos leave keep
  their proportions.
- **C. Two known lacks join.** Two replicas each add a known lack to one goal at
  `r`. After the join, the goal reads `r`. Where the costs together leave less than
  `r`, it reads their product.
- **D. A cancel leaves the level, and a reopening restores it.** With the costs
  also taken away, the goal reads what it reads with the todo done.
- **E. A level is explained.** The level is the level with every open todo done,
  times what each open todo leaves.
- **F. A late todo is done.** The level with a todo done does not depend on its
  deadline.
- **G. The migration keeps each level** at its instant.

**Restated in the same place, with the same number:**

| Law | New statement |
|---|---|
| 215 | Just after a reading at `r`, the goal reads `max(0.001, r)` |
| 212 | The level is a line in the fulfillment of each todo, and it does not fall |
| 244 | After a person says a cost, the goal reads `now`, and it reads `done` with the todo done |
| 246 | The level depends on the registers alone, so writes of different registers commute |
| 253 | A cost of one pair changes no other goal |
| 254 | A reading at the present level changes no level and no price, at any later instant. Today this law has four exceptions. Now it has none for a goal whose reading is flat |
| 161, 163 to 165, 171, 173 | The same, with costs in the place of moves, and with no world |
| 199, 202 to 206, 256, 257, 262, 266 | The same, for the shorter definitions above |
| 208 | `show` prints the costs in the place of the effects |
| 233 | A done todo reads 1, also after its deadline |

**Retired** (each keeps its number and the word "Retired"):

| Laws | What they kept right |
|---|---|
| 210, 211, 213, 214, 216, 217, 219, 220 | the share, its divisor and its anchor |
| 146, 148, 162, 166, 249, 250, 267, 277, 278 | the missed level and the deadline as an event |
| 169, 170, 172 | the likelihood, and a move that lowers a goal |
| 245 | the judgment as an event in an order (law 215 as restated holds the rest) |
| 167, 168, 251, 252 | the effects register, its writer and its migration |

## Before and after

| | Before | After |
|---|---|---|
| Laws that §7.6 and the effects register hold (146 to 278) | 62 | 44: 25 leave, 7 come |
| Registers of a todo | 6, with `effects` | 6, with `costs`, one for each goal |
| Stored constructors for the work of a todo | 8: `EffectsRevised`, `Open`, `Due`, `Move`, `Outcome`, `Closes`, `AtLeast`, `AtMost` | 2: `CostRevised`, `GoalRead` |
| Facts that a link holds | 5: the kind of bound, its number, the likelihood, the missed level, the deadline | 1: `left` |
| Ideas that a reader needs for a level | 12: course, missed, move, three bounds, likelihood, world, judgment, share, `φ` and the divisor, missed level, order of events, recurring factor | 4: reading, `left`, fulfillment, the floor |

What leaves the code: the modules `shortfall`, `share`, `anchors` and `world` of
`prodrome-fpl`, the time-ordered fold of `timeline`, `Course::Missable`, the types
`Bound`, `Move`, `Outcome`, `Likelihood` and `Effects`, and the module `migrate`
with its verb `migrate-work`. The type `Share`, a number in `(0, 1]`, is renamed
and becomes the type of `left`. The vectors in `conformance/effects.py` hold the
deleted form. We delete that file with its form, and write a new file by hand. We
regenerate no vector.

**What a person can no longer say**, and what to write in its place:

- *A todo that harms a goal when it is done* (`AtMost`). The formula gives a done
  todo no cost. Read the goal again when the todo is done. Until then, no price
  warns of the harm. This is a real loss.
- *How likely a todo is to help* (`likelihood`). The brief excludes a confidence
  beside a level. Say the level that you expect.
- *Work that gives nothing after its deadline.* Cancel the todo: "nobody will do
  it" leaves the cost in place.
- *The goal now, done and missed as three free levels.* With a deadline, `c` is
  `missed / done`, and the level now follows from the course of the todo. See the
  next section.
- *Many large gains on a low goal.* Ada's book example has a kitchen at 0.40, and
  each of two repairs alone takes it to 0.70. In the product, these two would
  take it to 1.23. So the second link makes the first cost smaller: the first
  repair alone then gives 0.571, and both give 1. We rewrite chapter 2 of the book.

## A deadline

The brief gives a todo one fulfillment, "its own course towards a deadline". The
present course of a dated todo starts at 0.98 and falls to 0. So a dated todo
costs almost nothing until the deadline is near, and the whole of `c` after it.
With `c = 0.5` and `R = 0.808`, the goal reads 0.80 early, 0.61 half-way down, and
0.40 after the deadline. Once the todo is done, it reads 0.81.

This has two effects that a reader of this note must accept or refuse:

1. A lack that is felt today cannot have a course that starts at 0.98. The
   writer of a cost refuses `now / done` at or below the present fulfillment. It
   answers with the start that the course can have. For example, for a goal at
   0.40 that reads 0.80 when the todo is done and 0.20 when it is missed, `c` is
   0.25 and the course starts at 0.333.
2. If a person gives a deadline to a todo that had none, its fulfillment goes
   from 0 to 0.98, and its goals rise. This is what the person wrote: little of it
   is felt before the date. The command that revises the spec prints each goal
   that changes. To keep the goals where they are, start the course at 0. The
   deadline then changes no level.

We keep the one fulfillment, because a second number for "felt now" is the missed
level again under another name.

## The migration

`prodrome migrate-costs` moves one store, once, at one instant. The verb and the
parser of the old form live in one module that no reading calls. The next release
deletes the module.

1. It reads the level `L` of each open goal in the old form.
2. For each open todo of the goal it writes one cost: the level without the todo
   divided by the level with it. "With" is the old level with the todo done, or
   its expected level where the old move has a likelihood. "Without" is the missed
   level where the todo has a deadline, and else `L`.
3. It writes a `GoalRead` at `L`, by rule 1. So the goal reads `L`. A reading that
   moves with the time keeps its term, and the numbers in `over` carry the work
   that was done since: each such todo has the ratio of the level before its step
   and the level after it.
4. It checks each level against the old one, to 1e-12, and writes nothing where
   one differs.
5. It removes the `EffectsRevised` objects with `rewrite` (SPEC §3), which exists
   for this purpose. The names of later objects of the same todo change, so the
   other copies of the store are cloned again.

`--dry-run` prints each level and each cost. The verb lists what it cannot carry,
for the owner to decide: each `AtMost`, each gain or missed level that gives a
`left` of 1 or more, and each link to a goal with no reading. Three more points:

- A goal that reads exactly 0 prints 0.001 afterwards (rule 4). Every group and
  every price reads the same number as before. This is the one exception to "the
  same number".
- The level *now* is kept. The level with one todo done can change, where rule 1
  makes the costs of a goal smaller and for a dated todo.
- A reading at an instant before the migration shows each goal without its old
  links. A done todo that is reopened after the migration has no cost until
  somebody says one.

## The forms that we turned down

- **Store `R` as the goal's spec.** It needs no map, so it is smaller. But two
  devices that each add a known lack both write `R = r / c`, and the goal then
  reads `r · c`, which neither meant. It also cannot correct a reading that moves
  with the time, because no term of the kernel divides by a number. And the store
  holds a number that nobody said. We give up one field for these three.
- **Store the reading with the *names* of the open todos.** Then a new cost for
  a todo changes what an old reading means.
- **Store one number in the place of the map,** the product of what was open. Two
  known lacks do not join, because the product does not say which todo is in it.
- **Put the correction in the cost,** as "this lack was known". Then a cost that
  is taken away leaves the goal where it is, when it should rise. Each later
  reading must also write every cost of the goal.
- **Make the costs smaller at each reading, and store nothing.** Then a stored
  `left` of 0.5 acts as 0.63, and a person sees a number that is not in force.
- **One `costs` map for a todo,** as `effects` is today. A link to a second goal
  and a change to the first then conflict.
- **Let `left` be 0,** for "without this, nothing". Then a reading above 0
  contradicts a cost, a reading of 0 says nothing about `R`, and both need a rule.
- **Write the new reading at a cancel,** so that `R` takes the cost over at once.
  Another device that reads the goal at the same time then loses the cost, and a
  reopening needs a second write.
- **Compose the costs with the mean of a group.** Work on the worst goal then
  counts least.

## The five questions, and who would ask them

1. **What does it mean?** A level is a number in `[0, 1]` under multiplication, a
   commutative monoid with the unit 1. A todo *acts* on a goal by one element. A
   reading fixes the action of everything that no todo explains.
2. **What is already there?** The register for each pair (`EntryRevised`),
   `Least` for two candidates, `Share` for a number in `(0, 1]`, the floor of
   `Mean`, the link of a todo over the time, and `rewrite`.
3. **Which law?** Laws A to G, and law 254 without its exceptions.
4. **What is impossible by construction?** A cost that raises a goal, a cost of
   0, a level above 1, a cost that names the instant at which it was written, and
   a move with a missed level above its gain.
5. **What goes?** The two lists in "Before and after".

Is a small language hidden here? No. The costs of a goal are a product of numbers
and no term, and the one interpreter is the product.

- *Conal Elliott* asks for the meaning first. The formula is the meaning, and the
  two stored events follow from what people say. This reader deletes the fold over
  the time, because the meaning has no time in it.
- *Edward Kmett* and *Justin Le* see the monoid and the two semilattices of the
  joins. They delete the kinds of bound.
- *Alexis King* asks which cost cannot be written. The ranges of `left` and `over`
  answer that, and 1 removes the state "no cost".
- *The Pijul and git maintainers* and *Martin Kleppmann* ask what two replicas
  say together. Each fact has its own register, and the table above gives each
  pair of acts.
- *The Rust maintainers* ask for no parallel path. The old form and its reader go
  in the same pull request.
- *A person who plans a move of house* says two numbers that they can picture.
