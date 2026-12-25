### Changed: a proof that grows does not check a signature twice

- **Breaking: `Proof::grow` takes a `&Checks`** and checks each new signature
  through it, as `Proof::through` does. Several proofs over the same objects
  that share a table check a signature once while the table holds it. No proof
  answers differently (law 276). See `docs/UPGRADING.md`, entry 27.
