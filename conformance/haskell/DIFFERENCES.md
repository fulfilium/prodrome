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
- **Two records that did not see each other** show it too: one has an item and
  no spec, and the other has neither. The least of the two candidates is
  `Least(Absent, …)` here, and the checklist alone in the command line. Both
  have the same value.

The entries below come from the comparison with the command line on random
stores (`compare/`). Entry 1 shows there too, at seed 4674. An event in an
input is written without the fields that have no effect. An entry keeps its
number when another entry is removed.

## 5. A conflict on an entry

- **Input** (seed 5768): two concurrent `EntryRevised` of one entry of one todo.
- **The command line:** the row has `conflicts` of `{}`.
- **This program:** `conflicts` holds the entry with its two candidates.
- **The SPEC:** §6 says that a row shows such a register whole.
- **Judgement:** the Rust is wrong by the text. A reader of the row sees no sign
  that two writers disagree.

## 6. One damaged object hides an early instant everywhere

- **Input** (seed 5093): `Completed(c, 2026-01-02, ada)`, and
  `Reopened(c, 2026-01-01, bob)` that rests on it, with `bob` untrusted. The
  file of another object, on which neither of them rests, is damaged.
- **The command line:** `verify` reports the damaged object, and does not report
  that the `Reopened` is `dated`. Without the damage it reports it.
- **This program:** it reports `dated` in both cases.
- **The SPEC:** §3 limits `dated` and `below` to the history. The two events are
  in the history, because the store holds all that they rest on.
- **Judgement:** the command line is probably wrong. A person who repairs a store
  sees the early event only after the last repair (question 7).

## 9. A course that can be missed

- **Input:** `d = Decay(0.55, 0.05, 2026-01-03T17:00:00, 3 days)` and
  `a = Ref(d)`, asked at 2026-01-08. No seed from 1 to 30000 shows this entry.
- **The command line:** the price of `a` is 1.0, because the decay is missed. The
  link of `a` is that decay at every instant.
- **This program:** `a` is not missed, because its function is a `Ref` as it is
  stored.
- **The SPEC:** §7.6 does not say which function is a decay that can be missed
  (question 39).
- **Judgement:** the text is unclear, and both programs are probably wrong. In
  both programs, a deadline that was revised once is never missed.
