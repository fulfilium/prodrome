### Fixed: a missed deadline

- **A todo whose deadline was moved is missed after its new deadline.** A plan
  reads the deadline of the spec in force at its instant (`SPEC.md` §7.6, law
  277). An earlier build took a todo as missed only when its spec was one
  `Decay` since the todo was created. See `docs/UPGRADING.md`, entry 21.
- **No miss raises the level of a goal.** A todo without a value stays at `∅`
  when its deadline passes (law 278). An earlier build gave it the missed level
  of its effects, so the level of a goal over it could rise. See
  `docs/UPGRADING.md`, entry 21.
- **A group whose one member is a call that expands to a `Ref` is a group.**
  `prodrome show` prints its `rule` line, and it is a root of the plan.

### Added: the group that a term is

- **`prodrome::groups::group_in` gives the group that a term is, with its calls
  expanded.** `Expanded::stored` gives an expansion as a `Term`.
