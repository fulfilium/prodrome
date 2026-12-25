### Documentation

- The guide answers the questions that a new reader could answer only from
  the source or the generated documentation: how a schema refuses an event,
  what a store does with a refused event that it receives, which events the
  policy `Untrusted` makes claims, how to keep events of your own on disk, and
  how to make a second copy there.
- The guide warns that a store on disk fails every write if it holds an event
  that the schema's `admits` refuses, and that `prodrome fsck` moves only a file
  that does not hash to its name.
- "A store you can share later" says which checks each call that takes objects
  in makes, that `sync` leaves out an object that the schema refuses, and how a
  store on disk takes the prints of a letter (`EventStore::admit`).
- The documentation of `fold::Product` has an example with two registers.
- The documentation of `Body::asks` and `Schema::asks` states the default, and
  `Untrusted::of` has a description.
