# Instructions for coding agents

You are a coding agent that works in this repository. Follow these
instructions for every change. If an instruction conflicts with a request,
ask the person who made the request before you continue.

## Before you push

Run this command, and push only when it passes:

```console
$ PRODROME_MAX_CASES=32 scripts/check.sh
```

The script runs the same commands as the `cargo` job of the CI, with the
same flags: `lint` (fmt, the checks in `scripts/`, clippy, the docs and the
doctests) and `test` (every other test). `.github/workflows/ci.yml` runs
no cargo or python command that the script does not run. Do not add a
command to the workflow. Add it to `scripts/check.sh`.

If you change the wasm or `flake.nix`, also run
`nix flake check`.

If your change alters what a program can observe (a value, a stored byte,
or a result of `verify`), change `SPEC.md` in the same pull request. Add a
law in SPEC section 9 with a property test that checks it, or add a vector
in `conformance/`. Add the entry to the changelog file of your pull request,
`changelog.d/<branch>.md`, as `CONTRIBUTING.md` describes. Do not edit
`CHANGELOG.md`: only a release changes it. Give a new law the number
after the last law on `main`, and never change the number of a law that a
release holds. `scripts/law_numbers.py` checks the numbers, and each "law N"
in the repository.

Before you write a new type or function, search the catalogue, the list of
the public items of the libraries. `python3 scripts/catalogue.py` prints it,
and `nix build .#catalogue` gives it as a file. Do not commit it.
`scripts/check.sh` and the flake check `prodrome-catalogue` fail when the
generator cannot read a source, or when the catalogue is larger than 100000
bytes.

## Write the upgrade entry of a breaking change

A change is *breaking* if it changes a stored form, a reading, a verb of the
command line, or a public call of a crate, so that a program or a store
that worked with the last release does not work, or reads differently,
with your change.

If your change is breaking, add its entry to `docs/UPGRADING.md` in the same
pull request. The entry says what changed, what a store that the last
release or an earlier commit of `main` wrote reads as now (name the exact
output, such as "each todo prices at 1" or the text of the refusal), and the
steps to move the store, with the `prodrome` commands that do it. Test the
steps: put each command in a `console` block, and run the block in a test, as
`cli/tests/upgrading.rs` does.

"Migrate, then delete" applies to each store form that the last release could
write, and not only to the stores that the authors hold. When your change
deletes a form, a field, a verb, a card act or a reading path, do one of
these things in the same pull request:

1. Write one verb that moves a store in the old form to the new form, and
   test it on a fixture store that the old build wrote.
2. If the move needs a decision of the owner of the store, say so in the
   entry, and give the smallest worked example: a small store before and
   after, with the exact commands.

Do not write that "no store needs a migration" until you have read a store
in the old form with your build. A form that only `main` wrote, between two
releases, is also a form to move, as long as a commit of `main` is a version
that a program can pin.

## Name what a pull request completes

If a pull request against `main` completes a roadmap item, add a line
`Completes: <item id>` to its description. Name several items with commas.
If it completes nothing, add no line. Read the open items with `prodrome
list` on the branch `roadmap-data`, and name an item only when the code on
the branch does all that the item asks. The check in
`.github/workflows/completes.yml` refuses an id that the roadmap does not
hold, and the workflow records the completion when the pull request merges.
If the work completes only part of an item, record the new text of the item
in a pull request against `roadmap-data`.

## Never do these things

- Never skip, weaken, disable or delete a test to make the CI pass. Fix the
  code, or report the failure.
- Never regenerate a vector in `conformance/` or `wasm/conformance/` to make
  a test pass. These files are fixed.
  A row changes only by hand, as `conformance/README.md` describes.
- Never change the fields of a stored constructor that a release contains.
  To store new data, add a new constructor.
- Never edit or delete an object in a store. On the `roadmap-data` branch,
  add objects only through the `prodrome` CLI.
- Never write private data in this repository. The repository is public.
  Do not name a private person, an account, a deployment, a place or a
  private project. You can name a public author for published work, as a
  reference names the author of a paper.
  In examples and tests, use neutral names, such as the actor `ada`.
- Never put two unrelated changes in one pull request.

## Style rules

Each rule has an example from the code. Where today's code does not follow
a rule yet, the rule lists the exception. Do not add new exceptions. When
you change code that is listed as an exception, fix it if you can.

### 1. Make invalid states unrepresentable

Use a sum type for a value that has several states. Do not use a `bool` or
an `Option` to encode a state. For example, `dag::finding::Unread` gives
each reason that a file is not an object its own variant:

```rust
pub enum Unread {
    Io(ProdromeError),
    Tampered(Hash), // the hash of the bytes
    NotText,
    Unparsed(ProdromeError),
}
```

