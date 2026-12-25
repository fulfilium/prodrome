# Design: a new copy takes what it shows first

This note was written before any change was made. It proposes stages. Stage 1
of section 6 is built: `Lacking::wanted_first` and SPEC laws 258 to 261.
Stages 2 and 3 are not built. The program `core/examples/shape_first.rs`
produces each measured figure. Sections 2 to 5 describe the library before
stage 1.

## The problem

A new replica takes every byte of every object before it shows anything. A
program with long histories of text pays for all of the text on each new
device, also when the device shows only the last page.

The roadmap item `lazy-content-by-hash` proposes to split each object into
two parts. In this note, the **shape** of an object is everything but its
text: its parents, its header (entity, instant, actor, kind), its short
fields, and a reference to the text. The **text** is the long content that a
person wrote.

## The result

1. "A text that I have not fetched yet" is not the same idea as "a text that
   was dropped". Law 73 is the law that differs (section 1).
2. We recommend an order, and no new stored form. The store of record sends
   whole entities, the newest first. On a generated store of 50,000 objects,
   the last page is then ready after about 0.8 seconds or less instead of 15
   to 18 seconds, and the list of the open entities after about 5 seconds
   (section 4).
3. All the shapes of a store have about as many compressed bytes as its open
   entities have as whole objects. So taking every shape first does not make
   the open list faster.
4. We build a constructor that holds a text by its hash only if stage 1 leaves
   the open list of the generated store of 50,000 objects slower than 10
   seconds (section 6). Stage 1's measurement is 4.2 and 5.0 seconds, so we do
   not build it.

## 1. Is a text that is not fetched yet a dropped text?

No. The bytes of the two can look alike, but the two states are at opposite
ends of the order.

Take one text, and one replica that knows its name. The replica is in one of
three states:

```text
not yet  <  here(text)  <  dropped
```

The order says which state wins when two replicas merge.

- **Not yet** is the least state. It says nothing about the text, so any
  other state replaces it: `not yet ∨ here(text) = here(text)`. A replica
  leaves this state when it learns more.
- **Here** has only one possible text, because the name is a hash of the
  text. Two replicas that both hold the text hold the same text.
- **Dropped** is the greatest state. It is a decision of a holder:
  `dropped ∨ here(text) = dropped`. A text that arrives later does not undo
  the decision. A set of deletion marks ("tombstones") in a replicated set
  behaves in the same way.

A husk (SPEC section 3) is the state "dropped". These laws say so, and each
of them is false for "not yet":

| Law | What it says of a husk | What "not yet" needs |
|---|---|---|
| **73**, the law that differs | No operation of any replica makes a dropped part readable again. A whole that is offered for a husked name is not taken. | The whole, or the text, is taken when it arrives, and the part becomes readable. |
| 71 | A husked store reads as its whole for a holder with no key. This holds for good, because a destroyed key does not return. | The reading changes when the text arrives. A reader must see that a text is missing. |
| 78 | A husk holds at least one dropped part and no sealed part. A clear text has no husk. | Most texts are clear. |
| 74, 77 | A replica takes a husk only from its keeper of record. No signature proves a husk. | A new copy can pull from any replica. |

Law 73 is the law that cannot be kept. The others could be extended with new
cases. If a husk could be filled, then an erasure would last only until the
next pull from a replica that still holds the whole. That is the case that
law 73 excludes.

There is a second difference. The form of an object, whole or husk, is not
merged today. `Replica::receive` "never replaces a name that it keeps, whole
or husk". If a replica with the whole meets a replica with the husk, each
keeps its own form. The merge of law 35 joins the sets of names, and each
holder decides the form for itself. A copy that fills in needs a join on the
form too, and the library does not have one.

So the shortcut that the question hoped for does not exist. We cannot treat a
new copy as a replica of husks that fills in without a change to law 73.

## 2. What a partial replica means

### The value

A replica that holds shapes and some texts is a pair `(S, T)`:

- `S` is a set of shapes that is closed under parents;
- `T` is a set of texts. Each text is named by its hash, so `T` is a set and
  not a map that can disagree with another map.

