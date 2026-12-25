### Added: a schema with several registers derives its product

- **`#[derive(fold::Product)]` writes the product of a struct of registers.**
  `#[register(NAME = TYPE)]` gives each field the name and the type of its
  register. A field that is a `Climb` refuses a write that falls, and
  `climbing` lists it. The compiler refuses a struct that leaves out a name or
  gives one name twice. A schema with a component beside its named registers
  implements the trait, as before. No stored byte and no reading changes.
- **`fold::Hold` is the trait of the holder of one register.** It replaces
  `fold::sole::Hold`: it has the type `Schema`, and its method `climbing` takes
  the register's name. `fold::sole::One` is a derived product. See
  `docs/UPGRADING.md`, entry 29.
- `fold` re-exports `Stamp`.
