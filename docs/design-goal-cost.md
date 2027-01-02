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

- `R` is the level that the goal has with the cost of every open todo gone.
  Nobody writes it. The program computes it from the last reading.
- `c` is the part that one todo *leaves* of the goal while nothing of the todo
  is done. A cost is *small* where `c` is near 1.
- `f` is the *fulfillment* of the todo: how much of it is done, from 0 to 1. A
  todo with no deadline has 0 while it is open. A done todo has 1.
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
| The level starts from the course, and a fold applies each event since the judgment, in the order of their instants | The level is one product. It needs no order of events and no instant of a judgment |
| A move has a bound (`Closes`, `AtLeast`, `AtMost`) and a likelihood | A cost has one number, `left` |
| `factor(c, φ, f) = (1 − c f) / (1 − c φ)` | `m(c, f) = c + (1 − c) f` |
| The writer stores `(D − L) / ((1 − L) − φ (1 − D))` | The writer stores the level with nothing of the todo done, divided by the level with the todo done |
| A missed deadline takes the goal to a stored level | The todo's own course falls to its end, so the goal pays the cost |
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
> completed, and from the instant at which a plan does it. Else it is the least
> reading at `t` over the specs of the todo that are in force (§6) and that
> have a deadline or are a `Recur`. Where there is no such spec, and where the
> reading is `∅`, it is 0. A todo that recurs is never completed for ever: a
> plan that does it at `s` adds a tending at `s`, and `f_a` is the reading of
> the `Recur` with that tending. The fulfillment reads the specs and not the
> link (§7.2), so a checklist, a `Least` of two deadlines and a cancel do not
> change it.
>
> What `a` LEAVES of `g` at `t` is `m_a(t) = c(a, g) + (1 − c(a, g)) · f_a(t)`.
>
> A READING of a goal is a term `r` with a map `over` from todos to numbers in
> `(0, 1]`. The term is what somebody saw. The map holds what each todo with a
> cost left of the goal at that instant, and it holds 1 for a todo that was
> done. The goal without the cost of its open work is
>
> ```
> R(t) = min(1, max(0.001, r(t)) · Π m_a(t) over the cancelled todos / Π over)
> ```
>
> and it is `∅` where `r(t)` is `∅`. So `R` holds the cost of a todo that nobody
> will do. The number 0.001 is the floor that a `Mean` puts under each of its
> members (§7).
>
> Where concurrent readings stand, `R` is the least over them. A todo that one
> reading holds and another does not is a todo that the second writer did not
> know. So the second reading is also divided by the number that the other holds
> (the greatest, where several hold one).
>
> The LEVEL of an open goal is `R(t) · Π m_a(t)`, over every todo `a` that is not
> cancelled. A goal that is completed or cancelled reads 1. A todo that no cost
> names is done by doing it: it reads 1 from there, and its own function before.
>
> The functions of a plan are these. Each one reads the two registers and stores
> nothing.
>
> - The level of the goal now.
> - The level with `a` done: the same product with `f_a` of the done todo.
> - The UNEXPLAINED part: `1 − R`. It is what is still missing when every open
>   todo is done.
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
  `clamp((R − L) / step, 0, 1)`.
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
  `SpecRevised` and `Created` keeps its meaning. Each meaning has one print.
- The number `left` cannot be 0, and the parse refuses it. So `R` never divides
  by 0. No type holds a negative cost or a cost that raises a goal.

One wrong write is still possible. A bare `SpecRevised`, or a content record with
a spec, on a goal with costs says the level that the goal has with every cost
gone. An application that means the level *now* must call the writer of rule 1.
The parse cannot refuse the event, because it does not see the costs.

Where two concurrent writes stand in a register, the register keeps both, as
each register does now. A cost reads the least cost, which is the greatest `left`.
So a cost that one device took away or made smaller stays so. The readings join
as section 7.6 above says. The row still shows the conflict.

