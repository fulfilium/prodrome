# Where this program and the reference disagree

Each entry gives the smallest input that shows the difference, what the
SPEC says, and which side this program takes. The checker holds the exact
rows of the vectors that disagree (`disagreements` in `check/Main.hs`), and it
fails when another row disagrees or when a listed row agrees.

## 1. A record that takes the checklist away, on a todo without a spec

- **Where:** `absent/view.py`, seed 27, the todo `beta`, at the three instants
  after 5 October. The fields `value` and `spec` differ.
- **Input:** two content records of one todo, one after the other. The first has
  no spec and three items. The second has no spec and no items.
- **The vector:** the todo reads 0.5 for ever, from the three items of the first
  record.
- **This program:** the todo reads `∅` from the instant of the second record.
- **The SPEC:** §6, item 4, puts a piece at every moment at which "a checklist
  length" changes, and the piece holds `checklist(spec in force, items in
  force)`. The length in force is 0, and `checklist(own, 0)` is `own`, which is no
  term. The text does not say what a piece with no term is. The two readings are
  `Absent`, which this program takes, and "no piece", which the vector shows.
- **Judgement:** the text is unclear, and the vector is probably wrong. Under
  "no piece" the row shows a demand that no record in force states, and a store
  that holds the second record alone reads `∅` for the same record in force.
