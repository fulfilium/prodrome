### Fixed: two short texts for one todo are a content conflict

- **Two copies of a store that add one id with different texts and no
  `--detail` now read as a conflict.** `list` and `show` print both texts with
  ` | ` between them, and `show` names both `Created` events after
  `conflict:content`. Before, they printed one text and reported nothing.
  `restate` settles the conflict. While a content record writes the todo, the
  records decide its content, as before. No stored byte changes. See
  `docs/UPGRADING.md`, entry 24, and `SPEC.md` §6, law 282.
- **`fold::Product::conflict` answers whether one register of an entity is in
  conflict.** It is a provided method, so an implementor changes nothing.
- **`TodoEvent::asks` returns false for a `Created`.** A `Created` binds
  whoever wrote it, as a content record does, so the short text of an
  untrusted actor takes part in the conflict.
- **A `Created` with an empty text replaces no text.** `show` and `--json`
  keep the last text that is not empty.
- **The help of `restate`, the guide and the README say that `restate` changes
  the text of a todo.**
