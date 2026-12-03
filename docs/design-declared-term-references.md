# The references of a declared term field

This note decides issue 174: whether a term that a declared record holds is
a node of the graph of references, as a todo's spec is. Pull request 171
(issue 136) added the field type `Term()`, and it left the term out of that
graph: no walk, no `lacks`, no fetch and no loop detection read its
references. This note gives the answer, the design, and the cost. For what
was implemented, see `SPEC.md` section 6, "The price of a declared entity",
and law 127.

## 1. The answer: yes

A term that a register of a declared schema holds is the price of its
entity. The entity is then a node of a set of stores (SPEC section 7.2), as
a todo is, and every reader of a link reads the references of the term.

Four terms of art are used below. A REGISTER is a named value of an entity
that events write (SPEC section 6). A PRICE is the term that an entity's
reading prices as. A NODE is an entity as a link names it: a store and a
key. A SET OF STORES (`fpl::Stores`) holds, for each store, the function of
time of each of its nodes; the walk, `lacks`, the link and the loops of
section 7.2 read nothing else.

The reason for yes: the graph of references already has one input, the set
of stores, and one way to fill it, `fold::stores`. A todo's spec reaches the
walk because the todo schema implements three traits of
`prodrome-reading`: `Price` (the terms of a reading), `History` (the terms
at one moment of the history) and `Bind` (what a term reads of the entity
in the environment). `fold::flatten` folds these into a function of time,
and `fold::stores` puts each function in the set. No reader of the set
knows which schema made a function. So a declared schema needs only the
three traits, and it needs no second path. The walk, `lacks`, the link and
`loop_path` read a declared entity exactly as they read a todo, and each
promise that SPEC section 7.2 makes about them holds for every schema,
because the code that keeps it is the same code.

## 2. What a declared schema states

Nothing new. A register HOLDS TERMS when its type is `Term()` or a list of
terms. Admission already computes the type of each register from the
fields that write it (the typing law), so the admitted declaration knows
which registers hold terms (`Declaration::holds_terms`). A schema text and
its name do not change.

The generic code reads no declared type. It calls `Price::terms` and
`History::moment`, as it does for a todo. The one parse of a record's terms
is one fold over a field's value (`Datum::terms`): a term gives itself, a
list gives the terms of its items, and any other value gives none. The
candidates of each register that holds terms
(`Registers::candidate_terms`) apply this fold to the value that the
register's order reads.

## 3. The price of a declared entity

- One term for each candidate of each register that holds terms, in the
  order of the registers.
- A candidate that is a term prices as the term.
- A candidate that is a list prices as `Least` over its distinct terms,
  in the order of their prints, and as `Absent` where the list is empty.
  `Least` is the meet in the order of fulfillment, so an item that tests
  several claims is priced at the least of their prices.
- The entity prices as `Least` over its candidates, as every schema with
  a price does (law 34). A conflict of two writers therefore prices as its
  most urgent candidate, and the walk reads the references of both.
- An entity with no register that holds terms written has no price, and
  the set holds `Absent` for it.
- A declared entity has no outcome and no tending. It binds nothing in the
  environment, so an `After` or a `Recur` that names it reads it as never
  resolved.

A term field that no register writes is a value of one event, and of no
reading. It has no value at an instant, so it is no part of a price and
its references are no edges. A schema that wants such a term to be an edge
declares a register that writes it. A reader still links any term with
`link_term`, as a term that is no node's function.

## 4. What a loop through a declared record means

A loop is the same loop as a todo's. A node is on a loop at an instant
where the walk of its piece in force returns to it. The loop can pass
through todos, declared entities or both, in one store or across stores,
because a set of stores holds them alike. A node on a loop reads `∅` there,
and `loop_path` gives the path. A later write that removes the reference
from the piece in force ends the loop from the instant of the write on
(issue 125, release 0.11.0).

## 5. What the store promises about lacks and fetches

The promises of SPEC section 7.2 do not change, and they now hold for a
declared store too:

- `lacks` names each qualified reference (`RefIn`) that the walk meets to a
  store or an entity that the set does not hold. It reads `∅` (law 41).
- An unqualified reference (`Ref`) to an entity that the store does not
  hold does not link (`Unknown`).
- A reader that fetches the store that `lacks` names, and builds the set
  again, steps into that store. A sync is per store, as before: no object
  of the DAG names an entity, so the DAG and its closure do not change, and
  law 21 holds.

## 6. What changes for a store written before

No stored byte, no schema text, no schema name and no reading of a
register changes. An append and `verify` read no term reference, as
before. Before this change, no program could put a store at a declared
schema in a set of stores, because `Declared` did not implement the three
traits. So no earlier reading changes either. A program that now puts such
a store in a set reads its entities as nodes.

## 7. How this fits issue 127

Issue 127 sets the direction of the term language: a kernel of constructs,
and definitions stored by hash. Its comments add the requirements of a
second application. This design fits them as follows.

- **A price on a declared schema.** A declared schema gets a price from
  the registers that hold terms. A definition is how such a price is
  composed: a term in a field can call a body by its hash (SPEC section
  7.5), and the link expands the call with the bodies of the prodrome
  that holds the entity, as it expands a call of a todo's spec.
- **A call whose argument the reading computes.** This design does not
  answer it, and it does not close it. The price is a term, so a later
  construct of the kernel that reads a value from the reading extends
  every price, the declared ones included, without a change to how a set
  of stores finds the terms.
- **Definitions stored by hash.** The store keeps storing syntax. A call
  in a term names its body by hash, and the meaning of the call does not
  depend on the store that holds the event.

## 8. Choices that were set aside

- **No.** The store would keep a second kind of term that its readers
  cannot see, and an application would repeat the walk of section 7.2 for
  it. Issue 174 asks for the store to name what it lacks and to see a loop,
  and only the set of stores can do that.
- **Every term field an edge, written by a register or not.** A node has
  one function of time, and SPEC section 6 builds it from the readings of
  registers. A field that no register writes has no reading.
- **A new form that names the price register.** The types of the
  registers already state which registers hold terms. A new form would
  change the grammar, and a program of an earlier version would refuse
  every schema that uses it.
- **A conflict priced as the product of worlds, as a todo's.** A todo
  needs worlds because its state and its spec combine into one term. The
  registers of a declared entity do not combine, and `Least` is
  associative, commutative and idempotent (law 26), so `Least` over all
  candidates gives the same value as `Least` over worlds.
