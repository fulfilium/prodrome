# The term kernel on one page

A *term* is a function from an instant to a number in `[0, 1]`, or to no
value. A todo's priority is a term. Programs build terms, print them, parse
them and evaluate them. This page lists every form of the *kernel*, which is
the set of forms that an evaluator reads directly, and it walks one term from
its construction to its normal form.

For the laws of each form, read [`SPEC.md`](../SPEC.md) section 7. For the
reasons for the design, read
[`design-kernel-definitions.md`](design-kernel-definitions.md). This page
copies neither.

## What the kernel is

In the `prodrome-term` crate, a term is `Term`, the fixed point of the type
`TermF<A>`, and `TermF<A>` is `Kernel(KernelF<A>) | Ref | Call`. `KernelF<A>`
holds the 17 forms below. `Ref` names the fulfillment of another entity, and
`Call` names a definition by hash. The function `link` in `prodrome-fpl`
replaces each `Ref`, and `expand` replaces each `Call`. A `Closed` is a term
over `KernelF` alone, and an evaluator reads only a `Closed`.

## How to read the entries

Each entry gives the form as `print_term` writes it, then how it reads, then
one example in that notation. A *child* is a field that holds a term. `now`
is the instant of the reading. `∅` means no value. `d` is a span, such as
`timedelta(days=3)`, and `t` is an instant, such as
`datetime(2026, 9, 1, 0, 0, 0)`. Build a form with the `mk_*` function of the
same name in `prodrome_term::fpl`, such as `mk_decay`. These functions check
the bounds of SPEC section 7.

## The 17 forms

**`Flat(value)`**: the constant `value`.
`Flat(value=0.4)`

**`Decay(start, end, end_date, lead_up, start_date?)`**: `1.0` before
`start_date`, `0.98` before `end_date − lead_up`, then a line from `start` to
`end`, and `end` after `end_date`.
`Decay(start=0.55, end=0.05, end_date=t, lead_up=d, start_date=None)`

**`Curve(points)`**: a line between the points, and the first or last value
outside them. A point is `CurvePoint(at, value, label)`.
`Curve(points=(CurvePoint(at=t, value=0.2, label='start'), CurvePoint(at=t, value=0.9, label='due')))`

**`Conj(terms, p)`**: the power mean with exponent `p` of the children that
have a value, each raised to at least `0.001`. It is `∅` when no child has a
value.
`Conj(terms=(Flat(value=0.5), Flat(value=0.8)), p=-1.0)`

**`Least(terms)`**: the smallest value among the children that have one. It
has at least one child.
`Least(terms=(Flat(value=0.5), Flat(value=0.8)))`

**`Mean(members, p)`**: the weighted power mean of the children that have a
value. A member is `Member(weight, term)`, and each weight is above 0.
`Mean(members=(Member(weight=2.0, term=Flat(value=0.5)), Member(weight=1.0, term=Flat(value=0.8))), p=-1.0)`

**`Offset(delta, term)`**: moves the value `x` of the child to
`x(1 − |delta|) + max(0, delta)`.
`Offset(delta=0.1, term=Flat(value=0.3))`

**`Gate(gate, body)`**: `max(1 − gate, body)`. A gate with no value is no
gate.
`Gate(gate=Flat(value=0.2), body=Flat(value=0.6))`

**`Shift(delta, term)`**: the child, read at `now + delta`.
`Shift(delta=timedelta(days=-1), term=Flat(value=0.3))`

**`Within(window, p, term)`**: the power mean of 65 samples of the child
over `[now, now + window]`.
`Within(window=timedelta(days=2), p=-1.0, term=Flat(value=0.3))`

**`Importance(w, term)`**: the value of the child raised to the power `w`.
`Importance(w=2.0, term=Flat(value=0.3))`

**`After(event, anchor, term, pending, needs?)`**: while `event` has no
completion, it reads `pending`. After a completion at `done`, it reads `term`
at `now − (done − anchor)`. After a cancellation, it reads `1.0`.
`After(event='tickets', anchor=t, term=Flat(value=0.3), pending=Flat(value=0.6), needs=None)`

