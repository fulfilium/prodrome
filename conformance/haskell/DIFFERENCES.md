# Where this program and the reference disagree

Each entry gives the smallest input that shows the difference, what the
SPEC says, and which side this program takes. The checker fails when a row of
the vectors disagrees.

The entries below come from the comparison with the command line on random
stores (`compare/`). An event in an input is written without the fields that
have no effect. An entry keeps its number when another entry is removed.

## 9. The deadline of the spec in force

- **Input** (seed 3756): the todo `d` has one spec, `Piecewise(Flat(0.5),
  (Piece(2026-01-01, Decay(0.5, 0.5, 2026-01-01, 1 day)),))`, asked at
  2026-01-02.
- **The command line:** the level of `d` is 0.5. It gives a todo a deadline only
  where the link of the todo is one `Decay` over the whole of time. So a todo
  whose deadline was revised once is never missed.
- **This program:** the level of `d` is 1.0. The `Decay` is in force and it ended
  before the plan, so `d` is missed, and a todo that raises itself is missed at 1.
- **The SPEC:** §7.6 takes the deadline from the spec in force, the term that the
  link holds at the instant of the plan.
- **Judgement:** the command line is wrong. This entry goes when the library reads
  the deadline of the spec in force.

## 10. A miss of a todo that reads no value

- **Input** (seed 1): the effects of the todo `a` have the deadline 2026-01-02 and
  move `d` with `AtMost(0.5)`. No spec gives `a` a value. Asked at 2026-01-03.
  Seed 1236 shows the same for the price of a member of a group.
- **The command line:** the level of `a` is 1.0, because it takes `Least(∅, 1)`.
- **This program:** the level of `a` is `∅`.
- **The SPEC:** §7.6 says that a missed deadline gives the lesser of the level and
  the missed level, and `∅` where the level is `∅`.
- **Judgement:** the command line is wrong. A group over `a` rises there because a
  deadline was missed. This entry goes when the library keeps the `∅`.

## 11. A claim that a completed todo is open

- **Input** (seed 80826): the todo is completed, and the untrusted writer `bob`
  reopens it at the instant of its completion.
- **The command line:** `claimed` is `""`. The text is empty where the claim is
  only that the todo is open.
- **This program:** it gives the same text. An earlier comparison expected
  `open`, and that was the difference.
- **The SPEC:** it does not name the text of `claimed`. The claimed reading of the
  todo is open in both programs.
- **Judgement:** the comparison of this program was wrong, and it is repaired. No
  seed shows a difference.

## 12. A group whose member is a call

- **Input** (seed 132526): `f` is defined as `Ref(Arg(0, entity))`, and the spec
  of `c` is `Mean((Member(0.5, Call(f, ('a',))),), 0.0)`. Both are written at
  2026-01-01, and the plan is asked at that instant.
- **The command line:** `c` is no group, so the prodrome has no root and no todo
  has a price. It looks for the references in the term as it is stored.
- **This program:** `c` is a group over `a`, and it is the root.
- **The SPEC:** §7.6 says that the tree is an expanded term, and §7.5 says that
  `expand` replaces each call with its body. The expanded term is
  `Mean((Member(0.5, Ref(a)),), 0.0)`, which is a group.
- **Judgement:** the command line is wrong.