## The four rules

**1. A new reading.** The writer takes the level `r` that a person says. It
writes `GoalRead` with `r` and with what each todo leaves now. Nothing else is
needed while `r` is at most `Π m` over the open todos. Above that, the costs were
too big. The writer then sets each open cost to `c^(f + k (1 − f))`, with the one
number `k` in `[0, 1]` for which the product of what they leave is `r`. It writes a
`CostRevised` for each cost that changed, and returns them beside the reading, so
the command prints them.

- For todos with no deadline, `f` is 0 and the rule is `c^k`. The same power for
  each keeps their order and the proportion of their logarithms. A reading of 1
  gives `k = 0`: every such cost becomes 1, because nothing is missing.
- A todo with a far deadline has an `f` near 1, so it costs almost nothing now.
  A good reading today says nothing about that cost, and the rule keeps the part
  that is not felt. For example, a reading of 1 over a todo with `f = 0.98` and
  `c = 0.50` leaves `c = 0.507`. The goal then reads 0.99, and the command says so.
- The cost of a cancelled todo is in `R` and not in this product. It does not
  change, and it makes no open cost smaller.

**2. A new cost.** The writer takes two levels: the goal with nothing of the todo
done, and the goal with the todo done. The first must be less than the second,
and at least 0.001. For a todo with no deadline they are "now" and "done". The
writer shows a person the present level as "now", and the level without this
todo's cost as "done". For a new todo the two are equal, and the person changes
one.

- It stores `c`, the first level divided by the second.
- Where the person left "done" alone, the lack is new. It writes the cost alone,
  and the goal falls.
- Where the person changed "done", the writer first corrects `R`: it applies
  rule 1 to the level "done" over the other costs. It then writes the reading,
  with the new todo in `over`, and the goal stays at "now".

So one function holds both cases, and it stores no mark for "known". For a todo
with a deadline, the first level is the level when the date has passed. The
section "A deadline" says what the goal then reads today.

**3. A cancel.** A cancelled todo keeps its fulfillment, and `R` takes what it
leaves. So a bare `Cancelled` changes no level. This is "nobody will do it". In
the store nothing moves: `R` takes the cost over by its definition, and no second
write is needed. For "there was no fault", the writer also writes `left=1.0` for
each goal, and the goal rises. The command asks which of the two it is, and
refuses a cancel of a todo with a cost where the answer is absent. Reopening a
todo of the first kind restores everything. Reopening one of the second kind
restores the todo with no cost, and a person says the cost again.

**4. A goal that is read at 0.** The reading has the floor 0.001. A `Mean` with no
offset already reads 0 as 0.001, so its value does not change. A member with an
offset can differ by at most 0.001, because the offset comes before the floor.
Without the floor, `R` would be 0, and no work could raise the goal. With it, a
person can say "0 now, 0.50 with the keys": the cost leaves 0.002. Two limits
remain. A goal at the floor cannot fall, so a new lack there is said by changing
"done". And new costs can take a level below 0.001; to confirm such a level reads
the goal at 0.001.

## What two devices do apart

`R` is not stored. A goal stores what somebody saw and what was open then. The
ordinary acts decide this:

| Act | What it writes | What stays |
|---|---|---|
| confirm the present level | the reading | `R`, every cost, every later level |
| do a todo, or take that back | the state of the todo | `R` and the costs |
| move a deadline | the spec of the todo | `R` and the costs. The level follows the course |
| link the todo to another goal | the cost of another pair | this goal entirely |
| cancel a todo ("nobody will do it"), or take that back | the state of the todo | the level and the costs. The cost moves between `R` and the open work |
| say a cost again | that cost, and the reading if "done" changes | the other costs, except by rule 1 |

The numbers in `over` are levels and not references to the costs. If they were
references, a person who changes a cost would also change what an old reading
means. The map also holds the done todos, at 1. Without them, a reader could not
tell "done" from "not known to this device".

