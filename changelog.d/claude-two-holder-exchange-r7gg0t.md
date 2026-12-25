### Added: the exchange of two holders of one store

- **`exchange::Peer` is what one holder of a store knows about another.**
  `begin` and `answer` give the letters that the holder sends, up to a size that
  the caller gives. `hear` takes a report, and `reached` answers which objects the
  other has reported. The letters can be lost, repeated and reordered (SPEC
  §3, "An exchange", laws 269 to 272). The sharing guide shows two programs
  that exchange a store.
- **A report can be signed.** `Letter::sign` signs it for one reader, and only
  `SignedReport::open` gives it back, with the key that signed (law 273).
- **`Secret::sign_bytes` and `PublicKey::verifies` sign and check bytes that
  are no object**, under a word of their own (law 275). A stored `Signed` does
  not change.
- **`dag::read_text` and `Dag::from_texts` read a stranger's texts.** They
  compute each name, and take an object only in its canonical form (law 274).
  `Dag::print` gives the print of an object that the DAG holds.
- **`Proof::grow` adds objects to a proof** without making it again, from the
  answer of `Dag::grow` (law 276). `Dag::grow` and `Dag::holds` are documented.
- **`Secret::expose_seed` gives the seed to store**, `Secret` is `Clone`, a
  public key and a signature are literals, and `Datetime::EPOCH` is the start of
  1970 as a value.

### Changed: a page refuses a stranger's text that is not canonical

- **Breaking: a page that is opened on a stranger's texts takes an object only
  in its canonical print.** A text with one more space or a comment is no
  object there. `fromKeeper` reads as before. See `docs/UPGRADING.md`, entry
  18.