**The order** is inclusion in both parts: `(S, T) ≤ (S', T')` when `S ⊆ S'`
and `T ⊆ T'`. **The merge** is the union of both parts. Each part is a
lattice, so the pair is a lattice. The merge is commutative, associative and
idempotent. This is law 35 ("Sync is the join") for each part.

"Not yet" is not a stored state. A shape in `S` names a hash, and the hash is
not in `T`. No replica stores a mark for it, so no mark can be wrong.

"Dropped" is a third set `D` of hashes, and a text is readable when its hash
is in `T` and not in `D`. `D` only grows, so the triple is a lattice too. A
design that needs erasure adds `D`. It never encodes `D` as absence from `T`.

### The reading

There are two kinds of reading.

1. **A reading that needs no text** is a function of `S` alone. It is exact,
   and it does not change when a text arrives. These are the causal order,
   the heads, the conflicts, the lifecycle of an entity, its standing under a
   policy that reads no text, and its price. An entry of SPEC section 6.7
   holds the names of the content records and not their text, so
   `view::entries` is such a reading. A title or a checklist that the list
   shows, or a term that a price reads, is a short field and stays in the
   shape.
2. **A reading that needs texts** returns what it has and what it needs. The
   reading of a page is a list of rows, and each row holds one of two values:
   the text, or the reference of a text that the replica does not hold. This
   is a sum type, so a program cannot show an absent text as an empty one.
   Law 44 has the same form: a reading is total over what a replica holds,
   and it names what it lacks.

Both readings are monotone. If a text arrives, one row changes from a
reference to its text, and nothing else changes.

### The simpler partial replica

The recommended design needs only the first part of the pair. A set of whole
objects that is closed under parents is a replica today (law 40). Its reading
is the reading of a smaller history.

The parents of a change never leave its entity, except for the genesis (SPEC
section 3). So a set of whole entities is closed under parents. The row of an
entity in such a set is its row in the full store, with two exceptions:

- the price of an entity whose term names an entity that has not arrived;
- the standing of an object whose key objects have not arrived.

The host removes the second exception when it sends the key objects first. It
removes the first when it sends the entities that a term names with the
entity.

A replica of this kind does not know which entities it lacks. The device can
show the open list that it holds. That the list is complete is the word of
the keeper until the pull ends.

## 3. What is true of the bytes

**Today, one hash covers the whole print.** The name of an object is the
SHA-256 of its canonical print. The print holds the parents, the header and
the text. No hash covers a part, so a device that holds the shape without the
text cannot compute the name.

**What a device can check before the text arrives, with today's names.** SPEC
section 3 says it for a husk. The device can check that the parents are
present. It can check that a verified object names this name as a parent, so
the name is a real one. It cannot check one clear field: not the instant, not
the actor and not the kind.

**What a sender can lie about, and when the lie is found.**

| | Shape under today's name | Shape that holds the hash of its text |
|---|---|---|
| the header, the parents, the short fields | the sender can forge each one | a forged shape has another name, so it is refused at once |
| the text | found when the text arrives: the shape and the text no longer hash to the name | found when the text arrives: the text does not hash to its reference |
| which of the two is false | not known | known: the text |
| "I do not have this text" | cannot be told from a refusal | cannot be told from a refusal |
| "there are no more objects" | found only when another replica sends one | the same |

With today's names, a lie about the header is found only if the device
fetches the text. A device that never opens the page never finds it.

**A signed object.** `Signed` covers the name of an object, and so the bytes
that hash to the name.

- With today's names, a signature over an object whose text is absent proves
  that the key signed that name. It proves nothing about the shape. The
  standing is `Vouched` at most, which is the word of the sender (law 77).
- With the hash of the text in the shape, the signature proves the whole
  shape without the text. It also proves the hash of the text. When the text
  arrives and hashes to the reference, the text is proven, with no second
  signature.

**A hash of a clear text reveals a guess.** If a shape holds the hash of a
short private text, and the text is erased, then a person who guesses the
text can check the guess against the hash. So the reference of a private text
must be the hash of its sealed bytes. The erasure then destroys the key, as
`design-sealed-slots.md` describes.

## 4. Measurements

### The stores

