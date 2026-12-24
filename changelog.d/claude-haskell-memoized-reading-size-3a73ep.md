### Added: the Haskell definition reads a store again with what it kept

- **`conformance/haskell/kept/` holds a fold that takes the results of the last
  reading from a table.** `nix build .#prodrome-conformance-wasm` also builds
  `result/bin/measure-again`. This program asks for the list of a store, adds
  one event, and asks again, in Haskell and in Rust. The README of the
  directory holds the times. No answer of the library changes.