**`Recur(todo, anchor, term, pending)`**: as `After`, but it slides to the
latest tending of `todo` at or before `now`.
`Recur(todo='vacuum', anchor=t, term=Flat(value=0.3), pending=Flat(value=0.6))`

**`Periodic(period, anchor, term)`**: the child, repeated every `period`
from `anchor`.
`Periodic(period=timedelta(days=7), anchor=t, term=Flat(value=0.3))`

**`Piecewise(head, pieces)`**: the child of the last piece whose instant is
at or before `now`, and `head` before the first. A piece is `Piece(at, term)`.
See the worked term below.

**`OffsetBy(delta, term)`**: `Offset` where the offset is itself a term. A
`delta` with no value is no offset.
`OffsetBy(delta=Flat(value=0.2), term=Flat(value=0.3))`

**`Absent()`**: `∅` at every instant. It is the identity of `Conj`, `Least`
and `Mean`.
`Absent()`

Outside the kernel, `Ref(todo='vacuum')` and `RefIn(store='home',
entity='vacuum')` refer to the fulfillment of an entity, and `Call(definition,
args)` calls a body by its hash (SPEC section 7.5).

## One term, from start to result

The term below says: a report reads `0.3` until 1 September, and then it
decays to `0.05` at its deadline on 15 September, and the whole is raised by
`0.1`. The program builds the term with the `mk_*` functions, prints it,
parses the print, closes the term, and normalizes it. Normal form pushes
`Offset` under `Piecewise`, so that each piece holds its own offset. The
program checks each step with `assert_eq!`, and `cargo test` runs it.

```rust
use prodrome_term::fpl::{
    delta_from_hours, mk_decay, mk_flat, mk_offset, mk_piecewise, parse_iso, parse_term,
    print_term, FplError,
};
use prodrome_term::term::Closed;

fn main() -> Result<(), FplError> {
    // Build: 0.3 until 1 September, then a decay to the deadline.
    let start = parse_iso("2026-09-01")?;
    let deadline = parse_iso("2026-09-15T17:00:00")?;
    let decay = mk_decay(0.55, 0.05, deadline, delta_from_hours(72.0), None)?;
    let schedule = mk_piecewise(mk_flat(0.3)?, vec![(start, decay)])?;
    let term = mk_offset(0.1, schedule)?;

    // Print: the canonical text, and its parse is the same term.
    let printed = print_term(&term);
    assert_eq!(
        printed,
        "Offset(delta=0.1, term=Piecewise(head=Flat(value=0.3), \
         pieces=(Piece(at=datetime(2026, 9, 1, 0, 0, 0), \
         term=Decay(start=0.55, end=0.05, end_date=datetime(2026, 9, 15, 17, 0, 0), \
         lead_up=timedelta(days=3), start_date=None)),)))"
    );
    assert_eq!(parse_term(&printed)?, term);

    // Close: the term holds no `Ref` and no `Call`, so it is a `Closed`.
    let closed = Closed::of(&term).expect("the term holds only kernel forms");

    // Normalize: the offset moves under the piecewise, into each piece.
    let normal = closed.normalize().term();
    assert_eq!(
        print_term(&normal),
        "Piecewise(head=Offset(delta=0.1, term=Flat(value=0.3)), \
         pieces=(Piece(at=datetime(2026, 9, 1, 0, 0, 0), \
         term=Offset(delta=0.1, term=Decay(start=0.55, end=0.05, \
         end_date=datetime(2026, 9, 15, 17, 0, 0), lead_up=timedelta(days=3), \
         start_date=None))),))"
    );
    Ok(())
}
```

The normal form reads as the term does at every instant. Its head, an `Offset`
of `Flat(0.3)`, reads `0.3 × 0.9 + 0.1 = 0.37` before 1 September.
To read a `Closed` at an instant, call `fulfillment` in the `prodrome-fpl`
crate.