Use a newtype only where code checks or constrains the value. `TodoId`,
`Hash`, `Actor` and `Name` in `data/src/event.rs` are newtypes with a
private field, because each one has its own rule for valid text.

**Exceptions.** `observe::NextChange` encodes three states with
`at: Option<Instant>` and `exact: bool`. `github::Delivery` has the field
`pull_request: bool`. The fields `start` and `end` of `TermF::Decay` are
plain `f64` values, although they must be in `[0, 1]`.

### 2. Parse, don't validate

Check input once, at the edge of the program. Return a type that keeps the
result of the check, so that later code does not check again:

```rust
pub fn new(text: impl Into<String>) -> Result<TodoId, ProdromeError> // in impl TodoId
```

The smart constructors in `term/src/fpl/construct.rs`, such as `mk_decay`, follow the
same rule for terms. `literal::Finite::new` follows it for numbers.

**Exceptions.** `Term::new` is public, and the fields of `TermF` are
public, so code can build a term without the `mk_*` checks.
`literal::print_float` takes an `f64` instead of a `Finite`.
`declared::admit` checks the key and stamp laws, but it does not return a
type that records the result.

### 3. Write total functions

Do not call `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!` or
`unimplemented!` for a state that you think is impossible. Change the types
so that the state cannot occur, or return a `Result`.

**Exception.** The production code has no `unwrap`, `panic!`, `todo!` or
`unimplemented!`. It has about 40 calls to `expect` and 3 calls to
`unreachable!`, mostly in `data/src/literal.rs`, `term/src/fpl/printed.rs`,
`fpl/src/observe.rs` and `declared/`. Each call has a message that names
the invariant, for example in `term/src/fpl/printed.rs`:

```rust
fn float_value(value: f64) -> literal::Value {
    literal::Value::Float(
        Finite::new(value).expect("a Term's floats are finite: every mk_* refuses the rest"),
    )
}
```

Do not add a new call. If you must keep one, write the invariant in its
message.

### 4. Match exhaustively

Do not write a `_ =>` arm in a match on one of this workspace's own enums.
Then a new variant forces every match to handle it. A `_ =>` arm is
acceptable for a foreign type, such as `char`, `&str` or an integer.

**Exception.** About 27 matches on our own enums have a `_ =>` arm. Some
are single-variant projections, such as a function that returns `Some` for
one variant of `Value` and `None` for the rest. Some are off-diagonal pairs
in a match on a pair of enums, as in `declared/src/order.rs`. Others give
a default behaviour, for example the matches on `Envelope` in
`dag/src/dag.rs`, `dag/src/sign.rs` and `store/src/store/memory.rs`.
Replace the default-behaviour arms when you change these functions.

### 5. Defunctionalize

If a set of behaviours is closed, write it as an enum, and interpret the
enum in one function. Do not use closures or trait objects for a closed
set. A term is data, not a closure:

```rust
/// The fixed point `Term ≅ TermF Term`, a deep embedding and never a closure.
pub struct Term(Box<TermF<Term>>);
```

`fpl::fulfillment` interprets a `Term`, and `chain::compile` rewrites one.
Use a trait object only for a set that is open to other programs, such as
`literal::Vocabulary` and `nest::Level`, or to pass an effect in, such as
the `print_of` callback of the store traits.

### 6. Keep the core pure, and put effects at the edge

Do not make a value that the core computes depend on the clock. An
event's `at` is a field that its writer sets. Only `cli/` reads the system
clock to stamp events, in `cli/src/price.rs`.

Make the state between two steps an explicit value, and write a run as a
fold over the steps. For example, `fold::read` computes an entity's
registers as the last value of a `scan` over its event stream:

```rust
pub fn read<'a, E: Schema>(stream: &'a [Stamp<E>], at: Option<Instant>, policy: &impl Policy<E>)
    -> E::Registers<'a> { scan(stream, at, policy, |_, _| {}) }
```

**Exception.** `store/src/store.rs` does file input and output, and it calls
`SystemTime::now()` to decide when to look at a file again. The time does
not affect any value that a read returns. The store also draws random bits
for the names of temporary files and for a genesis nonce. `spread::spread`
runs a map over a vector on several threads, for the store's reads and
`Dag::from_prints`; its answer is the map's, whatever the number of threads.

### 7. Write generic functions, and one combinator with laws

If the body of a function does not depend on a type, make the function
generic over that type. Write one combinator with stated laws, and use it
everywhere. Do not write copies. Examples:

- `TermF::traverse`, with `Term::cata` and `Term::try_cata` built on it, in
  `term/src/term/functor.rs`;
- `topo::linear`, the crate's one causal order, which
  `dag/src/dag.rs` and `digest/src/lib.rs` use;
- `memo::fold`, for every cached fold.

**Exception.** `dag/src/dag.rs` has its own Kahn walk to admit objects whose
parents are missing.

### 8. Laws are tests

