### Changed: a program with its own event writes less by hand

- **`Replica::put(object)` writes one object that the caller holds, such as a
  genesis, a key or a signature, and answers its name.** Before, a program
  hashed and printed the object and gave `Replica::receive` a function that
  answered for the one name. A store on disk, a store in memory and an overlay
  each have `put` (SPEC law 283).
- **Breaking: the stored form of a body is the trait `schema::headed::Stored`,
  and the derive of `Literal` writes all of it.** `NAME`, `EVENTS`, `fields`
  and `parse` move from `Body` to `Stored`, and `parse` answers the key and the
  body. A body with a derived form deletes the four items, and a body with a
  form of its own moves them. The items `HEADED`, `KEY`, `headed_arm` and
  `parse_event` of `Stored` are deleted. No stored byte changes. Follow entry
  25 of `docs/UPGRADING.md`.
