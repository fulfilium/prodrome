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

## 2. Numbers that only the command line refuses

- **Input:** `SpecRevised(b, Decay(start=1.0, end=0.5, …))`.
- **The command line:** `verify` says that the object does not parse. It also
  refuses `Decay.lead_up` of 0, `Importance.w` of 0, `Within.window` of 0,
  `Within.p` outside [-32, 32], and `Decay.start` above 0.98.
- **This program:** the term parses.
- **The SPEC:** §7 states a bound for `Periodic.period` and for the exponents of
  `Conj` and `Mean`, and none of these.
- **Judgement:** the text is unclear. It must state each bound, because the bound
  decides whether a stored object is an object. The generator stays inside the
  bounds, so no seed shows this entry. An argument of a call can reach such a
  field, so the generator keeps the arguments inside the bounds too.

## 4. A group that names one todo twice

- **Input** (seed 5088): `SpecRevised(d, Mean((Member(0.5, Ref(b)), Member(0.5,
  Ref(b))), p=0.0))`, and the todo `b`.
- **The command line:** `d` is not a group, so the store has no root and no
  todo has a price.
- **This program:** `d` is a group and the root.
- **The SPEC:** §7.6 defines a group as a `Mean` over references. It states no
  condition that the references differ.
- **Judgement:** the Rust is wrong by the text, or the text lacks the condition.

## 5. A conflict on an entry

- **Input** (seed 5768): two concurrent `EntryRevised` of one entry of one todo.
- **The command line:** the row has `conflicts` of `{}`.
- **This program:** `conflicts` holds the entry with its two candidates.
- **The SPEC:** §6 says that a row shows such a register whole.
- **Judgement:** the Rust is wrong by the text. A reader of the row sees no sign
  that two writers disagree.

## 6. An event that is earlier than its ancestor, outside the history

- **Input** (seed 5093): a damaged `Genesis`, `Completed(c, 2026-01-02, ada)`, and
  `Reopened(c, 2026-01-01, bob)` that rests on it, with `bob` untrusted.
- **The command line:** `verify` reports `stranger`, `foreign` and `redundant` for
  the objects that rest on the damaged one, and does not report `dated`.
- **This program:** it reports `dated` too.
- **The SPEC:** §3 states the rule for each event, and does not limit it to the
  history.
- **Judgement:** the text is unclear (question 7).

## 8. The order of the printed list

- **Input:** `a = Mean((Member(0.5, Ref(d)),), p=0.0)` and `d = Flat(0.5)`.
- **The command line:** the table has `d` before `a`, by price. The key `order` of
  `--json` has `a` before `d`.
- **The SPEC:** §6 gives the order of a list of entries, "defined here and by no
  host": ascending in value, and ties by name. The key `order` follows it, and the
  table does not.
- **Judgement:** the text is unclear. Law 207 describes the column of prices, and
  does not say that it orders the table. This program takes the order of §6.
