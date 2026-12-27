### Changed: an old letter hides no loss

- **Breaking: a report of `exchange` states its place in the history of its
  writer, and the newest letter of the reader that its writer had heard.** A
  holder took the order in which reports arrived for the order in which they
  were written. So a letter from before the loss of a store could arrive after
  the loss and hide it, and an object stayed away until somebody began again.
  The reports of one run of a program now add up in any order, and a holder
  knows from its own letters which of two runs is the later one (SPEC §3, "An
  exchange", laws 272, 279 and 285). `Peer::new` takes a name for the run, and
  `Peer::answer` takes the run that it answers. See `docs/UPGRADING.md`, entry
  30.
