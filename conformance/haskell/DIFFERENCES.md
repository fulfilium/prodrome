# Where this program and the reference disagree

Each entry gives the smallest input that shows the difference, what the
SPEC says, and which side this program takes. The checker fails when a row of
the vectors disagrees.

The entries below come from the comparison with the command line on random
stores (`compare/`). An event in an input is written without the fields that
have no effect. An entry keeps its number when another entry is removed.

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
