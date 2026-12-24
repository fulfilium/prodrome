### Changed: a next change is exact off the exact fragment too

- **`next_change` names the microsecond at which the observed value changes.**
  Off the exact fragment an earlier build answered a bound, and for a `Mean`
  with a member that has no value the bound was one microsecond after `now`.
  So a program that waits for the answer read again at once and saw nothing
  new. The search now halves each stretch of time that can hold a change, and
  reads the evaluator at the last microsecond. `exact` is `false` only where
  no change comes before the answer and the search stopped there: at a
  horizon, or where the term costs too much to search further (`SPEC.md` §7,
  laws 38 and 200). See `docs/UPGRADING.md`, entry 22.
- **Limit: a window over a window, or over a large group, can still answer a
  bound just after `now`,** as before.

### Fixed: a change before a binding between two microseconds

- **`next_change` reads the microsecond before such a binding.** An earlier
  build left it out of its search, and could answer "never" where the observed
  value changes there.
