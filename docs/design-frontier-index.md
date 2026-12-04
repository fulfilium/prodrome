# Design: a frontier for each entity, kept as objects come and go

This note describes the design of the change. For what was implemented, see
`SPEC.md` (section 3, "The frontier of an entity", and law 139).

## The problem

A program that writes to a store needs the heads of one entity: the held
objects of the entity that no held object rests on. A new change names
those heads as its deps. The heads are defined only where everything that
the entity's held objects rest on is held. Where a name is missing, the
entity has no heads, and what the program needs to know is the missing
names.

Three pieces of the library compute this, each in its own way:

- `Memory` in `store/src/store/memory.rs` kept the tips of the history and
  the names that the history rests on and does not hold (`tips` and
  `wanted`). It updated both for each object that arrived. When an object
  left the history, it computed both again from every object.
- `lacked_among` in `dag/src/dag.rs` computed the missing names of a graph
  from every object. Only `Memory` called it.
- `Dag::tips_in` filters the tips of the whole history by prodrome, and
  `store.merge` called it.

The pieces that this change leaves as they are are named in section 5.

## 1. The type of a frontier

```rust
pub enum Frontier {
    Heads(BTreeSet<Hash>),
    Lacks(BTreeSet<Hash>),
}
```

A frontier has two cases, and a reader must handle both. There is no
`Heads` that stands on a missing name, and no `Option` or `bool` that tells
the reader which case it holds. An entity with no held object has `Heads`
with no name, so the answer is total.

## 2. The index

`Rests<K>` holds three maps. `K` is the entity: any ordered label that the
caller gives an object.

- `held`: each held object, with its entity and the names that it rests on;
- `resting`: each name, held or not, with the held objects that rest on it;
- `entities`: for each entity, its `heads` (held objects of the entity with
  no entry in `resting`) and its `lacks` (each name not held that a held
  object of the entity rests on, with the number of those objects).

The index keeps both parts for every entity, also while the entity lacks a
name. So the frontier goes from `Lacks` to `Heads`, and back, with the
steps of the objects that moved.

Rests on what: an object can rest on a name that is held under another
entity. The frontier of an entity counts that name as held. So the tips of
all entities together are the tips of the whole set, also where a history
has an edge between two prodromes (the finding `Crossing` of `verify`).

## 3. The operations and their cost

Let `p` be the number of names that an object rests on, and `c` the number
of held objects that rest on it.

| Operation | What it does | Cost |
|---|---|---|
| `hold(entity, name, rests_on)` | Adds the object. The `c` objects that rested on it no longer lack it. Each of the `p` held names that it rests on stops being a head. Each of the `p` names not held becomes a lack of the entity. | `p + c` map searches |
| `forget(name)` | Reverses `hold`. A name that lost its last object becomes a head again. The `c` objects that rested on it lack it. | `p + c` map searches |
| `frontier(&entity)` | The sum of section 1. | the size of the frontier |
| `tips()` | The held objects that no held object rests on. | the number of tips |
| `awaited(&name)` | A held object rests on the name, and the name is not held. | one search |

Neither `hold` nor `forget` reads another object of the entity. A hold of a
name that is held changes nothing, because a name is the hash of an object.
A forget of a name that is not held changes nothing.

The index costs two sets of names for each held object, beside the objects.
For 30,000 objects with two parents each, that is about 8 MB.

## 4. The law

Law 139 holds the index to the definition. The test computes the frontier of
each entity from the set of held objects, with no index, after each step of
a generated script of holds and forgets. The test also compares the tips
and `awaited`. The names of a world include names that no object
has, the name of the object itself, and names that make a cycle, because
`Rests` takes any names. The law is over sequences, so it ran once at
20,000 cases.

## 5. What the change replaces, and what it leaves

`Memory` keeps a `Rests<Genesis>` over the objects of its history, with the
prodrome as the entity. It holds each object that joins the history. When an
object is gone, `Dag::settle` takes the history again and answers the objects
that left it: those that rest on the gone object, and the members of a group
that the DAG no longer holds whole. `Memory` forgets exactly those names. The
history is the one owner of the question of what left it, so the index
follows the group rule and any later rule of the history. `Memory` does not
take the tips again from the whole history. `Memory::tips` reads them from the
index. `store.merge` reads the frontier of the legacy prodrome from
`Memory::frontier`, and refuses where the frontier is `Lacks`. The
`wanted` set of `Memory` is `awaited`. `lacked_among` is removed.

The change leaves four pieces:

- `Dag::tips`, which derives the tips of a DAG once, from every object, by
  a merge of two sorted lists. A `Dag` is a value, and it has no index. The
  derivation is cheaper than a hold of each object where the DAG is read
  once. I removed from it the half that computed the missing names.
- `Dag::tips_in`, for the same reason. A reader that holds a `Dag` and not
  a `Memory` still calls it.
- `registers::heads` and `Basis::heads`. They compute the heads of one
  entity's stream of writes by the relation `descends` between writes, and
  not by the names that an object rests on. That is a frontier of a
  different order, and the deps of a change are its result. I did not
  express it through `Rests`.
- `Dag::excluded`, which lists each missing name with the objects that wait
  for it, from every object. A `Dag` that a reader holds has no index.

A reviewer can overrule any of these four.
