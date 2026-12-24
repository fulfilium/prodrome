### Changed: a checklist that was taken away stops counting

- **A record in force that states no demand reads `∅`.** A todo without a
  spec whose later record holds no item kept the value of the items of its
  first checklist. Its function now has an `Absent` piece from that record on,
  and its price there is `∅` (SPEC §6, item 4). With two records that did not
  see each other, one with an item and one without, the piece is a `Least`
  that holds `Absent()`. Its value is the value of the checklist. No stored
  byte changes. See `docs/UPGRADING.md`, entry 17.
- **Breaking: `History::moment` of `prodrome-reading` takes no `head`.** It
  takes `now` and `first`.
- **Six values of `conformance/absent/view.py` are corrected by hand** (seed
  27, the todo `beta`). They held the value of the items that its second record
  took away. Both implementations now read `∅` there.
