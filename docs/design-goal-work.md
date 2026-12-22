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
- **A missed level wins over a done level.** In the code before this change, a
  done level is a floor that wins over every ceiling. In the link reading, the
  ceilings cap the product of the links.

## The five questions

1. **What does it mean?** Let `J` be the instant of the latest judgment. For
   each link let `φ` be the fulfillment of the todo at `J`, and `f` its
   fulfillment at `t`. The level at `t` is
   `min(c, 1 − (1 − b(t)) · ∏ factor(f, φ))`. The factor is 1 where `f = φ`,
   and it takes a lone link to its done level where `φ = 0` and `f = 1`. The
   ceiling `c` is the least missed level whose deadline is after `J` and
   before `t`, with the todo not done by it.
2. **What is already there?** Both registers, `Fulfillment`, `Link`, the
   product of the shortfalls, the ceilings, and `Action::raising`. The instant
   of the judgment is in the spec register.
3. **Which law?** A judgment and a link write different entities, so they
   commute (law F of the brief). The product does not depend on the order of
   its factors (law D). At `J` every factor is 1 (law A). The rule for a todo
   that no other todo moves is the same rule: its work raises itself to 1.
4. **What is impossible by construction?** A new judgment cannot drop a link,
   because it does not write the register that holds the link. A plan cannot
   be read without its anchors, because `Objective` holds them. The two
   readings cannot disagree, because one of them goes.
5. **What goes?** See the next section.

## What each pull request deletes

- **The plan reads links.** `Gains`, `Judgment`, the search for an anchor, the
  methods `value_with`, `expected_with`, `level_with` and `Plan::anchors_with`,
  the floors of `fpl/src/{pull,batch,action,gap}.rs`, and the mode
  `Moves::is_empty`.
- **The other form goes.** `reading/src/link.rs` (436 lines), the judged row
  of `todo/src/group.rs`, the verb `migrate-links`, and the laws 230 to 241
  that only the judged row has.
