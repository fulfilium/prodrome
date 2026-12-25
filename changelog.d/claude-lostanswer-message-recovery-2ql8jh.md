### Changed: a letter states whether it begins or answers

- **Breaking: a report in a letter of `prodrome::exchange` is a `Begin` or an
  `Answer`.** A holder that hears a letter that begins sends all that it owes,
  also an answer that it sent before. So a message that was lost goes again when
  either holder begins, and its writer needs no new connection (SPEC §3, "An
  exchange", laws 279 to 281). A letter costs no more bytes. The word `Report` of
  an earlier letter is refused. No stored object changes. See
  `docs/UPGRADING.md`, entry 23.
- **Breaking: `Peer::begin`, `Peer::answer` and `Peer::owes` replace
  `Peer::tell` and `Peer::letter`.** A program sends `begin` when it has a reason
  of its own, and `answer` after a letter arrives. `answer` does not repeat an
  answer, so a program compares no letter with the last one that it sent.
