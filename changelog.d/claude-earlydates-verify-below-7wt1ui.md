### Fixed: a missing object no longer hides a wrong date

- **`verify` reports `dated` over the history, whatever else is damaged.**
  Before, one missing or damaged parent anywhere in the store hid every
  `dated` finding. A store with such a parent can now show `dated` findings
  that it did not show before. `below` reads the same history, so neither
  rule reports a member of a group that the store does not hold whole. No
  stored byte changes.
- **`SPEC.md` names the characters of white space** (§4): the 25 characters
  with the Unicode property `White_Space`. The Rust reads this set already.
  The Haskell program in `conformance/haskell/` now reads it too.
