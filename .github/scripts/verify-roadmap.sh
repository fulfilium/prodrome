#!/usr/bin/env bash
# Check that a `prodrome` binary accepts a roadmap store, in the two states
# that the roadmap workflows meet. Used by ci.yml on every pull request, with
# the binary that the pull request builds and the store on `roadmap-data`.
#
#   verify-roadmap.sh PRODROME STORE
#
# THE INVARIANT. When the script exits 0, the binary PRODROME accepts STORE
# in both of these states:
#
# 1. The store as a fresh checkout holds it: `verify` reports no finding, and
#    `list` reads every item.
# 2. The store after one write: a copy of the store takes one `add`, and
#    `verify` reports no finding on the copy.
#
# The issue mirror, the pricing step and the completions each write to the
# store, and then run `prodrome verify` at their step "Verify the store". A
# write makes local files (`.writes` and `.heads`) that a fresh checkout
# lacks, so some findings of `verify` (law 81) show only in state 2. If
# state 2 fails here, those workflows fail too, after the pull request merges.
#
# The script writes only to a new temporary directory, and never to STORE.
# When a check fails, the script prints the findings of `verify`, then one
# line `::error::` that names the check that failed, and exits with the
# status of the command that failed.
set -euo pipefail

prodrome=$1
store=$2

fail() {
  echo "::error::$2"
  exit "$1"
}

"$prodrome" verify --store "$store" ||
  fail $? "prodrome verify refused the store $store as a fresh checkout holds it."
"$prodrome" list --store "$store" ||
  fail $? "prodrome list could not read the store $store."

copy=$(mktemp -d)/roadmap
cp -R "$store" "$copy"
"$prodrome" add --store "$copy" --actor ci --priority 80 \
  --body "A write by the pull request check" ci-check-write ||
  fail $? "prodrome add refused a write to a copy of the store $store."
"$prodrome" verify --store "$copy" ||
  fail $? "prodrome verify refused the store $store after one write. The issue mirror, the pricing step and the completions would fail at their step \"Verify the store\"."
