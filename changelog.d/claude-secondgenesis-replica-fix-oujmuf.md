### Changed: a store takes one history, unless its handle names a genesis

- **A second copy cannot take a second history by mistake.** A history is the
  objects that one genesis begins, or all the legacy objects. A store on disk,
  a store in memory or an overlay whose handle names no genesis now refuses a
  receipt that begins a second history, and it takes nothing.
  `EventStore::admit` answers the new reason
  `Why::SecondHistory { held, arriving }`. An earlier build took both histories, and refused each later
  append (`SPEC.md` §3, "One history or several", and law 284). No stored byte
  changes.
- **`in_genesis` states that a store holds several histories.** Such a handle
  takes every history, as before, and it refuses `init`.
- **The refusal of a write into an empty store tells a copy to receive first.**
  An earlier build told it to call `init`, which began a second history.
- **Breaking: a program that receives several histories into one store opens it
  with `in_genesis`,** and a match on `Why` takes a new arm. Follow entry 27 of
  `docs/UPGRADING.md`.
