### Changed: a todo says what it costs a goal while it is open

- **A goal reads its level with its open work done, times what each open todo
  leaves of it.**
  A todo that is done costs nothing, so the goal rises. `SPEC.md` §7.6 gives the
  function, and laws 287 to 294 state it. The note
  `docs/design-goal-cost.md` gives the reasons.
- **The event `CostRevised` states what a todo leaves of a goal.** It takes the
  place of `EffectsRevised`. Two devices that write the costs of one todo to two
  goals do not conflict. Two concurrent costs of one todo to one goal are two
  candidates, and the reading takes the smaller cost.
- **The event `GoalRead` states the level that somebody saw a goal at,** with
  what each todo left of the goal then. A new level corrects the level with the
  open work done, and leaves the costs. Where the level does not fit the costs,
  `prodrome revise` makes the costs smaller together and prints each change.
- **`prodrome link TODO GOAL` takes `--now`, `--done` and `--missed`.** To raise
  `--done` states a known lack, and the goal stays where it is. To lower `--now`
  states a new problem, and the goal falls.
- **`prodrome cancel TODO` asks for `--why` where the todo holds a goal down.**
  With `no-fault`, the goal rises. With `nobody`, the goal stays where it is.
- **What somebody saw of a goal that a todo costs counts as 0.001 or more,** so
  that work on the goal always raises it.
- **A todo whose deadline has passed can still be done.** It holds its goal down,
  and its price shows what the goal gains. Its price was 1.

### Added: the verb `prodrome migrate-costs`

- **The verb moves a store from `EffectsRevised` to costs.** Each goal reads the
  same level at the moment of the move, and a goal below 0.001 reads 0.001. Entry
  31 of `docs/UPGRADING.md` gives the steps.

### Removed: effects, their bounds and their likelihood

- **The event `EffectsRevised`, the verbs `effects` and `migrate-work`, and the
  types `Effects`, `Move`, `Bound`, `Likelihood` and `Moves` are deleted.** The
  parser of the old form stays in `prodrome::migrate`, for the verb
  `migrate-costs` alone.
