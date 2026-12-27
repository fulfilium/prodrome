### Added: a key that the program does not hold can sign

- **An unsigned print is the text that a key signs, and the text of the signed
  print before and after the signature.** `Signed::unsigned` and
  `Letter::unsigned` make one, so a browser or a card can sign an object and a
  report. `Unsigned::new` reads the three texts back, and `Secret::complete`
  signs the first text and puts the signature in its place (law 286). No stored byte and no signed message changes.
