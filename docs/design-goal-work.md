# A goal keeps its own reading, and a todo keeps the work it does

This design note was written before its change was made. For what was
implemented, see `SPEC.md` §7.6.

A *register* is one field of a todo that events write. A *judgment* is a
write of a goal's spec register. A *link* is one entry of a todo's effects
register: the level of a goal once the todo is done, and its level once the
deadline of the todo has passed with the todo not done.

| Fact | Register that states it | Written by |
|---|---|---|
| The goal's own reading, a term `b(t)` | the goal's spec | a judgment (`SpecRevised`, or `Created` with a spec) |
| The parts of a goal, under an exponent | the goal's spec, a `Group` | the person who arranges the tree |
| The work of a todo: a done level and a missed level for each goal, and one deadline | the todo's effects | the person who links (`EffectsRevised`) |
| The goal's level | none | nobody: the plan computes it |

The code corrects the brief in three places.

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

A judgment says what the goal reads at its instant. A link says what the goal
reads with the todo done, if nothing else changes after the link is written.
The *statement* of a link is the later of its write and the latest judgment.

## The five questions

1. **What does it mean?** The level at `t` is a fold over the events since the
   judgment, in the order of their instants, that starts from `b(t)`. A todo
   that is done multiplies the shortfall `1 − level` by `(1 − D) / (1 − L)`,
   where `D` is the done level and `L` is the level at the statement of the
   link. The factor is at most 1. A deadline that passed undone, and a cost
   that is done, take the level down to a number. A todo that recurs has a
   fulfillment that changes with the time and no instant at which it is done,
   so its factor applies last.
2. **What is already there?** Both registers with the instants of their
   writes, `Fulfillment`, `Link` with its factor, and `Action::raising`.
3. **Which law?** A judgment and a link write different entities, so they
   commute (law 246). With one todo done after its link was written, the goal
   reads the done level of the link (law 244). At the judgment no event counts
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
It holds the level that the history gives, and one link for each action. The
prices, the gaps and the readings all ask it, so it takes the place of
the module `pull`. The steps of the fold are maps `s ↦ max(a, r·s)` of the
shortfall, and a pair `(a, r)` can hold a composition of them. `Timeline`
carries the level itself in place of the pair, for two reasons. A course can
read `∅`, and a miss then gives a level where there was none. And the level
after a miss is the missed level to the last bit, where the pair gives it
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

`reading/src/work.rs` holds the writer of a link, and `cli/src/migrate.rs`
holds the verb `migrate-work`.

1. **Meaning.** A link is a map from the effects of one todo to its effects
   with one more goal. The migration is a function from the writes of a goal
   to the level of the goal and the links of its todos.
2. **Already there.** The effects hold the links and the deadline, and
   `Plan::level` gives the level that the migration writes. The migration asks
   it with the old store read in the new form, so it has no second rule for a
   level.
3. **Law.** A link writes the effects of its todo and nothing on the goal (law
   251). The migration keeps each link and each level (law 252).
4. **By construction.** The two ends of a link are not groups, and a link with
   a deadline has a missed level: the function that writes a link refuses the
   rest. `prodrome effects` still writes any effects, as a literal.
5. **What goes.** The writer of the judged row, its two readers of goals and
   deadlines, and the verb `migrate-links`.
