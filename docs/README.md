# Documentation

If you want to use the program for your own work, start with the
[book](book/README.md). If you write a program that uses the library, start
with the [guide](guide.md). [`SPEC.md`](../SPEC.md) is the
specification.

## For users

- [`book/`](book/README.md), "How much does it matter?", teaches in nine
  chapters how to price work: what a number means, what a todo does for a
  goal, and how to find a number and correct it.
- [`guide.md`](guide.md) describes the model, the Rust API, the files on
  disk, and WebAssembly. For an event of your own, not a todo, start with
  [its program that signs one](guide.md#an-event-of-your-own-signed).
- [`guide-a-store-you-can-share-later.md`](guide-a-store-you-can-share-later.md)
  describes the choices that cannot change after a store's first object,
  for a program that keeps a store alone today and may share it later.
- [`kernel.md`](kernel.md) lists the 17 forms of the term kernel, each with
  its shape, its reading and an example, and walks one term from its
  construction to its normal form.
- [`UPGRADING.md`](UPGRADING.md) lists each breaking change since v0.12.0,
  what a store in the old form reads as, and the steps to move it.
- [`../SPEC.md`](../SPEC.md) is the specification. Section 9 lists the laws.
- [`../CHANGELOG.md`](../CHANGELOG.md) lists the changes in each release,
  and which changes affect the stored format. The files in `changelog.d/`
  list the changes since the last release.

## For contributors

- [`../CONTRIBUTING.md`](../CONTRIBUTING.md) describes the workflow for a
  change.
- [`../AGENTS.md`](../AGENTS.md) gives instructions to coding agents, and the
  rules for written English.
- [`development.md`](development.md) describes the tests, the CI, the
  conformance vectors, and the layout of the repository.
- [`../conformance/haskell/README.md`](../conformance/haskell/README.md)
  describes the second implementation, an executable definition in Haskell.
- [`roadmap.md`](roadmap.md) describes the roadmap branch, how issues become
  roadmap items, and how to add items.
- [`viewer.md`](viewer.md) describes how GitHub Pages publishes the Prosopon store viewer with the roadmap.
- [`script-law.md`](script-law.md) describes how to run the script law
  (SPEC law 68) over an application's own schema.
- [`plan-model-sources.md`](plan-model-sources.md) compares the planning model
  of the `fpl` crate with four fields of the literature.
- [`github-agent.md`](github-agent.md) describes the issue mirror and the
  pricing bot, and the limits of trust in them.

## Design notes

Each design note was written before its change was made. For what was
finally implemented, see `SPEC.md` and `CHANGELOG.md`.

- [`design-empty-term.md`](design-empty-term.md): a design for `Absent`, a
  term that has no value, and for the two layers of the store.
- [`design-change-identity.md`](design-change-identity.md): a design in which
  a change is named by its event and by the writes that it replaces.
- [`design-frontier-tips.md`](design-frontier-tips.md): a design for a
  pull that names the replica's tips when the store of record does not
  hold its token.
- [`design-register-types.md`](design-register-types.md): a design for typed
  registers. Events are stored without a schema, and a program applies a
  schema when it reads the events.
- [`design-script-law.md`](design-script-law.md): a design for the script
  law, which drives three replicas through random steps and checks every
  invariant after every step.
- [`design-literal-derive.md`](design-literal-derive.md): the design of
  `#[derive(Literal)]`, the routes that were weighed, and the measurements.
- [`design-inflationary-reading.md`](design-inflationary-reading.md): why
  the reading of an inflationary register is the greatest of all its writes, how other
  CRDT libraries define such a register, and what the change costs.
- [`design-core-face.md`](design-core-face.md): a measure of what a
  program reads to use the core, and a plan in stages to make it smaller:
  shorter doc comments, a narrower public API, and smaller crates.
- [`design-viewer-stores.md`](design-viewer-stores.md): a design for one
  hosted viewer of every public store: the address in the page's link, how
  the page finds a store's objects, trust, and one list of several stores.
- [`design-plan-value.md`](design-plan-value.md): a design for the value
  of a plan over a tree of todos at seven instants, the price of a todo by
  it, the laws of both, and a comparison of two forms of the value. The form
  of an action in it is an earlier one.
- [`design-goal-cost.md`](design-goal-cost.md): a design in which each open todo
  leaves a goal only a part of its level, and a reading of a goal holds what was
  open when it was taken. `SPEC.md` §7.6 states this form.
- [`design-goal-work.md`](design-goal-work.md): which register states a
  goal's own reading and which one states the work of a todo on the goal,
  and how the plan computes the level of the goal from both. It describes the
  form before `design-goal-cost.md`.
- [`design-cli-references.md`](design-cli-references.md): a design for
  the words with which the command line prices a todo by another todo, in
  its own store or in another store, and for how `list` and `show` read
  such a todo when the other store is or is not given. We found that
  the design is not ready to build until the core can repair a loop of
  references.
- [`design-loops-heal.md`](design-loops-heal.md): a design in which a loop
  of references reads `absent` only at the instants at which the pieces in
  force form it, so that an ordinary `revise` repairs it. It lists the
  readings and the frozen vectors that change in release 0.11.0.
- [`design-kernel-definitions.md`](design-kernel-definitions.md): a design
  for the hash of a term, for definitions that events give a name and a
  body, and for calls that hold the hash of a body. In it, we measure the places
  that match on the term type, report a prototype of constructs as their
  own types, and order the work in stages.
- [`design-declared-term-references.md`](design-declared-term-references.md):
  a design in which the terms of a declared schema's registers are the price
  of their entity, so that the walk, `lacks` and the loops of a set of
  stores read their references as they read a todo's spec.
- [`design-publish-order.md`](design-publish-order.md): a design in which we list
  each place where a reader of a store's files learns a name, state the
  order in which the store writes each name after its content, and put the
  order in one function with a law that tests it.
- [`design-frontier-index.md`](design-frontier-index.md): a design for an
  index of what rests on what. The index holds the heads of each entity, or the
  names that the entity lacks, as objects are held and forgotten.
- [`design-sealed-slots.md`](design-sealed-slots.md): a design for content
  sealed under a key of its own, the key's lifetime, a reseal under a new
  key, and an erasure that destroys the key and leaves a husk.
- [`design-two-owners.md`](design-two-owners.md): a design for how two
  people's programs send each other objects, for whose word binds in a store
  of two, for how the two people meet, and for what carries the objects.
- [`design-exchange.md`](design-exchange.md): the design of the exchange in
  the library: what one holder of a store knows about another, what it owes
  it, and who may say what another holds.
- [`design-shape-first.md`](design-shape-first.md): a design, with
  measurements, for what a new copy of a store takes first, and an answer to
  whether a text that is not fetched yet is a dropped text.
- [`SIMPLIFY-PLAN.md`](SIMPLIFY-PLAN.md): a plan to remove duplicated code,
  so that the crate has one term functor, one schema, one evaluator, and one
  fold.
