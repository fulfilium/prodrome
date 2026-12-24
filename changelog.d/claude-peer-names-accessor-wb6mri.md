### Changed: a peer gives its names

- **`exchange::Peer::names` borrows every name that a `Peer` holds.** These
  are the names given to `Peer::new` or `extend`, and the names of the reports
  that it heard. A program that keeps the names between two runs writes those
  that its storage does not hold, and needs no second copy beside the `Peer`.
- **Breaking: `Peer::hear` returns nothing.** Take the difference of
  `Peer::names` and the stored names. See `docs/UPGRADING.md`, entry 20.
