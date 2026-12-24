### Changed: the Haskell definition of the stores, and its checks, use the same method

- **In `conformance/haskell/`, an object of a store is a shape over the names
  that it rests on.** The edges of the graph are what the shape holds, and the
  declaration of each shape is its literal form. Each row of a vector file is a
  declared record too, and the comparison with the `prodrome` binary is divided
  into one module for each concept. No answer of the program changes, and no
  answer of the library changes.