The stores are generated, and each run draws the same numbers. An entity of
the reference todo schema is one history: `Created`, then `Authored` with a
text (80%), `Tended` (10%) and `SpecRevised` (10%). A last `Completed` closes
70% of the histories. Histories overlap in time over 11 months.

- In a **long** store, each history has 2,000 objects (250 in the store of
  1,000 objects).
- In a **short** store, the lengths have an exponential distribution with a
  mean of about 10.

The length of a text has a log-normal distribution: the median is 400
characters, and the parameter sigma is 1.3. The measured mean is between 927
and 993 characters, and 1% of the texts are longer than about 8,000. The words
come from a list of 4,000 generated words, and the frequency of a word is
about the inverse of its rank. The distribution is an assumption, and not a
measurement of real texts.

The compressed size is that of `gzip -6` over one stream. The words are drawn
independently, and real text repeats phrases, so real text can compress
better. That would make the texts a smaller part of the bytes.

### The share of the bytes that is shape

"Without the text" counts the print less its text. "With the reference" counts
the print with a 64-digit hash and a length in the place of the text.

| Store | Whole, MB | Without the text | With the reference | Whole, gzip MB | With the reference, gzip |
|---|---|---|---|---|---|
| long, 1,000 | 1.20 | 34% | 39% | 0.365 | 25% |
| short, 1,000 | 1.07 | 36% | 41% | 0.324 | 26% |
| long, 50,000 | 58.1 | 35% | 40% | 17.6 | 26% |
| short, 50,000 | 50.0 | 38% | 43% | 15.1 | 28% |
| long, 200,000 | 229.9 | 35% | 40% | 69.7 | 26% |
| short, 200,000 | 200.2 | 38% | 43% | 60.4 | 28% |

A shape has about 400 bytes. Two names of 64 digits and the empty fields of
the payload are most of them. For another store, with a mean text of `m`
bytes in a fraction `f` of the objects, the share without the text is about
`400 / (400 + f·m)`.

### The sets that each design sends

| Design | For the last page | For the open list |
|---|---|---|
| today | the whole store | the whole store |
| A, husks that fill in | the shapes of one history and 50 texts, with a name for each shape | all shapes, with a name for each |
| B, a text under its own hash | the shapes of one history and 50 texts | all shapes |
| C, newest entities first | one history, whole | the open entities, whole |
| B and C together | as B | the shapes of the open entities |

"The last page" is the newest 50 texts of the history that was written last.
"The open list" is the rows of `view::entries` that are open. The host picks
the open entities.

Today, the last page needs the whole store because the pull cannot be divided.
`pieces::cut` divides a pull only between groups (law 127), and in the linear
order the histories of these stores overlap. We ran the cut with the entity
as the group:

| Store | Pieces in the linear order | Pieces with the newest entity first | First piece, newest entity first |
|---|---|---|---|
| long, 50,000 | 1 | 25 | 2.29 MB |
| short, 50,000 | 1 | 51 | 0.08 MB |
| long, 200,000 | 1 | 100 | 2.30 MB |
| short, 200,000 | 1 | 192 | 0.08 MB |

In each store the first piece of the new order holds the whole last page.

### The bytes, with gzip, in MB

| Store | Today, both | Page: A | Page: B | Page: C | Open: A | Open: B | Open: C | Open: B and C |
|---|---|---|---|---|---|---|---|---|
| long, 1,000 | 0.365 | 0.030 | 0.037 | 0.087 | 0.061 | 0.090 | 0.092 | 0.023 |
| short, 1,000 | 0.324 | 0.004 | 0.004 | 0.003 | 0.067 | 0.085 | 0.147 | 0.036 |
| long, 50,000 | 17.6 | 0.138 | 0.195 | 0.689 | 3.09 | 4.50 | 4.29 | 1.08 |
| short, 50,000 | 15.1 | 0.009 | 0.010 | 0.009 | 4.79 | 4.26 | 5.02 | 1.38 |
| long, 200,000 | 69.7 | 0.136 | 0.192 | 0.696 | 13.1 | 18.1 | 17.4 | 4.48 |
| short, 200,000 | 60.4 | 0.006 | 0.007 | 0.006 | 19.8 | 17.1 | 18.8 | 5.27 |

