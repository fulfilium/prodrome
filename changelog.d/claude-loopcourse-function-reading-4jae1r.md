### Fixed: a plan reads the whole function of a todo

- **The course of an open todo is its function over the whole time axis.** A
  plan took the term in force at the instant of the plan and kept it for all
  the days of the plan, so a loop of references that starts later had no
  effect on a price. A todo that was on a loop at the instant of the plan had
  no price. The todo now reads `∅` at each instant where it is on a loop, it
  stays in the plan, and it has a price (SPEC §7.6, law 268). The term of a
  todo that recurs is its whole function too. Only the answers of a store
  where a loop or an unknown node exists at some instant change. No stored
  byte and no vector changes. `docs/UPGRADING.md`, entry 16, shows an example.
- **`Linked::whole` gives a link as one term.** The term reads at each instant
  what the standing of the link reads there.
