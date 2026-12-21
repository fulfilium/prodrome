# Design: answers of named pure functions, kept by the heads they read

This note was written before the change was made. For what was implemented,
see `SPEC.md` (section 6, "Answers kept by heads", laws 242 and 243).

## The problem

A server computes a value of a pure function over a store, such as the list
of open tasks. The server sends the value with the heads that it read. A
client keeps the newest answer for each function and arguments. The client
needs a key for an answer, a way to keep answers that arrive in any order,
and a rule to choose the newest.

An application already keeps readings of a chain. The key of a kept reading
is the hashes of the events read, the policy and the function. This note
asks whether the answers and the kept readings use one cache.

## 1. Meaning

An answer at heads H means f(S at H): the value of the function f over the
events of the store S that lie below H. The answer holds nothing else. No
clock and no instant is in it.

## 2. Already there

- `memo::Key` is a function name and an argument name. `memo::name` makes a
  name from bytes and child names. `memo::Cache` keeps one value for each
  key and reports two values at one key as a finding.
- `Dag::tips` and `Dag::closure` give the tips of a history and the events
  below some tips.
- `core/tests/all/memo_entities.rs` shows an application that keeps one
  value for each entity as entries of this cache.
- `memo::fold` memoises a fold over a tree of content names. A set of
  answers is not a tree, so the table is a case of the cache, not of `fold`.

## 3. Law

- Law 242: the heads determine the events read, so a key by heads is a key
  by events. The answer at fixed heads is f at those heads, in any order of
  arrival.
- Law 243: the newest answers are the maximal elements of the kept answers
  under the order "the history of H is below the history of K". Maximal
  elements are a function of the set, so arrival order does not matter.
  Incomparable heads are both maximal.

The proof of law 242 is the hash of an object: the bytes that the hash covers
include the parents, so the events below a set of tips are one set, which
`Dag::closure` returns.

## 4. By construction

- The key is one type, `Asked`: a `Question` (function name and arguments
  name) and the tips. The policy is part of the function name or of the
  arguments, so no side channel exists.
- The table keeps each answer in the one cache. The list of keys of each
  question is private, and only `insert` changes it.
- `newest` reads descent from the DAG that the caller gives. The table does
  not hold a DAG or a clock.

## 5. What goes

Nothing is deleted. No stored form changes, so no entry in
`docs/UPGRADING.md` is needed. The note adds no eviction policy and no file
format: the table uses the memory holder of the cache. A client that needs
them can use the cache's holders in a later change.