If the page is instead the newest 50 texts of the whole store, then C sends
each history that holds one of them. That is 0.69 MB or less at 50,000
objects, and 2.80 MB (long) or 0.05 MB (short) at 200,000.

### The time, in seconds

The time is the sum of two parts. We **measured** the time to receive the
objects into a `MemoryStore`, fold them and compute the rows: the median of
five new processes, on a machine of 4 cores with nothing else running. We
**computed** the time of the network from the bytes, with the model of
`pieces_cut.rs`: 9 million bits each second, and one delay of 170 ms. For A,
we used the measured part of B, because the library cannot read a husk of a
clear text.

| Store | Today, both | Page: A | Page: B | Page: C | Open: A | Open: B | Open: C | Open: B and C |
|---|---|---|---|---|---|---|---|---|
| long, 1,000 | 0.5 | 0.2 | 0.2 | 0.3 | 0.2 | 0.3 | 0.3 | 0.2 |
| short, 1,000 | 0.5 | 0.2 | 0.2 | 0.2 | 0.3 | 0.3 | 0.3 | 0.2 |
| long, 50,000 | 17.5 | 0.4 | 0.4 | 0.8 | 4.8 | 6.0 | 4.3 | 1.5 |
| short, 50,000 | 15.4 | 0.2 | 0.2 | 0.2 | 6.2 | 5.7 | 5.1 | 1.8 |
| long, 200,000 | 71.3 | 0.3 | 0.4 | 0.8 | 19.9 | 24.3 | 17.5 | 5.7 |
| short, 200,000 | 61.3 | 0.2 | 0.2 | 0.2 | 24.7 | 22.4 | 18.7 | 6.6 |

The measured part alone, in milliseconds:

| Store | Whole store | All shapes | Page: B | Page: C | Open: C | Open: B and C |
|---|---|---|---|---|---|---|
| long, 1,000 | 23 | 17 | 5 | 6 | 5 | 4 |
| short, 1,000 | 17 | 22 | 0 | 0 | 9 | 8 |
| long, 50,000 | 1,716 | 1,874 | 57 | 46 | 322 | 347 |
| short, 50,000 | 1,792 | 1,785 | 1 | 1 | 429 | 389 |
| long, 200,000 | 9,181 | 8,056 | 53 | 57 | 1,875 | 1,520 |
| short, 200,000 | 7,436 | 6,980 | 1 | 1 | 1,767 | 1,704 |

The slowest of the five runs of one figure takes up to 65% longer than the
fastest, at 50,000 and at 200,000 objects. So this table does not separate
"whole" from "shapes".

If a device learns the hashes from the shapes and then asks for the texts, A
and B need a second trip of 170 ms. The table counts one trip, for a host
that picks the 50 texts itself.

### What stays in memory

The growth of the resident memory of the process, in MB, with the prints and
the parsed objects in a `MemoryStore`:

| Store | Whole store | All shapes | Page: B | Page: C | Open: C | Open: B and C |
|---|---|---|---|---|---|---|
| long, 1,000 | 7 | 6 | 3 | 3 | 3 | 3 |
| short, 1,000 | 7 | 6 | 1 | 1 | 4 | 3 |
| long, 50,000 | 318 | 252 | 17 | 18 | 83 | 67 |
| short, 50,000 | 295 | 240 | 1 | 1 | 96 | 77 |
| long, 200,000 | 1,248 | 988 | 12 | 15 | 318 | 251 |
| short, 200,000 | 1,175 | 958 | 1 | 1 | 359 | 291 |

The column for a page of B counts the shapes and not the 50 texts, which are
about 0.05 MB.

### What the figures say

1. **The last page needs an order and not a format.** With C it takes about
   0.8 seconds or less at each size. B saves at most 0.5 seconds more.
2. **All shapes first is not faster than the open entities whole.** Shapes are
   26% to 28% of the compressed bytes. At 50,000 and 200,000
   objects, the open entities are 24% to 33%, because 24% to 37% of the
   histories are open. A store with fewer open
   entities favours C, and a store with longer texts favours B.
3. **The cost of the processor follows the count of objects, not their
   bytes.** All shapes take about as long to receive and fold as all wholes.
   So a design that sends every shape keeps this cost, and a design that
   sends fewer objects removes it.
