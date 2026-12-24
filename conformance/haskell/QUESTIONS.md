# Questions that SPEC.md leaves open

Each entry names the section, the readings that its text allows, and the
reading that this program takes. The last sentence of an entry says what the
choice rests on, where it rests on more than the text: "the vectors" are the
files in `conformance/`, and "the command line" is the Rust program, which was
run for the comparison after the choice was made.

## Section 6, folds and rows

16. **The checklist.** The text gives a `Conj` over the items and not its
    exponent. It does not say whether items that are done count. The vectors show
    the exponent -4 and count every item.

## Section 7, terms

52. **A series that is sampled.** Section 7 says that the breakpoints are those
    of the normal form. It does not say whether the normal form or the term
    decides that a series is sampled. The two differ: a `Gate` of a `Piecewise`
    of constants is not in the exact fragment, and its normal form, a `Piecewise`
    of `Gate`s of constants, is. This program asks the normal form both
    questions. The vectors show it for the knots of a sampled series, and hold no
    term for which the two readings disagree on "sampled".