| Two devices, apart | After the join |
|---|---|
| One finishes the heating. The other reads the new flat at 0.25 with it open. | The reading holds 0.5 for the heating, so the goal reads 0.50, as both meant |
| One finishes the heating and confirms 0.40. The other finishes the bed and confirms 0.30. | 0.60, with both done, as both meant |
| Each adds a *known* lack that leaves 0.5, to a goal at 0.20. | Each reading is also divided by the cost that only the other holds, so the goal reads 0.20, as both meant |
| Each adds a *new* lack that leaves 0.5, to a goal at 0.80. | The costs are two registers, so the goal reads 0.20, as both meant |
| One adds a new lack. The other reads the goal without it. | The reading, times the new cost |
| One cancels a todo, "nobody will do it". The other reads the goal. | The reading, because the cancel changes no level |
| One cancels a todo, "there was no fault". The other reads the goal, and the costs become smaller. | The cost is gone, because 1 is the least cost |
| Each moves the deadline of one todo. | The todo has the lesser fulfillment of the two until somebody settles the row |
| One finishes a todo and then reads 0.7. The other reads 0.4 with the todo open, where it leaves 0.5. | 0.7, the lesser of 0.7 and 0.8. The row shows the conflict |
| Each reads the goal, at 0.3 and at 0.4, with the same todos open. | 0.3 where no cost changed. Where the reading 0.4 made the costs smaller, a level between the two: 0.36 for the new flat. The row shows the conflict |
| Each adds a *known* lack, and together they are more than what is missing: 0.5 and 0.5, for a goal at 0.40. | `R` stops at 1 and the goal reads 0.25, which is below what both said. The row shows the conflict, and the next reading makes the costs smaller |

The last two rows do not say what both meant. In the first, two people disagree.
In the second, no number satisfies both devices. In both, the next reading
settles the goal.

## The laws

The letters are names for this note only. A law gets its number in `SPEC.md`
when we write its test.

**New:**

- **A. A cost is the unit or it lowers.** An event with `left` or a level of
  `over` outside its range does not parse, and each event prints and parses back.
- **B. Too big is made smaller, together.** For any reading, after the writer,
  `R ≤ 1` and no cost is bigger than before. For todos with no deadline, the
  logarithms of the costs keep their proportions.
- **C. Two devices join.** Two replicas each add a known lack to one goal at `r`.
  After the join, the goal reads `r`, or the product of the two costs where that is
  less. Two replicas each finish one todo and confirm the goal. After the join, the
  goal reads what it reads with both done. Of two readings with the same todos
  open, the join lies between the two.
- **D. A cancel leaves the level, and a reopening restores it.** With the cost
  also taken away, the goal reads what it reads with the todo done.
- **E. A level is explained.** The level is `R` times what each open todo leaves,
  and `R` is the level with every open todo done.
- **F. A late todo is done.** The level with a todo done does not depend on its
  deadline.
  deadline.
- **G. The migration keeps each level** at its instant.

**Restated in the same place, with the same number:**

| Law | New statement |
|---|---|
| 215 | Just after a reading at `r`, the goal reads `max(0.001, r)`. Where todos have a deadline, it can read less, because rule 1 keeps a cost that is not felt |
| 212 | The level is a line in the fulfillment of each todo, and it does not fall |
| 244 | After a person says a cost, the goal reads the first level with nothing of the todo done, and the second with the todo done |
| 246 | The level depends on the registers alone, so writes of different registers commute |
| 253 | A cost of one pair changes no other goal |
| 254 | A reading at the present level changes no level and no price, at any later instant, for a goal whose reading is flat and whose level is at least 0.001. Today this law has four exceptions |
| 161, 163 to 165, 171, 173 | The same, with costs in the place of moves, and with no world |
| 199, 202 to 206, 256, 257, 262, 266 | The same, for the shorter definitions above. Law 205 loses its half about a likelihood |
| 208 | `show` prints the costs in the place of the effects |
| 233 | A done todo reads 1, also after its deadline |
| 268, 277, 278 | The same, with the fulfillment in the place of a course with a deadline |

