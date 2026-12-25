# Conformance vectors

Each `.py` file in this directory holds the vectors of one law or one
function, in the literal grammar of SPEC section 2. A test under
`core/tests/all/` reads each file and checks every row against the code.
`cargo test` reads these files and never writes them.

The rows are the contract. No program generates them. A person edits a row
by hand, and the edit follows these rules:

1. Change only the rows whose meaning changes. A diff of a vector file
   shows no other byte.
2. Give the reason for each changed row in the description of the pull
   request, and in the changelog entry of the change (`CONTRIBUTING.md`). If a change moves
   many values, list them in a table, as the entry for the loops change does.
3. Change the law in `SPEC.md` in the same pull request, and name the test
   that reads the file.
4. Do not edit a row to make a failing test pass. A failing row shows a
   change that the SPEC does not allow. Fix the code, or report the failure.

## Where the rows came from

The project took most vectors from an earlier reference implementation.
Two sets are different. A person drew them once from this crate's own random
generators under a fixed seed, because no other implementation existed for
them:

- `view/*.py` (SPEC section 6.7), from `a_log` in `core/tests/common/mod.rs`.
- `absent/*.py` (SPEC law 18), from the generators in
  `core/tests/common/terms.rs` and from `a_log_with_absence`.

The second implementation, described below, checks these rows from outside.

A person corrected six values of `absent/view.py` by hand: the value and the
function of the todo `beta` of seed 27, at three instants. The second record of
that todo takes the items of its first record away, and it has no spec. The rows
held the value of the old items. A record in force that states no demand has the
term `Absent` (SPEC section 6, item 4), so the value is `∅` and the function has
an `Absent` piece.

The generators have changed since then, so a draw from them today gives
different rows. The files do not depend on the generators, and a change to a
generator does not change a row.

A person wrote `finding.py` (SPEC law 111) by hand. Each row is a tiny
store, broken in one way, and the findings that a person expects from it.
No program read the findings from the code. The names of the objects in a
row are the SHA-256 of their prints.

A person wrote `content.py` (SPEC law 279) by hand. Each row is a tiny DAG
of one todo, and the writes that the content conflict of the todo names. The
names of the objects are the SHA-256 of their prints. The Haskell
implementation reads the same rows.

A person also wrote `declared_term.py` (SPEC laws 125 and 126) by hand.
Each row is one event at a declared schema with a term field, and either
its canonical print, the object that a store writes and the name of that
object, or the refusal of its parse or of its append. The person computed
each name as the SHA-256 of the object's print, and wrote the rows of the
bound of nesting, which repeat one layer, with a loop, both with tools
outside this crate.

`bodies.py` (SPEC section 7.5) is a third kind. A person computed its rows
once from the SPEC alone, with a second implementation of the hash, the
substitution and the evaluator that does not use this crate. That
implementation is not kept, so no program generates the rows.

## The second implementation

`haskell/` holds a second implementation of the library, which its author
wrote from `SPEC.md` without reading the Rust code. It checks the vector
files too, and it never writes them. Its
[README](haskell/README.md) says how to run it.
