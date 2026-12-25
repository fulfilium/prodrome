### Changed: a todo event is a header and a kind

- **Breaking: `TodoEvent` is a struct with the two fields `header` and
  `kind`.** The `Header` holds the todo, the instant and the actor, which
  every event has. The `EventKind` is the sum of the nine kinds, and each kind
  holds only its own fields. Before, `TodoEvent` was the sum, and each kind
  repeated the three fields. No stored byte changes, and no JSON changes.
  Follow entry 26 of `docs/UPGRADING.md`.