**Retired** (each keeps its number and the word "Retired"):

| Laws | What they kept right |
|---|---|
| 210, 211, 213, 214, 216, 217, 219, 220 | the share, its divisor and its anchor |
| 146, 148, 162, 166, 249, 250, 267 | the missed level and the deadline as an event |
| 169, 170, 172 | the likelihood, and a move that lowers a goal |
| 245 | the judgment as an event in an order (law 215 as restated holds the rest) |
| 167, 168, 251, 252 | the effects register, its writer and its migration |

## Before and after

| | Before | After |
|---|---|---|
| Laws that §7.6 and the effects register hold (146 to 278) | 62 | 46: 23 leave, 7 come |
| Registers of a todo | 6, with `effects` | 6, with `costs`, one for each goal |
| Event kinds of the schema | 8, with `EffectsRevised` | 9, with `CostRevised` and `GoalRead` |
| Stored constructors for the work of a todo | 8: `EffectsRevised`, `Open`, `Due`, `Move`, `Outcome`, `Closes`, `AtLeast`, `AtMost` | 2: `CostRevised`, `GoalRead` |
| Facts that a link holds | 5: the kind of bound, its number, the likelihood, the missed level, the deadline | 1: `left` |
| Ideas that a person needs for a level | 12: course, missed, move, three bounds, likelihood, world, judgment, share, `φ` and the divisor, missed level, order of events, recurring factor | 4: reading, `left`, fulfillment, `R` |
| Ideas that a program needs as well | the joins of two registers | 4: `over`, the join of two readings, the smaller costs of rule 1, the floor |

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
- *How likely a todo is to help* (`likelihood`). A confidence beside a level is a
  second number for one judgment. Say the level that you expect.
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

A todo has one fulfillment, and for a dated todo it is the todo's own course. A
`Decay` reads 0.98 until its lead-up begins, whatever its start is. In the
lead-up it falls in a line from its start to its end, and it keeps the end after
the deadline. So a dated todo costs almost nothing until the lead-up, and then
more each day. Take a course that falls from 0.98 to 0, a goal at 0.80, and
`c = 0.50`. The goal reads 0.80 early, 0.60 half-way down, and 0.40 after the
deadline. Once the todo is done, it reads 0.81. The level after the deadline was
a stored fact in the present form. Here the course of `f` holds it.

This has three effects that a reader of this note must accept or refuse:

1. A lack that is felt today cannot have a course that reads 0.98 today. For a
   dated todo, a person says the level when the date has passed and the level when
   the todo is done, and the command prints the level that follows for today. To
   have a lack that is felt today, let the lead-up cover today. For example, take
   a goal that reads 0.40 now, 0.80 when the todo is done and 0.20 when it is
   missed. Then `c` is 0.25, and a lead-up that starts at 0.333 today gives 0.40.
2. If a person gives a deadline to a todo that had none, its fulfillment goes
   from 0 to 0.98, and its goals rise. This is what the person wrote: little of it
   is felt before the date. The command prints each goal that changes.
3. If a person moves a deadline that has passed to a later day, the goal rises
   again, in the example from 0.40 to 0.80. The present form does this too (law
   278). To keep the goal low, read it again after the move.

We keep the one fulfillment, because a second number for "felt now" is the missed
level again under another name.

## The migration

`prodrome migrate-costs` moves one store, once, at one instant. We delete the old
form and every reading of it in the pull request that builds this design. The
parser of the old form and the old level stay in the module of the verb alone,
because a store that the last release wrote needs a way to move. No other code
can call them, and the release after the next one deletes the module.

