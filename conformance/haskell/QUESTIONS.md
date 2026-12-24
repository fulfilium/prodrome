# Questions that SPEC.md leaves open

Each entry names the section, the readings that its text allows, and the
reading that this program takes. The last sentence of an entry says what the
choice rests on, where it rests on more than the text: "the vectors" are the
files in `conformance/`, and "the command line" is the Rust program, which was
run for the comparison after the choice was made.

## Sections 3 and 4, objects and events

7. **`dated` and the edits of a loop outside the history.** Section 3 limits
   `dated` and `below` to the events of the history. The command line gives
   neither where the store has any object that is missing or damaged, so one
   missing object hides a wrong instant everywhere. This program follows the
   text (`DIFFERENCES.md`, entry 6). The text does not state what the command
   line does, because a person who repairs a store needs each finding that the
   objects at hand can show.

## Section 6, folds and rows

16. **The checklist.** The text gives a `Conj` over the items and not its
    exponent. It does not say whether items that are done count. The vectors show
    the exponent -4 and count every item.
17. **A record that takes the checklist away.** On a todo without a spec, the
    piece could be `Absent`, or there could be no piece. This program takes
    `Absent` (`DIFFERENCES.md`, entry 1).

## Section 7, terms

52. **A series that is sampled.** Section 7 says that the breakpoints are those
    of the normal form. It does not say whether the normal form or the term
    decides that a series is sampled. The two differ: a `Gate` of a `Piecewise`
    of constants is not in the exact fragment, and its normal form, a `Piecewise`
    of `Gate`s of constants, is. This program asks the normal form both
    questions. The vectors show it for the knots of a sampled series, and hold no
    term for which the two readings disagree on "sampled".

## Section 7.6, plans and prices

39. **The course of a todo with a deadline.** An open todo "has its function as
    its course", and law 154 gives a decay a course that can be missed. The text
    does not say which function is such a decay. This program takes a function
    that is a `Decay` as it is stored. The command line takes a linked term that
    is a `Decay` (`DIFFERENCES.md`, entry 9). The text does not state either
    rule, because under both of them a deadline that was revised once is never
    missed: its function is a `Piecewise`. The rule to state is probably that the
    spec in force is a `Decay`, and neither program has it.
43. **"Does not link".** An open todo that does not link has no level. The phrase
    could include a todo on a loop. This program says no, because section 7.2
    gives a loop the reading `∅` (`DIFFERENCES.md`, entry 3).
49. **A miss over a reading of `∅`.** A todo that raises itself is missed at 1, and
    `Least(∅, 1)` is 1. So a todo that states nothing reads 1 after its deadline,
    and a group over it rises because the deadline was missed. Both programs do
    this, and it follows from the text. The question stays, because a miss that
    reads as a success is probably not what the author intended.
