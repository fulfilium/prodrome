# A goal keeps its own reading, and a todo keeps the work it does

This design note was written before its change was made. For what was
implemented, see `SPEC.md` §7.6. The form that this note describes is not in
the code any more: [`design-goal-cost.md`](design-goal-cost.md) replaces it.

A *register* is one field of a todo that events write. A *judgment* is a
write of a goal's spec register. A *link* is one entry of a todo's effects
register: the share of what is missing from a goal to 1 that the todo closes,
and the level of the goal once the deadline of the todo has passed with the
todo not done.

| Fact | Register that states it | Written by |
|---|---|---|
| The goal's own reading, a term `b(t)` | the goal's spec | a judgment (`SpecRevised`, or `Created` with a spec) |
| The parts of a goal, under an exponent | the goal's spec, a `Group` | the person who arranges the tree |
| The work of a todo: a share and a missed level for each goal, and one deadline | the todo's effects | the person who links (`EffectsRevised`) |
| The goal's level | none | nobody: the plan computes it |

The code corrects the brief in four places.

- **The level is not frozen at the judgment.** The brief starts from the level
  `B` at the judgment. A measured reading moves after the judgment, and a
  frozen `B` would stop it. So the level starts from `b(t)`, which is `B` at
  the judgment and wherever the reading is flat.
- **The fold loses the instant of a judgment.** The spec register keeps the
  event with its instant, but the row of a todo does not show it, and the
  knots of the row's function include writes of every other register. The row
  gets the instant of the spec in force.
- **A missed level is an event and not a ceiling.** The brief takes the missed
  levels as a ceiling over the product of the links. Then no work that is
  linked after a miss could repair the goal: a goal at the missed level 0.10
  with a new link to 0.80 would read 0.10 with that work done. So a miss takes
  the level down at its instant, and later work gains from there.

- **A link holds a share and not a level.** The brief stores the level of the
  goal with the todo done. A level gives a gain only against the level that
  the goal had at some instant, so each later write of the link or of the goal
  changed the gain. For example, a goal is judged 0.5, and a link says 0.7.
  Other work takes the goal to 0.8, and a person confirms 0.8. The link then
  gave nothing. As a share, the link closes 0.4 of what is missing, and the
  goal goes from 0.8 to 0.88. The share needs a new stored constructor,
  `Closes`. The brief ruled out a new one, and the review of the second pull
  request asked for it.

A judgment says what the goal reads at its instant. A person says a link as a
level, and the writer turns the level into the share once.

## The five questions

1. **What does it mean?** The level at `t` is a fold over the events since the
   judgment, in the order of their instants, that starts from `b(t)`. A todo
   that is done multiplies the shortfall `1 − level` by `1 − c`, where `c` is
   the share of its link. A deadline that passed undone, and a cost
   that is done, take the level down to a number. A todo that recurs has a
   fulfillment that changes with the time and no instant at which it is done,
   so its factor applies last.
2. **What is already there?** Both registers with the instants of their
   writes, `Fulfillment`, `Link` with its factor, and `Action::raising`.
3. **Which law?** A judgment and a link write different entities, so they
   commute (law 246). With the todo done at the write of its link, the goal
   reads the level that the person said (law 244). At the judgment no event counts
   (law 215). One more action in a plan never lowers a level (law 161). The
   rule for a todo that no other todo moves is the same rule: its work raises
   itself to 1.
4. **What is impossible by construction?** A new judgment cannot drop a link,
   because it does not write the register that holds the link. A plan cannot
   be read without its anchors, because `Objective` holds them. The two
   readings cannot disagree, because one of them goes. No action can move a
   goal that is completed or cancelled, because the reader of the store gives
   the kernel no move to it (law 248).
5. **What goes?** See the next section.

`Timeline` in `fpl/src/timeline.rs` is the one new type of the kernel. It is
the level of one situation at one instant, as a function of the days of a plan.
It holds the level that the history gives, and the move of each action. The
prices, the gaps and the readings all ask it, so it takes the place of
the module `pull`. The steps of the fold are maps `s ↦ max(a, min(b, r·s))` of the
shortfall, and a triple `(a, b, r)` can hold a composition of them. `Timeline`
carries the level itself in place of the triple, for two reasons. A course can
read `∅`, and a miss leaves it `∅`, where the triple holds numbers. And the level
after a miss is the missed level to the last bit, where the triple gives it
through two subtractions.

## What each pull request deletes

- **The plan reads links.** `Gains`, `Judgment`, the search for an anchor, the
  methods `value_with`, `expected_with`, `level_with` and `Plan::anchors_with`,
  the module `pull`, the floors of `fpl/src/{batch,action,gap}.rs`, and the
  mode `Moves::is_empty`.
- **The other form goes.** The module `link` of `prodrome-reading` (436 lines), the judged row
  of `todo/src/group.rs`, the verb `migrate-links`, and the laws 230 to 241
  that only the judged row has.

## The two modules of the second pull request

`reading/src/work.rs` holds the writer of a link, and `reading/src/migrate.rs`
holds the migration. Both give events, and the host appends them. The verbs
`link` and `migrate-work` are the host of the command line.

1. **Meaning.** A link is a map from the effects of one todo to its effects
   with one more goal. The migration is a function from the writes of a store
   and the levels that its owner states to the events that move the links.
2. **Already there.** The effects hold the links and the deadline, and
   `Plan::level` gives the level that the migration writes. The migration asks
   it with the rows of the store set to their new form, so it has no second
   rule for a level and it needs no store.
3. **Law.** A link writes the effects of its todo and nothing on the goal (law
   251). The migration keeps each link and each level (law 252).
4. **By construction.** The two ends of a link are not groups, and a link with
   a deadline has a missed level: the function that writes a link refuses the
   rest. `prodrome effects` still writes any effects, as a literal.
5. **What goes.** The writer of the judged row, its two readers of goals and
   deadlines, and the verb `migrate-links`. When no store holds the old form,
   the module `migrate` and the verb `migrate-work` go.

## The share of a link

`Share` in `data/src/level.rs` is the number that a link holds.
`Objective::share` in `fpl/src/share.rs` computes it from a level, and
`Plan::moved_with` gives the levels back.

1. **Meaning.** A share `c` is the map `s ↦ (1 − c)·s` of the shortfall. Two
   shares compose by the product of `1 − c`. This is a commutative monoid, and
   its unit is the share 0, which no link needs to hold.
2. **Already there.** The fold multiplies the shortfall by a factor, and the
   offset of a link in the old form is `1 − c`.
3. **Law.** The writer and the reader agree (law 244). A write of the effects of
   a todo changes no other goal (law 253). A judgment at the present level
   changes nothing (law 254).
4. **By construction.** No write changes what another stored link means,
   because no reading takes the instant of the write of a link.
5. **What goes.** The instant of the write of the effects, in `Anchors`, in the
   row of a todo and in the wire form; and the events of the fold that stated
   a link.
