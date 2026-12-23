# Questions that SPEC.md leaves open

Each entry names the section, the readings that its text allows, and the
reading that this program takes. The last sentence of an entry says what the
choice rests on, where it rests on more than the text: "the vectors" are the
files in `conformance/`, and "the command line" is the Rust program, which was
run for the comparison after the choice was made.

## Section 2, literals

1. **The print of a float.** The text asks for the shortest digits that parse
   back to the number. Several digit strings of one length can parse back.
   Either any of them is a print, or only the nearest to the number is. This
   program takes the nearest.
2. **The arguments of a constructor.** The grammar gives the keyword form.
   Section 6 says that positional arguments of a term parse. The text does not
   say whether keywords in another order parse, or whether an integer parses in
   a field that holds a float. This program accepts both, and prints the
   canonical form.
3. **The printable set.** The text says that an implementation must not take the
   set from the Unicode data that it links. Either the program must hold a copy
   of the table, or it must only be certain that the set is the fixed one. This
   program takes the set from the compiler, and refuses to run when the digest
   of the set is not the digest in the text.

## Sections 3 and 4, objects and events

4. **The tips of a snapshot.** The text says that `previous` is the last
   snapshot among the tips. It does not say which one is the last where several
   snapshots are tips, or whether `tips` also lists it. This program takes the
   last in the linear order, and leaves it out of `tips`, as the vectors do.
5. **A change that names a legacy root as its genesis.** It could be a
   `stranger`, because the root is not a `Genesis`. This program reports
   nothing, as the vectors do.
6. **What a snapshot attests.** Law 28 says that `verify` reports an object that
   a snapshot attests and the store lacks. The objects could be the tips alone,
   or the whole closure of the snapshot with its genesis. This program takes the
   closure. The command line does too. A missing genesis therefore has two
   findings, `stranger` and `incomplete`.
7. **Findings outside the history.** Where an object is missing, the objects
   that rest on it are outside the history. The text does not say which rules of
   `verify` still apply to them. This program applies each rule that reads only
   the objects that the store holds. The command line leaves out `dated`
   (`DIFFERENCES.md`, entry 6).
8. **The sentence of a `dated` finding.** An event can be earlier than several
   ancestors. The text does not say which one the sentence shows. This program
   shows the latest instant among all ancestors, as the vectors do.
9. **The order of the findings.** The text gives none. The vectors list them in
   the linear order of the objects.
10. **Signatures.** The text asks for a strict check, with no key of small order
    and a canonical scalar. It does not say whether a small order of the point in
    the signature, or a point with a second encoding, fails the check, nor whether
    the equation has the cofactor. No vector shows one. This program refuses a
    small order in both points, reads the second encoding, and uses no cofactor.
11. **The rule of a `TodoId`.** Four places name the rule, and no place states
    it. This program refuses the empty text only.
12. **The fields of `Source` and `Note`.** The text gives no types for them, and
    no vector holds a value of either.

## Section 6, folds and rows

13. **The order of the candidates of a register.** The text says "the
    candidates" and no order, but a row prints them and a price reads the first
    one. This program orders them by the name of the object that wrote them. The
    command line agrees.
14. **The order of the worlds of a conflict.** The function of a todo in conflict
    is a `Least` over its worlds, and the hash of a `Least` depends on the order.
    This program lists the world "open" first and then the outcomes in the order
    of their instants. The command line agrees.
15. **A record that writes no spec.** It could write "no spec" to the register,
    or leave the register alone. This program leaves it alone, as the vectors do.
16. **The checklist.** The text gives a `Conj` over the items and not its
    exponent. It does not say whether items that are done count. The vectors show
    the exponent -4 and count every item.
17. **A record that takes the checklist away.** On a todo without a spec, the
    piece could be `Absent`, or there could be no piece. This program takes
    `Absent` (`DIFFERENCES.md`, entry 1).
18. **A todo with an "open" candidate and an outcome candidate.** Its state is in
    conflict. The text does not say whether an open list holds it. This program
    says no: a todo is open where every candidate is "open". The command line
    agrees.
19. **The conflicts of a row.** Section 6 says that `conflicts` of a row holds
    an entry register in conflict, under the name `entry:` and the id of the
    entry. This program holds it, and the comparison reads how many registers
    `conflicts` holds.
20. **A claim of "open".** The field `claimed` of a row holds the claimed state,
    and the empty text where nobody claims one. The vectors also write the empty
    text for a claim of "open", and no text says so.
21. **One event that writes a register twice.** A declared schema can name one
    register in two fields of one event. The text does not say which value wins.
    No vector holds the case.
22. **The words of a row.** The text gives shorter forms for a number, an instant
    and a span of whole days or hours. It does not say how another argument
    prints. This program uses the canonical print.
23. **The order of a printed list.** Section 6 gives one order for every list of
    entries, by value. The command line prints its table in the order of the
    prices (`DIFFERENCES.md`, entry 8).

## Section 7, terms

24. **The names of the fields.** The table writes `a` for a child term, and the
    prints have `term`. The text does not list the field names of each
    constructor. This program takes the names from the vector files.