1. It reads the level `L` of each open goal in the old form.
2. For each open todo of the goal it writes one cost: the level without the todo
   divided by the level with it. "With" is the old level with the todo done, or
   its expected level where the old move has a likelihood. "Without" is the missed
   level where the todo has a deadline, and else `L`. Each is at least 0.001.
3. It writes a `GoalRead` at `L`, by rule 1. So the goal reads `L`. A reading that
   moves with the time keeps its term, and the numbers in `over` carry the work
   that was done since: each such todo has the ratio of the level before its step
   and the level after it.
4. It checks each level against the old one, to 1e-12, and writes nothing where
   one differs. It compares a level below 0.001 as 0.001.
5. It removes the `EffectsRevised` objects with `rewrite` (SPEC §3), which exists
   for this purpose.

`--dry-run` prints each level and each cost. The verb lists what it cannot carry,
for the owner to decide: each `AtMost`, each gain or missed level that gives a
`left` of 1 or more, each link to a goal with no reading, and each moving reading
since which a step lowered the goal, because `over` holds no number above 1.

These things change for the owner of a store:

- A goal that reads below 0.001 prints 0.001 afterwards (rule 4). This is the one
  exception to "each goal reads the same number".
- The level *now* is kept. The level with one todo done can change. Rule 1 can
  make the costs of a goal smaller. A dated todo with an early gain loses most of
  that gain: a goal at 0.40, 0.80 when done and 0.20 when missed reads about 0.41
  with the todo done. The verb lists each such todo, and the owner gives it a
  lead-up that covers today.
- A reading at an instant before the migration shows each goal without its old
  links. A done todo that is reopened after the migration has no cost until
  somebody says one.
- `rewrite` changes the names of later objects, so the other copies of the store
  are cloned again. It drops the signatures of keys that the owner does not hold.
  It refuses a store where it would change a `Sealed` or a `Woven` object or a
  member of a group record. The verb then writes nothing and prints the refusal.
  The new release cannot write to such a store, because it does not parse the old
  events (SPEC §3). Its owner keeps release 0.14.0, or starts a new store from
  the open todos. This is a cost of the decision to delete the old form.
- The verb replaces `migrate-work`. A store in the form before `migrate-work` is
  moved with that verb of release 0.14.0 first. The upgrade entry gives the two
  steps.

## The forms that we turned down

- **Store `R` as the goal's spec.** It needs no map, so it is smaller. But two
  devices that each add a known lack both write `R = r / c`, and the goal then
  reads `r · c`, which neither meant. It also cannot correct a reading that moves
  with the time, because no term of the kernel divides by a number. And the store
  holds a number that nobody said. We give up one field for these three.
- **Leave the done todos out of `over`,** because they cost nothing. Then "done"
  and "not known to this device" look the same. Two devices that each finish a
  todo and confirm the goal would join to 0.90, where both meant 0.60.
- **Make every cost smaller by the same power, also one that is not felt.** Then
  a good reading long before a deadline deletes the cost of missing it.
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
   a move with a missed level above its gain. The bare `SpecRevised` of "What is
   stored" is not impossible.
5. **What goes?** The two lists in "Before and after".

Is a small language hidden here? No. The costs of a goal are a product of numbers
and no term, and the one interpreter is the product.

- *Conal Elliott* asks for the meaning first. The formula is the meaning, and the
  two stored events follow from what people say. This reader deletes the fold over
  the events, because the meaning has no order of events in it.
- *Edward Kmett* and *Justin Le* see the monoid and the two semilattices of the
  joins. They delete the kinds of bound.
- *Alexis King* asks which cost cannot be written. The ranges of `left` and `over`
  answer that, and 1 removes the state "no cost".
- *The Pijul and git maintainers* and *Martin Kleppmann* ask what two replicas
  say together. Each fact has its own register, and the table above gives each
  pair of acts.
- *The Rust maintainers* ask for no parallel path. No reading of the old form
  stays, and its parser lives in the verb that moves a store.
- *A person who plans a move of house* says two numbers that they can picture.