4. **Memory follows the count of objects too.** All shapes save about 20%.
5. **B helps the open list only together with C.** The shapes of the open
   entities alone are about a quarter of the bytes that C sends.

Each run also prints a hash of the open rows (todo, lifecycle and value) and
of the row of the last history. The hashes are equal for each set that
answers a question, so in these stores a reading of whole entities, or of
shapes, gives the rows of the full store.

## 5. The designs

### A. Husks that fill in

The keeper sends each object as its print with the text dropped, under the
name of the whole. The device replaces it when the text arrives.

- **What a program changes.** Its schema declares which clear fields can be
  dropped. Each of its readers handles an absent text.
- **What the SPEC gains.** A third form beside whole and husk, with a join on
  the form. Laws 73, 74, 77 and 78 each get a second case, so that a holder
  can tell "not yet" from "dropped" in every operation.
- **A store that exists.** Its stored bytes do not change, and its old
  objects benefit too. This is the one advantage of A over B.
- **Why not.** The device cannot check a header before it holds the text
  (section 3), so it can pull only from its keeper. A signature proves
  nothing until the text arrives. The library must also keep two states that
  look alike and have opposite merges, and a mistake between them undoes an
  erasure.

### B. A constructor that holds the hash of the text

An event holds a value such as `Text('<sha256>', <length>)`, and the text is
stored under its hash beside the objects, for example at `texts/<sha256>`.

The constructor belongs in the value of an event, and not in the envelope. An
envelope does not know which field of an event is a text, and only the schema
does. A `Slot` of the `slot` crate is already a value of this kind, so `Text`
has a precedent. A program can also do this in its own schema today, with no
change to this library.

- **What a program changes.** It adds a new event constructor with a `Text`
  field, and it writes new events with it. Each reader of the text handles a
  sum: the text, or a reference that is not held.
- **What the SPEC gains.** The constructor, the store of texts, the pair of
  section 2, and laws for it: the merge of the texts is a union, a text is
  taken only if it hashes to its name, and a reading of the shapes does not
  change when a text arrives. `verify` reports a text that is absent and does
  not count it as damage.
- **A store that exists.** Each stored object keeps its bytes and its text,
  and reads as before (law 22). Only new events have small shapes. A store
  with years of text gains nothing for those years.
- **The risk.** A store then has objects that promise bytes it may not hold.
  A backup, a sync and an `fsck` must each know about texts. The history of
  git shows the cost (below).

### C. The newest entities first, in packs

The host sends the same objects in another order: the genesis and the key
objects, then each entity as one block, the newest entity first. It cuts the
list into pieces with `pieces::cut`, and it compresses each piece. For a
program that opens on its list, the host puts the open entities before the
others.

- **What a program changes.** The host passes the order of the entities. The
  device shows its page after the first piece, and it marks the list as
  incomplete until the pull ends. While the pull runs, the device must not
  write to an entity that has not arrived: the write would have no parents,
  and it would conflict with the entity's history when that arrives.
- **What the SPEC gains.** One law about the order (section 6). No form, no
  verb and no stored byte.
- **A store that exists.** It benefits at once, for each object it holds.
- **What it does not do.** The device still takes every byte in the end, in
  the background. A single history of 50,000 objects is one block, so its
  last page needs all of it.

The words "a range of recent objects" can also mean the last 50 objects of
one history without the older ones. That set is not closed under parents. The
interior of law 40 leaves all of it out, and no head can be derived from it.
So the unit is the entity and not the object.

### D. Do nothing

At 1,000 objects, today's pull takes about half a second, and nothing is
needed. At 50,000 objects it takes 15 to 18 seconds before the first page.
The library has the parts to divide a pull, and its order prevents their use.
So we do not recommend D.

### What git and Pijul show