State each law in `SPEC.md` section 9. Check each law with a test, and name
the law in the test's doc comment. Use `proptest` for a law over generated
inputs, and a vector in `conformance/` for a fixed input:

```rust
/// Law 26: commutative, associative, idempotent, `Least([t]) = t`, and
/// `Absent` is the identity.
#[test]
fn least_is_a_semilattice(a in a_term(), b in a_term(), c in a_term(), env in an_env()) {
```

Configure each property test through `core/tests/common/cases.rs`, so that
`PRODROME_MAX_CASES` applies to it.

### 9. Put one concept in each file

Name each file for its concept, and put the main type first.
`data/src/topo.rs`, `data/src/fold/frontier.rs` and
`dag/src/dag/finding.rs` are good examples.

**Exception.** Some large files contain several concepts:
`fpl/src/fpl.rs` (about 800 lines), `wasm/exports/src/lib.rs`,
`data/src/literal.rs`, `store/src/store.rs` and `data/src/event.rs`. If you
add a new concept to one of these files, put it in a new file instead.

### 10. Do not program defensively

Do not add a check for a state that the types already exclude. If a check
seems necessary, change the type instead.

The crate is the context, and not the function. A reader holds one crate
whole, so a function that its crate does not make public can rely on how the
crate calls it. Before you write a check, read the callers in the crate. If
none of them produces the case, write no check, and do not make the function
handle uses that the crate does not have.

A crate is a library. Make its public interface general, because a program
outside this repository can call a public item with any value of its types.
That interface is the boundary, and its types carry what a caller must
respect.

A function's signature is its contract: the types show what it takes and
what it gives, and the name describes its job. Where a piece must be modular,
make it a function with a precise signature and a plain name, and trust the
signature in place of a check.

In a review, a finding names the caller, the public entry point or the
stored data that reaches the case. "A later caller could" is not a finding.

**Exception.** `literal::print_float` calls `debug_assert!` to check that
its `f64` is finite. A `Finite` argument would make the check unnecessary.

### 11. Keep it simple, but not simpler

Do not add a wrapper, a trait, or a parameter that no code uses. Add an
abstraction when a second user needs it, not before. Do not remove a type
that keeps an invariant only to save lines.

### 12. Comments describe the code, not its history

In a comment, write what the code does and why. Put the history in the
commit message. Do not write "used to", "now", "since 0.3", or "moved from" in a
comment. A comment can describe stored data from an earlier version, such
as a store from before version 0.9 that has a `HEAD` file, because the code
still reads that data.

**Exception.** A few comments still describe history, for example in
`wasm/exports/src/wire.rs`, `dag/src/policy.rs` and `store/src/store.rs`.

## Write plain technical English

Write all prose in plain technical English, close to ASD-STE100. This rule
covers code comments, documentation, CHANGELOG entries, commit messages,
pull request descriptions, and the text of roadmap items. A new reader must
understand each sentence on the first read.

1. Give each sentence a concrete subject, a plain verb, and an explicit
   object. Say who does what to what.
2. Make only people and programs act. A document, a plan, a file, a law, a
   design or an idea does not write, decide, promise, keep, say, want, know
   or learn. A text may describe, list, name, show or hold what is in it.
   Wrong: "The plan moves the readers to the library." Right: "We move the
   readers to the library (stage 3)."
3. Do not write riddles, wordplay or slogans. State the fact plainly.
4. Use common words. Define each term of art (for example fold, register,
   policy, head, claim, binds) in one plain sentence where it first
   appears, or link to its definition. Do not put two terms of art in one
   phrase.
5. Put one idea in each sentence. Write instructions in the imperative.
   Put a condition first.
6. Keep the words "the" and "a". Do not drop words to save space.
7. Use the active voice and the simple present tense.
8. Write descriptions as explanations for a stranger, not as notes to
   yourself.

Examples of compressed text, and the plain text to write instead:

| Do not write | Write |
|---|---|
| the history is free, and a schema is its reading | Events are stored without a schema, and a program applies a schema when it reads the events. |
| what the stored bytes promise | which changes affect the stored format |
| It folds and prices them with the core compiled to WebAssembly. | The page computes each item's current value in the browser, with the Prodrome core compiled to WebAssembly. |
| Each note proposed a change before it was made. The SPEC says what landed. | Each design note was written before its change was made. For what was implemented, see `SPEC.md`. |

For a pull request, follow `.github/pull_request_template.md`: write two or
three plain sentences about the change, and one line about how you tested
it.

## Lints

The CI runs `cargo clippy --workspace --all-targets -- -D warnings`. The
modules `digest`, `memo` and `nest` also enable `clippy::pedantic`. The
binaries forbid `unsafe` code. The repository does not enable
`clippy::unwrap_used` or `clippy::wildcard_enum_match_arm` yet, because of
the exceptions to rules 3 and 4.
