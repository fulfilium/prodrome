### Added: a record with a sum field is a `Sum`

- **`derive(Literal)` writes `Sum` for a record with a field marked
  `#[literal(sum)]`.** A variant of an enum can now hold such a record. No
  printed form, stored byte or vector changes.
- **Breaking: `codec::tailed` is gone.** Only the derive called it.
- **Breaking: a program that wrote `Sum` or `Record` by hand for such a record
  must delete that impl.** It now conflicts with the derived `Sum`.
  `docs/UPGRADING.md`, entry 19, says what to change.