**git partial clone** leaves out file contents and fetches them when they are
read. Its
[design notes](https://git-scm.com/docs/partial-clone.html) describe the
problems that a store with promised objects gets:

- Fetching each missing object when a command reads it is slow, because each
  object costs a trip. git changed the commands that read many objects to
  collect the names first and to fetch them in one batch. So a reading must
  return every name that it needs, as in section 2, and must not fetch inside
  the reading.
- git must tell an object that is missing on purpose from one that is lost.
  It marks the packs that came from a remote that promises the rest. With B,
  the reference in the shape says that a text exists. It does not say who has
  it.
- A missing object needs the remote to be reachable. A device that is offline
  cannot open an old page. C ends with a full copy, so it has this limit only
  during the first pull.

The **commit graph** of git keeps the parents and the dates of the commits in
a separate file, so that a walk does not parse each commit. It is a cache:
git can delete it and compute it again. It makes the shape fast to read
without a change to the name of a commit. A cache cannot reduce what a new
device must trust, but this is the right form for a cost of the processor.

**Pijul** hashes the contents of a change apart from its actions: a hashed
change
[has the field `contents_hash`](https://docs.rs/libpijul/1.0.0-alpha.4/libpijul/change/struct.Hashed.html),
so the actions can be verified without the contents. This is design B. Pijul
had this field in the format of its changes. A store that has no such field
gets the benefit only for new objects.

### The rows of the roadmap

| Row | Effect |
|---|---|
| `lazy-content-by-hash` | Stage 1 answers its need for the last page. The row stays open for stage 2, with the condition of section 6. |
| `event-header-body-split` | No design closes it or needs it. The row is a change of the code of `TodoEvent`, which is made, and the stored bytes stay the same. B does not build on it, because B is a value in an event. |
| `quiet-pull-from-heads-record` | No effect. The row is about a pull that has nothing to send, and this note is about a first pull. |
| `ancestry-beyond-bitsets` | No effect. Ancestry is part of the shape, so its memory is the same with every shape held. While only some entities are held, C holds fewer of the sets. |

## 6. The recommendation

Build stage 1. Do not build stage 2 unless stage 1's measurement asks for it.

### Stage 1: a list in the order that the host wants

**Meaning.** The host gives a list of names that it wants, in order. The
result is the objects that the pull lacks, ordered so that each wanted name
comes as early as its parents allow. It is what the first name rests on, then
what the second name rests on less what is already listed, and so on. The
objects that no wanted name reaches come last, in the linear order.

**The one general piece.** It is a function on `Lacking`, beside `lacking`. The
newest entity first, the open entities first, and the key objects first are
three lists of wanted names, and not three functions. `Dag::closure` gives
what a name rests on, `pieces::cut` divides the result, and
`Lacking::record_with` records what a piece sent. The function works on
closures and not on entities, so it is also correct for stores in which
parents leave the entity, such as those written before 2026-10-01.

**Laws**, each a property test with a number after the last law on `main`:

1. For every history and every list of wanted names, the result is a
   permutation of `lacking`, and each prefix, joined to what the pull reaches,
   is closed under parents.
2. For each `k`, a prefix of the result is exactly the first `k` wanted names
   and what they rest on, less what the pull reaches.
3. For any prefix that holds an entity whole, with the key objects and the
   entities that its term names, the row of the entity is its row in the full
   store.
4. A pull that stops after any piece and continues with the recorded token
   ends with the objects of a pull that did not stop.

Laws 1 and 4 are about sequences, so they run once at 20,000 cases.

**The example.** `pieces_cut.rs` writes each of its threads in one burst, so
its threads never overlap. The pull request of stage 1 gives it a store whose
threads overlap.

**The five questions about a new concept.**

1. *Meaning.* It is a function from a set of objects and a list of wanted
   names to an order on the set.
2. *Already there.* The parents already hold the constraint, and the instants
   already hold the recency. The linear order of the pull does not use the
   recency. The new order does.
3. *Law.* Law 1 makes each choice of the host safe, so no choice is a special
   case.
4. *By construction.* The host gives wanted names and not a finished list, so
   it cannot produce a list that sends an object before its parents.
5. *What goes.* The change deletes no code in the library. A host that sorts
   its own list deletes that sort.

### What stage 1's measurement must show

Stage 1 repeats the measurement of section 4 with a real pull: the new order,
`pieces::cut`, gzip on each piece, and a device that applies the pieces one by
one. It reports the time until the open list is complete, on the same model of
the network.

**Build stage 2 only if both of these are true:**

1. The open list of the generated store of 50,000 objects takes more than 10
   seconds, in the long or in the short store. Section 4 predicts 4.3 and 5.1.
2. The shapes of the open entities take less than half of that time. Section 4
   predicts about a third.

We chose 10 seconds as the longest wait that a person accepts once, on a new
device, for a list that already shows its first rows. We chose 50,000 objects
because `design-table-store.md` uses that size. The choice of the size
matters: at 200,000 objects, section 4 predicts 17.5 and 18.7 seconds, which
is over the limit. So if the maintainers decide that a first open list at
200,000 objects is a case that the library serves, the answer changes, and
stage 2 is worth its cost.

If only the first condition is true, the cost is in the objects and not in the
texts, and stage 2 is the wrong tool.

### Stage 2, if it is built: a text under its own hash

A crate beside `slot` holds the `Text` value, its parser, and the type of a
text that may be absent. Its laws: the print of a `Text` parses back to it,
and a text is accepted only if it hashes to the reference. A program adopts it
with a new event constructor, and no stored object changes.

### Stage 3, if it is built: the store of texts

The replica holds the pair of section 2. Its laws: the merge is the union of
both parts, a reading of shapes does not change when a text arrives, and a
reading that needs texts names every text that it lacks. The device fetches
the names in one batch. This stage also decides how a dropped text is held,
as the set `D` of section 2, with law 73 stated for it.

**The five questions about stages 2 and 3.**

1. *Meaning.* A `Text` is the name of a text. A store of texts is a set.
2. *Already there.* The hash of a text already decides the text, so the store
   keeps no map and no list of what is missing. The missing texts are the
   names in the shapes less the names in the set.
3. *Law.* The merge of the sets is a monotone join, so texts can arrive in any
   order and more than once.
4. *By construction.* The value that a reader gets is either the text or its
   reference, so a page cannot forget the absent case.
5. *What goes.* In a program that adopts it, any rule for which texts to send
   to a new device.

### What stage 1's measurement showed

`shape_first` makes a real pull of each generated store of 50,000 objects. The
host orders the objects with `wanted_first`, cuts them between histories with
the schedule of 64 KiB doubling to 1 MiB, and writes each piece with
`gzip -6`. The device takes the pieces one by one into a `MemoryStore`. The
times add the model of the network to the measured work of the device, and
each is the median of five new processes on a machine of 4 cores.

The host gave two lists of wanted names. "Newest" names the tip of each
history, the newest history first. "Open first" names the tips of the open
histories and of the history of the last page before the others, each part
newest first.

| Store and list | Pieces | Last page, s | Open list, s | Every object, s | Open list, MB | All pieces, MB |
|---|---|---|---|---|---|---|
| long, newest | 25 | 0.85 | 14.0 | 16.1 | 15.1 | 17.9 |
| long, open first | 25 | 0.86 | 4.2 | 16.1 | 4.36 | 17.9 |
| short, newest | 51 | 0.19 | 14.5 | 14.5 | 15.6 | 15.6 |
| short, open first | 51 | 0.19 | 5.0 | 14.0 | 5.28 | 15.6 |

In the linear order, the same cut gives one piece for each store. The open
rows and the row of the last page are the rows of the full store. Ordering the
50,001 objects takes less than 11 ms.

The answers to the two conditions:

1. **No.** A program that opens on its list puts the open entities first, and
   then the open list is complete after 4.2 seconds in the long store and
   after 5.0 seconds in the short store. Both are under 10 seconds. With the
   newest entity first, it takes 14.0 and 14.5 seconds, so the order of the
   list matters.
2. **Yes, by the model of section 4.** The shapes of the open entities take
   1.5 and 1.8 seconds there, about 36% of 4.2 and 5.0 seconds. This figure is
   not a measurement of a pull, because no store holds a text by its hash.

Only the second condition is true, so we do not build stage 2.

## 7. What is not known

- The network is a model. A browser, a slow disk and a phone's processor were
  not measured.
- The distribution of the texts and the 30% of open histories are assumptions.
  If all the histories are open, C sends the whole store for the open list,
  and the shapes are about a quarter of it.
- Attachments, such as pictures, were not measured. They are much larger than
  texts. A program that puts them in events needs design B for them, at any
  size of the store.