25. **The ranges of the fields.** The text bounds few of the numbers. The command
    line refuses more of them (`DIFFERENCES.md`, entry 2). This program refuses
    only what the text refuses, and a `Curve` without a point.
26. **Where exact arithmetic ends.** `Conj`, `Mean` and `Importance` raise a
    number to a real power, which is irrational. The text asks for a tolerance of
    1e-9 at the end, and does not say where a program can round. This program
    computes with rationals up to each such power, and rounds there to a double.
27. **The samples of `Within`.** The text places the samples at `now + window *
    i / 64`, and an instant is a whole number of microseconds. The quotient could
    be rounded down, toward zero or to the nearest. This program rounds down. No
    vector can tell.
28. **A crossing inside a `Least`.** Two pieces can cross between two whole
    microseconds. This program puts the change at the first microsecond at or
    after the crossing.
29. **The knots of a series.** The text asks for "a second knot before each jump"
    and gives no distance. The vectors use one second. The text also does not
    give the positions of the samples of a sampled series. The vectors show 96
    equal steps, together with the jumps and bends of the exact parts.
30. **The parts that are constant.** The text treats "constant composites" as
    exact, and does not list them. In the vectors a `Within` or an `After` over
    `Flat` terms is sampled, and a `Gate`, a `Conj` or an `Offset` over `Flat`
    terms is exact.
31. **The words of `explain`.** The text uses "certifies" and "peak" without a
    definition. From the vectors, the first is `(sum of x^p - (n - 1))^(1/p)`,
    and the second is the sample with the largest share, the first one where two
    are equal.
32. **The explanation of a cancelled `After`.** The text does not say at which
    instant it explains its term. The vectors show the instant of the reading.
33. **The notes of a tended `Recur`.** The text does not name their keys, and no
    vector holds one.

## Section 7.2, references

34. **The definition of a loop at an instant.** The SPEC leaves the definition to
    a design note, which the author of this program did not read. This program
    calls a reference *moved* where it stands beneath a `Shift`, a `Within`, a
    `Periodic`, or the term branch of an `After` or a `Recur`, because that
    reference reads another instant. A todo is on a loop where a walk over the
    references that are not moved comes back to it.
35. **A loop that only a moved reference reaches.** The walk could stop there or
    follow it. This program reads `∅` at the todos on the loop, and gives the todo
    that reads them its own number.

## Section 7.5, bodies

36. **The order of the findings of a call.** A call can be too large, too deep and
    unfit at one time. The text does not say which reason a reader gets.
37. **The level of a call.** A `Piecewise` above a call could count in its depth.
    This program does not count it, because section 7 does not count it.
38. **The sentences of a refusal inside a body.** The text gives no words.

## Section 7.6, plans and prices

39. **The course of a todo with a deadline.** An open todo "has its function as
    its course", and law 154 gives a decay a course that can be missed. The text
    does not say which stored function is such a decay. It could be a function
    that is a `Decay`, or a function whose piece in force is one. This program
    takes the first. The command line agrees.
40. **The deadline of an action whose effects have none.** The deadline of an
    action is that of its effects, or else that of its course. The effects
    `Open(moves)` state that there is no deadline, or they state nothing about
    one. This program takes the first reading.
41. **The root of a directory.** The text defines the root of a store, where a
    store has one genesis. A directory can hold two. The price of a todo could
    use the root of its own prodrome. The command line uses the root of the
    prodrome whose genesis has the least name, for every row, and the comparison
    follows it.
42. **The price of a todo that does not exist yet at the instant.** The text gives
    none, and no row of a list shows one. The comparison leaves it out. Such a
    todo is still a situation of the plan, because the text says "each todo that
    is not a group". So a move on it counts. The command line agrees. A todo
    that no event names is no situation.
43. **"Does not link".** An open todo that does not link has no level. The phrase
    could include a todo on a loop. This program says no, because section 7.2
    gives a loop the reading `∅` (`DIFFERENCES.md`, entry 3).
44. **An open todo that does not link, and that moves other todos.** It could
    leave the plan, or stay an action. This program keeps the action, and removes
    only the move of the todo on itself. The command line agrees.
45. **Effects that move nothing.** `Due(deadline, moves=())` could say that the
    todo has no effect, or that its owner gave none. This program takes the
    second, so the todo raises itself. The command line agrees.
46. **A group that names one todo twice.** The text defines a group as a `Mean`
    over references and excludes nothing (`DIFFERENCES.md`, entry 4).
47. **Effects in conflict.** The price of a todo is the least over its candidates.
    The text does not say which candidate the other actions of the plan use. This
    program uses the first one. The command line agrees.
48. **A deadline at the instant of the judgment.** A miss counts after the
    judgment. The text does not say whether "after" includes the same instant.
    This program says that it does not.
49. **A miss over a reading of `∅`.** A todo that raises itself is missed at 1, and
    `Least(∅, 1)` is 1. So a todo that states nothing reads 1 after its deadline.
    The rule follows from the text, and its author possibly did not intend it.
50. **Past passes of a recurring action.** The text gives the factor of past
    passes for `Closes` alone. This program counts `AtLeast` and `AtMost` only
    from the plan.
51. **`Times k`.** A sentence of the section names the bend of a `Times k`, and no
    section defines that name.
