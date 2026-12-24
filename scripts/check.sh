#!/usr/bin/env bash
# THE CHECKS OF A PUSH: ONE LIST, FOR A CONTRIBUTOR AND FOR THE CI.
#
# The two parts are the two checks of the `cargo` job in
# .github/workflows/ci.yml, and the workflow runs nothing else of cargo or
# python. A contributor runs the same commands with the same flags:
#
#   scripts/check.sh lint    fmt, the scripts, the changelog, the catalogue, clippy, the docs, the doctests
#   scripts/check.sh test    every other test of the workspace
#   scripts/check.sh         both, lint first
#   scripts/check.sh long    the long run of the script law (SPEC law 68):
#                            about 1,000 scripts of up to 80 steps, some
#                            minutes. The nightly CI run runs it after `test`.
#
# `test` runs each property law at most PRODROME_MAX_CASES cases when the
# variable is set. Before a push, run:
#
#   PRODROME_MAX_CASES=32 scripts/check.sh
#
# Outside `nix develop`, the script enters it, so that the toolchain is the
# flake's. Where nix is not installed, it uses the tools on the PATH.
# scripts/test_check.py checks that the workflow runs this script and no
# other cargo or python command.
set -euo pipefail

if [ -z "${IN_NIX_SHELL:-}" ] && command -v nix > /dev/null; then
  exec nix develop --command "$0" "$@"
fi
cd "$(dirname "$0")/.."

# The crates whose source directory must not name the facade crate
# `prodrome` (see scripts/edges.py). This is the one list of them.
EDGE_CRATES=(data memo declared dag store slot nest tags digest term fpl todo reading)

lint() {
  cargo fmt --all --check
  python3 scripts/test_edges.py
  python3 scripts/test_doc_paths.py
  python3 scripts/test_law_numbers.py
  python3 scripts/test_check.py
  # Only a release changes CHANGELOG.md: a pull request writes its entries in
  # changelog.d/. The check compares with the merge base with main, and it
  # fetches the history when the checkout is shallow, as in the CI.
  python3 scripts/changelog.py check
  # Each file path and each directory path in backticks in AGENTS.md,
  # CONTRIBUTING.md, README.md and docs/ names a file or a directory of
  # the repository.
  python3 scripts/doc_paths.py
  # SPEC section 9 holds each law number once, in order, and each "law N"
  # in a tracked file names a number that it holds. The check cannot tell
  # whether law N says what the citing sentence needs. The same script
  # checks that each live law names a Rust or Python file, and that each
  # `file.rs::name` in a law names a function that a tracked file defines.
  python3 scripts/law_numbers.py
  # scripts/catalogue.py fails when it cannot read a source of a library, or
  # when the catalogue passes its size limit. The flake check
  # `prodrome-catalogue` runs the same program.
  python3 scripts/catalogue.py > /dev/null
  # With no module named, edges.py prints each path in a crate of the
  # library that names the facade (`prodrome::`), which also breaks the
  # build. It does not prove the layering of a cut: each stage of
  # docs/design-core-face.md runs the script with a module set before it
  # moves files, and its section records the commands.
  for crate in "${EDGE_CRATES[@]}"; do
    python3 scripts/edges.py "$crate/src"
  done
  cargo clippy --locked --workspace --all-targets -- -D warnings
  # The docs of each library with warnings denied, so that a broken or
  # ambiguous link fails the check. The three runs take about 40 seconds
  # from a cold target/.
  export RUSTDOCFLAGS="-D warnings"
  cargo doc --locked --workspace --no-deps --lib
  cargo doc --locked --workspace --no-deps --lib --all-features
  cargo doc --locked --workspace --no-deps --lib --no-default-features
  unset RUSTDOCFLAGS
  cargo test --locked --workspace --doc
}

test() {
  cargo test --locked --workspace --lib --bins --tests
}

long() {
  cargo test --locked -p prodrome-core --test all script::a_long_run -- --ignored --nocapture
}

case "${1:-all}" in
  lint) lint ;;
  test) test ;;
  long) long ;;
  # Each part runs as a command of its own, and not on the left of `&&`,
  # where bash does not apply `set -e` inside the function: so a failed
  # command in `lint` stops the script.
  all)
    lint
    test
    ;;
  *)
    echo "usage: $0 [lint|test]" >&2
    exit 2
    ;;
esac
