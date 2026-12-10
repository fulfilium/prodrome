# Design: a pull names the replica's tips when its token is not known

This note was written before the change was made. For what was
implemented, see `SPEC.md` (laws 155 and 156).

## The problem

A replica pulls with `Since::Frontier(token)`. The store of record reads
the token as the closure of the tips that it recorded under the token (SPEC
law 47). The store of record keeps the most recent 512 frontiers of a store
(`frontier::KEPT`) and lets older ones go. If the store of record does not
hold the token, `Frontiers::answer` reads the pull as `Reached::Unknown`,
and the answer lists every object of the store. A replica that was offline
for a long time then receives every object again, although it holds most
of them.

The replica knows what it holds, so it can say so: it names its tips, the
objects that it holds and that no other object it holds names as a parent.
The tips are the same set that a token stands for.

## The new form

```rust
pub enum Since {
    Nothing,
    Frontier(Token),
    /// The tips of the objects that the replica holds and the store holds.
    Tips(BTreeSet<Hash>),
}
```

`Since::Tips` takes a set of names, and any set is a valid value. It
needs no check, because a name that the store does not hold is passed over
(next section).

## What the answer is

The answer reaches the closure, in the store's objects, of the named tips
that the store holds. It lacks every other object, in the store's linear
order. When the named tips include every tip of the store, the answer
reaches every object and walks none (`Reached::Everything`).

This is the answer that `Frontier(token)` gives when the token is known
(law 155), with one difference: `Frontier` reads a token as unknown when
the store does not hold one of its tips, and `Tips` closes over the tips
that the store holds. The code is one function, `Frontiers::resting_on`,
which both forms call. The pull by tips is never `Reached::Unknown`.

**Why it is safe.** The answer lists only objects of the store. So an
object that the replica holds and the store does not hold, such as an
unposted write, is never in the answer, and the store never sends it back.
A name that the store does not hold adds nothing to the reach, so it does
not change which objects the answer lacks (law 156). The answer can include
an object that the replica already holds. The replica takes it again by
name, and that changes nothing.

**What it costs.** The store reads only the names. It does not know the
parents of a tip that it does not hold. An object of the store that the
replica holds, and that lies below an unposted tip only, is not in the
closure, so the answer sends it again. The replica avoids this cost:
it names the tips of the objects that it knows the store holds (what it
pulled, and what it posted), and not the tips of everything it holds. A
replica that names the tip of an unposted write sends a set that is correct
and can cost more objects than needed. The store of record needs no change
for this, because the replica knows which objects it has posted.

## How a client uses it

A replica asks with its token first. If the answer is `Reached::Unknown`,
the host sends no object, and the replica asks again with its tips. The
store of record then answers the difference, and records the frontier of
what the replica then holds, so the next pull names a token again.

The other choice is to send the tips at once on every pull. We do not choose
it, for these reasons:

- The size of a tips set does not make the token unnecessary for a wide
  store, and does not make the tips cheaper for a narrow one. For a mostly
  linear store, the tips set holds one name, 64 hex digits (65 bytes with a
  newline), the same size as a token. For a store with `b` open branches
  the set holds `b` names, and a token stays 64 characters.
- A pull that names a token needs no work by the replica to find its tips.
  The case where a token is not known needs 512 other recorded frontiers
  since the replica last pulled, or a restored store, so it is rare. An
  extra request in a rare case costs less than a larger request in every
  case.
- The host keeps one request form that has a constant size in the common
  case, and the form with tips is for the case where it is needed.

The library has no pull client. `Frontiers::answer` is the store of
record's side, and a host or an application owns the request and the
retry. This change adds `Since::Tips` and the answer to it, and stops
there.

## What does not change

No record, token or stored byte changes. `Token::of` and the `Records`
trait are as before. A pull by `Nothing` or by a token reads as before,
except that the answer for a known token whose tips are the store's tips is
now decided by the same function as a pull by tips, with the same result.
