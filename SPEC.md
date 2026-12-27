# Prodrome — the specification

Prodrome is a temporal, content-addressed event database: event objects in a
DAG, folds that turn them into belief at a moment, and FPL, a fuzzy temporal
logic whose terms are a todo's fulfillment as a function of time. This
document is the contract; the crates in this repository are its reference
implementation. §9 lists the laws every implementation must pass, bit for bit
where this text requires it and to 1e-9 where this text gives that bound, and `conformance/*.py`
holds the vectors they are checked against.

## 1. Principles

- **Types first.** Every value below is a closed algebraic type. Invariants
  live in smart constructors that return an error; a record that exists is
  valid. Names that mean different things are different types even when they
  are all strings: `Hash`, `TodoId`, `Actor`, `Name` do not mix.
- **One evaluator.** Fulfillment is computed in one place, and every consumer
  reads numbers it produced.
- **Order is causal, time is data.** Events are ordered by the DAG. The `at` a
  writer stamped is read by the folds as data and never affects a merge.
- **Decoration, not evaluation.** An explanation or a rendering is an
  annotation of the core's structures, the same shape with a value at each
  node, never a second reading of the semantics.
- **Add kinds, never change shipped fields.** A stored constructor's fields
  are frozen; `""` means absent on shipped string fields; evolution is a new
  constructor.

## 2. Values and the literal grammar

Every stored object is one expression of a small Python-literal grammar,
printed canonically and parsed strictly. Printing is total and deterministic:
equal values print byte-identically.

- `None`, `True`, `False`.
- Integers: decimal, optional leading `-`.
- Floats: Python `repr`, the shortest string that round-trips, and of the
  shortest ones the nearest to the number; integral values carry `.0`;
  exponent form when the decimal exponent is `< -4` or `>= 16`;
  `inf` and `nan` are not storable.
- Strings: Python `repr`: single quotes unless the text contains `'` and no
  `"`; escapes `\\`, the delimiter, `\n`, `\r`, `\t`; other non-printable
  characters as `\xNN`, `\uNNNN`, `\UNNNNNNNN`; printable non-ASCII as
  itself. The printable set is defined below.
- `datetime(Y, M, D, h, m, s)`, with a seventh microsecond argument only when
  non-zero; naive local time.
- `timedelta(days=…, seconds=…, microseconds=…)`, only the non-zero parts, in
  that order; `timedelta()` for zero.
- Tuples: `(a, b)`, `(a,)`, `()`.
- Constructor calls `Name(field=value, …)`: every field, in declared order,
  keyword form. The admitted names are the vocabulary of §3, §4 and §7 plus
  `datetime` and `timedelta`. §4's half is the core's kinds UNION the host
  payload's — its record kind and the constructors that kind's fields nest —
  so the whitelist is a union and is still a whitelist; where the two would
  name the same constructor, the core's wins and the host's is unreachable.

**The printable set.** The General_Category values of Unicode 16.0.0
decide which characters print as themselves. A character is printable when
its category is not Cc, Cf, Cs, Co, Cn, Zl, Zp or Zs, and SPACE (U+0020) is
printable too. These are the categories that CPython's `str.isprintable`
refuses. The Unicode version is part of this specification, and it never
changes. So the print of a string is a function of the text alone, in every
implementation and every build, and an object keeps its name. A
character that a later version of Unicode assigns is unassigned (Cn) in
16.0.0, so it prints as an escape. The parser
reads the escape back to the same character, so the print loses nothing.
The set holds 154,810 characters in 736 ranges. Write each range as one
line, `FIRST..LAST` and a newline, with each code point in uppercase hex
of at least four digits, as in `0020..007E`. The SHA-256 of these lines,
in order, is
`b428bdfd5ffc52d306a2642112ab0f61bfd99eabef85e4d1a4f37ede2cc48595`. An
implementation can take the set from any source, such as the Unicode data
that it links, if it checks that the set has this digest.

This rule is a clarification, and it changes the name of no valid object.
Before the rule, the reference implementation took the set from the crate
`unicode-general-category` at any version 1.x. Versions 1.0.0 and 1.1.0,
the only ones published, hold the data of Unicode 16.0.0, and law 67 checks
that the set above is the set of that data for every character.

Parsing admits exactly this grammar: no names, operators, comprehensions or
attribute access. The arguments of a call can come in more ways than the
print writes them. Arguments without a name come first and fill the
declared fields in order, and named arguments come in any order. A field
given twice, a field that the constructor does not have, and a field left
out are refused, but a field with a default (§4, §7) can be left out.
An integer is read as a float in a float field of a term, and in no other
float field. A call dispatches to its smart constructor, whose error is
the parse error. Anything else is a refusal, never a crash; the parser is
fuzzed.

A literal nests at most 128 levels. The outermost expression is at level 0,
and each argument of a call and each member of a tuple is one level below
the call or the tuple that holds it. The parser refuses an expression below
level 128, so a parser that reads by recursion needs a bounded stack. This
sentence states what the reference parser does, and it changes no object.

**The vector vocabulary.** `conformance/*.py` — the evidence §9 is checked
against — is one expression of THIS grammar, printed by this printer and read
by this parser, against a SECOND whitelist that is disjoint from a store's:
`Folds`, `Dags`, `Fpl`, `Axis`, `Series`, `View`, `Links`, `Recurs`,
`Changes`, `Husks`, `Hashes`, `Loops`, `Expansions`, `Defines`, `Snapshots`,
`Findings`, `Contents`, `DeclaredTerms`, `EffectsVectors`, `EntryVectors`;
`FoldCase`, `DagCase`, `FplCase`, `AxisCase`,
`SeriesCase`, `ViewCase`, `LinkCase`, `RecurCase`, `ChangeCase`, `HuskCase`,
`HashCase`, `LoopCase`, `LoopStore`, `LoopEvent`, `LoopReading`, `LoopRow`,
`BodyCase`, `CallCase`, `DefineCase`, `SnapshotCase`, `FindingCase`,
`ContentCase`, `DeclaredCase`, `EffectPrint`, `EffectFold`, `EffectWrite`, `EntryPrint`,
`EntryFold`, `EntryWrite`;
`Bound`, `Open`, `Spec`, `Content`, `Object`, `Parents`, `Conflict`, `RowConflict`, `Stretch`, `LoopPath`, `LoopStep`, `Step`, `Price`, `Sample`,
`Wrote`, `Priced`, `Named`,
`File`, `Bytes`, `Directory`, `Found`,
`Knot`, `Asked`, `Row`, `Layer`, `Normal`; and, for an explanation's
decoration, `Node`, `NoteEntry`, `One`, `Many`, `Maps`, `Fields`, `Pair`. A
STORE's parse admits none of these and a VECTOR's parse admits none of §4's
or §7's: two vocabularies, one grammar, one parser, and neither can widen the
other.

Inside a vector, every stored object, event and term is a STRING holding its
canonical print — never a nested literal — because those exact bytes are what
the vector is evidence of (§9.1). Instants are `datetime(...)`; the mappings a
vector needs (by todo id, by object name) are tuples of a named constructor,
since this grammar has tuples and no mapping.

## 3. Objects and the DAG

- An **object** is one of eight constructors.
  - `Genesis(label, nonce)` begins a prodrome. `label` is the host's name for
    it and `nonce` is 32 lowercase hex characters drawn once, so two
    prodromes a host labels alike are two. It has no parents and no event,
    its name is the prodrome's identity, and every object that names it
    rests on it.
  - `Change(genesis, deps, event)` is an event, named by its prodrome and by
    the writes it supersedes. `deps` are object names, sorted, distinct and
    possibly empty; `event` is required, since a change without one would be
    a merge and there are none.
  - `Snapshot(genesis, tips, previous)` attests a state of one prodrome.
    `tips` are sorted, distinct and non-empty, and `previous` is a snapshot's
    name or `''`.
  - `Sealed(prev, event)` and `Woven(parents, event)` are the LEGACY
    envelopes, read forever: `append` writes neither, and `merge` writes a
    `Woven` only over a legacy store's tips. A `Sealed` has one parent,
    `prev == ""` at a legacy root; a `Woven` has two or more, sorted and
    distinct, and its `event` may be `None`: a merge is structure.
  - `Signed(object, key, signature)` is a DETACHED signature: `key`, an
    Ed25519 public key as 64 lowercase hex (a point of the curve), signs the
    object named `object`, and `signature` is the signature's 64 bytes as
    128 lowercase hex. What is signed is the UTF-8 bytes `prodrome object `
    followed by `object`, so a signature covers an object's name and through
    it every byte of the object, its genesis and deps included, and the
    signed object's bytes and name never change: an object gains signatures
    at any time, from any number of keys. A signature `R ‖ s` VERIFIES under
    the key `A` when `s` is below the group order, neither point has a small
    order, and the bytes `R` are the encoding of `sB − SHA-512(R ‖ A ‖
    message)·A`, with no cofactor. So a second encoding of the point `R` is
    refused, and one of `A` is not.
    A key also signs bytes that are no object, under another word. The
    signed bytes of a report (§3, "An exchange") are `prodrome report `, the
    key of its reader, a space and the report's print. Those of an
    application's own bytes are `prodrome bytes ` and the bytes. No two of the
    three words begin alike, so a signature of one kind verifies as no other
    (law 275).
    A program that does not hold a key can have its holder sign. An UNSIGNED
    print is the text that the key signs, and the text of the signed print
    before and after the signature. A reader of these three texts refuses a
    first text that begins with neither the word of an object nor the word of
    a report (law 286).
    Signing is deterministic, as RFC 8032 says, so one key signing one object
    writes one `Signed`, byte for byte, however often it signs. A holder that
    signs with a random value gives another signature that verifies, and so
    another `Signed` with another name. Its prodrome is its
    object's, which is why it names no genesis.
  - `KeyAdded(genesis, actor, key)` registers `key` for `actor` in the
    prodrome `genesis`. It rests on its genesis alone, so registering a key
    twice is one object and a key may sign before it is registered (a device
    signs what it wrote offline and is registered when next seen).
  - `KeyRevoked(genesis, deps, actor, key)` revokes `key` for `actor` in
    `genesis`, except for the signatures beneath it: `deps` are object
    names, sorted, distinct and possibly empty, and name what its writer
    stands behind, as a change's deps name what its writer saw (§5 reads
    it).

  WHAT AN OBJECT RESTS ON, `parents_of`, is the edges it names and the
  genesis it names, sorted and distinct: a `Change`'s `deps` and `genesis`,
  a `Snapshot`'s `tips`, a non-empty `previous` and `genesis`, a
  `KeyRevoked`'s `deps` and `genesis`, a `KeyAdded`'s `genesis`, a
  `Sealed`'s `prev` (none at a root), a `Woven`'s `parents`, a `Signed`'s
  `object`, and nothing for a `Genesis`. A change rests on its genesis as on
  its deps: an object names its genesis because it is in that prodrome, and
  cannot be held without it. This is the causal order, and every rule below
  that reads parents reads these and nothing else: the tips, the
  linearisation, `ancestors`, the interior, `verify`'s missing parent, and
  `adopt`'s and `receive`'s parents-first walk. So a genesis is beneath
  everything begun from it, and a head only of a prodrome that holds
  nothing else. (Before 2026-10-04 `parents_of` left out the genesis, so
  every prodrome's heads held its genesis and the linearisation could put a
  change before it; no stored object's bytes or reading changed with it.)
- An object's **name** is `sha256(utf8(print(object)))` in lowercase hex.
  The file `objects/<name>.py` holds exactly that print, or, for a
  `Change` whose sealed parts were dropped, its husk (below), and a loader
  re-hashes the bytes before parsing them. `event_id(e) =
  sha256(utf8(print(e)))` names an EVENT apart from where it was written; it
  is never stored.
- **Every object has exactly one genesis.** A `Change`, a `Snapshot`, a
  `KeyAdded` or a `KeyRevoked` names it; a `Genesis` is its own; a `Signed`'s
  is its object's. A `Sealed("", …)` is a legacy root and serves as a genesis:
  every legacy object, and every object that names a legacy root, is in one
  prodrome, whose genesis is the least legacy root by name. No `deps`
  or snapshot edge crosses geneses. So a store may hold several prodromes, a
  union of two stores of different geneses is DISJOINT, and every fold,
  register and entry factors into per-genesis ones, a todo keyed by
  `(genesis, todo)` (§6). A `Change` that names a legacy root may depend
  on legacy writes, whose global ancestry overstates what it depends on;
  that is safe, since a later write can only settle more than the chain
  says, never less.
- **One history or several.** A *history* is the objects of one prodrome. The
  handle of a replica (the value that a program opens, for a store on disk, a
  store in memory or an overlay) states how many histories the replica holds.
  - A handle that names no genesis states ONE history, and it writes into
    that history. A receipt that begins a second one is refused, and nothing
    is taken: `receive`, and so `put`, `accept`, `sync`, `adopt` and an
    overlay's flush, answers an error, and `admit` answers
    `Why::SecondHistory`. Both name the two geneses. Where two histories
    reach an empty replica in one receipt, it is refused too. A second legacy
    root begins no second history, because every legacy object is in one
    prodrome.
  - An object that waits is held (a genesis whose group is not complete, or
    an object whose genesis is missing). So its history is the one history of
    the replica, and `init` is refused. The replica takes the missing objects
    of that history.
  - A handle that `in_genesis(genesis)` gives states SEVERAL histories, and it
    writes into the one of `genesis`. It receives every history. A write is
    refused until `genesis` arrives, and `init` is refused, because a new
    genesis is never the named one.
  - An empty replica takes the first history that arrives. An append into an
    empty replica is refused, and the refusal says that a copy receives the
    objects of the other store first.
  - The handle decides about receipts only. `Dag::grow` on a DAG that no
    store holds is the union (law 35), and it refuses no history. A union of
    the files of two stores, a `git merge` among them, can also give one
    store two histories. A handle that names no genesis then reads the
    union, takes more objects of the histories held, refuses one more
    history, and refuses a write.
  - An overlay follows its own handle, and its flush follows the handle of its
    base. So an overlay over an empty base can begin a history. Where the
    base then receives another history, the overlay reads both, and its
    append and its flush are refused. No object is lost: `accept` from the
    overlay gives its objects to another replica.
  Law 284.
- **A write is durable.** Every file the store writes goes to a randomly
  named temp file in the directory it is written to, created exclusively
  (never a fixed `<name>.tmp`, which two writers of one object would
  share), and is synced to disk before it is renamed into place; the
  directory is then synced, once after a batch of placements (one append,
  one adoption). In a batch, every temp file is written before the first
  is renamed. The store makes them durable in one of two ways (law 83).
  It takes one `syncfs` of the file system where the batch holds 256
  prints or more, the kernel is Linux 5.8 or later (read by `uname`), and
  the file system (read by `fstatfs`) is ext2, ext3, ext4, XFS, btrfs or
  ZFS. It opens the handle that it syncs through before it writes the
  first byte, so the sync reports every error of writeback since, which may
  be another program's write; then the batch is not placed. Everywhere
  else (a smaller batch, an earlier kernel, FUSE, overlayfs, any other
  file system) it syncs each temp as it writes it. A staging or a sync
  that fails removes the temps it made. A stop of a batch can leave a temp
  for each object that was not yet renamed. Every temp is written under
  the lock, and a hold that was killed, or in which a write failed, keeps
  no mark of the last hold, so the next hold of the lock (a write,
  `decide`, `record_heads()` or `fsck`) lists `objects/`, also in a store
  opened as alone, and removes each temp it finds in `objects/` and in
  the root, with no sync, and leaves every other entry; an entry named
  like a temp that cannot be removed stays, and `verify` reports it (law
  82). A directory the store makes (the root, `objects/`,
  `quarantine/`) is synced into its parent before anything is written into
  it, and a move into `quarantine/` syncs both directories. So a crash
  leaves either no file or the whole one, never an empty file under the name
  of an object, and at worst temps that `verify` reports until
  the next hold.
- **A name appears after its content.** A reader of a store's files
  learns a name by listing `objects/`, `groups/` or the root, or by reading
  the tips of the record of heads. The store writes each of its files
  under a name in one order, and every writer of such a name uses it: a
  batch of placements into `objects/`, a husk that replaces an object, the
  record of a group, `.gitattributes` and `.gitignore`. The order is
  these four steps. Every file is written to a temp file in its directory.
  The bytes of every temp file are made durable. Each temp file is renamed
  to its name, in the order of the batch. The directory is synced. A name
  therefore never appears before its file is whole, and a stop between two
  steps leaves temp files and whole files under their names (law 138).
  - The record of heads is written after the last sync of a directory of
    its hold, so every tip that it names is whole and durable when the
    record is complete. A record that a reader finds cut short is no
    record (laws 61 and 65). The mark `.writes` names no file.
  - The record of a group is the one name that appears before the files
    that it names: it lists the members that the writer has not yet placed.
    A reader takes it as a declaration, and holds back each member until
    it holds every member (§3, "A group"). No tip, no history and no
    record of heads names a member before every member is placed.
  - A program that changes `objects/` by another door (a checkout, a copy
    of files) is outside this order. Law 62 and `verify` say what a store
    reads then.
- **A store reads the largest down-set it holds.** A history is a set of
  objects closed under parents, and a store's files need not be one: an
  object set aside (`quarantine`) or not yet arrived leaves what rests on
  it naming a parent the store lacks. The store's HISTORY is the INTERIOR
  of its objects, every object whose ancestors are all held; every read
  (the objects, the fold, `tips()`, an append's deps) reads it and nothing
  else. An object outside it is held, verified, and waits: no read sees it
  until what it rests on arrives, and then it joins as any arrival does.
  The interior is never more than the objects, idempotent and monotone, so
  it is a function of the object set (law 40); of a store closed under
  parents it is the store. A store that holds the record of a group also
  holds back the members of the group until it holds every member (see "A
  group" below, law 134).
- **A husk** is a stored form of a `Change` whose event holds SEALED
  PARTS: parts that a schema seals under named keys, so that only a holder
  of the key opens one. The husk is the canonical print of the change with
  each sealed part replaced by its DROPPED form, which names the key and
  holds nothing a key opens. The store keeps the husk under the name of
  the whole change, and the husk does not hash to that name. A schema has
  husks when it declares them (`Husking`, `Schema::husk` and `Schema::filled`);
  at every other schema a print that does not hash to its name is tampered, as above.
  - A loader hashes the bytes once. Bytes that hash to the name are the
    whole. Other bytes are read as a husk at the schema's husk vocabulary,
    which has the dropped forms and no sealed form, but only where the
    bytes come from their KEEPER OF RECORD (below). A husk holds at least
    one dropped part and no sealed part, its fields are a `Change`'s, and
    its bytes are exactly the canonical print of the object they parse
    to: a comment, a space or a field out of order is no husk (law 78).
    Bytes that do not read as a husk are tampered (`conformance/husk.py`).
  - WHOSE WORD A REPLICA TAKES is the receiver's decision, and no
    schema's. A whole proves itself, and a husk does not, so a replica
    takes a husk only from a party that its caller names as its keeper of
    record. Every door that takes prints from another party takes the
    sender as one argument, `Sender::Keeper` or `Sender::Stranger`:
    `receive`, `accept`, `sync`, `adopt`, `adopt_objects` and
    `Dag::from_prints`. From a stranger a print that does not hash to its
    name is tampered, as at a schema without husks, and the receipt takes
    nothing. An overlay's flush gives its base its own objects as their
    keeper. A replica in a page reads the objects that the page sends it
    as a stranger's texts, and computes the name of each (law 263),
    unless the page names itself their keeper
    (`fromKeeper`): the module cannot know where the page got the bytes,
    and the page can. It reads its own history, when it writes, as its
    keeper's, and a husk's row in its `verify` says `husk: true`. Its
    first write receives its history from the prints that the page sent,
    as they were sent, and never from a new print of an object that it
    read: a schema's reader can keep less than the print holds, and then
    the new print has another hash (law 209).
  - THE DIRECTORY IS ITS OWN KEEPER'S WORD. A store reads every file of
    `objects/` as their keeper, so the party that writes a file there
    speaks as keeper: the store itself, or a program that puts files there
    by another door (a version-control checkout or merge, a copy; see
    "The record of heads" below). A husk put there under a name that a
    true `Signed` covers is vouched for and binds under the policy that
    requires signatures, `verify` reports no finding for it, and `fsck`
    leaves it, on the word of whoever wrote the file. So a keeper that
    lies can make any clear fields bind under a real signature. A host
    that brings objects in by another door, and does not take that door's
    word, asks the store which names it holds as husks (`Dag::husks`) and
    how the proof stands for each (`Proof::standing`), and sets aside or
    replaces what it does not take.
  - A husk reads as the object that it prints. For a holder that keeps no
    key, a sealed part reads as the name of its key, so a husk reads as
    its whole. The dropped form keeps every clear field: the key, the
    instant, the actor and the registers written. So the fold reads the
    husk where it read the whole (law 71).
  - WHAT A HOLDER OF A HUSK HAS VERIFIED OF ITS NAME: it holds nothing that
    a key opens; and its parents are in the history, which a store checks
    for a husk as for a whole, so a husk whose parents are absent waits
    outside the history. WHAT IT HAS NOT VERIFIED: that the name is the
    hash of the whole, since SHA-256 cannot be recomputed without the
    dropped bytes. Each verified object that names the husk as a parent
    binds the name, and a husk that no such object names is bound by its
    maker's word alone. The clear fields are its maker's word too: the
    holder that dropped the parts from a whole it had verified, or the
    keeper of record that a holder received the husk from.
  - `husk(names)` replaces each named object that the history holds whole,
    as a `Change` whose event holds a sealed part, with its husk, made from
    the whole that the look under the store's lock verified. It passes over
    every other name. Each file is replaced as an object is placed: the
    husk is written to a temp file and synced, and the temp is renamed over
    the whole; `objects/` is synced once after the last rename. A stop at
    any step leaves the whole or the husk under the name (law 75). The
    husk rests on what the whole rests on, so the heads, the order and the
    record of heads do not change, and the record is not removed (law
    72). The caller decides which names to husk, because only the caller
    knows which keys are destroyed.
  - A replica never takes back a sealed part that it dropped or took
    dropped (law 73). `receive` stops at every name that the history
    holds, whole or husk, so a whole offered for a husked name is never
    read, and a receipt never replaces a print that a replica keeps
    outside its history. An append that decides a change under a name that
    the history holds as a husk writes nothing. An overlay answers its
    base's print where both keep a name, so a husk in the base hides a
    whole in the overlay's own layer.
  - A replica's `kept(name)` answers the print that it keeps under a name,
    the whole or the husk, and `accept` sends `kept`. `print(name)`
    answers only bytes whose hash is the name, and nothing for a husk. A
    replica takes a husk for a name that it does not hold from its keeper
    of record, which holds no more of the name, and refuses it from any
    other party. A frontier's answer sends a husked object as its husk
    (law 74).
  - A SIGNATURE PROVES A WHOLE AND VOUCHES FOR A HUSK. A `Signed` covers a
    name, and proves the bytes that hash to it (§5). Where a signature
    would prove the whole, it VOUCHES for the husk held under the name:
    the husk stands on its maker's word, and on the signature that its
    maker verified over the whole. No signature proves a husk. Since a
    replica takes a husk only from its keeper, no receipt from another
    party makes an object proven or vouched for whose bytes the receiver
    did not hash to its name (law 77).
  - A SIGNER SIGNS ONLY BYTES IT HAS HASHED. A husk's clear fields are not
    bound to its name: whoever hands a holder a husk under a name may have
    written another whole under it, and a signature of the name proves
    that whole on every replica that holds it. So a holder signs an object
    only where it holds it whole in its history (`Secret::sign_whole`),
    and refuses a name it holds as a husk or not at all (law 80).
  - `verify` reports no finding for a husk as a husk, and does not count
    husks: `Dag::husks` names them. It reports a husk as it reports a
    whole for what the husk says: a broken chain where a parent is absent,
    and `Unsigned` where its actor has a key and no signature vouches for
    it. A print that holds a sealed part, or no
    dropped part, under a name that it does not hash to, is tampered, and
    `fsck` sets it aside.
- **A sealed slot** is a part of an event that holds content sealed under
  one key (the crate `prodrome-slot`). A schema puts slots in its events,
  and is a schema with husks (above) whose sealed parts are its slots and
  whose `Seal` is the name of a key. `docs/design-sealed-slots.md` gives
  the reasons for each choice below.
  - A slot prints as `SealedSlot(key, nonce, box)` or as
    `DroppedSlot(key)`. `key` is the name of the key, 64 lowercase hex.
    `nonce` is 24 bytes, and `box` is the cipher text and its tag of 16
    bytes, each as lowercase hex. A schema's vocabulary for wholes admits
    `SealedSlot`, and its vocabulary for husks admits `DroppedSlot`. A
    husk drops each sealed slot to `DroppedSlot` with the same key.
  - A KEY is 32 bytes, its SECRET, that the host draws. Its name is
    `sha256("prodrome slot name " || secret)`, and its cipher key is
    `sha256("prodrome slot cipher " || secret)`. The cipher is
    XChaCha20-Poly1305 with the nonce of the slot and the associated data
    `"prodrome slot " || name`. The host draws a nonce for each seal. The
    core draws no random bits, and reads no clock.
  - A KEYRING is the set of keys that one holder keeps, each with its end,
    an instant that the host gives. A key that the keyring holds is in one
    of three states at an instant `at`: LIVE where `at` is before its end,
    EXPIRED at or after its end, and DESTROYED after `destroy`. A live key
    seals and opens. An expired key opens and seals nothing. A destroyed
    key has no secret and opens nothing. The keyring refuses to keep a
    name that it holds or destroyed, so a destroyed key never comes back
    (law 143).
  - A READ of a slot answers its content where the keyring keeps its key,
    live or expired, and the slot is sealed. It answers the name of the key
    where the key is destroyed, where the keyring never held it, or where
    the slot is dropped, as a holder with no key reads a husk (law 71). A
    box that does not authenticate under a kept key is an error (law 142).
  - A RESEAL opens a slot with one key and seals its content under a live
    key, with a new nonce. A program writes the resealed slot in a new
    change. The change that holds the old slot stays, under its name, and
    its slot stays sealed under the old key until an erasure (law 144).
  - An ERASURE of a key (`erase`) destroys the key in the keyring first.
    Then it husks each change that the history holds whole, that holds a
    slot sealed under the key, and whose every slot is sealed under a key
    that the keyring does not keep, as `husk(names)` does. A change with a
    slot under a kept key stays whole, because a husk drops every sealed
    part. The history keeps every name, and `verify` stays clean (law 143).
    A register reads the key of a slot and not its content, so the store
    folds as it folded before the erasure (law 145).
  - An erasure is the holder's own. Each replica keeps its own copy of a
    box, and a box is unreadable on every replica exactly when every holder
    of its key has destroyed the key. The library moves no key between
    holders.
- **A run of appends** (`append_all`) decides each event as an append does,
  over one look and over the changes decided before it, and places every
  new object at the end, with one directory sync. A run writes the objects
  that one append after another writes (law 76). A run stops at the first
  event that is refused, and places the changes decided before it. An
  append, a write of a `Genesis`, a `Snapshot` or a merge, and the
  placement of a receipt are each a run. Each change of a run is admitted
  to the store's memory as it is decided, so that the next event sees it.
  A placement that fails leaves the memory as a cold read of the files:
  the run's objects are forgotten, and the files are looked at again,
  since those renamed before the failure are in the store (law 79).
- **A read is total; a write is not.** A file of `objects/` that is no
  object (it fails its hash and is no husk, it is not text, it does not
  parse at the schema the store is opened at) is held as UNREAD, with why, beside the
  objects, and read again at every look. What rests on it waits, as on an
  object not arrived, so every read answers the history of what verifies,
  and what it leaves out is named as a replica's reading names it (law 44):
  every name held or rested on that is no object, why, and the objects
  above it. A store and a replica holding the same files read the same
  (law 45). A WRITE refuses while anything is unread (every append, merge,
  snapshot and adoption, and the coordinated decision they begin with),
  naming the file: a write names the store's heads, and an unread file may
  be one, so a reading may leave a file out but a decision may not guess
  what it held.
- **Tips are derived.** `tips()` is the set of objects of the history no
  object names as a parent: a function of the object set alone, in any
  order it is listed. A
  store on disk is its `objects/` and its `groups/` (the records of
  groups, "A group" below) and nothing else, for every value that a
  decision or `tips()` reads (the record of heads below is derived from
  them), so two copies that each
  only added objects and records are merged by uniting the files — a `git merge` of two
  clones is this union and cannot conflict. A store under git needs
  `objects/** -text -diff` in the `.gitattributes` that governs it, so that
  no line-ending conversion or text merge rewrites the bytes a name is the
  hash of: a write to a store whose root holds no `.gitattributes` first
  writes one, durably, marking `objects/**` and `quarantine/**` `-text
  -diff`, and never rewrites one that is there. A store written before 0.9 also holds `HEAD` (one tip) and
  `refs/` (one file per head while there were several); nothing reads them,
  the objects derive exactly what they named (§9.17), and `verify` reports
  them as leftovers to delete.
- **The record of heads.** A store on disk also keeps `root/.heads`, a file
  derived from its objects and local to one machine. The record holds
  `Heads(count=<n>, tips=(<names>))`: the canonical print (§2) of the tips
  of the history and the count of its objects, with the tips in name order
  and no newline after the print. `heads()` reads the record, and one
  `stat` for each recorded tip, in place of a listing of `objects/`. It
  serves the record when the record parses as exactly that print and every
  recorded tip's file is present. Otherwise it derives the heads as
  `tips()` does. `tips()` and every decision derive, and no decision reads
  the record. `Dag::heads()` derives the same heads from a DAG: the tips of
  its history and the count of its objects (law 65). A host that places
  its own files, and keeps the record by the steps below, derives the
  record with `Dag::heads()` from the history that it has read.
  - A holder of the store's lock removes the record, and syncs the root,
    before it places or moves any object. It syncs the root also when the
    record is already absent. If the removal fails, the write fails before
    it changes `objects/`. When the holder lets the lock go, it writes the
    record of the heads that it holds: it unlinks any record that is there,
    creates the file anew and writes it, with no temp file and no sync. A
    record that is lost or cut short at any byte does not parse, and no
    record is written over another, so a power loss cannot mix two.
    It writes the record once for each hold of the lock, also after several
    appends. A hold whose placement failed writes no record. A hold that
    placed nothing rewrites the record only when it differs from the
    derived heads. If the final write fails, the write still succeeds, and
    the record is absent. So no stop of a write of the store, by a killed
    process or by a power loss, leaves a served record that is not the
    derived heads (law 61).
  - Before the store first writes the record into a root that holds no
    `.gitignore`, it writes one, durably, with the lines `/.heads` and
    `/.writes`, and it never rewrites a `.gitignore` that is there. A host
    that keeps its own `.gitignore` adds both lines to it. Two clones never
    share a record.
  - A program that changes `objects/` without the store uses a door that
    the store does not own: a union or a copy of object files, a same-name
    move of files from a staging store, a version-control merge or
    checkout of the directory, or an older binary that writes no record.
    After such a door, the record can be older than the objects, and a
    handle that has read the store reads the history that it read (see
    "The mark of the last hold" below). The one remedy is a hold that
    lists `objects/`: a host calls `record_heads()`, which lists in every
    store, derives and records the heads, and writes a fresh mark, so that
    every handle lists at its next read. (In a store opened as shared,
    every hold lists; in a store opened as alone, a decision does not.) Until then, readers of `heads()` see the last
    recorded history, and `verify` reports the record as stale. Such a
    door also speaks as the store's keeper for every husk it brings (§3,
    "A husk"): a host that does not take its word asks `Dag::husks` and
    `Proof::standing` which objects stand on it. `verify`
    takes no lock, so it reads the record before its look at the objects
    and after it, and reports a stale record only when both reads found
    the same record. Deleting `.heads` loses nothing, since the next hold
    records it again, but it is no remedy: `heads()` then derives from a
    listing, while `tips()` and the other reads of a warm handle still read
    what the handle read. So after such a door a host calls
    `record_heads()`.
- **The frontier of an entity.** A program labels each object that it
  holds with an entity, for example the prodrome that the object is in.
  `Rests` is an index of what rests on what. A program calls
  `hold(entity, name, rests_on)` for an object that it holds, and
  `forget(name)` for an object that it no longer holds. `Rests` keeps, for
  each entity, a `Frontier`. Let `H` be the names held under any entity.
  The frontier of an entity is `Lacks` of the names that a held object of
  the entity rests on and that are not in `H`, where there are any. Where
  there are none, it is `Heads` of the held objects of the entity that no
  object of `H` rests on. An entity that holds no object has `Heads` with
  no name. So an entity has heads only where everything that its held
  objects rest on is held, and a program that reads a frontier cannot
  take heads that stand on a missing name. `hold` and `forget` read the
  names that the one object rests on and the held objects that rest on it,
  and no other object of the entity. A name that is held is held once.
  The frontier depends only on the objects held, and not on the order of
  the holds and forgets (law 139). The tips of a store's memory are the
  heads that `Rests` keeps over the objects of its history, and they equal
  `Dag::tips()` of the history.
- **The manifest.** A store on disk can keep `root/index.json`, a file
  that lists the name of every object that `objects/` holds. A host that
  cannot list a directory, such as a static file host, serves the file, so
  that a program that reads the store from the host knows which files to
  fetch. The file is one JSON array of strings. Each string is the name of
  an object: 64 lowercase hex digits. The array is sorted in the order of
  the names and holds each name once. `manifest()` (the command `prodrome
  manifest`) writes the file, under the store's lock, as the array with no
  space, then a newline: `["<name>","<name>"]`, or `[]` for a store with no
  object. It lists exactly the files of `objects/` that are named
  `<name>.py` for a well-formed name, whether or not their bytes hash to
  their name, because the host serves each such file. It writes the file as
  one durable write, so a reader finds the old file or the new one. No
  write of the store changes the file, so it lists the objects that
  `objects/` held when `manifest()` last ran. A reader reads the names as a
  set, and the order and the repeats of the array carry no meaning. The
  manifest is no object and no read depends on it: a store with no manifest
  reads and verifies as it does without this paragraph (law 141).
- **The mark of the last hold.** A store on disk also keeps
  `root/.writes`, a file local to one machine that holds a mark: 32
  lowercase hex digits of fresh random bits, with no newline. Every hold
  of the lock (each write, `decide`, `record_heads()` and `fsck`) removes
  the file when it takes the lock, with no sync, and writes a fresh mark
  when it lets the lock go; a hold that refuses before its end leaves no
  file. A file that is absent, cut short or not exactly that print holds
  no mark. A mark is compared for equality alone, and no hold writes a
  mark that a hold wrote before, so a file put back to an older mark is a
  door like any other, which the next hold ends. A handle keeps the mark
  that it read before its last listing of `objects/`, or that its own hold
  wrote, with its memory: a memory that a panic empties keeps no mark. A
  hold whose placement failed, and whose look after the failure failed
  too, keeps no mark. A read of the history (`held()`, `tips()`, `dag()`,
  `folded()`) reads the file, and lists `objects/` only when it holds no
  mark or another mark than the one the handle keeps. So a read sees every
  write of the store at once, and a change by a door that the store does
  not own at the first read after the next hold of the lock that lists. A
  fresh handle, `verify`, `record_heads()`, `fsck`, `heads()` where it does
  not serve the record, and every hold of a store opened as shared always
  list; a decision of a store opened as alone lists only where its mark is
  not the file's ("The doors a store has" below). A hold in which a write
  failed keeps no mark, and every mark is drawn from the system's random
  source, so two processes forked from one parent draw different marks.
  - Every process that writes a store runs a version that writes the
    mark: an older binary holds the lock and writes no mark, so its writes
    are a door to the handles of a newer one. A store never rewrites a
    `.gitignore` that is there, so the host of a store written before the
    mark adds the line `/.writes` to the store's `.gitignore`. `verify`
    reports each of `.heads` and `.writes` that is there and that the
    store's `.gitignore` does not name as its own line
    (`Finding::Unignored`, law 81). A tracked mark carries no harm, since a
    mark put back is a door that the next hold ends, but it is local to one
    machine and does not belong in a repository.
- **The doors a store has.** The program that opens a store on disk says
  who may change its `objects/` (`EventStore::with_doors`, `Doors`). It
  decides one thing, what a decision (`decide` and every write) reads:
  - `Doors::Shared`, the default: other programs may change `objects/` (a
    `git merge`, a copy of files, a second binary of another version), so
    a decision lists `objects/` and reads every door.
  - `Doors::Alone`: nothing but this library, under this store's lock,
    writes `objects/`. A decision reads as a read does: the mark of the
    last hold, and a listing only where the mark is not the one its handle
    keeps. For such a store, every law of a store of record holds over any
    script with no door (law 84).
  - A door that a store opened as alone said it lacks is found and loses
    nothing (law 85). An object that arrives by it is not read as history
    by a handle that has read the store, also under that handle's own
    holds, until a handle that lists (a fresh handle, or `record_heads()`)
    holds the lock. Until then, `verify` reports the record of heads as
    stale (`Finding::StaleHeads`), and a fresh handle reads the object.
  - The choice changes no stored byte, so a store moves between the two by
    being opened the other way (law 86).
- **`init(label)`** writes a prodrome's `Genesis`, once. A copy of a store
  does not call it: the genesis arrives with the objects of the other store.
- **Appending writes a `Change`**, never a `Woven`, into the writer's
  genesis; a store of several geneses is written through a handle that
  names one.
  - If the genesis holds an object whose event prints byte-identically to
    `event`, `append(event)` writes nothing and answers the first such
    object in the linearisation, even one since superseded. Appending is
    IDEMPOTENT: replaying a delivery whose claim was overridden brings
    nothing back, and a host that means to assert it again, having seen the
    override, says something new — a new `at`, a new note.
  - Otherwise it writes `Change(genesis, deps, event)`. `deps` are the
    HEADS of `event`'s entity in the writer's genesis: every object the
    writer holds whose event names that entity, in any register or none,
    that no other such object descends from. They are an antichain, and
    what the writer SAW of the entity, as a git commit's parents are what
    its author had. Each register's frontier is beneath them, so a write
    still supersedes what it supersedes (§6.6), and nothing else. The heads
    are read STRUCTURALLY: under the policy where everything binds, and at
    no moment, because a name records what its writer held and never a
    reader's policy or moment. The first write to an entity has `deps` of
    `()`. (Before 2026-10-01 `deps` were only the frontiers of the
    registers `event` writes, so a writer's add and complete of one entity
    were recorded as concurrent; objects written then keep their bytes and
    read as they did.)
  - An append writes only an object that a reader parses back: it refuses
    an event whose object would print nesting deeper than the 128 levels
    that the parser reads (§2), before any object carries it, with the
    nesting of the object (law 126). The check is the store's, so it holds
    for every schema and every event, also one that a program built
    without a parse, such as a `SpecRevised` whose spec nests too deep.
    Before this rule a store wrote such an object, and every reader left it
    out; a store that holds one keeps it, and `verify` reports it as an
    object that does not parse.
  - A write to an INFLATIONARY register (§6) that is below, or does not
    stand on, the reading it supersedes is refused before any object
    carries it, by the same structural reading. The empty reading is
    included: the first write to an entity is asked against the reading of
    no writes. A write is below the reading where its value is not `≥` the
    reading under the register's order. A schema MAY refuse more than its
    order does, for example a value that stands only on one named value
    beneath it. The append refuses exactly the writes that `verify` finds
    `Below` (law 70). Of the todo's registers only the tendings are
    inflationary, and a `Tended` supersedes nothing, so no event of §4 is
    refused; a schema whose register supersedes and is inflationary is held
    to it (law 32). A receipt takes such a write all the same, when another
    writer built it as a change: a receipt refuses no valid object, so that
    the union of two stores' files converges whatever the order of
    arrival. The write does not lower the reading, which is the greatest of
    all writes (§6), and `verify` reports it.

  `deps` never leave the entity (one todo, under the todo schema): a store
  of changes is a disjoint union of per-entity DAGs, and changes to
  different entities are concurrent. A change's name is a function of its
  genesis, its event and what its writer held of its entity, and of nothing
  else: two replicas that agree about an entity write byte-identical
  changes to it, whatever else each holds. Two that disagree may each write
  one event over their own heads; those are TWINS, two objects with one `event_id`, each
  superseding only what its own deps reach, and a register reads them as
  one candidate (§6).
- **`snapshot()`** writes `Snapshot(genesis, tips, previous)`: the genesis's
  tips (never the genesis, once anything rests on it), and as `previous`,
  apart from `tips`, the last snapshot among them in the linear order; where
  no other tip is left, that one is the answer and nothing is written. Its
  closure is
  exactly what it attests: an object is in it iff it existed when the
  snapshot was written, because a name cannot be computed before what it
  hashes, and on a `previous` chain each closure contains the one before. A
  snapshot written before 2026-10-04 may name its genesis among its tips;
  it attests the same down-set. No fold reads a snapshot, and no change
  depends on one. When to write one is
  the host's call.
  - A replica in a page writes one by `snapshot(genesis)`, which names the
    genesis as `append` does and answers `{hash, objects}` as `append` does.
    It is the object that the store on disk writes over the same objects.
  - After it, the genesis has one tip over all that the writer holds of it, so
    a side that lists what it holds (`hold`, below) names one object for that
    genesis (law 265).
  - A snapshot rests on everything that it is above. Where that holds a husk,
    the snapshot is unsendable, and `hold` is not shorter.
  - Where a reader lacks an object beneath a snapshot, the snapshot waits. No
    change waits with it, since none depends on a snapshot. Only an object
    whose writer named the snapshot, such as a signature of it, rests on it.
  - Two writers that were apart and snapshot different sets write two
    snapshots, and both are tips. The next snapshot rests on both.
- **`rewrite(store, plan, map, sign)`** moves the objects of a store once, in
  place. An application uses it to move an old stored form to a new form, and
  then deletes the reader of the old form. It names no application type. It
  takes the store's lock, and it records the heads and the mark as every
  write does.
  - The PLAN says of an object one of three things: keep it, leave it out, or
    write its event again. An object that the plan does not name is kept. A
    name that the store does not hold has no effect. `map` is a function from
    the old event to the new event.
  - A rewrite renames only what must change. An object's name is the hash of
    its print, so an object that changes its name changes the name of each
    object that rests on it. The rewrite writes again each object that the
    plan names, and each object that rests on one that changed its name.
    Every other object keeps its bytes, its name and its signatures. An
    object written again keeps the genesis that it names and the event that
    it holds, unless the plan wrote its event again, and it names the new
    names of what it rested on.
  - Where an object is left out, each object that rests on it rests on what
    it rested on. This holds for each field that names many objects: the
    `deps` of a change or of a revocation, and the `tips` of a snapshot. Where
    this makes one name in a field rest on another name in the same field,
    the rewrite drops the name that the other rests on, so that `verify`
    reports no `redundant`. An object is left out too when a field that holds
    one name names a left-out object: the genesis of an object, the object
    that a signature signs, the `previous` of a snapshot. A snapshot that
    has no tip left is left out. So leaving out a set of objects that is
    closed upward, with each object that rests on one of them, renames
    nothing (law 222).
  - A `Signed` covers a name (§5), so an object that changes its name loses
    its signatures. For each signature of such an object by a key that
    `sign` holds, the rewrite writes a new signature by that key over the new
    name. It does not write a signature by a key that `sign` does not hold.
    A snapshot that rests on a changed object is written again as any object
    is, so the key that signed it signs it again, where `sign` holds the key
    (law 227). A signature of an object that stays is not written again.
  - A husk (above) that the rewrite writes again stays a husk. `map` takes the
    event that the husk holds, with each dropped part, and gives the new
    event with each dropped part. The rewrite makes the whole that the new
    husk stands for by `Schema::filled`, which puts filler in each dropped
    part under the name of the same key, and hashes the whole. The husk is
    the print that the store places under that name. The whole is not placed
    (law 228). A schema that has husks answers `Schema::filled`.
  - The rewrite places the new objects first, parents first, and then
    removes the files of the old objects, children first. At each step the
    store holds a set of objects that is closed under parents. A stop leaves
    the old objects and some of the new ones, and the same call again
    finishes the work, because a name that the store does not hold has no
    effect.
  - The answer holds each object that the store held, by its old name, with
    one of three outcomes: it stays, it is written again under a new name, or
    it is left out. An object whose new print is its old print stays. A DRY
    RUN, which takes no lock and writes nothing, answers what the rewrite
    answers (law 226).
  - The rewrite refuses, and writes nothing, in these cases: an object that
    it would change is a `Sealed` or a `Woven`, or a member of a group (the
    record of a group names its members), or `map` gives for a husk an event
    that does not print as a husk. A field of an event that names an object by
    its name, such as a `Reference` (§6), is not changed, so `map` must not
    need the new name of another object.
- **Linearisation** is Kahn's algorithm over parents with a min-heap on the
  name: deterministic, causal first, and arbitrary only between incomparable
  objects, which the name orders and no instant does. It orders an entity's
  `stream` (§6.7) and numbers objects for the ancestry index, and decides
  no value (law 25). A missing parent or a cycle is a refusal.
- `ancestors(x)` is the transitive parent closure; `concurrent(a, b)` holds
  when neither is an ancestor of the other.
- **`verify`** changes nothing and reports an object not hashing to its
  name, a missing parent, a cycle, a malformed `Woven`, a leftover `HEAD` or
  `refs/`, a record of heads that parses and is not the derived heads, a
  `.heads` or `.writes` that the store's `.gitignore` does not name (law
  81), every entry of `objects/` that is not named `<name>.py` for a
  well-formed name (a temp an interrupted write left, or a stray) and every
  temp in the root as garbage, each by name — the reads pass over such an
  entry, and only `verify` speaks of it — a manifest (above) that is no JSON
  array of object names (`manifest`), an object that `objects/` holds and the
  manifest does not list (`unlisted`), and a name that the manifest lists
  and `objects/` does not hold (`unheld`), and nothing of a store with no
  `index.json` — a receipt for
  each file in `quarantine/`, which stands in for the missing parent that
  object would otherwise be reported as, and an event of the history that the
  policy does not `confirm` (§5) dated before any of its ancestors — a writer
  whose stamp the host forces cannot legitimately be dated behind what it was
  written on top of, where a backfill can; a change's ancestors are what its
  deps rest on, so it cannot be dated behind what it was written OVER. It
  also reports an object naming a genesis the store does not hold as a
  `Genesis` or a legacy root (an edge to it is that finding, never also an
  edge between
  geneses), an edge between geneses, a dep another dep of the same change rests on, a dep that
  is not a write to its change's entity, each name in the closure of a
  snapshot, its genesis included, that the store does not hold, a `Signed`
  that does not verify, an object
  whose actor has a key in its prodrome and which no key of that actor's
  proves (§5's proof, every key object counted), and a write of the history to
  an
  inflationary register (§6) that is below, or does not stand on, the
  reading of the writes to its entity that it rests on, the empty reading
  of a first write included, which an append would have refused (`Below`,
  laws 32 and 70). It reports a field of an event that must name an event
  of its own schema (a `Reference(to)` of §6, "A schema may be declared")
  and names an object the store does not hold, or a held object that is no
  event of the constructor the field requires, which an append would have
  refused (`Unmet`, law 107). A finding is no refusal: the store holds the
  event, and the named event may arrive later. A field that may name any
  object, also of another store (a `Reference()`), is never a finding.
  There is no unreachable object and no stale
  head to report: every object is a tip or beneath one, and no tip rests on
  another. Only the two rules that compare an event with everything it rests
  on, `dated` and `below`, are limited to the history. The other rules apply
  to every object the store holds, so a person who repairs a store reads what
  is wrong with an object before its missing ancestor arrives.
- **A finding is a value.** Each finding of `verify` and of `verify_prints`
  (below) has a KIND, the
  NAMES of what it is about, and a DETAIL apart from those names
  (`Finding`). The findings of a store are a set: their order means nothing.
  A name is the name of an object, or the path within the
  store of a file. The kinds, and what each finding names:

  | kind | the finding names | the detail |
  |---|---|---|
  | `io` | nothing | the error of an input or output, with a path on the host |
  | `unread-io` | the object | the error of the read |
  | `tampered` | the object | the hash of the bytes |
  | `not-text` | the object | nothing |
  | `unparsed` | the object | the refusal of the parse, which can quote a field's value |
  | `uncanonical` | the object | nothing |
  | `garbage` | the file | nothing |
  | `leftover` | `HEAD` or `refs/` | nothing |
  | `quarantined` | the file in `quarantine/` | nothing |
  | `unignored` | `.heads` or `.writes` | nothing |
  | `broken` | the parent, or the member of a group, that no object is | why the name is unread, which can quote a field's value |
  | `cycle` | nothing | the refusal of the order, which names an object |
  | `dated` | the object | its instant, and the latest instant among its ancestors |
  | `stranger` | the object and the genesis that it names | nothing |
  | `crossing` | the object and its parent | nothing |
  | `foreign` | the change and its dep | nothing |
  | `redundant` | the change, its dep, and the dep that rests on it | nothing |
  | `incomplete` | the snapshot and the object that it lacks | nothing |
  | `forged` | the signature | nothing |
  | `unsigned` | the object | the actor |
  | `below` | the write | the refusal of the append, which can quote the values of the register |
  | `unmet` | the object and the name that its field holds | the field, and the constructor that it requires |
  | `stale-heads` | `.heads` | the counts of the record and of the store |
  | `manifest` | `index.json` | why the file is no array of object names |
  | `unlisted` | the object | nothing |
  | `unheld` | the name that the manifest lists | nothing |

  The variants of `Unread` give the kinds `unread-io`, `tampered`,
  `not-text` and `unparsed`. A host matches on the variant to learn what
  happened, and never reads a sentence. `Display` prints the sentence of
  `prodrome verify`, which holds the detail. The SHORT FORM
  (`Finding::short`) prints the kind, then each name after a space, and
  nothing else: `tampered 3c20…`, `garbage objects/stray.tmp`, `io`. A host
  prints the short form where the content of a store must not appear, such
  as the log of a build (law 111). `conformance/finding.py` holds a store
  broken in each way, with its findings; a cycle has no case, because no
  store on disk holds one without a collision of SHA-256.
  A finding about one print names that print as its OBJECT
  (`Finding::object`): the print that is no object, or the object that
  breaks a rule. The object of `redundant` and `foreign` is the change, of
  `crossing`, `stranger`, `unsigned` and `unmet` the object, of
  `incomplete` the snapshot, of `forged` the signature, of `below` the
  write, of `dated`, `uncanonical` and the kinds of `Unread` the name. A
  finding about a file or a step of the store, a cycle, and `broken` have
  no object: the objects that rest on a missing parent break no rule
  themselves. The kinds `manifest`, `unlisted` and `unheld` have no object
  either: each is about the file `index.json`.
- **The check of arriving objects**, `would_find(arriving, policy)` of a
  DAG, changes nothing. It answers, for the objects of `arriving` that the
  history does not hold, the findings whose object is one of them that
  `verify` reports of the history with them added, of the kinds that the
  object and what it rests on decide: `stranger`, `crossing`, `foreign`,
  `redundant`, `forged`, `dated`, `below` and `unmet` (law 131). An object
  of `arriving` that the history holds is passed over. A program that
  admits objects from another program calls the check before it stores
  them, and refuses an object that it finds, because a store never takes
  an object back.
  - It refuses an arriving object that rests on a name that neither the
    history nor `arriving` holds, with the refusal of the order. So it
    reports no `broken`, and no `incomplete`, because a snapshot attests
    exactly what it rests on. It refuses a history that has no linear
    order, and a cycle among the arriving objects.
  - It reports no `unsigned`. Whether an object is `unsigned` depends on
    objects that it does not rest on: a signature rests on the object that
    it signs, and the key of an actor can lie anywhere in the prodrome. So
    an arriving signature or key can also change the findings of objects
    that the history holds. A program that needs `unsigned` calls `verify`.
  - A reference is no edge, so `unmet` reads every object of the history
    and of `arriving`, and not only what the object rests on. The check
    reads the objects of the history, and not the objects that wait outside
    it (§3, "A replica").
  - The check reads the linear order of the history and its index, which
    the DAG keeps (law 59), and places each arriving object after the
    order. For each arriving object, the deps rule walks the positions
    between its least dep and its other deps, as `verify` does, and the
    rules of the genesis, of a signature and of a reference look up each
    name once. The date rule walks down from an event that the policy does
    not confirm, and the rule of an inflationary register folds the writes
    that a write to such a register rests on. For a change, both walks
    reach the writes to its entity beneath it and its genesis.
- **A group** is a set of two or more objects that a writer made as one
  act, such as a second object that rests on the first. A store admits a
  group whole or not at all, and no reading of the store shows part of
  one (law 134). A group is no new kind of object, and no object carries
  a mark: it is a RECORD beside the objects.
  - THE RECORD. The record of a group is the canonical print (§2)
    `Group(members=(<names>))`, with two or more names in name order and
    no newline after it. The store keeps it as the file
    `groups/<name>.py`, where the name is the SHA-256 of the print, so the
    same group has the same record in every store, and two stores that
    hold records are merged by uniting the files, as their objects are.
    The print holds no line end, so a conversion of line ends by version
    control leaves it as it is. A file of `groups/` that is no record (it
    fails its hash, or does not parse as a canonical `Group` of two or
    more names) is passed over by every read, and `verify` reports it as
    `garbage`, as it reports an entry of `groups/` that is not named like
    a record.
  - THE READING. A history holds each group whole or not at all. An
    object joins the history once everything that it rests on is in the
    history, and the members of a group join it together, once the store
    holds every member and everything that each member rests on outside
    the group is in the history. Where no group rests on a second group
    that rests on it, this history is the largest down-set of the objects
    that holds, of each group, every member or none. A member outside the
    history waits, as an object
    whose parent is missing waits. `Dag::excluded` names each member of a
    group that no object is, with the members that it holds back and the
    objects that rest on them, and `verify` reports that name as `broken`.
    Two groups that share a member are held as one. A group whose members
    rest on a second group whose members rest on the first is in no
    history, as a cycle is in none. Law 40 is the case of a store that
    holds no record.
  - ADMISSION. `admit(prints, unit, sender)` of a store takes a UNIT that a
    writer posts: one object (`Unit::One(name)`), or a group
    (`Unit::Group(group)`), with the prints of its objects. It takes the
    lock, and passes over each object of the unit that the history holds.
    It refuses the whole unit, and writes nothing, where a print of
    another object of the unit is missing or is no object at the store's
    schema, where the check of arriving objects (law 131) refuses these
    objects together, or where it finds anything of them. The refusal
    (`Refused`) holds the unit and the reason, and the reason names the
    object: `Missing`, `Unread`, `Unordered` (the refusal of the check,
    which names the object) and `Found` (the findings, each with its
    object, `Finding::object`). The policy of the check is the store's at
    its history, as `verify` asks it. Otherwise the store places the
    objects that the history lacks, and answers their names (`Taken`). A
    unit of one object is judged and placed as one object.
  - THE ORDER OF THE WRITE. Where two or more objects of a unit are new,
    the store writes the record of those objects as a group first: after
    the removal of the record of heads, the record of the group is staged,
    synced, renamed into `groups/`, and the directory synced. Then the
    store places the objects as a run places them, in name order. A
    reader lists `objects/` first, and begins its listing of `groups/`
    after that listing ends. A listing can miss an entry that is placed
    while it runs, but never one that was placed before it began. So a
    reader that finds a member also finds the record, and a reading,
    during the write or after a stop at any step of it, holds every member
    or none. After a stop, the record and the members placed before the
    stop stay, held back, and the same admission later places the rest.
    A unit of one new object needs no record: one rename places it whole.
  - A refused unit leaves every file of the store as it was, byte for
    byte, but the mark of the last hold (`.writes`), which every hold of
    the lock writes afresh.
  - Only a store on disk reads records. A replica that is handed prints,
    a store in memory, and `verify_prints` read no record: `sync` sends a
    store's history, which holds each group whole, and the receiving
    replica places the objects as one receipt.
- **The check of law 1 over a directory**, `verify_prints(root)`, changes
  nothing and names no schema. Each file of `root/objects/` must be named
  `<name>.py` for a well-formed name, its bytes must hash to the name, they
  must be UTF-8 text that parses as one literal of §2 in the open
  vocabulary (any constructor name, keyword fields), and the canonical
  print of that literal must be the bytes. It reports a file that breaks
  the law with the kinds `garbage`, `unread-io`, `tampered`, `not-text`,
  `unparsed` and `uncanonical`. It reads each file as a store reads it
  (the hash, then the text, then the parse), with the open vocabulary in
  place of the schema's, so it reads a husk as tampered. A store reads a
  file that hashes to its name and is not canonical (a space or a comment
  after the print) as the object that it parses to, and `verify` reports
  nothing for it: only this check reports `uncanonical`.
- **`fsck`** is `verify` after QUARANTINE: every file of `objects/` whose
  bytes do not hash to its name, and that the store does not read as a
  husk (§3, "A husk"), is moved, under the lock and durably, to
  `quarantine/<name>.py`, or, where other bytes already lie there,
  `quarantine/<name>.<sha256 of its bytes>.py`, so no set-aside bytes are
  ever overwritten or deleted and the same bytes set aside twice are one
  file; the report names each (the receipt). A file that hashes to
  its name stays (it is the object, even one this reader cannot parse), and
  a stray is reported, never moved. Such a file blocks writes until its
  owner decides what it is: a newer schema's object is read by opening the
  store at that schema, and a print no schema parses is moved out of
  `objects/` by hand. A read leaves a file failing its hash, and read as
  no husk (§3), out, and says so; a write refuses rather than guess what it held, and
  its refusal names the object and this operation (`prodrome fsck`). No
  read takes anything in `quarantine/` for part of the history.
  Set aside, the store reads the largest
  down-set it holds: the history without the object AND WITHOUT
  EVERYTHING RESTING ON IT, which is exactly what a replica that never
  received the object holds (law 40). `tips()` answers (the object's
  parents may be tips again), and `verify` reports the receipt until the
  object is restored from a replica and the quarantined file deleted. An
  append made meanwhile rests on the heads of that history; once the
  object is back, what rested on it rejoins, concurrent with the append.
- **`adopt(source, tip)`** copies in everything `tip` rests on that the store
  lacks, its genesis among it, verifying all of it
  before writing any, and writing parents before children, since an object
  belongs to the store as soon as its file exists. Placement falls out of the
  derivation: a tip already contained changes nothing; a tip containing every
  tip fast-forwards; otherwise it is a second tip. A tip of a second history
  is refused where the store holds one (law 284). The source may be another
  store or a map of prints that arrived over a wire (`adopt_objects`); only
  where the bytes are read from differs. A change's bytes do not show
  which store holds it, so moving its file between two stores of one genesis
  changes no name (law 29).
- **`merge(parents)`** writes a `Woven` over them, every legacy tip by
  default: a legacy store's join, which a store of changes never needs.
- **A replica** is any set of objects closed under parents that reads (its
  objects, their fold, its tips), appends and receives: a store on disk, a
  store in memory, or an overlay. `receive(seeds)` takes in what `seeds` rest
  on that it lacks, verifying every object as `adopt` does before it takes any,
  parents first. A replica whose handle names no genesis takes one history
  ("One history or several"). `put(object)` receives one object that the caller
  holds, such as a genesis, a key or a signature (law 283). An append decides
  on what the replica holds by the rules above, so two replicas holding the
  same objects write the same bytes, wherever each is held.
- **A replica in memory is a value.** A program can copy it. The copy holds
  the same set and writes into the same genesis, and a write to either is not
  seen by the other (law 255).
- **A refused object** is an object that a replica holds and that the
  remote it writes to refused. The replica keeps the object, so the person
  who wrote it does not lose it, and it does not believe the object. A
  replica in a page whose caller is the keeper of record reads the rows
  `{hash, text, refused}` that the page sends it, where `refused` holds the remote's words, and a row without it
  is believed. Every reading leaves out each refused object and each object
  that rests on one, as it leaves out a print that is no object (law 44),
  and it names each refused object once, with the remote's words and the
  objects that rest on it (law 201). The page decides which objects the
  remote refused. The replica does not ask the remote.
- **The sendable part** of a replica is each object of its history that is
  whole and rests, through parents and deps, only on whole objects. A
  stranger can check that part and no more. `Dag::lack(theirs)` gives what a
  replica tells a side that lists the names `theirs`: `hold`, the tips of
  the sendable part; `unsendable`, each husk and each object that rests on
  one; and the objects of the sendable part that no listed name is or rests
  on, parents first. A name that the replica does not hold is passed over.
  The `since` of a replica in a page answers with these three, and each
  object as `{hash, text}` (law 264).
- **A stranger's text** is an object only where it is the object's canonical
  print, byte for byte. `read_text` takes a text and answers its name, the
  hash of its bytes, with the object or the reason that it is none. A text
  that parses and is not canonical (a space or a comment more) is refused: it
  would give one object two names. Where a schema's reader keeps less of an
  event than the print holds (law 209), the event counts as printed when the
  literal that was read prints as the text. `Dag::from_texts` and a page that
  is opened on a stranger's texts read each text so (law 274). A keeper's own
  file that is not canonical still reads.
- **An exchange** of two holders of one store is the join of their two sets.
  Each sends the other LETTERS. A letter is a report and prints. A *report*
  states what its writer holds, as two lists of names, and each name speaks
  for its object and all that the object rests on. `both` covers what the
  writer holds under the names that the reader reported.
  `more` holds the other tips of the writer's history, and the other tips of
  the objects in the letter. The report also states what caused the letter. A
  letter that BEGINS was sent for a reason of its writer's own: its transport
  connected, it wrote, or its clock ran. A letter that ANSWERS was sent
  because a letter of the reader arrived. A holder keeps, for each other
  holder, what each run of the other reported, its own last answer to that
  run, and every name that a report stated: the *reached* names.
  - A RUN is one life of a program, from its start until it ends or loses its
    store. A run only gains objects, so what one of its reports states stays
    true of it. A program that drops an object is a new run from then on. A
    run has a name that no earlier run of its holder had. The
    caller gives the name, because a program that lost all that it had cannot
    know that it ran before. A *place* is the name of a run and the number of
    one of its letters: `Place(run=…, at=…)`, where the first letter has the
    number 1. A report states its own place, and in `heard` the newest letter
    of the reader that its writer has heard: one that begins has a number for
    each run that it is for, and an answer has the place that it answers. No
    two different reports to a reader that keeps what it heard have one place,
    where their writer passes to a later place at each change of its state and
    makes at most one letter from each state.
  - A reader takes the order of two reports from the reports and not from
    their arrival. Two reports of one run are ordered by their numbers. A
    report of run `v` is known to be later than one of run `w` where `v` has
    heard a letter that the reader sent after the one of `w` arrived. Where
    no such letter was heard, the reader knows no order.
  - What a holder OWES is a function of its set and of what it heard. It owes
    nothing where the report covers, with `both` alone, everything that the
    holder can send and everything that it holds under the report's names, and
    where the holder has each object that `both` names. The writer of a report
    that names objects and has an empty `both` knows of nothing that both
    have, so its reader always owes it a letter. A holder that heard no report
    owes a letter.
  - A letter carries the prints of the sendable part that these names do not
    cover, parents first, up to a number of bytes that the caller gives, and
    at least one where one is lacking. The number does not count the report.
    Before a report is heard, the reached names stand in for it.
  - The reports of one run add up: the union of their names, and the newest
    place of each. So they can arrive late, again and in any order (law 285).
    The `both` of a report counts only where the report had heard the
    reader's present run, because the reader can have lost its store since an
    earlier one. The reports of two runs do not add up. So a holder that lost
    its store reports less, as a new run, and gets again what it lacks
    (law 272). The reached names only grow (law 271).
  - A run is LEFT OUT once another run is known to be later than all that it
    said. A run that was left out and still lives is in again with its next
    letter. A letter that begins goes to every run that is not left out, and
    what the other holds is then what all of them hold. An answer goes to the
    one run whose letter arrived. A holder owes a letter where it owes one to
    a run that is not left out.
  - A program begins when its transport connects and when it wrote, owed or
    not. It begins when its own clock says so, if it owes a letter. After it
    hears a letter it sends the answer, if there is one.
  - A letter that begins gets one answer, also where its reader owes nothing
    or sent the same answer before. So one that begins always gets what is
    owed (law 279), and learns what the other has. A letter that answers
    gets an answer only where its reader owes one, and only where the two
    lists of that answer, `both` and `more`, are not those of the reader's
    last answer to that run in this exchange. So the answers end, also where
    each holder refuses objects of the other (law 280). Two holders that
    refuse keep owing each other what the other does not take.
  - A letter from before a loss of a store can arrive after the loss. It
    speaks for the run that wrote it. The reader cannot know yet which of the
    two runs lives, so it still owes the new one what that one lacks, and the
    next letter of the new run leaves the old one out.
  - A report can be SIGNED by its writer for one reader. It then states its
    key, and only the reader that it was signed for can open it (law 273). The
    binding to a reader is needed because `both` is a statement about one
    reader: where several programs read one line, a holder that heard a report
    for another reader would believe something false about what the writer
    knows of it.
  - The canonical print of a letter is `Letter(report=…, prints=(…))`, where
    the report is `Begin(place=…, heard=((…, …),), both=(…), more=(…))`,
    `Answer(place=…, heard=Place(…), both=(…), more=(…))`, or
    `SignedReport(report=…, key=…, signature=…)` over one of these. The
    signature covers the word and the places. A text that is not the canonical
    print is no letter (law 281). No letter is stored.
  - The exchange has no clock and no list of what was sent. The writer
    of the last letter can owe it still, until it hears again. The caller
    decides when to begin again. Where neither holder refuses an object, one
    letter that begins and arrives ends what is owed.
  - A holder can refuse an object that arrives. No report states a refusal,
    so the other offers the object again, with all that rests on it. Where
    those prints fill a letter, the objects after them do not go.
- **`accept(from, to, chosen)`** is `to.receive(chosen)` with `from`'s prints:
  the join restricted to what `chosen` rest on. Where `chosen` is closed under
  parents over `to`, `to` reads as it did plus exactly `chosen` (law 39). A
  `to` that holds one history refuses a second one, and then nothing is taken
  (law 284). `sync`, an overlay's flush and `adopt` are it, with everything,
  all of the overlay's own objects and one tip chosen.
- **`sync(from, to)`** is `to.receive(from.tips())`: `to ∪ from`, the join.
  It reads no register. It is idempotent and order-free, and a sync cut
  short leaves `to` closed under parents and is completed by the next
  (law 35).
- **An overlay** over a replica writes to memory and reads `own ∪ base`:
  the base's objects and fold, with its own objects folded over them. It
  writes nothing to the base until flushed, and its flush is `sync(overlay,
  base)`.
- **A frontier token** names a frontier, a set of tips, in 64
  characters: the sha256 of the tips' names in sorted order, each followed
  by a newline. A pull asks a store of record for the objects that a
  replica lacks. The store of record reads the pull's token, sends some
  objects, and records the tips of what the replica then holds under their
  token. The replica names that token in its next pull. The store of
  record keeps a bounded number of the most recently recorded frontiers of
  each store. It reads a token as the closure of the tips recorded under
  it when it holds every one of those tips. It reads any other token, one
  it never recorded, let go or forgot, or one that names a tip it no
  longer holds, as unknown, and answers that pull as one from a replica
  that holds nothing (law 47). A pull can instead name the replica's tips
  as a set of names. The store of record reads the tips that it holds as
  the token's tips, never reads the pull as unknown, and passes over each
  name that it does not hold (laws 155 and 156).
- **A pull in pieces** is an answer that a store of record sends as
  several pieces, each a part of a list of the objects that the replica
  lacks, in the list's order. The list is in a causal order: each object
  comes after its parents, or the replica holds them. The linear order is
  one such list (`Lacking::lacking`), and the wanted order below is another.
  The store library cuts the list (`store::pieces::cut`). The caller gives
  each object a group, for example the thread of messages that the object
  belongs to, and a size in bytes. A cut falls only at a place where every group lies wholly on one
  side, so a replica never holds only the oldest objects of a group. The
  objects between two such places form a block. A schedule gives the size
  of each piece: a first size, and then each size times a whole growth, up
  to a ceiling. Each piece takes whole blocks until it holds at least its
  size, so a block larger than its piece's size is a piece of its own, or
  ends the piece that it starts in. Groups whose objects come between each
  other's in the order form one block, so such groups make large pieces.
  The cut changes neither the answer nor what a piece records (law 127).
- **The wanted order** puts first what a replica shows first
  (`Lacking::wanted_first`). The host gives a list of wanted names of
  objects, for example the key objects, then the tips of the open entities.
  The list that the store gives holds the objects that the replica lacks:
  what the first name rests on (the object and its ancestors), then what the
  second name rests on less what is already listed, and so on. The objects
  that no wanted name reaches come last. Each of these parts is in the linear
  order. A wanted name that the replica does not lack adds nothing: the
  replica holds the object, or the store does not have it. The order changes
  no object, no name and no answer of `verify` (laws 258 to 261).
- **A decision is the store of record's.** A question no monotone reading
  answers ("is it still standing, so I may perform?") is asked of a store on
  disk under its lock, and the record of its answer appended and synced
  before the lock is let go and the effect performed. A store in memory and
  an overlay hold no lock another writer takes and do not write through, so
  no decision is asked of one; monotone writes need no lock, and every
  replica appends them.
- **A history held in a register** is held by its heads: an event field of
  names, printed as a tuple sorted and distinct, whose register's type gives
  the schema of the objects that they name (design §6.3). THE OBJECT MODEL GAINS
  NOTHING: no constructor and no field of an envelope is new, the inner
  objects are objects of their own schema in a replica of it, and their
  names are global. A NEST of such histories flattens into one history
  keyed by path, each object at the path of the register that held its
  history and then its entity's key, under the name it had: no object is
  renamed and no dep rewritten. An object's parents are of its own level,
  so a held history's head, or a parent within it, that its level lacks is
  a missing object; causality crosses levels only where a write names the
  inner heads it saw.

## 4. Events

A store is opened at a **schema**: its event vocabulary, the entity each
event is about, the registers each event writes (§6), and which events a
policy is asked about (§5). A schema is the STORE'S type and no object
carries it, so `Genesis(label, nonce)` is frozen as it was; a stored print
is parsed against the envelopes' vocabulary (§3) and then the schema's, and
an event the schema does not name is refused at that boundary. Every event
records what it is about, when its writer thought it happened (data, §1), and who wrote it.

The texts that name something have one rule each, and the parse refuses a
text outside it: a todo id is `[a-z0-9_-]+`, an actor is `[a-z][a-z0-9_-]*`,
a name is `[A-Za-z][A-Za-z0-9_]*`, and a hash is 64 lowercase hex digits. A
text is *blank* when it holds nothing but white space. White space is the
25 characters that have the Unicode property `White_Space`: U+0009 to
U+000D, U+0020, U+0085, U+00A0, U+1680, U+2000 to U+200A, U+2028, U+2029,
U+202F, U+205F and U+3000.

The REFERENCE schema is the **todo schema**, below: every conformance vector
was taken at it, and every legacy envelope (`Sealed`, `Woven`) belongs to
it. Kinds and fields, in order; all shipped; `""` means absent.

- `Created(todo, at, actor, text, note)`
- `Completed(todo, at, actor, note)`, `Cancelled(…)`, `Reopened(…)`
- `Tended(todo, at, actor, note)` — care taken on a todo that is never done,
  a pass at a recurring chore. It changes no state, spec or content: §6.1
  folds it into the tendings, and §7.3's `Recur` reads them.
- `SpecRevised(todo, at, actor, spec, note)`
- `EffectsRevised(todo, at, actor, effects, note)` — what doing the todo
  does, from `at`. The field `effects` is one of two constructors:
  `Open(moves)` for a todo with no deadline, and `Due(deadline, moves)`
  for a todo with a deadline, where `deadline` is an instant. A situation
  is a todo. The field `moves` is a tuple of pairs `(situation, move)`
  sorted by situation, with each situation once; the empty tuple says that
  the todo moves nothing. In an `Open` the move is `Move(bound,
  likelihood)`. In a `Due` the move is `Outcome(done, missed)`, where `done`
  is a `Move` and `missed` is a level. A `bound` is `Closes(share)`, which is
  a gain that closes a share of what is missing to 1, `AtLeast(level)`, which
  is a gain to a floor, or `AtMost(level)`, which is a cost. A level is a
  float in `[0, 1]`. A share and a likelihood are floats in `(0, 1]`. The
  print always holds the bound and the likelihood of a move, the likelihood 1
  included, so a move has one print. The parse refuses a level, a share or a
  likelihood outside its range, a move with no likelihood, an `Outcome` whose
  `missed` is above the level of an `AtLeast` bound, and a `moves` tuple
  that is not sorted or that holds a situation twice. For a `Closes` or an
  `AtMost` bound the parse admits every `missed`, because a share and a level, or a cost
  and a miss, have no order. The kind holds no field for the effort of the todo.
- `EntryRevised(todo, at, actor, entry, kind, words, state, note)` — from
  `at`, the todo carries the entry `entry`. A group is a todo, so a group
  carries entries too. The field `entry` is the id of the entry: 64
  lowercase hex digits, which name no object. The field `kind` is the word
  `note`, `decision` or `rule`. The field `words` is Typst markup source, as
  the body of a record is, and the parse refuses blank words. The field
  `state` is the word `in_force` or `retired`. A todo has any number of
  entries. A later `EntryRevised` with the same `todo` and `entry` revises
  the entry, and retires it where its `state` is `retired`.
- **The record kind**: `KIND(todo, at, actor, <the host's fields>)`.

The eight kinds above are the TODO SCHEMA's: their fields are its semantics,
and they are frozen here. Each is about the todo it names. A text can leave
out the field `note` of each, and no other field: the note is then `''`, and
the print holds it. A record is a todo's CONTENT, and content is a
deployment's — so a host **payload** supplies

- `KIND`, the constructor name, and the record's fields and their declared
  order, which together are the stored bytes and are frozen the same way;
- the VOCABULARY of the constructors those fields nest, which is §2's
  whitelist's other half;
- the parse and the print of those fields, the parse refusing what a smart
  constructor refuses;
- and the two readings §6 takes from a record and the only two: the spec it
  carries (§6.2, §6.4) and its checklist length (§6.4).

Nothing else about a record is read anywhere in this document. The REFERENCE
PAYLOAD — the one `conformance/*.py` was taken with, and the one every
`Authored(...)` in those vectors round-trips under — has these fields, where
`:= v` gives the value of a field that a text leaves out:

```
Authored(todo, at, actor, kind, created, body, spec, rationale := (), category := '',
         waiting_on := '', detail := '', source := None, subtodos := (), notes := (), note := '')
Source(sender, subject, date, hash := '', thread_id := '', message_id := '')
SubTodo(body, done)
Note(on, lines)
```

`kind` is a name, and `category` is a name or `''`. `created` and `date` are
instants, `done` is a boolean, `spec` is a term or `None`, `source` is a
`Source` or `None`, and `subtodos` and `notes` are tuples of the rows above.
`rationale` and `lines` are tuples of texts, and `lines` is not empty. `on` is
one of `block`, `tail`, `todo`, `created`, `category`, `waiting_on`,
`source`, `detail` and `subtodos`. Every other field is a text, and neither
`body` is blank. The database stores and prints these texts and never
interprets them.

**A composed schema.** A store can hold the events of two schemas `A` and
`B` over one DAG. It is then opened at the composed schema `Both<A, B>`,
whose events are the events of `A` and the events of `B`:

- The key of an event is `Side<A::Key, B::Key>`: the event's own key, on the
  side of its schema. So an entity of one schema is never an entity of the
  other, also where the two keys print alike.
- Each event writes the registers of its own schema, and an entity's
  registers are the registers of its own schema, read as that schema reads
  them (§6). A conflict of a register is a conflict of that schema alone.
- A policy reads each event as an event of its schema (§5), so a writer whom
  the policy does not trust writes a claim on either side.
- The vocabulary is the union of the two vocabularies. A program builds the
  union once, when it opens the store, and the union refuses two
  vocabularies where the name of an event of one schema is a name that the
  other schema admits, or where both nest a constructor of one name with
  different fields. A constructor that both nest with the same fields, such
  as the terms of §7, is admitted. Within each schema, a core name still
  hides a payload's constructor of the same name (§2); the union compares
  the signature that each schema gives for the name, so a hidden constructor
  stays unreachable.
- An event prints as the event of its schema prints. The print holds no
  side: the parse finds the schema by the name of the event's constructor.
  So no stored byte changes. An object of `A` has one name in a store of `A`
  and in a store of `Both<A, B>`, and a store that holds only events of `A`
  reads at `Both<A, B>` as it reads at `A`.
- A reader of one schema reads the nodes of that side alone, at the types of
  that schema. In a prodrome that a `Genesis` begins, the other side's
  objects are not among them, and neither is an object with no event that
  rests on one, such as a signature of it or a snapshot above it: a store
  of the schema alone would not hold them in its history. Every event of
  the reader's own schema is among them, also a change whose deps name an
  object of the other side: the fold reads such a dep as a dep on an object
  of another entity (§3, a foreign dep), which places nothing, and `verify`
  reports it. So every write that a composed append rests its deps on is a
  write that the side reads (law 108). In the legacy prodrome, the other side's objects are nodes
  with no event, which keep the prodrome's order, so that a write above one
  still descends from the writes below it.
- A reference (§3, "`verify`") requires an event of one constructor of its
  own schema, but its field can hold the name of an object of the other
  schema. A composed store holds that object, so an append refuses the event
  as a reference to an object of another kind. A store of the schema alone
  does not hold it, so it takes the event, and `verify` reports a reference
  that the store does not hold.

Two limits stand at the edge of a composed store:

- A composed schema reads no husk. A store at `Both<A, B>` reads a print
  that does not hash to its name as tampered, also where `A` or `B` reads
  it as a husk, and a store with a tampered print refuses every write.
  Open a directory that holds husks at its own schema.
- The composition goes one way. After the first event of `B`, a program
  that opens the directory at `A` alone reads that object as a print that
  does not parse, and refuses every write to the directory. Open the
  directory at `Both<A, B>` before the first event of `B` is written.

**The schema of definitions.** A DEFINITION gives a name to a body of the
body language (§7.5). It is an event of a schema of its own, `Definitions`:

- `Defined(name, at, actor, body, note)`

`name` is the event's key, a WORD: a `Name` (§8), which matches
`^[A-Za-z][A-Za-z0-9_]*$`, that is not 64 lowercase hex characters. A
reader reads a text of 64 lowercase hex characters in `Call(definition=…)`
and in the command line's `--call` as the hash of a body, so a word never
has that form, and a print whose name has it is not an event of the
schema: a store reads its file as a print that does not parse, whatever
program wrote it (`conformance/define.py`, `Unread`). `body` is a body in the grammar of §7.5, and the
parse admits it through the three rules of §7.5. So a print whose body
breaks a rule is not an event of the schema, and a store reads its file as
a print that does not parse (§3). `note` is text for people, such as the
names that the writer gives the parameters. A `Defined` writes the one
register of its name, whose order is discrete (§6, "The registers of a
name"). The schema asks a policy about every `Defined` (§5), so a `Defined`
by an actor whom the policy does not trust is a claim.

**A store of todos with definitions.** A host opens every store of todos at
the composed schema `Both<todo, Definitions>`, with the vocabulary that the
union of the two vocabularies gives, whatever the directory holds. A reader
of todos reads the todo side's nodes, at the types of the todo schema, and
the bodies of each prodrome (§7.5, "The bodies of a prodrome"). A directory
that holds no `Defined` reads at the composed schema as it reads at the todo
schema alone: every object has its own bytes and its own name, `verify`
finds the same, and the todo side lists the same rows (law 110). A program
that opens the directory at the todo schema alone reads it as before until
the first `Defined` is written to it. From then, by the second limit above,
that program reads each `Defined` as a print that does not parse, and its
reading leaves out each `Defined` and everything that rests on one: each
signature of a `Defined`, each snapshot taken after it (a snapshot names
every tip), and each todo change whose deps name a `Defined`. It keeps
every other todo write. A store on disk at the todo schema alone refuses
every append while it holds such a print, and its `receive` of a replica
whose objects include a `Defined` refuses the receipt whole. The command
line of this repository opens every store at the composed schema. Its verb
`define` writes a `Defined`. The first `Defined` of a store is a step that
cannot be undone, so `define` writes it only with `--start-definitions`,
and without the flag it refuses, writes nothing, and says what a program at
the todo schema alone loses. The help text of the command line says the
same. The WebAssembly module of this repository opens every replica at the
composed schema too, so it reads every row of a store as the command line
reads it (law 97).

**A call by name.** A writer that names a body by its name, as the command
line's `--call NAME` does, resolves the name once, at the write: the name
reads the body that its register reads under the writer's policy, over
every write that the writer's replica holds (§6, "The registers of a
name"). The write holds the hash of that body and never the name. So a
later `Defined` of the name, by any writer, changes no call that exists,
and no reading of one (law 122): a todo follows a new body only when a
writer writes a new call. A writer refuses a name whose register reads no
body under its policy, or two bodies in a conflict, and the command line
prints the hashes, so that a person can call one body by its hash. The
command line prints, on the standard error, the hash that each word of a
write resolved to (`claim = 2d9accbc…`), so that a writer sees which body a
word names now. `define` resolves each word of a body by the same function,
and refuses a call of the body whose arguments hold no parameter and do not
fit its callee, because such a call never fits; a call whose arguments hold
a parameter is checked at each call of the body. Its warning that a
`Defined` replaced another body is computed from the writes that its change
rests on, which the store's lock made the heads of the word. The store
refuses none of these writes: the check is the writer's courtesy, by
`mk_call` against the bodies that the writer holds (§7.5).

## 5. Standing

The database does not decide whom to believe. It asks the HOST, about one
object carrying an event at a time, and the answer is a `Standing`:

- **`Binds`** — the folds take it. It writes its registers and it is what the
  store believes.
- **`Claims`** — the folds refuse it. It is stored and it is SHOWN, beside the
  answer that stands, and it changes no confirmed reading.

A **policy** is that function: `standing(object, event) : Standing`, of the
object (its name, and the event it carries) and of a READING of the history
it is in, the proof below, and nothing else — not of the log's order, not
of the position, not of the moment. A policy that reads nothing of the
history is the same at every one; a reader asks a policy that does at the
history it reads (`at(history)`), and a store asks its own at every
`verify`. Every fold in §6 takes one, §6.7 takes one, and §3's `verify`
takes one; nothing in the database reads an actor name to decide anything.
A policy is asked of every object carrying an event. The SCHEMA says which
of its events are about standing (§4): the reference policy binds any other
whoever wrote it, and a policy that requires signatures asks of every one.
The todo schema asks about every kind but the record and the `Created`.

A policy answers one further question, whose default is the reading above:
`confirms(event)`, "is this the host's own word", which is `standing(event) ==
Binds` unless the policy says otherwise. Two readers ask it and neither is a
fold — §6.7's `confidence` field, and §3's clock rule — and a policy that folds a
writer's events while still marking them as that writer's is why it is asked
separately. `Claims` implies not `confirms`.

**The reference policy** — the one `conformance/*.py`'s `untrusted` fields
name, and the one this repository's vectors were taken under — is a set of
actor names, over any schema. An event `Claims` when its actor is on the set
and the schema asks about it — under the todo schema, a `Completed`,
`Cancelled`, `Reopened`, `Tended` or `SpecRevised` event; everything else
`Binds`, a content record and a `Created` included, because writing content is
what such a writer is for
and a fold that hid its writes would be an outage that reports success. It
`confirms` an event exactly when the actor is not on the set — so a content
record from a named actor binds and is still shown as that actor's. The empty
set is the policy under which everything binds and nothing is a claim.

**Naming is structural, belief is not.** A change's `deps` (§3) are read
under the policy where everything binds, because a name records what its
writer held. A reading's registers still fold only what its policy binds
(§6): a claim neither joins a confirmed frontier nor removes a write from
one, whatever its deps, so an untrusted change cannot settle a conflict
between trusted writes in the confirmed reading. A LATER binding write that
descends from it does, since its writer held everything the claim names.
Each reading has its own candidates — the confirmed reading's are the
binding writes, and a register none of whose writes binds is unwritten
there; the claimed reading's are all of them — so a claim never moves a
confirmed price (law 11), and one more urgent than the confirmed answer is
SHOWN (§6.7). Twins differ in standing only where a policy reads the proof:
a signature covers an object's name, so it proves the twin it signs and not
another placement of the same event over other deps, which would supersede
what its actor never saw.

**Proof: who wrote an object, read from the history.** An object's `actor`
is a field its writer chose; the history can prove it. A `Signed` (§3)
PROVES the object it signs when its signature verifies, its key is
registered to that object's actor in that object's prodrome by a
`KeyAdded` that counts, and every `KeyRevoked` of that key for that actor
that counts has it among its ancestors. Which key objects count is the
reader's: EVERY one for `verify` (the structural reading, as deps are
read), and under a policy that requires signatures, those a signature by
one of its ROOT keys that verifies covers. The proof of a history is the
set of objects it proves; it is a function of the object set, never of
the order the objects arrived in (law 42).

So a revocation keeps exactly the signatures its writer stood behind, those
beneath its deps, and takes away every other signature by its key: one made
after it, beside it, or before it and unseen by its writer. Nothing but the
objects shows which came first, and a revocation that named nothing takes
every signature away. A key revoked stays revoked, since adding it again
writes the same `KeyAdded`. A signature need not come after its key's
registration: a device signs offline and is registered when next seen. A
key registers or revokes no key; only a root does, because a key that could
would make what a revocation means depend on which of two revocations came
first.

A signature covers a name, and so proves the bytes that hash to the name.
A husk (§3) is not those bytes. Where a signature would prove the whole,
it VOUCHES for the husk held under the name instead: the husk stands on the
word of its maker, the holder that dropped the parts or the keeper of
record that a replica took it from. No signature proves a husk.
`Proof::standing` answers one of three: `Proven`, `Vouched` or `Unsigned`.

**The policy that requires signatures**, over any policy `P`, with a set
of ROOT keys: an object by actor `A` binds only where the proof of its
history, key objects counted where a root signed them, proves it or, for a
husk, vouches for it, and then as `P` says. A host takes husks only from
its own store and its keepers of record, so a husk that the proof vouches
for binds on the word of whoever wrote it: the holder that dropped its
parts, the keeper of record a replica took it from, or the program that put
its file in the store's directory (§3). A keeper that lies can make any
clear fields bind under a real signature. For an honest maker the husk
binds as its whole bound, so husking a store changes no reading under this
policy; it is the host's own word where it is proven and `P` confirms
it. An object it does not prove CLAIMS, whatever its kind, a content record
included, and is stored and shown as every claim is. It is the meet of `P`
and "proven", so it composes with any policy, and under it the reading is
`P`'s with exactly the unproven objects' events claims, whatever order the
objects arrived in. A history whose actors have no keys reads under any
policy that does not require signatures exactly as it did, and adding
signatures and keys to a history changes no reading under such a policy
(law 42).

**Both readings stay in the database** (§6.7): the CONFIRMED one, under the
host's policy, and the CLAIMED one, under the policy where everything binds. A
store that kept only the filtered reading could not show a claim at all, and
showing one is the whole point of storing it.

## 6. Folds

**A schema's registers.** An entity's REGISTERS are a product, one
component per register the schema names, each a join-semilattice, so the
product is one and folding a stream into it is a monoid action (6). The
schema routes each event to the registers it writes. A register a write
SUPERSEDES in holds its FRONTIER, the writes to it no later write to it
descends from; one that only accumulates is a grow-only set, joined by
union. Each register has a TYPE: its values, a partial order on them, and
the value a write gives it. The order decides no succession; the register's
reading is the MAXIMAL values of its frontier's values, the free completion
of the order: one is a value, and more is a conflict. A type may declare its
register INFLATIONARY, every write `≥` the reading it supersedes; §3's
append refuses a write that is not, before any object exists. The reading
of an inflationary register is the MAXIMAL values of ALL its writes, not of
its frontier's: the register is a join-semilattice whose value is the join
of every write it holds, so the reading is a function of the set of writes
and never of their ancestry or arrival. Where two maximal values are
incomparable, the reading holds both, a conflict, as a frontier's does;
each value is named by the least write that carries it among the writes
that no write of an equal value descends from. In a history where every
write is `≥` every write to its register that it rests on, which is every
history that appends wrote, this reading is the frontier's, write for
write. A write that another writer built below its reading is taken by a
receipt (§3), does not lower the reading, and is reported by `verify`. So
the reading of an inflationary register never falls as objects arrive, and
the reading of a union of object sets is the join of their readings, for
any object sets (law 32). A reading at a down-set, at an instant or under a
policy is the maximal values of the writes in that down-set, dated by that
instant and bound by that policy: a store that holds a write below its
reading still reads, at an earlier instant, the greatest of what was
written by then. A schema MAY
also carry a PRICE: the §7 term each candidate of an entity's reading prices
as, the reading priced as `Least` over them, their meet (law 34); for the
todo, a candidate is a world (4), and for a declared schema, a candidate
of a register that holds terms (below). An entity whose schema has no
price has none at all, which is not `Absent`.

**A schema may be declared.** A schema is a value a store is opened at, and
no object carries it. Beside a schema written as code, one may arrive as
TEXT, in the §2 grammar under the schema language's own closed vocabulary:
`Schema(key, events, registers)`, each `Event(name, fields)` a constructor
whose `Field(name, type)`s are in printed order, a type one of `Text()`,
`Integer()`, `Real()`, `Instant()`, `Reference()` (a §3 name),
`Reference(to)` (the name of an event of the constructor `to`),
`Enum(alternatives)`, `List(item)` and `Term()` (a term of §7), and each
`Register(name, order,
inflationary, writes)` ordered by one of `Discrete()`, `Total()` (over an
integer or a real), `Total(least)` (the same order, over the numbers at or
above `least`, an integer over an integer field and a real over a real
field),
`Machine(covers)` (the reflexive and transitive closure of its `(lower,
upper)` pairs over an enum's alternatives) and `Inclusion()` (a list read as
a set), written by `Write(event, field)`s. It is ADMITTED only when, in this
order: it parses; it is its own canonical print, every set (events and
registers by name, alternatives, covers, writes) sorted, so its name is the
hash of its text as an object's is; its names are unique, and no event's is
an envelope's or the grammar's own, nor, where a field is a term, the name of
a constructor of §7, no event writes one register twice, and no pair of
`covers` repeats; every event has the key field, a text;
every event has `at`, an instant, and `actor`, a text; every
`Reference(to)` names an event of the schema, and every register is
written, by existing fields of one type, the type its order reads; every
machine's covers are acyclic; and every inflationary register's order has a
bottom. A refusal names the first law that fails. An admitted schema's
events print as their constructor with every field in declared order, its
registers are read as every register is (the maximal values of the
frontier under the declared order), but an inflationary one is read as the
maximal values of all its writes, and is held to §3's refusal. A declared
schema's price is the terms that its registers hold (below, "The price of
a declared entity").

A `Real()` field holds a finite 64-bit float. Its literal is a float of §2,
the print that a term's numbers have, so the grammar gains no spelling of
a number. A real is never `-0.0`: a program that gives `-0.0` gets `0.0`,
and the parse of an event refuses the literal `-0.0`, an integer literal
such as `1`, and a literal that is not finite. So each real has exactly one
print, and `Total()` over reals is the order of the numbers, in which no
two distinct stored values compare equal (law 105).

`Total(least=b)` gives the order a least value. The parse of an event
refuses a value below `b` in a field that writes such a register, whether
the register is inflationary or not. So an inflationary register under it
reads `b` before any write: no write is below `b`, and the first write is
asked against `b`. `Total()` keeps its text, its meaning and its name, and
an inflationary register under it is still refused under the bottom law,
by a refusal that names `least` (law 106).

A `Reference()` field, in a list or not, names any object, also of
another store, and neither an append nor `verify` checks it: its text, its
meaning, its name and what `verify` reports of it do not change. A
`Reference(to=E)` field names an event of the constructor `E`, which is an
event of the schema, and so of the store's own history. An append refuses
an event with a `Reference(to=E)` that names an object of the history that
is no `E` event. It takes an event whose `Reference(to=E)` names an object
that the store does not hold, because the event may arrive later, and
`verify` reports it until it does (§3), as it reports a held object that
is no `E` event, which only a receipt brings. To name an object of another
store, a schema declares `Reference()`. Law 21 does not change: a
reference is a field and not a dep, so it adds no edge to the DAG (law
107).

A `Term()` field, in a list or not, holds a term of §7 as a VALUE: a
function from instants to a fulfillment, whose references name entities of
a set of stores (§7.2). The parse of an event builds the term from its
literal with the smart constructors of §7, so it refuses each literal that
the parse of a todo's spec refuses, with the words of the smart
constructor after the name of the field, as in `Aimed.term: Flat.value
must be in [0, 1], got 1.5`. A term prints in its canonical print (§2), so
an event with a term field round-trips byte for byte, and the field adds no
spelling to the grammar. A literal in another form, such as positional
arguments, parses, and the event prints it in the canonical form. An append
writes a term only as deep as a reader parses the object back (§3, law
126): an object writes two levels above a field, `Change(event=E(field=…))`,
so the print of a term in a field nests at most 126 levels, the bound of a
todo's spec, and one level less for each list around it.

Two terms are one value of a register exactly when their canonical prints
are equal, so one value is one stored form. Two terms with one hash (§7.4)
can have two prints, such as `Flat(value=0.0)` and `Flat(value=-0.0)`, and
they are two values: `Discrete()` reads two concurrent writes of them as a
conflict, and `Inclusion()` reads a list of terms as the set of their
prints, which prints alike whatever the order of the list. A term keeps
`-0.0`, as a todo's spec does, so a term field holds every term that a
todo's spec holds. No other order reads a term.

The admitted schema's vocabulary is its events and, where a field is a
term, the 24 constructors of §7: `Absent`, `After`, `Arg`, `Call`, `Conj`,
`Curve`, `CurvePoint`, `Decay`, `Flat`, `Gate`, `Importance`, `Least`,
`Mean`, `Member`, `Offset`, `OffsetBy`, `Periodic`, `Piece`, `Piecewise`,
`Recur`, `Ref`, `RefIn`, `Shift` and `Within`. So a declaration with a
term field that names an event `Mean` or `Member` is refused under the
unique law. The unique law keeps the two sets apart, so
a schema with a term field names no event with one of these names, and a
schema whose events already take one of them cannot gain a term field: it
keeps its text, and a new schema with new event names holds the terms. A
program of a version before `Term()` refuses a declaration that names it
under the grammar law, because `Term` is no constructor of its schema
language; it reads no store at that schema, and so it misreads none.

**The price of a declared entity.** A register HOLDS TERMS when its type
is `Term()` or a list of terms, at any depth. Admission reads this from
the declared types of the fields that write the register, so a schema
states nothing more, and a reader finds the terms of an entity through the
schema's price, without reading a type that it does not know. The price of
an entity (above) is one term for each candidate of each register that
holds terms, in the order of the registers. A candidate that is a term
prices as that term. A candidate that is a list prices as `Least` over its
distinct terms, in the order of their prints, and as `Absent` where the
list is empty. So an entity prices as `Least` over the terms of its
registers (law 34), and an entity with no such register written has no
price. Its function of time is the one of §6.4, built by the same fold as
a todo's: a piece at each instant at which one of its registers is
written, and a register that is not written yet at a piece reads as first
written. A declared entity has no outcome and no tending, so it binds
nothing in the environment, and an `After` or a `Recur` that names it
reads it as never resolved.

So each entity of a declared schema is a NODE of a set of stores (§7.2),
as a todo is. The set that a reader builds over a store at a declared
schema (`fold::stores`) holds a member whose functions are these prices,
with `Absent` for an entity with none. A `Ref(x)` in a term of the store
names the entity `x` of the store, and a `RefIn(store, x)` in a term of
any member names the entity `x` of that store. Every reader of a link then
reads the references of the terms as it reads a todo's (law 133). The walk
steps to each node that a term names. `lacks` names each qualified
reference to a store or an entity that the set does not hold, and a reader
that fetches that store and builds the set again steps into it. An
unqualified reference to an entity that the store does not hold does not
link (`Unknown`). A node whose references return to it is on a loop: it
reads `∅` there, and `loop_path` gives the path, whether the loop passes
through todos, declared entities or both. A store at a schema whose
registers hold no term gives each entity `Absent`, so it adds no step, no
lack and no loop to any walk. A term field that no register writes is a
value of its event and of no reading, so its references are no edges. A
reader links such a term with `link_term`, as a term that is no node's
function.

The DAG does not change. A reference in a term names an entity and not an
object, so an append and `verify` do not check it, `verify` reports none,
and it adds no edge to the DAG (law 21). A term admits a `Call` (§7.5) in
its literal form, and the parse checks no body. The call names its body by
the hash of the body, so its meaning does not depend on the store that
holds the event. A link expands the call with the bodies of the prodrome
that holds the entity, as it expands a call of a todo's spec. The append
never evaluates, links or expands a term. For a store written before this
rule, no stored byte, no schema text and no schema name changes, and each
reading of a register reads as before. A reader that puts such a store in
a set of stores reads its entities as nodes.

Every fold is a projection of one entity's registers at a moment `t` under a
§5 POLICY. A write joins its register when it is dated at or before `t` and
the policy binds it — an event the schema does not ask about joins whoever
wrote it — and what it supersedes is ancestry alone: no clock and no
linearisation picks a winner. Every fold factors per genesis (§3), an entity
keyed by `(genesis, key)`; in a store of one genesis that key reads as the
entity's.

**The todo schema's registers** are its state, spec, content and effects,
which a write supersedes in, and its tendings. An `EffectsRevised` writes the
effects register, and no other kind does. The orders of the first four are
discrete, a value being the event that wrote it, so a reading is its
CANDIDATES, the distinct events of its frontier, exactly as before, in the
order of the names of the objects that hold them, and
twins (§3) are one candidate; the tendings are a grow-only set, ordered by
inclusion. None is inflationary: a `Reopened` after a `Completed` goes
back, which is why a todo's conflicts are shown and priced. Its valuation is
FPL, below. A content record and a `Created` join whoever wrote them.

**The text of a todo.** The short text of a todo is the `text` of a
`Created`, and a content record replaces it: where one or more records write
the content register, the records hold the content, and the register is in
conflict exactly where its frontier holds two or more of them (law 37). Where
no record writes it, the `Created` events are the content. Take the
`Created` events whose `text` is not `''` and of which no other such event
descends. The register is in conflict where they state two or more different
texts, and it then names, for each text, the first of them by name that states
it. A reader that shows the body of a todo in this conflict shows each of
those texts. So two copies of a store that each add one id with another short
text read a conflict, and two that add it with one text read none. A later
`Created` that descends from each of them settles the conflict, and so does a
record that a writer adds, because the record replaces the short texts. A
record also replaces a short text that was written apart from it (law 282).

**The entry registers.** A todo has one register for each entry that an
`EntryRevised` wrote to it, and the id of the entry names the register. An
`EntryRevised` writes the register of its entry and no other register, so a
revision of one entry never replaces another entry, even where the writer
held the other entry. The order of an entry register is discrete, as for the
registers above, and its reading is its candidates. One candidate is the
entry as it stands. Two or more candidates are a conflict. A row shows
such a register whole, and its `conflicts` names the register with its
writes, as for the other registers of a todo. The name of an entry
register is `entry:` followed by the id of the entry in lowercase hex.
The names of the other registers are `state`, `spec`, `content` and
`effects`. The ENTRIES IN FORCE of a todo are the candidates of its
entry registers whose `state` is `in_force`, in the order of the ids of
the entries. A candidate whose `state` is `retired` gives no entry. A
retirement and a revision of one entry that two writers write over the
same heads are a conflict: the revision stays in force, and the register
names both writes. None of the folds of this section reads an entry
register, so the environment, the specs and the function of a todo do
not depend on it. A writer that the policy does not bind is a claim, as
for the other registers (§5).

**The context of a todo.** A GROUP is a todo whose spec in force is a `Mean`
over references to the todos of its store, and a todo is NAMED by each group
that holds a reference to it. The PARENTS of a todo at the instant `t` are
the groups that name it, and the situations (§7.6) that the effects in force
of the todo move, in each candidate of a conflict. A situation is a todo, so
it has parents too, and it can carry entries. The CONTEXT of a todo at `t` is
the list of the entries in force at `t` of the todo and of each ancestor of
the todo, each with its distance. The distance of an ancestor is the length of
the shortest way up from the todo, and the distance of the todo is 0. Each
ancestor is read once, at its distance. The list is in the order of the
distance, then of the id of the ancestor, then of the order of the entries in
force. A todo under two groups has both lines of ancestors, and a todo that
no group names and whose effects move no situation has only its own
entries. A CUT of a context for a budget of `n` bytes is its longest prefix
whose words hold at most `n` bytes. So a cut drops the entries of the
farthest ancestors first, and the entries of a root go first.

The effects register holds what doing the todo does (§4). Its reading is the
`Effects` of each candidate: one candidate is the effects in force, and two or
more are a conflict, which a row shows whole (§6.7). A todo that no
`EffectsRevised` wrote reads the one candidate `Open(moves=())`. None of the
folds of this section reads the effects register, so the environment, the
specs and the function of a todo do not depend on it. A writer that the
policy does not bind is a claim, as for the other registers (§5). The
command line's `show` prints the candidates of the register as the line
`effects`, each as the literal that `effects` takes (§4), with no line for
the one candidate `Open(moves=())`, and `show --json` adds the key
`effects`, the array of those literals, with that one literal where no
`EffectsRevised` was written (law 208).

1. `env(t, policy)`, the environment, in two halves. `outcomes : TodoId →
   set of candidate bindings`: the candidates of the todo's state register,
   each `Completed(at)` or `Cancelled(at)`, with "open" a candidate where a
   `Reopened` is one; a todo whose one candidate is open is unbound.
   `tended : TodoId → set of instants`: the instant of every binding
   `Tended`, a grow-only set folded by union, so nothing removes a tending
   and no order among them matters. Only events the policy says `Binds`
   write either half.
2. `specs(t, policy)`: the candidate specs of each todo's spec register,
   written by a record's payload (whoever wrote it) or a `SpecRevised` the
   policy binds. A record with no spec does not write the register.
3. `content(t)`: the candidate records of each todo's content register,
   whoever wrote them — no policy parameter: content renders, and §6.7 marks
   the row instead.
4. `flatten(t, policy) : TodoId → Term`: one function per todo. Its head is
   `checklist(first spec ever, first checklist length ever)`, from the writes
   no other write to their register precedes; at every moment a spec, a
   checklist length or the bound state changed there is a `Piece(at, term)`:
   a flat 1.0 while resolved, else `checklist(spec in force, items in
   force)`, or `Absent` where that is no term; assembled by `mk_piecewise`. "Spec" and "items" are the
   payload's two readings (§4) and the whole of what a record contributes. A
   `Tended` puts no piece: it is care and not a transition, and the terms
   that read tendings read them from the environment (§7.3), so no stored
   function changes meaning. The head extends to −∞: a todo's function is
   total over time, and before anything was recorded about a half its unit
   is the earliest recorded demand of that half. A completion recorded
   before its record therefore stands against the demand that the record shows it
   had. Consequence: the prefix law (§9.2) is exact for every moment after a
   todo's first spec and first checklist are recorded; a late first half
   re-heads the curve before it. Absent when there was never a spec or a
   checklist. `checklist(own, n)` is `own` when `n == 0`; `Conj(n ×
   Flat(0.5))` when `own` is `None`; else `OffsetBy(own, Conj(…))`.

   **A conflict prices as its most urgent world.** A WORLD of todo `x` picks
   one candidate from each of `x`'s written state, spec and content
   registers; its log is the log less the other candidates of those
   registers. The term in each piece is `Least` (§7) over the worlds in force
   at that piece's instant, each world's term as above, so one world is the
   term above byte for byte. The worlds where `x` is open come before those
   where it is resolved, then they are in the order of the specs, and then of
   the content records. Of equal terms the first stays. Low is urgent, so a
   conflict rises and never
   sinks, and nothing picks a winner. Taking the most urgent spec and the
   most urgent state separately could build a combination no writer wrote; a
   world is always a reading some writer's view contains. The worlds are the
   product of the three candidate counts, and a conflict is shown and
   settled by the next write, so they are few.
5. `history(policy)`: the environment as a function of time. `history.at(t)`
   is the registers folded at `t`, which change only at the instants writes
   are dated; the tendings, a grow-only set, are their own history. No
   causal order enters it. It is a SCHEDULE: a value before any write, and
   from each instant a write is dated the registers folded there, its value
   at `t` that of the last such instant at or before `t`. Every fold at a
   moment above is this schedule, under its policy, read at `t`, and
   `flatten`'s pieces are it priced.
6. **Registers** over nodes `(name, parents, event, genesis)`, under any
   schema; for the todo's, one register
   per `(genesis, kind ∈ {state, spec, content}, todo)` holds its frontier,
   the writes to it that no later write to it descends from. A `Tended`
   writes no register: it joins the tendings, a grow-only set kept beside the
   frontiers, so concurrent tendings are their union and never a conflict.
   `extend(state, nodes)` is a monoid action. SUPERSESSION IS PER REGISTER:
   a write supersedes exactly the writes TO ITS OWN REGISTERS that it
   descends from, through any path; descending from a write in another
   register supersedes nothing there, and a conflict is two or more writes
   to one register none of which descends from another (law 37). A write
   that descends from a conflict settles it, and nothing else does: a merge
   settles nothing. The content register of a todo that no record
   writes is the one register that conflicts on its values and not on its
   writes: it is in conflict where its `Created` events state two or more
   texts (law 282).
   Ancestry is indexed within each `(genesis, todo)` for changes, whose deps
   never leave a todo, and over every legacy object for legacy objects, so
   only a mixed store pays for both. `conflicts_of` names each register whose
   frontier holds more than one write, and the content register of a todo that
   no record writes where two short texts stand against each other ("The text
   of a todo", above).
7. **The entry**, under a schema with a valuation; here the todo's.
   `entries(nodes, t, policy) : [Entry]`, one row per todo
   any event mentions, per genesis and by id. It is the composition of the
   folds and §7, stated once so every consumer performs it once. With
   `confirmed` the registers under the policy: `outcome` is the todo's
   candidate bindings, one member where nothing conflicts; `claim` is the
   candidate bindings under everything-binds, where their kinds differ from
   `outcome`'s, absent where they agree, and a row prints a claim of "open"
   alone as no claim; `spec = flatten(…)[todo]`, `Absent`
   (§7) where the todo has none, and `value` the standing at `t` of
   `link(node, stores)` (§7.2) under `confirmed`'s environment, where the
   node is the todo's prodrome and key and `stores` holds `flatten(…)` over
   each prodrome of the DAG, the legacy one included, with `Absent` for every
   other todo it mentions — so `value` is a number, `absent` where it reads
   `∅` or the todo is on a loop at `t` (the entry then holds the loop path),
   or, where the walk at `t` meets an unknown todo, those todos, and under a
   conflict it is the least over worlds; `content` is the names of the candidate content
   records, sorted, and never the records — a consumer that wants the
   payload looks the object up, because what a record MEANS is the host's;
   `conflicts = conflicts_of(confirmed)[todo]`; `stream` is every node whose
   event names the todo, in causal order — the one reading the linearisation
   orders, and since deps never leave a todo, Kahn's algorithm over the
   todo's own objects. CAUSALITY FIRST: a change rests on every write to
   its entity its writer held (§3), so a writer's own writes to one entity
   stream in the order it wrote them, whatever registers they touch and
   whatever instants they carry (law 36), and a write that reached a writer
   before it wrote streams before its write. The name breaks a tie only
   between writes that truly were concurrent; no instant ever does, so a
   host never stamps instants apart to order its own writes. A todo whose
   events are all dated after `t` is still a row, open and `absent`: `t`
   asks what is believed. `begun` is the least instant that an event of the
   row's `stream` carries, of any kind. A todo EXISTS at `t` when `begun ≤
   t`: its first event of any kind makes it, and no particular kind does. A
   todo that content records alone make, with no `Created`, exists from its
   first record. A list of what exists at `t` (an open list, a closed list)
   keeps exactly the rows that exist at `t`, so a list and a todo's own row
   name one set of todos (law 87). The open list holds a row whose one
   candidate is "open", and no row in conflict with an outcome. A row whose
   outcome binds at `t` exists
   at `t`. A
   LIST of entries is in one order, defined here and by no host: ascending
   in value, ties by `(genesis, id)`, then every row with no number, `absent`
   or not linking, by `(genesis, id)`. A reader may give a tie key: it
   compares after the number and before `(genesis, id)`. The key `order` of a
   JSON row is this order. The table of the command line is in the same order
   of the number that it prints first, the price where there is one root
   (§7.6).
   THE WORDS OF A ROW name each call of its `spec` (§7.5) by the names of
   its own prodrome (§6, "The registers of a name"), read under the policy
   over every write; they change no value, and a name of another prodrome
   never names a call. A reader prints a call of the body `h` as the first
   name, in the byte order of the names, whose register reads `h` alone; as
   a name and `?` where no name reads `h` alone and a name reads it in a
   conflict; and as `#` and the first 8 characters of `h` otherwise. It
   prints each argument as the words that write it: a number, an ISO
   instant, a span of whole days (`3d`) or hours (`12h`), a todo id, and,
   for a term, `0.7` for `Flat(value=0.7)`, the id for `Ref` (`todo:ID`
   where the id reads as a number) and `STORE/TODO` for `RefIn`; any other
   argument prints as its term with its calls by name, and a subterm with
   no call prints as its canonical print (§2). The reader never prints a
   body: `claim(0.7, 0.4)`, and not its expansion. The JSON of a row (the
   command line's `list --json` and `show --json`, and the WebAssembly
   module's `entries`) keeps every key of release 0.11.0 with its value,
   `spec` the canonical print and `unlinked` the library's words with no
   name, and adds four keys: `shown`, the function with each call by its
   name, which is `spec` for a function with no call; `calls`, each body
   that the function calls, in the order of its first call, as
   `{definition, head, names, text}`: the hash, the word that a reader
   prints (`{"kind": "name", "word": …}`, `{"kind": "conflict", "word": …}`
   or `{"kind": "none"}`), the names whose register reads the body and no
   other, and the line that the command line's `show` prints for it;
   `unexpanded`, where the row does not link at `t` for a call that did not
   expand, the finding of each such call in the library's words with the
   name beside the hash, and `null` otherwise; and `waits`, the references
   in force of the function at `t`, the first steps of its walk (§7.2, law
   113), as `{store, entity}` with `store` `null` for the row's own
   prodrome, so that a reference of the expansion of a call counts. The
   answer that holds the rows adds `definitions`: one member for each
   prodrome that holds a `Defined`, `{genesis, names}`, with each word of
   the prodrome and the hashes of the bodies that its register reads under
   the policy, sorted, none for a word that the policy binds no `Defined`
   of. A program that reads 0.11.0's keys reads this JSON. Where the store
   has one root (§7.6), the command line's `list --json` and `show --json`
   add one key to each row, `price`: the number of the price column of
   `list`, at full precision, or `null` where the row has no number (law
   207). Each row whose level (§7.6) is not its own reading, because the work
   of other todos changes it, also has the key `level`. The WebAssembly
   module's row has neither key.
   `confidence` shows whether the
   answer is the confirmed reading whole: a claim refused, a candidate
   content record the policy does not `confirm`, or both. Checked against `conformance/view/*.py` — SEEDED, not
   taken from the reference like the rest of `conformance/`: random logs
   drawn from this crate's own generator (`core/tests/common/mod.rs`'s
   `a_log`, the one `core/tests/all/fold_laws.rs`'s properties draw from too)
   under a fixed seed, folded at several instants under two reference
   policies. Their `untrusted` fields are read through the reference policy;
   the stored bytes and every expected answer are unchanged.
   No program writes these files. A row changes by hand, as
   `conformance/README.md` describes.
8. **The list of several stores** (`join::group`, `join::list`). A host
   loads each store from an ADDRESS, a place that serves the store's
   objects, such as a URL. The host reads the objects of each address on
   their own, as a replica reads them (§3): it leaves out each object whose
   bytes do not hash to its name, each object that does not parse, and
   everything that rests on one of them (law 40). An address can have a
   PIN: the genesis of the store that the host expects there, for a legacy
   chain its least root. An address that does not hold the genesis of its
   pin is in no store. Two other addresses are in one STORE when they hold
   a prodrome in common, directly or through other addresses, and the
   store holds the union of their objects. So where two copies of a store
   differ, the store holds every object that either copy holds. A store's
   PARTS are its prodromes, each with the objects on which its heads rest.
   The list shows every part, except a legacy chain where two stores or
   more hold one: a reader reads every legacy object as one prodrome, so
   the list cannot keep two legacy chains apart, and it shows neither. The
   ROWS of the list are the entries (item 7) of the union of the shown
   parts at `t`, in the list order of item 7, less each row of a prodrome
   that the list does not show. A row is one entity of one prodrome, so the
   items of two stores never merge, whatever their keys, and a row reads as
   its store reads through the other shown stores (`view::entries_with`,
   law 114; law 135). Each reference in force of a row's function at `t`
   (law 113) is a WAIT, one of three: `Loaded`, a node that has a row;
   `Unheld`, a key that a shown prodrome does not hold; and `Elsewhere`, a
   store that the list does not show, which reads `∅` (law 41). A row names
   the rows whose waits name it as `Loaded`, in the list's order. When the
   list adds a store, each wait on that store becomes `Loaded` or
   `Unheld`, and no other wait changes (law 137). Nothing of the list
   depends on the order of the addresses, except that a store lists its
   addresses in that order (law 136). The WebAssembly class of todos reads
   the list in one call, `Todos.join(addresses, at, untrusted)`, with
   `addresses` as `[{label, pin, objects}]`, where `objects` is the list of
   texts that the page fetched from the address. A row's `waits` lists each
   wait of the row as `loaded`, `unheld` (a todo that another listed store
   does not hold) or `elsewhere`. It omits a wait on a missing key of the
   row's own store, because the row's `unlinked` field already reports
   that todo, as it does for a single store. Each row of its answer is the
   JSON of a row (item 7) with its `key`, its `store`, its `waits` and
   `waitedBy`. A label is 1 to 32 characters of `a-z`, `0-9`, `_` and `-`.
   A part's label is the label of its store's first address, and where the
   store has several parts, that label, `-` and the first 8 characters of
   the part's genesis, or the whole genesis where 8 characters do not tell
   the labels apart. A row's key is its id where the list shows one part,
   and `<label>/<id>` where it shows several.

**The registers of a name.** An entity of the schema of definitions is a
word (§4), and it has one register, `definition`. Its value is the whole
`Defined` event under the discrete order, as a register of the todo schema
is. So a later `Defined` of a word replaces each earlier one that its
writer saw. Two writers who define one word without seeing each other give
the register two candidates. The word is in CONFLICT when the candidates
give two bodies or more; two candidates that give one body read as that
body, with no conflict, because a conflict is about bodies. The names of a
body are the words whose reading holds it, in the byte order of their
text, so "the first name" of a body is the least. A call holds the hash of
its body and never a word (§7.5), so a `Defined` that gives a word a new
body changes no call.

The names are read at no instant: every `Defined` that a replica holds
counts, whatever its `at`. So a `Defined` dated in the future names its
body from the moment that the replica holds it, and the name that a reader
prints beside a call is the one that a write by name would resolve to the
same hash now. A body that a word gave by a write that the policy binds,
and that the register does not read now, WAS that word until the `at` of
the first write that replaced that write, in causal order: the first that
descends from it. That `at` can be earlier than the replaced write's own,
where the replacing write is dated in its past.

**A cache is a tabulation of a pure function.** A CACHE is a set of pairs
of a KEY and a value. A key is two names: the name of a function, which
covers its code and every input that the code reads besides its argument,
and the name of the argument. A program reads a key through a cache as a
partial function: no value is a miss, one value is a hit, and two distinct
values are a FINDING, which a reader never answers as either value. A
reading through a cache equals the function, so a program may drop any
pair at any time. A cache belongs to no history and to no checkpoint.

A HOLDER keeps a cache's pairs, and every holder obeys the same laws (law
57). A holder in memory keeps them in a map. A holder in a file keeps them
in one file, so that a new process reads what an earlier process computed.
Memory in front of a file is the file read through a cache in memory; it
answers what the file answers, and it adds no pair. The JOIN of two caches
is the union of their pairs (law 56). An eviction policy bounds the number
of keys that a holder keeps, in memory or in a file (law 58). To FORGET a
set of keys is to drop them and to erase every byte of their values from
the holder's storage (law 55). A forget erases the values from the file. It
does not erase copies that a file system, a backup or another process keeps.
In particular, another process that holds a doomed pair in memory or in its
buffer of new records can write it again after the forget. So an
application with several processes makes every process forget the keys, or
gives the cache sealed values. A program that must not keep a readable value
gives the cache a value
sealed under a key that it can destroy, with a deterministic encryption, so
that two computations of one value store one value.

**Answers kept by heads.** An ANSWER is the value of a named pure function
at the heads of a history. The function's name covers its code and every
input besides its arguments, such as the policy. The arguments have a name
too. The heads are the tips of the history that the function read. The tips
name exactly the objects read, because the name of an object is the hash of
bytes that include its parents, so the objects read are the closure of the
tips (law 242). A table of answers is a cache of §6 whose key is the name of
the function and, as the name of the argument, the name of the arguments with
the tips as children. It adds no second cache. The table also lists the keys
of each question, a function with its arguments, and only an insert changes
that list.

A history H is below a history K when each tip of H is in the closure of the
tips of K. The NEWEST answers to a question are the kept answers whose heads
no other kept answer's history strictly contains. Answers at incomparable
heads are all newest, and they stay until a later answer replaces them. A
newest answer does not depend on the order in which answers arrive (law 243).
A program that reads an answer asks the DAG that holds the history, and the
table does not read a clock.

**A cache file.** A cache file starts with a header of 16 bytes: the eight
bytes `FF 70 72 6F 64 6D 63 31` (`FF` and `prodmc1`), and a generation, a
64-bit big-endian count that a writer raises each time that it compacts the
file. Records follow the header. A record is, in order: the mark
`FF 6D 72 00`; the length `n` of the value, 32 bits big-endian, at most
`2^26`; the 32 bytes of the digest of the function's name; the 32 bytes of
the digest of the argument's name; the value, which is the canonical print
(§2) of its literal; and the CHECK, the SHA-256 of every byte of the record
before it. A reader reads only a record whose check holds and whose value
parses as the type that it expects. A DEAD record keeps its mark and its
length, and has zeros for the rest of its bytes. A reader skips it as a
record of that length, so every reader agrees where the records end. Where
no record starts, a reader goes on at the next mark: the mark never occurs
inside a value, because a print is UTF-8 text without a NUL byte. So a
record that a stop cut short, that a disk damaged, or that a program wrote
in another form is no entry (laws 52 and 54). A file shorter than its
header is a file whose creation stopped, and it reads as an empty cache. A
file that begins with other bytes is not a cache file. A writer appends
records under an exclusive `flock` on the file. First it checks that the
record that it read last still ends where it ended, and otherwise it reads
the whole file again. Then it reads the records that other writers
appended, and truncates a record cut short at the end. A writer removes a
key by making every record of that key dead, a copy that another writer
appended included. A writer COMPACTS a file in place, under the exclusive
lock: it raises the generation, writes the records that it keeps one after
the other from the header, and truncates the rest. A reader that sees
another generation reads the whole file again. A holder keeps an index: for
each record that it read, the record's place, its length and its check.
After another holder writes, the place can hold a dead record, or, after a
compaction, another record of the same key with another value. So a holder
reads a value at a place only when the bytes there are the record that its
index describes: the same key, the same length and the same check.
Otherwise it reads what changed in the file, or the whole file again at
another generation. A holder skips the append of a pair that it already
holds only when it read the record of that pair in this way. A stop during
a compaction can lose a live record: a record that moves toward the header
by less than its own length is overwritten by the start of its own new
copy. What the
file then holds is still a subset of what was written. A holder reads the
whole file into memory to read it again, and a compaction holds the old
file and the new one at once. So a holder needs memory of at most twice the
file's length, and about 100 bytes of index for each key.

## 7. FPL

`Term` is the fixed point of `TermF a`:

```
Flat(value ∈ [0, 1])
Decay(start ∈ [0, 0.98], end ∈ [0, 1], end_date, lead_up > 0 := 7 days, start_date?)
Curve(points)             rows CurvePoint(at, value ∈ [0, 1], label := ''), at least one
Conj(terms, p ∈ [-32, 0] := -4)
Least(terms)              at least one
Mean(members, p ∈ [-32, 0])   rows Member(weight > 0, term), at least one
Offset(delta ∈ [-1, 1], term)
OffsetBy(delta, term)     delta is a term
Gate(gate, body)
Shift(delta, term)
Within(window > 0, p ∈ [-32, 32], term)
Importance(w > 0, term)
After(event ≠ '', anchor, term, pending, needs? > 0)
Recur(todo, anchor, term, pending)
Periodic(period > 0, anchor, term)
Piecewise(head, pieces)   rows Piece(at, term)
Ref(todo)
RefIn(store, entity)      entity is not empty and holds no `/`
Call(definition, args)
Absent()
```

The fields stand in their declared order. Each bound decides whether a
stored text is an object: the parse refuses a term outside a bound. A field
that `?` marks can be absent, and prints as `None`. A field with `:= v` has
the value `v` when a text leaves it out or writes `None`. The instants of
the rows of a `Curve` or a `Piecewise` strictly increase. `Ref.todo`,
`Recur.todo` and `RefIn.store` obey the rule of a todo id (§4). A span fits
in 64 bits of microseconds, and the year of an instant is in 1..=9999.
In the reference,
`TermF a` is `Kernel(KernelF a) | Ref | Call`: `KernelF a` holds the 17
constructors that are not references and not calls, `Ref`
holds both `Ref` and `RefIn`, and `Call` is the call of a body (§7.5). A
closed term (§7.2) is the fixed point of `KernelF` alone. The split is a
property of the reference's types and changes no print, byte, hash or
reading.

Semantics `⟦t⟧(now, env) ∈ [0, 1] ∪ {∅}`, over the real numbers. A program can
round at any step, where its result is within the bound of law 8. `∅` is NO
VALUE: a note, a reference, a proposal nobody has priced has no claim on
attention, and `∅` is not a number — an implementation's value type keeps it
apart (the reference's is `Option<f64>`). It is the identity of composition:
it neither raises nor lowers anything it is composed with.

- `Absent`: `∅` at every instant. It has no field; it prints `Absent()`.

- `Flat`: `value`. `Decay`: 1.0 before `start_date`; 0.98 before `end_date −
  lead_up`; linear from `start` to `end` across the window; `end` after.
  `Curve`: linear between points, clamped outside.
- `Conj`: the power mean, with exponent `p`, of the values of the members
  that have one, each clamped to at least 0.001; `p = 0` is the geometric
  mean; `∅` when no member has a value; empty is 0.5 (`Conj([])` has no
  member to be absent, and keeps its stored meaning).
  `Offset`: `x(1 − |δ|) + max(0, δ)`. `Gate`: `max(1 − ⟦gate⟧, ⟦body⟧)`; an
  absent gate is no gate, `⟦body⟧`, and an absent body is `∅`.
  `Shift`: `⟦a⟧(now + δ)`. `Within`: the power mean of those of the 65
  samples `⟦a⟧(now + i·step)`, `i = 0 … 64`, that have a value, `∅` when none
  does; `step` is `window / 64` to the nearest microsecond, a half to even.
  `Importance`: `⟦a⟧^w`. `Offset`, `Shift` and `Importance` take `∅` to `∅`.
- `Least`: the minimum of the members that have a value, `∅` when none does,
  so `Absent` is its identity, as for `Conj`. `Least([t])` is `t`. It is
  commutative, associative and idempotent: a
  semilattice. It is how a conflict prices (§6.4), since min cannot be
  written with the other constructors — `Conj`'s `p → −∞` limit is min, but
  `inf` is not storable, and `Gate` is a max.
- `Mean`: the weighted power mean, with exponent `p`, of the members that
  have a value, each value clamped to at least 0.001:
  `(Σ wᵢ·xᵢᵖ / Σ wᵢ)^(1/p)`, and `exp(Σ wᵢ·ln xᵢ / Σ wᵢ)` at `p = 0`, where
  `wᵢ` is the weight of the member. It is `∅` when no member has a value.
  With every weight 1 it reads as `Conj` reads (law 152), and scaling every
  weight by one factor greater than 0 does not change its reading (law
  153). A weight of 2 counts a member twice.
- `After`: unbound, `⟦pending⟧(now)`; `Completed(done)`, `⟦term⟧(now − (done
  − anchor))`; `Cancelled`, 1.0, whatever `term` reads. A binding counts only
  when `done <= now`. `pending` may be `Absent`, as `Recur`'s may. Where the
  environment holds several candidate bindings of `event` (§6.1), `After`
  reads the minimum over them of the reading under each.
- `Recur`: with `s = last_tended(env, todo, now)`, the latest tending of
  `todo` at or before `now`: none, `⟦pending⟧(now)`; else `⟦term⟧(now − (s −
  anchor))` — `After`'s slide, from the last pass (§7.3).
- `Periodic`: `⟦term⟧(anchor + ((now − anchor) mod period))`, the remainder
  Euclidean (non-negative), in microseconds.
- `Piecewise`: the piece in force, the last with `at <= now`, else the head
  — which may be `Absent`: priced from a date, or unpriced after one.
  `OffsetBy`: `offset(⟦term⟧, ⟦delta⟧)`; an absent delta is no offset,
  `⟦term⟧`, and an absent term is `∅`. So `checklist(own, n)` with an
  absent `own` reads as the checklist alone.
- `Ref(todo)` and `RefIn(store, entity)`: no reading of their own. Each is
  a variable, bound by `link` (§7.2); the semantics above are defined on
  CLOSED terms only.
- `Call(definition, args)`: no reading of its own. `expand` replaces it with
  its body, with its arguments in place of the body's parameters, before
  `link` reads the term (§7.5).
- **Normal form** (`mk_piecewise`): no pieces means the head; nested pieces
  are spliced; no adjacent equal pieces; instants strictly increasing.
  `Absent` is a leaf and `normalize` leaves it where it is. `normalize`
  pushes `Conj`, `Least`, `Mean`, `Offset`, `Gate`, `Importance` and `OffsetBy`
  under `Piecewise` over the merged partition, translates instants under
  `Shift`, and leaves `Within`, `After`, `Recur` and `Periodic` in place: a
  window, a lookup and a fold of time onto one cycle do not commute with a
  partition.
- **Explain** is a decoration, `Cofree KernelF (value, notes)`: the term's shape
  with each node's fulfillment at the moment its parent used it — `∅` where
  the node has none — plus notes. The SHARE of a member in a power mean of
  clamped values `xᵢ` is `xᵢᵖ / Σ xⱼᵖ`, and 0 for an absent member.
  - `Conj`: `shares`, and `certifies`, the least value that its worst member
    can have, given the value of the conjunction and its count `n` of members
    with a value: `(Σ xᵢᵖ − (n − 1))^(1/p)`, and `Π xᵢ` at `p = 0`. Both are
    omitted where the conjunction is `∅`.
  - `Within`: `peakAt` and `peakShare`, the sample with the largest share, the
    first of equals. The subterm is explained there, and at `now` where no
    sample has a value, without the notes.
  - `After`: `bound`, one of `pending`, `completed`, `cancelled`. `term` is
    explained at the slid instant where it is `completed`, else at `now`. Of
    several candidate bindings, the note is of the one with the least reading,
    the first of equals.
  - `Recur`: `bound`, `pending` or `tended`, and when tended `tended`, the last
    tending, and `agoHours`, the hours since it.
  - `Periodic`: `cycleStart`, the start of the cycle in force.
  - `Piecewise`: `pieces`, their count without the head, and `since`, the
    instant of the piece in force, empty for the head.

  A serialization of one is the term's own
  shape carrying those two at every node.
- **Breakpoints**: the slope changes and jumps of the exact fragment (`Flat`,
  `Decay`, `Curve`, `Absent`; `Piecewise`, `Least`, `Offset` and `Shift` of
  exact parts; `OffsetBy` of one constant and one exact part; and `Conj`,
  `Mean`, `Gate` and `Importance` of constants). They are those of the normal
  form. `Absent` is exact and has none; a `Least`'s include the instants
  where two of its members cross, each to the nearest microsecond, a half
  up. A series over `[from, to]` with a knot at `from`, at `to` and at each
  breakpoint
  between, and one a second before each jump, is the curve; a knot is `∅`
  where the term has no value, and no line is drawn to or from one. The
  series of any other term says that it is sampled: it has the knots of the
  exact parts of its `Piecewise`s, and one at `from + i·step`, `i = 0 … 96`,
  where `step` is `(to − from) / 96`, rounded as for `Within`.
- **Next change** (`observe::next_change(term, now, env, observation)`): a
  view shows a value at a precision, so what it draws is a function of the
  OBSERVED value. An `Observation` is a quantisation: `[0, 1]` in `n ≥ 1`
  equal steps, a value read as the step it rounds to (`down`, `nearest`
  with a half read upward, or `up`), and `∅` read as itself; it is
  monotone, so each step observes an interval and `observation ∘ ⟦t⟧` is a
  step function of time. The answer is `(at, exact)`: the first instant
  after `now`, on the microsecond grid, at which the observed value
  differs from its value at `now`, or none for never. EXACT on the exact
  fragment: affine between its breakpoints, so the step inside each
  stretch is found by bisection against the evaluator itself, and constant
  past the last. SEARCHED elsewhere, and exact too. An enclosure of the term
  over a stretch of time holds every value that the term takes in it: each
  atom's range, monotone composites on their children's bounds, a `Within`
  sample by sample (over a large child, over its widened span), `After` and
  `Recur` split where a binding or tending comes into force, and `Periodic`
  folded onto one cycle. A member of a `Mean` with no value anywhere in the
  stretch is no member of the mean. A stretch whose enclosure is the one
  observed value holds no change, and the search halves any other stretch.
  At a single microsecond the search reads the evaluator, so the first one
  that differs is the change. An enclosure over all time that is one value
  proves never, which is exact. The search looks about a thousand years
  ahead, and its work is limited. Past either limit the answer is a bound
  that is not exact: no change comes before it. `exact` is a fact about the
  answer, not the term's syntax. On the exact fragment the observed
  value from `now` on is itself a schedule, a knot at every step, and the
  answer is its first knot after `now` whose value differs. The environment is a snapshot, read as
  evaluation reads it: a binding or tending dated after `now` comes into
  force at its instant.
  A caller that keeps the earlier of many answers can pass a HORIZON,
  `before`, to `observe::next_change_before` and
  `observe::linked_next_change_before`. An answer before `before` is the
  answer without a horizon. Any other answer is not before `before` and not
  after the answer without a horizon. Off the exact fragment the search looks
  no further than `before`: the answer is exact where the change is at
  `before`, and otherwise `before` as a bound that is not exact. On the exact
  fragment the answer is the one without a horizon. Without a
  horizon, the two functions are `next_change` and `linked_next_change`.
  `NextChange::sooner` is the earlier of two answers, where none is later
  than every instant, and where the two name one instant the result is exact
  if either is (law 200).
- **From an instant on** (`fpl::onward(term, from)`): the term cut to the
  instants from `from` on. It reads as the term at every instant at or after
  `from`, against every environment (law 229). A layer reads each child at
  the instants that its semantics above name, so the first instant at which
  a child can be read follows from the first instant of its layer: the same
  instant for a pointwise layer and for the `pending` branch of `After` and
  `Recur`; the instant moved by `δ` for `Shift`; the first sample of the
  window for `Within`; and the anchor for `Periodic` and for the `term`
  branch of `After` and `Recur`, because a completion or a tending counts
  only at or before the instant that reads it. A `Piecewise` keeps the piece
  in force at its first instant and each later piece, and reads each piece
  from the start of its stretch. A `Piecewise` left with one piece is that
  piece. The cut of a cut is the cut at the later instant. `observe` cuts
  the term at the instant that it reads from before it answers, so
  `next_change`, `next_change_before`, `observed` and their `linked_` forms
  read no piece that ends before that instant: such a piece adds no cost,
  and a piece off the exact fragment there does not take the term off the
  fragment.
  The cut is a value that a reader computes. No store holds it, and it does
  not change the hash of a term.
- **The time axis.** A term is read at the instants of the time axis: the
  whole microseconds from `-262143-01-01T00:00:00` to
  `+262142-12-31T23:59:59.999999`, the range of the reference's calendar
  type, which holds the grammar's years 1 to 9999 (§2) and more. Every
  instant that evaluation computes lies on the axis. Where the sum or the
  difference of an instant and a span would lie outside the axis, the
  result is the end of the axis that it passes. So `Shift(δ, a)` read at
  `t` is `a` read at `t + δ` where that is on the axis, at the last instant
  where `t + δ` is after it, and at the first instant where it is before
  it. The rule applies to each instant that the evaluator computes: the
  shift of `Shift`, `After` and `Recur`, the samples of `Within`, the
  instant of `Periodic`, the start of `Decay`'s window, and the knots of a
  shifted schedule (a knot before the first instant holds at every instant
  of the axis, so it replaces the head; a knot after the last instant is
  never in force). This rule states what was undefined. A reading inside
  the axis keeps its value, and every vector stays as it was. A term holds
  only spans that fit in 64 bits of microseconds (about 292,000 years,
  inside the grammar's 999,999,999 days) and only instants of the grammar's
  years. Each smart constructor refuses the rest, so a stored term needs no
  check when it is read. Law 92.
- **Depth.** A reader of a term reads each layer by one call of its own, so
  the stack that the reader needs depends on the depth of a term. The DEPTH of
  a layer with no child is 0. The depth of any other layer is the depth of
  its deepest child plus 1, and the depth of a `Piecewise` is the depth of
  its deepest piece. A reference and the leaf of a call that did not expand
  have no child, and a call is one level above its term arguments. The
  normal form never makes a term deeper: it moves a layer beneath a
  `Piecewise`, which adds no level, and it splices nested schedules. The
  chain compiler (§7.1) makes a term at most one level deeper for each
  `After` on a path, where it writes the `Least` of the candidates of a
  conflict, and each such level holds a copy of the body for each
  candidate.
  THE BOUND is 192 levels: the level of the deepest expression that the
  parse reads (§2, 128), and 64 levels more for the layers that a schema
  writes above a stored term, such as a checklist or the `Least` of a
  conflict, and for the link of a short chain. Each level of depth is a
  level of the literal, so a parsed term is never deeper than 128, and no
  stored term is beyond the bound. These keep the bound: each smart
  constructor refuses a deeper term and states its depth, and so does the
  read of a call in its literal form, which builds a call without its
  body; `mk_body` refuses
  a body whose draft nests more than 192 levels, each constructor, call,
  reference and parameter one level; `expand` gives no expanded term deeper
  than the term that it expands or than the bound (§7.5, "Nesting"); and
  the link gives no closed term deeper (§7.2, "Depth"). A `Piecewise`
  stands directly in a `Piecewise` only in the expansion of a call, where a
  piece holds a finding, and the nesting counts each such layer, so a term
  that a program is given has at most twice its depth in layers, and one
  bound more.
  The bound is a rule of the language, and it is measured for the smallest
  stack that reads a term: the stack of one MiB of a program built for
  `wasm32-unknown-unknown`, in a build that optimizes the crates that read
  a term (a release build, or `opt-level = 1`, which this repository's tests
  use). Each reader returns at the bound on that stack with a margin of 1.9
  or more (law 121). A build at `opt-level = 0` takes five to eight times
  the stack: a program built so, or one whose stack is smaller than one
  MiB, runs a reader of a term on a thread whose stack is at least eight
  MiB. A program that builds a term with `Term::new` builds it without the
  bound, as it builds it without every other bound of the smart
  constructors. Laws 119 to 121, and law 124 for the JSON of a term.
- A term has ONE serialization and it is §2's literal print. A JavaScript
  boundary may carry a JSON shape of the same term — the reference one is
  `prodrome-wasm-exports`'s `json` module, lowercase kind tags and spans in
  hours — but that is a boundary's business and not the database's, exactly
  as a rendering is (§1).

### 7.1 The chain compiler

`After` and `Recur` (§7.3) are the terms that read history. Every other
constructor is a function of `now` and its subterms, so a term with neither
anywhere in it can be evaluated against no environment at all. The compiler
is that erasure: given a term and the environment as of one instant, it
answers a term with the same reading and no `After` or `Recur` left.

```
compile(term, env) : Compiled
compile_chain(functions, env) : (todo → Compiled) | ChainError::Cycle(path)
```

`Compiled` is the term the compiler produced together with the LINKS it
resolved. Its readers — `term`, `fulfillment(now)`, `explain(now)`, `notes` —
take no environment, and that is the whole claim: a compiled term cannot
consult one, because the constructors that would have been compiled away.

**Per link.** With `After(e, anchor, term, pending, needs)` and what the
snapshot holds about `e`:

- UNBOUND — `compile(pending)`. `bound` answers `None` at every instant, so
  the link is its pending branch and nothing else.
- `Completed(τ)` — `Piecewise(compile(pending), [(τ, Shift(anchor − τ,
  compile(term)))])`. Before τ the link is unbound; from τ the body slides by
  the slippage, and sliding `now` by a constant IS a `Shift`.
- `Cancelled(τ)` — `Piecewise(compile(pending), [(τ, Offset(1.0,
  compile(term)))])`. `x·(1 − |1|) + max(0, 1) = 1` for every `x`: the moot
  constant is a graded offset at δ = 1, and writing it as one keeps the mooted
  demand in the tree where a reader can still see what was dropped.
- A CONFLICT, several candidate bindings of `e` (§6.1) — `Least` of the link
  compiled under each candidate, so the compiled term reads what §7's
  `After` reads and law 13 holds as stated.

So each link contributes ONE graded offset δ ∈ [0, 1] — its MOOT GRADE, 1
where the upstream was cancelled and 0 everywhere else — applied with §7's
corrected form; δ = 0 is elided because `offset(x, 0) = x`, and so is a zero
`Shift`. An offset of `∅` is `∅`, and a cancelled upstream is moot whatever
the body reads, so a body holding an `Absent` is written `Gate(compile(term),
Flat(1.0))` instead: `max(1 − x, 1) = 1`, an absent gate is no gate, and the
dropped demand stays in the tree. The result is `normalize`d, so a chain (A
needs B needs C) is ONE
schedule at the root over the merged partition of the links' instants, and not
three freeze quantifiers the evaluator re-enters at every sample.

**Per recurrence.** `Recur(todo, anchor, term, pending)` with the snapshot's
tendings `s₁ < … < sₙ` of `todo` compiles to `Piecewise(compile(pending),
[(sᵢ, Shift(anchor − sᵢ, compile(term)))])`: `Completed(τ)`'s case once per
pass, exact because `last_tended` picks the latest tending at or before `now`
and a piece at `sᵢ` is in force from `sᵢ` until the next. A recurrence is not
a link: it contributes no note and no graph edge.

**`needs` is the COMPILER's field, not the evaluator's.** §7's semantics have
never read it and this does not change that: consuming it as a VALUE would
move a reading, and the law below forbids that. It is the link's declared LEAD
TIME, and the compiler is the first reader holding it beside the upstream's
actual instant — so a resolved link reports `ready = τ + needs`, the earliest
moment the link's own demand could be met, in its note. A host schedules by
it. The evaluator still does not read it.

**Cancellation is reported, never silent.** Every link becomes a note on the
compiled term — `pending`; `completed` with its slippage and its `ready`;
`moot` with its instant — and `explain` puts the moot ones at the root under
`moot`. §7's "a Cancelled upstream prices as moot and MUST be surfaced by
reporting" is a requirement on the REPORTING, and compiling is where it is
cheapest to honour: a 1.0 from a cancellation is indistinguishable from a 1.0
from a demand met, and only the note shows which of the two it is.

**Cycles are a value.** A single term is a tree and cannot cycle.
`compile_chain` is handed a MAP of todo to function whose links draw a graph
over those todos, and a cycle in that graph is a modelling error the compiler
is the first reader to see whole. It is refused as `ChainError::Cycle(path)`,
carrying the path so the host can name the loop, and never as a partial answer.

**This is an OPTIMISATION and not a semantics change.** Its law is §9.13,
`fulfillment(compile(t, env).term, now, ∅) == fulfillment(t, now, env)`. No
stored byte moves, no vector moves, and a host that never compiles reads
exactly what it read before.

**The cost.** The interpreter consults the environment once per `After` node
per evaluation, and `Within` is 65 evaluations of its subterm — so one link
under a window costs 65 lookups, and a chain of `d` links under one costs
65·d, at every query. The compiler pays one walk of the term (the resolution,
then `normalize`'s merge of the partition) ONCE, and every evaluation
afterwards pays none, because there is no `After` left to pay for.

WHAT THAT IS AND IS NOT WORTH, measured rather than assumed: on a chain of
three links under one window, 2000 evaluations, the lookups go from 390 000 to
0 for a 19 µs compile — and the WALL CLOCK moves about 7% in a release build,
because a lookup in a three-entry map is cheap. The saving being claimed is not
the microseconds. It is that the environment leaves the query path entirely: a
compiled term is a term (§7), so it can be cached, stored, shipped over a wire
and evaluated somewhere that holds no history at all, and the chain it came
from is one schedule a reader can see rather than a nest to re-enter.

### 7.2 References and linking

`Ref(todo)` is "the fulfillment of todo `todo`": a subtodo's parent, a group,
any todo whose demand is composed from other todos', or an unpriced object
that serves one. `todo` obeys `TodoId`'s rule and the constructor refuses
anything else. It is a LEAF of `TermF` and a
VARIABLE: a term holding one is OPEN, and evaluation — `fulfillment`,
`explain`, series knots, the compiler — is defined on CLOSED terms only, those
with no `Ref` anywhere. `Closed`, the fixed point of `KernelF`, is that type.
It has no constructor for a reference, so evaluating an open term is a type
error and not a wrong number, and an evaluator has no case for a reference.

```
link(node, stores) : Linked
link_term(term, prodrome, stores) : Linked
Linked   = a schedule over the time axis, with finitely many knots, of Standing
Standing = Term(Closed) | OnLoop | Unknown(nodes, calls, tooDeep)
```

`link` reads the function of each node EXPANDED (§7.5) with the bodies of
the node's own prodrome, under the limit of the gas of the set, which is
the limit of the reading's policy. The leaf of
a call that did not expand reads exactly as a reference to a node that
`stores` does not hold: the walk steps to it and stops there, and a node
whose walk meets it is `Unknown`, with the finding of the call in `calls`
beside the nodes in `nodes`. With no call in any function, every link is
the link of the terms as they are, byte for byte.

A NODE is a todo as the link names it: the pair of a prodrome and a key. A
prodrome is named by its genesis, or is the legacy chain, which has no
genesis. `stores` is the one input of a link: each prodrome of the reading,
the home prodrome of the term included, with the function of each of its
keys and its environment. `link` replaces every `Ref(x)` with the function
of `x`, linked in turn: bind for the free monad over `TermF`, with nodes as
its variables. A rebuilt `Piecewise` goes back through `mk_piecewise`, so a
spec that is a schedule, landing in a piece, is spliced like any nested
schedule. A closed term is its own link, untouched, as one `Term` stretch.
For a store, a member's functions are `flatten`'s (§6.4) over every todo of
its prodrome — an unqualified `Ref(todo)` names that todo in its own
genesis (§3) — and `Absent` for a known todo with none — a record whose
`spec` is `None`, or a todo only ever created — so `Ref(x)` means x's whole
function, its revisions and its lifecycle, a completed child reads 1.0 from
its completion, and a reference to an unpriced todo links and reads `∅`,
which a conjunction passes over. `link_term` links a term that is no node's
function, as if it were the function of a node of `prodrome` that nothing
refers to, such as the term of a `Term()` field that no register of a
declared schema writes (§6, "The price of a declared entity").

**One value for the rows of a reading.** `Links::new(stores)` is a value
that answers `link`, `link_term` and `lacks` for any node of `stores`, and
keeps the schedules, the components and the stretches that it built for
the next question. Each answer equals the answer of the function made for
that question alone, in any order of the questions (law 117), because the
schedule of a node depends only on `stores` and on the schedules of the
nodes that it reads. `link(node, stores)` is `Links::new(stores)` asked
once. A reader that links every row of a reading makes one value, so that
it builds each schedule once and not once for each row that reads it.

**Depth.** The link gives no closed term deeper than the bound (§7,
"Depth"). Where the term of a stretch would be deeper, the stretch is
`Unknown` with the finding `tooDeep`. The term of a stretch is the function
of the node with each reference replaced, and, in a member that a qualified
reference reaches, compiled. A term that reads such a stretch does not link
there either, as a term that reads a node that the set does not hold does
not link. So in a chain of references, each todo a layer over the next, the
rows that are more than 192 todos from the end of the chain do not link,
with the finding, and every other row reads what it read before. A program
with a larger stack read a number for those rows before this rule: the
rule turns a number into "does not link", and never one number into
another (law 120). The definition of the standing at an instant builds no
term, so a link reads the definition where no term that it builds is
deeper than the bound (law 94). The walk of `lacks` and `loop_path`
keeps its own stack, so a chain or a loop of any length costs
it no depth of the call stack (law 120).

A JavaScript boundary reads back the JSON of every term that the link
gives (§7, the serialization). Each array and each object of a JSON text
is one level, an empty one included. The JSON of a term, as the reference
boundary writes it, takes these levels:

- From the object of a layer to the object of its child: three for a piece
  of a `Piecewise` (the array `pieces`, the object of the piece, the
  object of the term) and for a term argument of a call (the array
  `args`, the object `{"term": …}`, the object of the term) and for a
  member of a `Mean` (the array `members`, the object of the member, the
  object of the term); two for a member of a `Least` or a `Conj`; one for
  any other child.
- Below the object of a leaf: two for the points of a `Curve` and for the
  arguments of a call with no term argument (the array, and the object of
  a point or of an argument); none for any other leaf.
- Around the object of the term in an argument: four in a link (its
  object, the array `knots`, a knot, and the standing whose key `term`
  holds the term), three in a list of stores (the list, a member, and its
  `functions`), and one in the specs of `link`.

A path of a term within the bound holds at most `2 · (192 + 1)` = 386
layers: at most 193 layers that are not a `Piecewise`, and at most one
`Piecewise` above each of them, because the smart constructors splice a
`Piecewise` that stands directly in a `Piecewise`. So such a term nests at
most `4 + 1 + 3 · (386 − 1) + 2` = 1,162 levels in an argument. A path of
193 `Piecewise` layers and 193 calls, each call the piece of a `Piecewise`
and each the one term argument of the call above, over a call with a
number or a `Curve`, nests exactly that much in a link. The reference
boundary (`prodrome-wasm-exports`) reads the text of an argument that
holds a term with a stack of its own, and it reads the term by one call
for each layer. It refuses text that nests deeper than 1,162 levels, and a
path of more than 386 layers before it reads the layers below, with an
error that names the bound. It refuses an object that holds one key twice.
A term deeper than the bound is refused by its smart constructor, with its
depth. So every term that a program is given crosses that boundary both
ways on a stack of one MiB (law 124). On that path, the reader of the JSON
of a term, built with the profile of the reference module for
`wasm32-unknown-unknown`, returns at 725 levels, about 3.8 times the
bound.

**The standing at an instant.** The STANDING of a node at an instant `s` is
what it reads there, and the link is a schedule that reads the standing at
every instant (law 94). The WALK of a node at `s` follows the references of
its function. It takes only the piece in force at `s` of each `Piecewise`,
and a reference that it meets there is a SAME-INSTANT read: the walk goes on
in the target's function in the same way. Beneath `Shift`, `Within`,
`Periodic`, or the `term` branch of `After` or `Recur`, it takes every piece
of each `Piecewise`, and a reference is a MOVED read: the walk takes every
piece of its target, and of everything the target reaches. A node is
`OnLoop` at `s` where its walk returns to it, by a read of either kind.
Otherwise it is `Unknown` with the nodes that
its walk meets and that `stores` does not hold, where there are any; the walk
does not enter, by a same-instant read, a node that is on a loop at `s`.
Otherwise the node reads the evaluation of its piece in force at `s`, with
each reference to a node on a loop at the instant of the read reading `∅`.
So a node that reads a loop, and is on none, keeps a value of its own.
`loop_path(stores, node, s)` is the path of one loop through the node: the
active chain of its walk when the walk first returns, each step marked
same-instant or moved. `steps(stores, term, prodrome, s)` gives the first
steps of the walk of `term`, a term of a function of `prodrome`, at `s`:
one step for each reference of the piece in force at `s` and for each
reference beneath a constructor that moves time, in declaration order, each
marked same-instant or moved. A `RefIn` to a store or an entity that
`stores` does not hold is no step: it is a LACK in its place among the
steps, which names the store and the entity, and says whether the set lacks
the store or only the entity. A reader names with these steps the todos
that a todo reads at `s` (law 113). `lacks(stores, node, s)` gives each lack
that the walk of the standing of `node` at `s` meets, in the order of the
walk, each once (law 115). A lack reads `∅` (law 41), and a reader names it
so that a person can give the store.

**Refusals are values.** A loop reads `∅` where and when it is reached: a
todo whose walk at `s` returns to it reads `∅` at `s`, and a loop that the
walk of a row does not reach changes nothing that the row reads. `Unknown`
is "does not link", at the instants at which the walk meets a node that the
set does not hold: for a store, an id that its prodrome has never seen. So
`link` is total and never loops, and a revise that removes a reference from
the piece in force removes a loop from the revise's instant on.

**A qualified reference.** `RefIn(store, entity)` is "the fulfillment of
`entity` in the prodrome `store` names": a term in one store priced by an
entity in another, such as a proposal priced by the todo it serves. `store`
is a genesis's name or a name the host declares for one, and obeys
`TodoId`'s rule, which a genesis's 64 lowercase hex does; `entity` is a key
as a nest's path holds it, not empty and holding no `/`. It is the same
variable as `Ref` with a qualifier: `Ref(todo)` is `todo` at home.

```
stores = { prodrome → (specs, env) }, names : name → genesis
```

`stores` is a SET OF PRODROMES, the host's environment, passed in (a
schema never reads another store): each member by its prodrome, its
entities' own functions and the environment its terms read. No name and no
genesis names the legacy chain, so only its own terms read it. A
`RefIn(s, x)` binds to `x`'s function in the member `s` names (a declared
name's genesis, else `s` read as a genesis), linked THERE, so an
unqualified `Ref` inside it names that member's own entity, and compiled
against that member's environment (§7.1), so no `After` or `Recur` of it
reads the history of the term it lands in. Each node that a qualified
reference reaches, and each node that it reads in turn, is compiled
against its own member's environment before another member's term holds
it; a node that the linked term reaches by unqualified references alone is
not compiled. By law
13 it reads, at every instant and under any environment of the term it
lands in, what `x` reads in its own prodrome. A store the set does not
hold, or an entity its member does not, links to `Absent` and reads `∅`:
what a store does not know of another prices no claim, and once a sync
brings it, the reference reads it. Every unqualified `Ref` means exactly
what it meant, and links alike under any `stores`. A loop across members
reads `∅` as a loop within one member does. A node is its prodrome and its
key, so a loop that leaves a member and comes back to it returns to the
node where it started. A node of another member is named `genesis/entity`
in a path.

**The rows of one store through other stores.** A reader can list the
rows of one store with prices that read other stores.
`view::entries_with(nodes, t, policy, others)` gives the rows of `nodes`
alone. Their prices read the set `view::stores_with(nodes, t, policy,
others)`: each prodrome of `nodes`, and each member of `others` whose
prodrome `nodes` does not hold. A member of `others` whose prodrome `nodes`
holds is not read, so the rows of `nodes` read `nodes`' own objects. A
store is named by its genesis, and a directory is only where a copy of it
is. So a host builds `others` with `fold::stores` over the union of the
objects of every copy that it reads, and two copies of one store are one
member, their objects joined. Over distinct geneses, the set is
`fold::stores` over the union of `nodes` and those objects, and each row
reads as its node reads in the union (law 114).

**A snapshot.** A SNAPSHOT of a node is its link over all of time, as one
reading gives it, written as a term with no reference and no call. It
means a function of time: the function that the node read, at every
instant, in the reading in which it was taken, with that reading's
policy, the bodies of each prodrome of its set, and its set of stores. A
snapshot is a courtesy of a writer, and not a new construct: the stored
term is a plain term of §7, written in a plain `SpecRevised`, and no
reader knows that it is a snapshot. So no later write, no body that
arrives and no store that is absent changes what it reads, and two readers
who hold the object read it alike (law 104).

```
snapshot(links, node) : Taken | Unsnapped
Taken     = (term, lacks, reads)
Unsnapped = OnLoop(stretch) | Unlinked(stretch, unknown) | TooDeep(depth)
          | Unprintable(why) | Nests(nesting)
```

`snapshot` takes the link of `node` in the set of `links` (`Links::link`):
a schedule of standings. Where every stretch is a closed term, the
snapshot is that schedule as one `Piecewise`, with the closed term of each
stretch compiled against the environment of the node's member (§7.1), so
that the term reads against no environment what the node reads with its
own. The term of each stretch is the one that the link gives: each call
expanded with the bodies of the prodrome that holds it, each reference
replaced, and each node that a qualified reference reaches compiled
against its own member's environment. A stretch on a loop has no term,
because a loop reads `∅` where a reader shows the loop and a term holds
no loop; a stretch that does not link has no value. So a node with such a
stretch has no snapshot, and the refusal names the first such stretch.

**What the snapshot reports beside the term.** A qualified reference that
names no node of the set, because the set holds no member of its store or
the member holds no such entity, reads `∅` (law 41), in the link and so in
the snapshot. That is the value that the reading read, so `snapshot` writes
it, and it reports each such reference that the walk of the node meets at
any instant (`Taken::lacks`), with the first instant at which the walk meets
it. The walk takes the same steps between two knots of the schedules of
the functions that it reaches, so `snapshot` asks the walk of §7.2 for its
lacks (`lacks`) at the first instant of the axis and at each such knot: a
store that only a past piece of the function reads is reported too. An
unqualified `Ref` to a todo that the set does not hold does not link, so it
is refused (`Unlinked`); a qualified reference that names no node is
reported, and a writer refuses it as one rule with that one: each reference
of the function that names no node of the set, at any instant, keeps the
snapshot from being written. `Taken::reads` is the node and every node of
the set that its function reads, in any piece.

**What the reading at the write leaves out.** The reading at an instant `w`
holds the writes dated at or before `w` (§6). A write that the store holds
and that is dated after `w` is no part of that reading, and so no part of
the snapshot. For example, a store holds a revise of `a` dated 10 January
that puts `a` on a loop, and a snapshot of `a` is taken at 5 January: the
snapshot reads a value on 11 January, where `show a --at 2027-01-11` shows
the loop. A loop or a stretch that does not link is refused only where the
reading at `w` holds it. The command line names, on the standard error, the
first write that the stores hold, to the node or to a node of
`Taken::reads`, and that is dated after `w`, and the `--at` that takes it.

`chain::compile` normalises its result, and the normal form moves the
knots of a `Piecewise` under a `Shift` by the shift, so it can build an
instant outside the years 1 to 9999 that the grammar prints. The smallest
such term is `Shift(delta=timedelta(days=-1), term=Piecewise(head=…,
pieces=(Piece(at=datetime(9999, 12, 31, 12, 0, 0), term=…),)))`: it prints,
and its normal form holds the instant 10000-01-01T12:00:00. A snapshot
compiles each stretch without that final normal form, which reads the
same at every instant (law 5), so the snapshot of that term is the term
itself. A node of another member is compiled with the normal form where
the link reads it, so a snapshot of a todo that reads such a node holds
the instant, and it is refused (`Unprintable`), with the refusal of the
smart constructor that names the instant. The compiled term can be one
level deeper for each `After` of a conflict, so a term deeper than the
bound of §7, "Depth", is refused too (`TooDeep`). Each layer is rebuilt by
its smart constructor (`Closed::printable`), as the parse of its print
rebuilds it, so the term prints and its print parses to the same term. A
term within the bound of depth can still print deeper than the parse reads
(§2): an object writes two levels above the term of its event,
`Change(event=SpecRevised(spec=…))`, so the NESTING of the print of the
term (§2, the level of its deepest expression) is at most `MAX_DEPTH − 2`,
126 (`TERM_NESTING`). A deeper snapshot is refused (`Nests`), because the
store refuses to write an object that nests deeper than the parse reads
(§3, law 126). Each layer of a term holds its children one level or more
deeper in its print, so a term within `TERM_NESTING` is within the bound
on depth.

The command line writes a snapshot with `--snapshot-of TODO` or
`--snapshot-of DIR/TODO`, at the write's instant, and the note of the write
records where the term came from: `snapshot of TODO as read at ISO`, with the
whole genesis of a todo of another store. The note is the place for it,
because the term holds no reference, a note is no part of any reading,
and every program that holds the object reads it. The words of the term
(the line `stated` of `show`) are `--term` with its print, because no
other words write it again: the words `--snapshot-of TODO` write the
price of `TODO` as it reads at their own write. The command line refuses
a snapshot that reports a lack, with `--with DIR` for a store that it did
not read, and it refuses a `--term` whose print nests deeper than
`TERM_NESTING`. `show` gives a price whose words are `--term` the line
`priced by`: the actor, the instant and the note of each write that the
reading of the spec register names under the policy at the instant, one
line for each candidate of a conflict. `show --json` carries those writes
of every price as the key `priced_by`, a list of `actor`, `at` and `note`.

No stored byte moves: `Ref` is a new constructor (§1), and a store without one
reads exactly what it read before. Nor does `RefIn`, a new constructor
beside it: a term without one prints, links and reads as before. Nor does `Absent`, a new constructor too: a
record whose `spec` is `None` reads as `Absent` at the todo, so an old store
reads as before except that a `Ref` to an unpriced todo, refused before `∅`
existed, now links.

### 7.3 Recurrence

A recurring todo is never done: vinegar the toothbrush every two months, pay
the rent on the first. Recording a pass as `Completed` would close it, so a
pass is a `Tended` (§4), which leaves the todo's state alone and joins the
environment's TENDINGS — per todo, a grow-only set of instants (§6.1). Two
replicas' tendings merge by union and never conflict (§6.6).

```
last_tended(env, todo, now) : Instant | None
```

is the latest tending of `todo` at or before `now`, under `bound`'s guard: a
pass recorded later never rewrites an earlier moment. Two terms read time
cyclically:

- `Recur(todo, anchor, term, pending)` repeats from the LAST PASS. `term` is
  authored against `anchor` and re-anchored to the last tending exactly as
  `After` re-anchors to a completion: a pass at `s` reads `term` at `now − (s
  − anchor)`, and no pass yet reads `pending`. `todo` obeys `TodoId`'s rule.
  The toothbrush is

  ```
  Recur(todo='toothbrushvinegar', anchor=datetime(2026, 8, 12, 0, 0, 0),
        term=Decay(start=0.98, end=0.3, end_date=datetime(2026, 10, 11, 0, 0, 0),
                   lead_up=timedelta(days=60), start_date=None),
        pending=Flat(value=0.3))
  ```

  — a decay from 0.98 on the day of a pass to 0.3 sixty days on, restarted by
  every pass, and 0.3 while it was never done.
- `Periodic(period, anchor, term)` repeats ON THE CALENDAR, whatever is done:
  `term` on `[anchor, anchor + period)`, and every instant, before `anchor`
  too, folded onto that cycle by a Euclidean remainder. `period` is positive.
  Rent and quarterly taxes are this.

Neither stores a curve and a `Tended` creates no piece, so `flatten` (§6.4)
gains no case and no stored object changes meaning: this is evolution by
adding kinds (§1). Both are temporal, so `normalize` leaves them in place;
`Recur` reads history, so the compiler resolves it (§7.1); neither is in the
exact fragment of the breakpoints, so a series over one is sampled.

A caution on reading the future, which `After` shares: a pass BEFORE the
anchor reads `term` later than `now`, so a `term` that itself reads history —
a nested `Recur` or `After` — reads it there. `Recur`'s own lookup never
looks past `now`; its body is a function of time like any other.

No stored byte moves: `Tended`, `Recur` and `Periodic` are new constructors
(§1), and a store without them reads exactly what it read before.

### 7.4 The hash of a term

A program identifies the syntax of a term by its HASH, a name of 32 bytes
that it computes from the term alone. Two terms that mean the same function
can have different hashes, for example `Least([t])` and `t`. The hash is not
an object's name: an object's name is the SHA-256 of its print (§3), and no
reader compares the two. The bytes that this section defines are hashed and
never parsed, so they are not a second serialization of a term.

The hash is a fold with one step for each layer:

```
hash(term) = name(own(layer), [hash(child) for each child, in declaration order])
```

**The name of a layer.** `name(own, children)` is the SHA-256 of these
bytes, in order: the five ASCII bytes `memo ` (with the space), the length
of `own` in decimal ASCII digits with no leading zero, the byte `:`, the
bytes of `own`, and then, for each child, the byte 0x20 (a space) and the
64 lowercase hex digits of the child's hash. A hash prints as 64 lowercase
hex digits. The length prefix and the fixed width of a child's hash make the
encoding injective. This is the content name of the memo crate,
`memo::name`, so that `memo::fold` memoises a fold over terms by their
hashes (§6, "A cache is a tabulation of a pure function").

**The bytes of one layer.** `own(layer)` is the constructor's name, then
each field of the constructor in its declared order (the order of the print,
§2), as the field's name, a tag byte and a payload. A NAME is its length in
one byte, then its ASCII bytes. Each count below is an unsigned number of 8
bytes, big-endian. Each tag is one ASCII letter.

| Field | Tag | Payload |
|---|---|---|
| a number `x` | `R` | the 8 bytes of `x` in IEEE 754 binary64, big-endian, with `-0.0` written as `0.0` |
| an instant `t` | `I` | the whole nanoseconds from `0001-01-01T00:00:00` to `t`, each day 86,400 seconds, as 16 bytes of two's complement, big-endian |
| an instant `t` inside a leap second | `J` | the payload of `I` for the instant one second before `t` |
| a span `d` | `S` | the whole nanoseconds of `d`, negative for a span into the past, as 16 bytes of two's complement, big-endian |
| a text `s` | `T` | the count of the bytes of the UTF-8 of `s`, then those bytes |
| an optional field that is not set | `N` | none |
| a child | `C` | none: the child's hash follows in the list of `name` |
| a tuple of children | `L` | the count of the children |
| a tuple of rows | `W` | the name of the row constructor (`CurvePoint`, `Piece` or `Member`), the count of the rows, then each row's fields in this same encoding, with no constructor name before each row |

`Ref(todo)` and `RefIn(store, entity)` are two constructors, and each text
field is a `T`. `Absent` is its name alone. An optional field that is set is
encoded as its kind: `Decay.start_date` as an instant, `After.needs` as a
span.

A call and a body (§7.5) add three encodings:

| Field | Tag | Payload |
|---|---|---|
| `Call.definition` | `H` | the 32 bytes of the hash, in the order of its hex digits |
| `Call.args` | `L` | the count of the arguments, then each argument's tag and payload, with no name: a term argument is `C`, a number `R`, an instant `I` or `J`, a span `S`, an entity `T`, and in a body a parameter `A` |
| a parameter of a body, at a field | `A` | its index as 2 bytes big-endian, then the byte of its sort: `t`, `u`, `r`, `i`, `s` or `e`, the first letter of the sort's name |

A parameter of sort `term` stands where a child stands, so it is a layer
of its own: its `own` is the name `Arg`, then the tag `A` and its payload,
and it has no child. Each other layer of a body has the `own` of the term's
constructor of the same name, with an `A` at each field that holds a
parameter. So two bodies that differ only in the sort of one parameter have
two hashes. A body's hash is the hash that a call to it holds.

**The order of the children** is the order in which their `C` tags and the
members of their `L` and `W` fields occur in `own`: depth first through the
fields, the rows included. It is the order of `TermF::traverse`. For
`Piecewise`, it is `head`, then the term of each piece in order.

For example, `Flat(value=0.5)` has `own` of 20 bytes,
`04 466c6174 05 76616c7565 52 3fe0000000000000` in hex, and no child. Its
hash is the SHA-256 of the ASCII `memo 20:` and those 20 bytes:
`be5c6a29a5d78a2afd3beef0051414f43fac7cf3bafb014379056a8e28eb29a0`.
`conformance/hash.py` holds fifteen terms with `own` and the hash of each
layer, one for each kind of field, one with an instant in the year 10000,
one with a `Piecewise`, and one with a `Mean`. `conformance/bodies.py` holds the same for
seven bodies and eleven calls (§7.5).

**What is canonical.**

- A number is encoded by its bits. Two numbers have one encoding exactly
  when they are equal, because `-0.0` and `0.0` are equal and are written
  alike. A smart constructor admits no `nan`, and a `nan` is encoded by its
  own bits.
- An instant and a span are encoded in nanoseconds, the resolution of their
  types, so the encoding holds every instant and span that a program can
  build, also those that the print refuses (§7, "The time axis"). A term
  that the parse builds holds whole microseconds. Every number of
  nanoseconds fits in 16 bytes: an instant of the reference's calendar is
  less than 2⁷³ nanoseconds from the year 1, and a span of its type is
  less than 2⁸³ nanoseconds long. The reference's instant type can hold an instant inside
  a leap second (the second `23:59:60`), which no parse and no constructor
  builds. Its own tag `J` keeps it apart from the first second of the next
  day, which has the same count of nanoseconds.
- The fields are in the declared order, and an unset optional field is `N`,
  as a field that a literal leaves out reads.
- The order of members is the term's own. `Least([a, b])` and `Least([b,
  a])` read the same and hash differently. A writer that wants one hash for
  one set of members sorts them.

Law 99.

### 7.5 Bodies, calls and expansion

A BODY is a term in which some fields hold PARAMETERS. A CALL is the hash of
a body (§7.4) and a list of ARGUMENTS. The meaning of a call is the meaning
of its body with the meaning of each argument in place of its parameter:

```
⟦Call(h, a₁ … aₙ)⟧ = ⟦bodies[h]⟧ρ   where ρ(i) = ⟦aᵢ⟧
```

Every constructor of §7 is compositional, so the call reads as its body
with the arguments written in place of the parameters (law 100).
`docs/design-kernel-definitions.md`, sections 2 and 3, gives the reasoning.

**The body language.** A body is written in the grammar of a term, with
two more constructors:

```
Arg(index=<i>, sort=<sort>)           a parameter, at a field of its sort
Call(definition=<hash>, args=(…))     a call of another body
```

and `Ref(todo=Arg(index=<i>, sort='entity'))`, the price of an entity that
is an argument. `index` counts from 0. `sort` is one of six names:

| Sort | The fields that take it | Its values |
|---|---|---|
| `term` | every child | a term |
| `unit` | every number field | a finite number in `[0, 1]` |
| `real` | every number field | a finite number |
| `instant` | `Decay.end_date`, `Decay.start_date`, `After.anchor`, `Recur.anchor`, `Periodic.anchor`, `Piece.at`, `CurvePoint.at` | an instant of the years 1 to 9999 |
| `span` | `Decay.lead_up`, `Shift.delta`, `Within.window`, `After.needs`, `Periodic.period` | a span of at most 64 bits of microseconds |
| `entity` | `After.event`, `Recur.todo`, `Ref.todo` | a todo id (`TodoId`'s rule) |

`CurvePoint.label` takes no parameter. An argument of a call in a body can
be a parameter of any sort. The core adds the names `Arg` and `Call` to the
vocabulary of a store (§2).

**What a body must keep.** A body is admitted when each of these rules
holds, and a refusal states the first rule that fails, in this order:

1. The indices of the parameters are `0 … n − 1`, each used, each with one
   sort.
2. Every parameter stands at a field of its sort.
3. An entity field holds a parameter and never a name, and the body holds
   no `RefIn`. So the meaning of a body does not depend on the store that
   reads it.

A field's own bound, such as `Conj.p` in `[-32, 0]`, is not checked in the
body: the smart constructor of the field's layer checks it when a call
expands. A body cannot hold its own hash, because the hash covers every
hash that the body holds. So a body calls only bodies that exist before it,
the bodies that a call reaches form a DAG, and expansion ends. No program
checks this.

**A call.** `Call(definition, args)` is a constructor of the stored term
language. `definition` is 64 lowercase hex digits. Each argument is a
literal: a term constructor is a term, a float or an integer is a number,
a `datetime` is an instant, a `timedelta` is a span, and a string is an
entity. The parse of a call checks only these literal forms, because the
reader holds no body at the parse. A writer builds a call against the
bodies that it holds (`mk_call`), which refuses each call that does not
expand. A number fits the sorts `unit` and `real`, and each other kind of
argument fits the sort of its name.

**Expansion.**

```
expand(term, bodies, limit) : Expanded
Expanded = the terms of §7 with no Call, and a leaf for a call that did not expand
```

`expand` replaces each call with its body, its arguments, expanded first,
in place of its parameters, and expands the calls of the body in turn.
Each layer that a call fills, and each layer above it, is rebuilt by its
smart constructor, so a `Piecewise` that a call brings into a piece is
spliced (§7, "Normal form"). A term with no call expands to itself. A call
does not expand where:

- `bodies` holds no body with its hash: `Undefined(hash)`, shown as
  `definition not held: <hash>`;
- its count of arguments, or the sort of an argument, does not fit the
  body, or a sort refuses an argument's value, or a smart constructor
  refuses a value that the expansion gives it: `Unfit(hash, why)`;
- its gas is more than `limit`: `TooLarge(hash, gas)`.

Where several of these hold, or the call nests too deep (below), the finding
is the first of: `Undefined` of the call; `Unfit` of its arguments, by their
count, then a sort, then a value; `Undefined` of a callee that it reaches;
`TooLarge`; and what the build of the expansion meets first, in declaration
order with the children of a layer before the layer, of a node that is too
deep and a refused value. `why` is `<a> arguments for <p> parameters`,
`argument <i> is not of sort <sort>`, `argument <i>: a unit must be in [0, 1],
got <x>`, or, for another refused value and for the refusal of a body, words
of the program's own.

A leaf with the finding takes the call's place. Only `link` reads it
(§7.2), so a row whose walk reaches the leaf does not link, with the
finding. A call whose PLAIN EXPANSION REACHES a callee that `bodies` does
not hold, in its body, in a body that the body calls, or in a term
argument that the plain expansion copies, does not expand either: its gas
is not defined yet, because the body that arrives adds its nodes. Its leaf
is `Undefined` with the first such callee in declaration order. So the
readings are monotone in the set of bodies: a body that arrives changes
only rows that did not link, into a value or into another finding, at
every instant, under every limit. The cost is locality inside one call: an
unheld callee in a piece of an argument that is not in force blocks the
call that holds the argument, where it is read. A call of the term that
stands in a piece not in force still decides nothing of the rest. A call
inside a body that has a wrong count or sort of arguments, of a callee
that is held, is a leaf in its own place: the body's text alone
decides it. A value that a sort or a smart constructor refuses inside a
body depends on the arguments of the call of the term that reached it, so
it makes that call `Unfit`, as the plain substitution of that call is
refused. The normal form of a `Piecewise` drops the pieces of a nested
schedule that are never in force, so a `Piecewise` that holds a finding in
a piece is kept as it was built, its knots in order and not spliced: no
normal form drops a finding. The leaf never reads `∅`: `∅` is a value that `Least` and `Conj`
pass over, and so a missing body or a lower limit would turn one number
into another. A call that cannot expand turns a number into "does not
link", and nothing else. A call of the prodrome `G` calls the bodies of
`G`, also where another member reads `G` through a `RefIn`.

**Gas.** The GAS of a term is the number of nodes of its PLAIN expansion,
which substitutes each call whose body is held and whose arguments fit the
body's count and sorts, and applies no smart constructor. A call whose body
is not held, or that does not fit, is one node, the leaf. A node is one
constructor of a term; a row of a `Curve` or a `Piecewise` is not a node.
A program computes the gas without the expansion: the gas of a body is
`k_b + Σ nᵢ·cᵢ`, where `cᵢ` is the gas of the term argument `i`, `k_b` the
count of the body's own nodes in its plain expansion, and `nᵢ` the count of
the occurrences of parameter `i` there. A call inside a body composes the
callee's pair with the gas of its arguments, so each body hash is priced
once in one reading. The count saturates at the largest number that the
program holds, and only a comparison with the limit reads it.

`expand` builds no layer that the gas does not count. It decides the fit of
each call, its count, its sorts and its values, before it builds any of
it. It compares the gas of each call of the term with the limit before it
builds the call, and gives `TooLarge` where the gas is more. It looks the
callee of a call inside a body up, and checks the count and the sorts of
the call's arguments, before it reads any of them. It builds a term
argument only where the body reads its parameter, once for each place
that the plain expansion counts, so it never builds an argument that a
call that does not expand drops. Some bounds hold across fields, such as
the order of the instants of a `Piecewise`, so only the smart constructor
of a layer finds them, once the layer's children are built. Such a layer
is not built: the leaf of the call takes the call's place. The layers that
were built before it are part of the plain expansion of the call, whose gas
was compared, so the work stays within that gas. A call inside a body is part of the plain
expansion of the call that reached it, so its gas is never more, and it is
not compared again. Under a lower limit, a row reads the same value
or does not link (law 101).

**Nesting.** The NESTING of a call is the depth of its plain expansion in
which each call stays a node above the expansion of its body. Each
constructor, each reference and each call is one level, and a parameter
takes the level of the place where it stands. A call of the term stands one
level below its place: a call at depth `d` of the term (§7, "Depth": a
`Piecewise` above it adds none) is level `d + 1`. A call written in a term
argument of another call continues the levels of that call. A call whose
expansion has a node below level 192, the bound of §7 "Depth", does not
expand: `TooDeep(hash)`, shown as `the call of definition <hash> nests deeper
than 192 levels`, takes the place of the call of the term, outside every
other call, whose expansion holds the node, and names its body. So an
expanded term is no deeper than the bound. The nesting counts the calls,
because a chain of calls that writes no layer is still a chain of steps for a
program that expands it, and it counts each `Piecewise`, because a body can
nest one `Piecewise` directly in another before the smart constructor splices
them. The gas of a call (below) is computed from the bottom of the chain of
bodies up, each body once, so a chain of any length costs it no depth of the
call stack; a call whose chain reaches a body that the reading does not hold
names that body (`Undefined`) at any depth, and a body that arrives turns
such a call into a number or into the finding `TooLarge` or `TooDeep`, and
never one number into another. `mk_call` refuses a call whose expansion holds
a finding, and a call that is deeper than the bound as a term. `expand`
checks the level of each node before it builds the node, so it builds nothing
below the bound. A row whose walk reaches the leaf does not link, as for any
other finding. **The default limit is 49,150 nodes**: the largest expansion
of nested complements, 14 deep, that a reader built through the smart
constructors and evaluated once within the time of one `prodrome list` of
1,000 todos, as the design note's section 3 measured.

**Where the limit lives.** The limit is a part of the reading's POLICY
(§5): a policy gives it beside the standing of each event, and every policy
gives the default unless its host says otherwise. So two readers of the
same events at the same instant under the same policy read the same, and
the limit is no part of the stored format: nothing is refused at a write.

**The bodies of a prodrome.** The bodies that the calls of a prodrome call
are the body of every `Defined` of the prodrome (§4), of every name and
every writer, each under its hash: a set that grows with the objects and
that the union joins. The set is read at no instant and under no policy, as
the deps of a change are (§5, "Naming is structural, belief is not"). A
call holds the hash of the syntax that it calls, so neither the writer of
the body nor the instant of its event changes what the call means. A
policy decides which body a NAME reads (§6, "The registers of a name"), and
which events that write calls bind. So two replicas that hold one object
set read every call alike, whatever order the objects arrived in (law 118).

A `Defined` is an object of the DAG like any other, so a `Defined` whose
deps name an object that the store does not hold, or one that it cannot
read, waits outside the interior (§3, law 40): its body is not held until
its parents are. The bodies stay a function of the object set, and they
only grow with it.

The store refuses nothing. A row whose walk reaches a call of a body that
the set does not hold does not link, with `Undefined`, whoever wrote the
call, as a row with a reference to a todo that the prodrome does not hold
does not link. A receipt, a pull of a frontier and a selective accept do
not change. To carry a definition into another store, a writer writes the
same body there in a `Defined`; the body has one hash in both stores. A
store that holds no `Defined` holds no body, and its rows read as the rows
of its todos read with no call expanded.

So a `Defined` that arrives or is appended changes the earlier readings of
the rows that did not link for "definition not held" to their readings
with the body, at every instant, also before the `Defined`'s `at`. It
changes nothing else, and it changes no number into another number. This
is the second exception of law 2.

Laws 100 to 103 and law 118.

### 7.6 The value of a plan

A program values a PLAN over a TREE, and prices each ACTION by it
(`docs/design-plan-value.md`). The module `plan` holds the types and the
functions. They change no stored byte. A program weights the members of a
group of the tree with `Mean` (§7).

A SITUATION is a fact with a level, and it has a COURSE. A course has a
closed term and answers, at each instant, `Ongoing(r)` or `Missed(r)`, where
`r` is a reading of §7. `Open(term)` answers `Ongoing` with the reading of
the term at every instant. `Missable { term, deadline }` answers `Ongoing`
with the reading of the term up to and at `deadline`, and after it answers
`Missed` with the reading of the term at `deadline`. No other course answers
`Missed`.

The tree is an expanded term (§7.5). Each reference names a situation by its
prodrome and its entity: a `Ref` names the legacy chain, and a `RefIn` names
the prodrome of the genesis that it holds. A reference reads `∅` at every
instant where the objective holds no such situation, and a call that did not
expand reads `∅`. Each layer of the kernel reads as §7 defines it.

An action has MOVES. A move names one situation, and it gives a bound and a
likelihood `p(a, s)` in `(0, 1]` (§4). The bound is one of three.
`Closes(c(a, s))` is a gain: doing `a` closes the share `c(a, s)` of what is
missing from `s` to 1. `AtLeast(done(a, s))` is a gain too: doing `a` raises
`s` to at least the level. `AtMost(done(a, s))` is a cost: doing `a` holds `s`
at or below the level. An action with a deadline `D_a` also gives, for each
move, the missed level `missed(a, s)`. For an `AtLeast` bound, `missed(a, s) ≤
done(a, s)`. For the other two, the missed level has no order with the bound.
A plan maps some actions to a number of days after now. The action `a`
is DONE BY the instant `t` in the plan `P` where `P` maps `a` to `k`, the
instant `k` days after now is not after `t`, and, where `a` has a deadline,
is not after `D_a`. An action that is done after its deadline is not done
for any reading.

A WORLD says, for each move of each action, whether the move holds. A move
that fails reads as if its action were not done: the situation keeps the
level that the plan without that action gives it, its missed level included.
The moves of one action fail together. Each action has one draw `u_a`,
uniform on `[0, 1)`, and its move to `s` holds where `u_a < p(a, s)`. Let `q_1
> … > q_k` be the distinct likelihoods of the moves of `a`, with `q_0 = 1` and
`q_{k+1} = 0`. The action has `k + 1` nested worlds: the world 0 holds no
move, with the weight `q_0 − q_1`, and for `j` in `1..=k` the world `j` holds
the moves with a likelihood of at least `q_j`, with the weight `q_j −
q_{j+1}`. A world of weight 0 is not read. Actions draw independently, so the
weight of a world of several actions is the product of the weights of its
parts.

An action has one FULFILLMENT `f` in `[0, 1]` for each instant: how much of
the action is done. For an action that is done once, `f` is 0 until the plan
does it and 1 from then. For an action that was done at an instant before
now, `f` is 0 before that instant and 1 from then. An action that recurs has
a `Recur` as its function (§7.3), and `f` is the reading of that term, where
a pass of the plan is one more pass of the todo. A percent that a plain todo
states for itself does not enter the level of another situation: a change of
that number would only rename the point of the link at which the todo stands
now.

The JUDGMENT of a situation is the instant `J(s)` at which a writer last
stated its course. The reading of the course already counts the work that was
done by then, so only what happens after the judgment changes the level. A
LINK `a → s` is a move `Closes(c)` of the action `a` on `s`.

The SHORTFALL of a situation is `1 − level`. Each move and each missed level is
a map on the shortfall, and no map depends on the instant at which somebody
wrote the move. So a stored link means the same whatever is judged or written
after it. The LEVEL of the situation `s` at the instant `t` under `P` in a
world is a fold over the time. Let `b(t)` be the reading of the course of `s`.
The fold starts at `L = b(t)`, and it applies each event after `J(s)` and up
to `t`, in the order of their instants. A move that does not hold in the world
gives no event:

| Event | The level after it |
|---|---|
| `a`, with `AtLeast(D)` on `s`, is done | the greater of `L` and `D` |
| `a`, with `Closes(c)` on `s` and done once, is done | `1 − (1 − L) · (1 − c)` |
| `a`, with `AtMost(D)` on `s`, is done | `Least(L, D)` |
| the deadline of `a` passes, where `a` is not done by it or its move fails in the world | the lesser of `L` and `missed(a, s)`, and `∅` where `L` is `∅` |

An event at the instant of the judgment is before the judgment, except an
event of the plan, which always counts. At one instant, the floors of
`AtLeast` come first, then the shares, and then the costs and the missed
levels. A deadline passes right after its instant, and a deadline at the
instant of the judgment does not count.

An action that recurs gives its links a state at the instant `t`, and not an
event. Its other moves have an event for a pass of the plan alone. Let `f(t)`
be the fulfillment of `a` under the plan. The judgment
already counts what was done of `a` at its instant, so let `φ` be the
fulfillment of `a` at `J(s)`, read without the plan, or 0 where the program
gives no judgment. The FACTOR of the link is

```
factor(c, φ, f) = (1 − c f) / (1 − c φ)
```

It is 1 where `f = φ`, and it is 1 where `c φ = 1`, because the judgment then
counts the whole shortfall as closed. For an action that is done once, `φ` is 0,
and the factor is the `1 − c` of the table. The factors of the actions that
recur apply after all the events: with `R` the product of
`factor(c, φ, f(t))` over the links whose action recurs, the level is
`max(0, 1 − (1 − L) · R)`.

The ACCOUNT of the level of a situation at `t`, under the empty plan, is
this fold with its intermediate values. It holds the instant `J(s)`, the
reading `b(t)`, and each step that changed the level, in the order in which
the fold applies them. A step names its action, its cause and the level after
it. The causes are three: the action was done at an instant, the deadline of
the action passed at an instant, or the action recurs and its factor applies.
The factors of the actions that recur apply as their running product, so the
last of their levels is the level with `R`. The level of the account is the
level after its last step, or `b(t)` where it has no step, and it is the level
of `s` at `t` (law 257). The account of a group holds the level of the group
and the account of each member that has one.

A person says a link as a LEVEL and not as a share. The writer of the link turns
the level `D` into the share once, at the write. With `L` the level that `s`
has now without the action `a`, and `φ` as above, the share is

```
c = (D − L) / ((1 − L) − φ (1 − D))
```

So `s` reads `D` where `a` is done at the instant of the write (law 244). The
divisor holds the shortfall before the cut at the level 0. The share lies in
`(0, 1]` for `D > L` and `φ < 1`. For `D ≤ L` or `φ = 1` no share gives the
level, and the writer refuses the link.

`Least` is the minimum of §7, and `∅` is its identity. A reference to `s`
reads the level at the instant `t`. Where no event happens and no action
recurs, the level is `b(t)`, and it is `∅` where `b(t)` is `∅`. Where a gain
has an effect, a level of `∅` counts as 0. A missed deadline gives no number to
a level of `∅`, so a miss never raises a level. In a situation that the program
gives no judgment, each event is after the judgment.

An event changes the level that is there when it happens. So work after a
missed deadline gains from the missed level (law 250). Two links of one
situation both count: the shares `c` and `d` together close the share
`1 − (1 − c)(1 − d)`, so two half-measures raise the situation more than one.

The fold starts from the reading `b(t)` of the course, and not from the
reading at the judgment. So a measured course keeps its movement after the
judgment. At the judgment, no event counts and every factor is 1, so
the level is the reading of the course (law 215).

A tree of todos is a case of this reading. Each todo is a situation. A todo
that is done has the course `Open(Flat(1))`. A todo that is not done has its
own course, and it is also an action that moves itself, with the bound
`AtLeast(1)` and the likelihood 1. An action that moves itself is done once,
whatever its function, because its course already reads the passes of the
todo. Where the course is `Missable`, the action has the deadline of the
course and the missed level 1. So a todo reads 1 from the instant at which
the plan does it, if the course answers `Ongoing` there, and else it reads
the answer of its course at `t`. A todo whose course answers `Missed` now
reads the missed reading of its course at every instant, in every plan.

Two builders give the course of a todo's own state. `progress(f)` is
`Open(Flat(f))`. `due(deadline, lead)` is `Missable` over `Decay(0.98, 0,
deadline, lead)` with that deadline. The function `translate` gives, for a
term that the command line writes, the leaf of the todo's own state under
the offset of its importance: a priority `Flat(p)` becomes `Offset(p,
Flat(0))`, and a decay `Decay(s, e, D, L)` with `e ≤ s` becomes `Offset(e,
Decay((s − e)/(1 − e), 0, D, L))`, with the same start date. Where the
decay reads 0.98, before its lead-up, the translation reads `0.98 +
0.02·e`; elsewhere it reads as the decay (law 154). `translate` gives no
leaf for any other term.

The value of a plan is the weighted power mean, with an exponent that the
program gives (0.5 by default), of the readings of the root now and 1, 2, 4,
8, 16 and 32 days after now. The reading `d` days after now weighs
`0.1^(d/32)`, and a day at which the root reads `∅` is not counted. The
value is `None` where no day is counted. The power mean of `Conj` and
`Within` is the weighted mean with every weight 1.

The value of a plan in the world where every move holds is `value(P)`. The
EXPECTED VALUE `E(x)` of a plan with `x` done now is the sum, over the worlds
`j` of `x`, of the weight `q_j − q_{j+1}` times the value of the plan in the
world `j`. Every move of an action other than `x` holds. It is not counted
where the plan is not counted in a world that is read.

The price of an action `x` under a plan `P` is a quotient of two values. The
dividend is the value of `P` in the world where every move holds. The divisor
is the expected value `E(x)` of `P` with `x` done now. Where two actions
raise the same situation, each has the gain of doing it next. A price is 1
where the divisor is not counted or is 0, and where the dividend is not
counted. A price above 1 means that doing `x` now costs value.

The price of the actions `X` together is the same quotient, with the worlds
of `X` in the place of the worlds of `x`: the product of the worlds of each
action of `X`. The price of one action is the price of the set that holds it.
A program prices a group by the actions below it. Where `x` has the moves of
one likelihood `p`, `E(x) = p · value(P with x done now) + (1 − p) ·
value(P without the moves of x)`.

A program that prices several sets of actions under one plan `P` reads the
value `value(P)` once, and it reads the level of a situation once for all the
sets. In a world of the set `X`, the level of the situation `s` at the instant
`t` takes what each action that moves `s` gives, as the fold above defines
it, from two parts. The first part is each action that is not in `X`, under
`P` and in the world where every move holds. The second part is each action in
`X`, done now, in the world. The history before now is the same for every set
and every world, so the program folds it once. Only a situation that an action
of `X` moves needs the second part. The result of the batch is the result of
the definition, bit for bit (law 199). The reason is that both readings apply
the same events in the same order: by instant, by kind, and then by the number
of the event. The cost of the batch is in the order of the number of
actions that move situations, and not of its square.

**The gaps of a plan.** A price ranks the actions that exist. The GAPS of a
plan rank the situations, so that a program can see where the objective
needs actions that no one wrote down. `Objective::gaps(P, step)` gives, for
each situation of the objective in the order of the keys, its PULL and its
COVER. The STEP is a number in `(0, 1]`, 0.2 by default, and it is the same
for every situation.

Let `L` be the level of the situation `s` now under `P`, in the world where
every move holds, and `to = min(1, L + step)`. The RISE of `s` takes the
level from `L` to `to` as new work does: it multiplies the shortfall of `s`
by `(1 − to) / (1 − L)` at every instant from now on, or by 0 where `to` is
1. It changes no other situation. The pull of `s` is `value(P with the rise) / value(P)`. It
is 1 where the two values are equal and where either is not counted, so it
is +∞ where `value(P)` is 0 and the rise gives a value above 0.

The cover of `s` is the share of the step that the gains of the actions
already claim. Each action that moves `s` with a gain is done now, and each
gain holds with its likelihood, independently. A cost is no cover, and an
action whose deadline is before now gives none. Let `factor_0(a)` be the
factor that a link of `a` gives `s` now under `P`, or 1 where it gives none,
and `factor_1(a)` the factor where the plan does `a` now. The EXPECTED level is
the level of `s` now, with the factor `factor_0(a) + p(a, s) · (factor_1(a) −
factor_0(a))` for each link, with the mean of the level before and after each
floor of `AtLeast`, weighted by its likelihood, and with each cost and each
missed deadline as `P` has it. Where `P` does no cost now, it is the mean of the
levels of the worlds, because the draws are independent. The cover is

```
cover(s) = clamp((expected(s) − L) / step, 0, 1)
```

Where `L` is not counted, the pull is 1 and the cover is 0. A situation with a
high pull and a low cover is a gap.

The gaps read the levels of the situations and `value(P)` once, as the
prices of a batch do, and they share that reading with the prices: the
value that each pull divides by is the dividend of each price. Then they
read one value for each situation, so the cost is in the order of the
number of situations.

Against a plan whose moves all have the likelihood 1, the plan has one world,
and the price of `x` mixes its worlds exactly. Against a plan that holds an
action with a likelihood below 1, the price mixes the worlds of `x` alone, and
it reads every other move of the plan as holding.

A GROUP is a todo whose spec in force is a `Mean` (§7) over references to
distinct todos, its members. A member is a `Ref` to a todo of the store of the
group,
or a `RefIn` to a todo of another store (§7.2). Each reference is bare, or
under an `Offset` with `δ` in `[0, 1]`. The members of
a group are its PARTS. A group holds no level of its own: a level that
somebody judges, and the work that todos do for a goal, belong to a goal that is
no group. The weight of the member is the weight of its row, and its offset is
`δ`. The reference of a member that is
a group stands for the term of that group, and so the tree of a group is a
term whose references name the todos that are not groups. A group that is
its own member, at any depth, also across stores, reads `∅` in its own place.
The ROOT of a store is the one group of the store that no group of the store
names as a member. Where a directory holds several prodromes, the command line
takes the root of the one with the least genesis for every row. A group of
another store does not count: only the groups of the store decide its root. A
store has no root where it has no group, where each group is named, or where
two or more groups are not named. The exponent −4 is the rule "all of", and
the exponent 0 is the rule "most of". The crates `prodrome-todo` (`group`)
and `prodrome-reading` (`groups`) build the term of a group, read it back,
and give the price of each open todo against the root.

**The facts of a store.** Four facts give the state of the plan, and each has
one register (§4).

| Fact | Register |
|---|---|
| the own reading of a goal, any term, judged or measured | the spec of the goal |
| the parts of a goal, under an exponent | the spec of the goal, a group |
| the work of a todo: for each goal, the share of its shortfall that the todo closes, and its level once the deadline is missed; and the deadline | the effects of the todo (law 168) |
| the level of a goal | none: the plan computes it |

So a judgment and a link write registers of different entities, and they
commute (law 246).

Each todo that an event names and that is not a group is a situation, also
before it exists (§6). An open todo has its function as its course: the
course is the link of the todo (§7.2) over the whole time axis, and not only
the term in force at the instant of the plan (law 268).

The DEADLINE of an open todo comes from its spec in force: the term `d` that
the link holds at the instant of the plan. The todo has a deadline where `d` is
a `Decay` and the link holds `d` at every instant from there up to and at the
end of `d`. The deadline is that end, and no other term gives one. The course
is then `Missable`: its term is the link with `d` in force from the deadline
on. So the todo is MISSED where the end of its spec in force is before the
instant of the plan, and it then reads what that spec reads at its end. A spec
that is no longer in force has no deadline that counts:

| The writes of the todo | Its deadline |
|---|---|
| a `Decay`, revised to a `Decay` with another end, once or more | the end of the last one, also where an earlier end had passed at the revision, and also where the last end had passed when it was written |
| a `Decay`, revised to a term that is not a `Decay` | none |
| any term, revised to a `Recur` | none: the todo recurs |
| any term, where the todo has sub-todos | none: its function is an `OffsetBy` over the sub-todos (§6), and it goes on |
| `Ref(b)`, where `b` is a `Recur` | none: the todo reads `b`, and `b` recurs |
| `Ref(d)`, where `d` is a `Decay` | the end of `d` |
| `Ref(d)`, on a loop at another instant | the end of `d`, unless the loop begins at or before that end; none where the todo is on the loop at the instant of the plan |

A `RefIn` to a `Recur` of another store links as one `Decay` for each
occurrence (§7.2), so the deadline is that of the occurrence that is in force.
Where two concurrent specs stand, the link holds their `Least`, which gives no
deadline.

An open todo that is on a loop at the instant of the plan is a situation that
reads `∅` there, so it stays in the plan and it has a price. At any other
instant of the plan where the todo does not link, its course reads `∅` too. An
open todo that does not link at the instant of the plan is no situation and
does not raise itself, and its moves of other todos stay. A todo that is not
open reads 1 at every instant of a plan. The moves of an action that name such
a todo are left out of the state that the plan values, so no work, no missed
deadline and no cost moves a completed or a cancelled goal, and no action
gains through it (law 248). The other moves of the action and its deadline
stay. The judgment `J(s)` is the instant of the spec in force of the todo, and
the latest one where the register holds several candidates. A `Created` that
holds a spec writes the register, and a todo with no spec has the instant from
which it exists. A new write of the same term is a new judgment (law 245). No
level depends on the instant at which the effects of a todo were written (law
253).

A todo is an action where its effects in force move a todo, and its moves are
those effects. The set of the MOVED todos holds the todos that the effects in
force of the open todos move, or it is a set that the program chooses. An
open todo outside that set also raises itself to 1, beside its effects, and
its own missed level is 1. The deadline of the action is the deadline of its
effects, or none for an `Open`. Where its effects move no todo, it is the
deadline of its course. So a store with no
effects is the tree of todos above. The settlement of a todo decides the
fulfillment of its action:

- an open todo whose function at the instant of the plan is a `Recur` recurs.
  Where the todo is on a loop at that instant, the piece in force of its own
  function decides. The todo meets a deadline only by a pass of the plan. Any
  other open todo is done once;
- a completed todo was done at the instant of its completion. So the goal
  gets the gain with no write on the goal, until its next judgment.
  Where the completion is after the deadline, the todo missed the deadline;
- a todo that was cancelled after its deadline missed the deadline, so the
  goal fell to the missed level at the deadline (law 249);
- a todo that was cancelled at or before its deadline, or that had none, is no
  action.

Each open todo that exists at `t` and is an action has a price. A todo whose
effects register
holds several candidates is in conflict, and its price is the least price
over its candidates. The other actions read their first candidate while a
candidate is priced. An action whose moves the tree does not name has the
price 1 (law 198). A group, a todo that is not open, and an open todo of the
moved set that has no effects have no price.

**What a todo does for its goals.** `Plan::moved_with` takes a set of todos
and reads the store once. For each todo it gives one answer for each
candidate of its effects, in the order of the register. The other actions read
their first candidate. For an open todo, the answer of a candidate is the
answer where the todo holds that candidate alone (law 266).
For each goal that the candidate moves, it gives the level of the goal now,
the level with the todo done, and the missed level of the candidate. Where the
deadline of the candidate is ahead, it also gives the level of the goal just
after the deadline where nothing more is done.

The level with the todo done is the level at the instant of the reading, where
the todo was done at the last instant that still counts: the earlier of that
instant and the deadline of the candidate. So for a todo past its deadline, it
is the level that the goal would have if the todo was done in time. For a todo
that recurs, the doing is a pass (law 267). A judgment of the goal that was
made after the deadline ends the effect of the work before it (law 245). So it
leaves a todo that is done once nothing to add. A pass of a todo that recurs is
a state, so it can still change the level.

**A set of stores.** The plan reads a UNIVERSE `U`, a finite set of stores.
Two copies of one genesis are one member of `U`. A NODE is a pair `(g, k)` of
a genesis and a key of that store. The key of a situation or of an action in
the kernel is a node, where the legacy chain stands for the store that has no
genesis.

The READING of a node `n = (g, k)` in `U` at the instant `t` is:

- the level of the situation at `t`, where `k` is a situation of a member;
- the mean, with the offset of each edge, of the readings of the members of
  `k`, where `k` is a component of a member. A component is a group. An
  unqualified `Ref(k')` in a component of `g` names the node `(g, k')`, and
  `RefIn(h, k')` names the node `(h, k')`;
- `∅`, where `g` is not a member of `U`, and where the member `g` holds no
  `k`.

`∅` is the identity of a mean, so a member that reads `∅` is left out of the
mean. A loop across stores reads `∅`, as a loop in one store does.

An OBJECTIVE `O` is any node that is a component of any member. The ROOT of a
member `S`, `root(S)`, is the one component of `S` that no component of `S`
names. The ACTIONS of `S`, `actions(S)`, are the todos of `S` that act, as
the facts of a store above give them. The moves of an action name keys of its
own store only. `actions(U)` is the union of `actions(S)` for each member `S`
of `U`. The price of an action `a` under `O` is the quotient of this section,
over the tree of `O`:

```
price_U(a, O) = value_U(O, ∅) / E_{U,O}(a)
```

The default objective of an action is the root of its own store.

The function `Plan::read_with` of `prodrome-reading` reads a universe. It
takes the rows of each member, the set of stores of `view::stores_with`
(§7.2) that reads the names of the stores, the moved todos
(`Moves::of` gives the todos that the effects of each store move), the
objective, and the instant of the reading. A member of a group that the set
does not hold reads `∅`, and `Plan::lacks` names its store and its entity, as
`lacks` of §7.2 does. A todo of a member that no row of the set holds reads
`∅`. A reader that finds no one root in a store gives no objective, and
`Plan::read_unpriced` gives the readings of the groups and no price.

A reading of one store through other stores writes nothing in them. The
functions of this section take rows and a set of stores, and no handle that
can append, so the types hold this property, and no test checks it.

**The reading over an interval.** The reading of an objective under a plan
is a function of time. `Objective::reading_series` gives it over `[from, to]`
as the knots of §7: each knot holds the reading at its instant, and a second
knot comes before each jump. The tree of one situation gives its level. A
knot reads the history of each prodrome as it was believed at the instant,
and the courses that the objective holds. Between two changes that the level
counts, the course is a line where its term is exact, and each change maps
it by a monotone piecewise linear function. So the level bends only where a
change falls, where the course bends, and where the course reaches a bend of
one of the maps: the level of an `AtLeast`, an `AtMost` or a missed deadline,
and `1 − 1/k` of a factor `k > 1`, each taken back through the changes before
it. The series is EXACT where each term that the reading
reads is exact and no action that recurs closes a share of a situation.
Otherwise the series holds the samples of a sampled term too, and it says so.
A jump of a situation's level has a knot on each side in both cases (law
256). `Plan::level_series_with` gives this series for a group, over the
objective that `Plan::level` reads, with a set of todos that are done at the
instant of the reading. With no todo in the set, the series is the level where
nothing more is done. With todos in the set, it is the level where those todos
are done now. Each uncertain move of those todos holds in the series. The
series with no todo and the series with one todo say together what the todo
does (law 262).

Laws 146 to 148, 151, 154, 157 to 159, 161 to 166, 169 to 173, 194 to
198, 199, 202 to 206, 210 to 220, 244 to 250, 256, 257, 262, 266 to 268,
277 and 278.

## 8. Types an implementation must have

`Hash` (64 hex), `TodoId`, `Actor`, `Name`; `Schema`, §4's store type as a
parameter — an event vocabulary with its parse and print, the key, instant
and actor of each event, the registers it writes, which events a policy is
asked about, and an entity's registers as a product — carried by value and
never as an existential, since one store holds one schema, its vocabulary
a value the store is opened at (a unit for a schema written as code, its
declaration for a declared one, §6), and beside it,
each only where the schema has it, `Price`, the term each candidate of a
reading prices as (§6), `History: Price`, the terms of each moment of a
price that changes with its history (§6.4), `Bind`, what a `Ref` reads of an
entity in its store (§6.1, §7.2), and `Row`, what a row shows and when it is
provisional (§6.7); `Both<A, B>`, two schemas over one DAG (§4), whose key
and registers are a `Side` of each schema's and whose vocabulary is a
`Union` that only a check of the two vocabularies' names builds; a register TYPE, its
values, their `Order` and the value a write gives it; `Payload`, the todo
schema's record kind as a parameter — a constructor name, a field order, a
vocabulary, a parse, a print, `spec` and a checklist length;
`Standing = Binds | Claims` and
`Policy`, §5's standing as a parameter — one function of an event, carried by
value like the schema and for the same reason, since one store reads under one
policy; `Envelope = Genesis | Change | Snapshot | Sealed | Woven` over a
schema's events, each object's genesis beside it (§3);
`TodoEvent`, the todo schema's events; `Term` as `Fix TermF`, `Absent` among its leaves; a value as
`[0, 1] ∪ {∅}`, `∅` never a number (`Option`); `Closed` (§7.2), the fixed
point of `KernelF`, a term with no `Ref` by construction, which is what every
evaluator takes; `Linked`, a schedule of
`Standing = Term(Closed) | OnLoop | Unknown(nodes, calls)` with private
fields (§7.2); `Node`, a prodrome and a key; `Stores`, a set of prodromes as
a link reads it, each member's functions and environment by its prodrome (a
genesis or the legacy chain), the bodies of each prodrome and the limit of
the gas of one call, and the names a host declares (§7.2); `Body`, a body
that keeps the three rules of §7.5, and `Expanded`, a term with no call and
a leaf for each call that did not expand (§7.5);
`Env`, the environment, each todo's candidate outcomes beside the grow-only
tendings (§6.1, §7.3);
`Explanation = Cofree KernelF Annotation`; `Compiled` (§7.1), a term with every
`After` and `Recur` resolved beside the `Link`s it resolved, whose readers
take no environment because a compiled term cannot consult one, and
`ChainError`, whose
`Cycle` carries the path; `Frontier`, an ordered set of writes, empty for
an unwritten register, and its candidates; `Order`, a partial order on a
register's values (`Discrete` by default, `Total`, inclusion on a set), and
`Inflationary`, a register type's declaration that a write only grows its
reading, and `Climb`, the register of an inflationary type, which keeps its
frontier and the writes that no other write outranks (a strictly greater
value, or an equal value written over it); `Node`, an object at the place its DAG gives it, which only a
DAG makes, since an object's prodrome is a function of the set it is in;
`Folded`; `Replica`, what every store is (§3), and `sync`, generic over
two of them; `Decision`, the store of record locked, the only value a
coordinated decision is asked of and one only a store on disk makes;
`Slot = Sealed | Dropped`, a part of an event under a key, whose sealed
form only a seal and a parse make, and `KeyState = Live | Expired |
Destroyed`, a key of a keyring at an instant, of which only a live key
seals (§3, "A sealed slot");
`Breaks`; `Entry`
(§6.7) over a schema with a valuation, keyed by genesis and key, whose
reading is the schema's (a todo's outcome is a candidate set), whose
function is always
there (`Absent` where the todo has none), whose value is a number, `∅` or
the unknown nodes where it does not link, with the loop path where the row
is on a loop, and whose `Confidence` is a sum with no "provisional for no
reason" inhabitant. Smart constructors validate; records are data; engine
code never calls a raw constructor.

## 9. Laws

Against `conformance/*.py` and on generated inputs:

1. `print ∘ parse` is the identity on every stored object, and `hash(print)`
   is its name. Records included: every `KIND(...)` print in the vectors
   round-trips byte for byte under the payload they were taken with.
   `verify_prints` checks the law over the files of a directory (§3).
   `finding_kinds.rs::a_print_that_is_not_canonical_is_read_and_breaks_law_1`.
2. **Prefix.** Appending a later event changes no earlier moment's reading,
   with two exceptions. The first is the head's unit (§6.4): a todo's first
   spec or first checklist, recorded late, re-heads its curve before it.
   The second is a body (§7.5, "The bodies of a prodrome"): a `Defined`
   that arrives or is appended changes the earlier readings of the rows
   that did not link for "definition not held" to their readings with the
   body, at every instant, also before the `Defined`'s `at`, and changes no
   other reading and no number into another number (law 118). With both
   halves recorded, exact.
   `fold_laws.rs::appending_a_later_event_changes_no_earlier_moment`; the
   first exception is `fold_laws.rs::a_late_first_half_of_the_head_re_heads_the_curve`.
3. Independent events commute; a uniform shift of every `at` changes no
   reading.
   `fold_laws.rs::independent_events_commute` and
   `fold_laws.rs::a_uniform_shift_changes_no_winner`.
4. `history.at(t) == env(t)`: by definition, since both are the registers
   folded at `t` (§6.5). The one function `fold::read` in `dag/src/fold.rs`
   makes each of them, so no test compares two implementations; the vectors
   still check the reading:
   `folds.rs::every_log_folds_to_the_references_env_specs_content_flatten_and_history`.
5. `mk_piecewise` is a normal form: unit, join, idempotent, no adjacent
   repeats. `normalize` preserves every reading, leaves nothing buried, and is
   idempotent.
   `fpl_laws.rs::mk_piecewise_is_a_normal_form`,
   `fpl_laws.rs::mk_piecewise_unit`, `fpl_laws.rs::mk_piecewise_is_idempotent`,
   `fpl_laws.rs::normalize_preserves_every_reading`,
   `fpl_laws.rs::normalize_buries_no_schedule` and
   `fpl_laws.rs::normalize_is_idempotent`.
6. The folds are the register projections (§6), so there are not two
   implementations to compare; conflicts are exactly the registers both
   branches wrote, an entry register among them; a merge settles nothing; a
   descending write settles.
   The function `Frontier::join` in `data/src/fold/frontier.rs` makes each
   fold a register projection: it keeps the writes that no other write
   descends from, and `Frontier::is_conflict` is true when it keeps two or
   more. The program in `conformance/haskell/` computes the registers a second
   time, from this text. The conflict clauses are checked by
   `fold_laws.rs::conflicts_are_the_concurrent_writes_and_a_descending_write_settles`.
7. Interpolation between series knots equals evaluation on the exact
   fragment: a line between two numbers, `∅` between two `∅`s, and a pair
   with one absent end only ever the second before a jump.
   `series_vectors.rs::interpolation_between_exact_knots_equals_evaluation`.
8. Fulfillment within 1e-9 of the reference on every vector; hashes, prints,
   linearisations, frontiers and `verify` findings exactly.
   `fpl_vectors.rs::every_term_prints_evaluates_normalises_and_explains_as_the_reference`,
   `folds.rs::every_log_folds_to_the_references_env_specs_content_flatten_and_history`
   and `dag.rs::every_dag_vector_linearises_tips_parents_and_verifies_alike`.
9. **The view is the composition** (§6.7): on any DAG and at any moment,
   every field of every entry equals the fold it is named by, and the rows
   are exactly the todos the events mention. Against `conformance/view/*.py`
   (seeded, §6.7) on linear chains and against `core/tests/all/fold_laws.rs`'s
   property on random DAGs.

Laws 10–12 QUANTIFY OVER THE POLICY (§5). They are what makes "the host
decides" honest: the database is a two-reading fold with a parameter, and these
show that the parameter can do nothing but select.

10. **The two readings are one under the policy that binds everything.** With
    every event binding, the claimed reading and the confirmed reading are
    equal at every moment: every fold answers the same, no entry carries a
    claim, and no entry is provisional. The empty reference roster is that
    policy and answers alike.
    `fold_laws.rs::the_two_readings_agree_under_a_policy_that_binds_everything`.
11. **A claiming event never moves the confirmed reading.** Append an event the
    policy only lets `Claim`, at any instant and about any todo, and every
    confirmed answer at every moment is the answer it was — the environment,
    the specs, the content, the functions, the whole history. It is stored and
    it is shown; it is not folded.
    `fold_laws.rs::a_claiming_event_never_moves_the_confirmed_reading`.
12. **Standing selects events, not positions.** Because `standing` is a
    function of the object and of a reading of the object set, never of a
    position, folding under a policy equals folding the sub-log of the
    events it binds under the policy that binds everything — and that stays
    true under any permutation of the log, since filtering commutes with
    reordering. Which events count is a function of the object SET (law 42
    for a policy that reads the proof); law 25 is the other half, that no
    linear extension of the DAG reads differently.
    `fold_laws.rs::standing_selects_events_and_not_positions`.

Law 13 quantifies over the ENVIRONMENT, and it is what makes §7.1's compiler an
optimisation rather than a second evaluator.

13. **Compilation preserves every reading** (§7.1). For every term and every
    environment, `fulfillment(compile(t, env).term, now, ∅)` equals
    `fulfillment(t, now, env)` to 1e-9 at every instant — the compiled side
    read against the EMPTY environment, which is the statement's teeth: it
    answers the same while unable to look anything up, because `After` and
    `Recur` are the only constructors that read the environment and compiling
    leaves neither. On `core/tests/all/fpl_laws.rs`'s own generators, the
    `a_term()` and `an_env()` §9.5 is checked over, tendings included; and
    pinned by every §9.8 vector, which the compiler does not touch, and every
    `conformance/recur.py` sample, which it reads the same.

Law 14 quantifies over the SPECS, and it is what makes §7.2's `link` a
substitution and nothing more.

14. **Linking is bind** (§7.2). Linking is total: for every node, term and
    set of stores, `link` and `link_term` return a `Linked`, and never
    refuse. A closed term links to itself, as one `Term` stretch. Where a
    term reaches no loop and no unknown todo, its link is one `Term` stretch:
    `fulfillment` of the link of `Ref(x)` equals `fulfillment` of the link of
    `x`'s function at every instant, linking against specs that still hold
    references reads the same as linking the specs first and the term
    against the closed ones, and the linked term is in `mk_piecewise`'s
    normal form. At an instant `s` at which the node `x` is not `OnLoop`,
    `link(x)` and the anonymous `link_term(F(x))` read the same standing at
    `s`. At an instant at which `x` is `OnLoop`, `link(x)` reads `OnLoop`,
    and `link_term(F(x))` reads `x`'s piece with each reference to a node on
    a loop read as `∅`: an anonymous term is no node, and it cannot be on a
    loop. A todo of a loop has a loop path that closes on itself, every step
    of it a reference that the spec of the step before holds. `Ref`
    round-trips through print and parse like every other constructor (law
    1). On `core/tests/all/fpl_laws.rs`'s generators, over acyclic specs, and
    on `common::standing::a_set_with_loops()`
    (`link_laws.rs::a_node_and_its_function_read_alike_off_the_loops`); and
    against `conformance/link.py`, written BY HAND from these laws — exact
    linked prints, readings to 1e-9, a schedule of standings for each case,
    an unknown todo, and a term that reads a todo on a loop, with the loop's
    path. Law 18 says what a reference to an unpriced todo links to.

Laws 15 and 16 are §7.3's: care is a set, and recurrence reads it as of now.

15. **A tending is care, not state** (§4, §6). A `Tended` changes no
    outcome, spec, content record, function or register at any moment, and
    every entry keeps its state, its function and its content — an open todo
    stays open. The tendings are a grow-only set: `history.at(t)` holds the
    ones dated at or before `t` (law 4), a merge of two histories folds to
    the union of their tendings, and a tending writes no register, so never
    a conflict.
    `last_tended(env, x, now)` is the latest tending at or before `now`, and
    a tending dated later changes nothing it answers. On
    `core/tests/all/fold_laws.rs`'s generators, which draw `Tended` among the
    other kinds, and `core/tests/all/fpl_laws.rs`'s.
    `fold_laws.rs::a_tending_changes_no_state_spec_or_content` and
    `fpl_laws.rs::the_last_tending_is_read_as_of_now`.
16. **Recurrence reads time as §7.3 says.** With the last tending of `x` at
    `s`, `Recur(x, anchor, term, pending)` at `s + d` equals `term` at
    `anchor + d`; with no tending at or before `now` it equals `pending` at
    `now`; and a tending of `x` dated after `now` changes nothing its own
    lookup reads at `now`. `Periodic(period, anchor, term)` at `now + period`
    equals itself at `now`, and on `[anchor, anchor + period)` equals `term`.
    Both round-trip through print and parse (law 1), and the smart
    constructors refuse a `Recur` whose `todo` is not a `TodoId` and a
    `Periodic` whose `period` is not positive. On `core/tests/all/fpl_laws.rs`'s
    generators; and against `conformance/recur.py`, written BY HAND from
    these laws — `Tended` prints folded under the reference policy, a claimed
    pass among them, and exact term prints with readings to 1e-9.
    `fpl_laws.rs::the_last_tending_is_read_as_of_now`.

Law 17 is §3's: the tips are the objects, so a union of stores is a union of
files.

17. **The tips are derived.** (a) The tips of a union of two stores are the
    tips of either side that the union does not name as a parent, and equal
    the tips of the union's object set; two stores' files copied into one
    directory derive exactly them. (b) Two writers who each append to a copy
    of one store, and whose object directories are then united (a `git
    merge`), read, fold and view exactly as the Prodrome's own replica merge
    of the two stores (`adopt` of the other's tips). (c)
    Derivation does not depend on the order objects are listed or files were
    written. And NO STORED BYTE MOVES: for every `conformance/dag.py` store,
    laid out with the `HEAD` and `refs/` its writer left, the derived tips are
    exactly the heads those files named. On `core/tests/all/tips.rs`'s random
    DAGs, pure and on disk, which also check that the tips cover the store and
    none rests on another; `core/tests/all/fold_laws.rs`'s two-writer property;
    and `core/tests/all/dag.rs`.

Law 18 is §7's empty term: `∅` is an identity, and nothing mistakes it for a
number.

18. **`Absent` is the identity of composition** (§7). (a) `Conj(ts ++
    [Absent], p) = Conj(ts, p)` whenever some member of `ts` has a value, bit
    for bit, and `∅` with it when none does; `Conj([])` is 0.5 and
    `Conj([Absent])` is `∅`. An absent gate or offset is none; an absent
    body or term, and `Offset`, `Shift`, `Importance`, `Within` or
    `Periodic` of `Absent`, is `∅`. (b) A term with no `Absent` evaluates
    exactly as it did before `Absent` existed: a value in [0, 1] at every
    instant, and every vector of laws 8, 13, 14 and 16 unmoved. (c) Against
    a store, the row of `x` is `link(x)`: `Absent` where `x` is known and has
    no function, and the standing of `x` at `t` (§7.2) where it has one. The
    anonymous term `Ref(x)` links to `Unknown(x)` at every instant where no
    event names `x`. A reference to a key that its prodrome does not hold
    makes the standing `Unknown` at every instant at which the walk meets it,
    and the row does not link there. The row's value at `t` is the value of
    its standing at `t`: a number or `∅` for a value, `∅` for `OnLoop`.
    (d) `explain` and the series carry `∅` where a node has no value — the
    root reads what `fulfillment` reads, every `Absent` node is `∅`, an
    absent member's share is 0 — and `Absent` is exact, with no breakpoints,
    so law 7 holds over it. Laws 5, 13 and 14 are checked over generators
    that draw `Absent` among their leaves too. On `core/tests/all/fpl_laws.rs`'s
    and
    `core/tests/all/fold_laws.rs`'s generators; and against
    `conformance/absent/*.py` — `fpl.py`, `series.py` and `view.py` in the
    shapes of `conformance/fpl.py`, `conformance/series.py` and
    `conformance/view/*.py` — SEEDED like the view vectors (§6.7): drawn from
    those same generators under a fixed seed, once. No program writes the
    files now, and a row changes only by hand, as `conformance/README.md`
    says. The frozen view vectors
    (law 9) changed exactly where this law says they must: their unpriced
    rows now read `value='absent'` and `spec='Absent()'`. When loops became
    local in time (laws 93 to 98), twelve values of `conformance/absent/view.py`
    in six seeds changed by hand, each from "does not link" to the standing
    that §7.2 gives (`docs/design-loops-heal.md`, section 6).

Laws 19–29 are §3's change identity and §6's candidates. Each names the
property test under `core/tests/all/` that checks it, on the generators the
laws above draw from, extended to diverging writers, replays, conflicts and
several geneses. `conformance/change.py`, written BY HAND from laws 19–21,
23, 24 and 28 like `link.py` (its written objects derived again under law
36's deps, every read unchanged), pins exact prints and names, a replay that
writes nothing, a twin pair, a conflict priced as its most urgent world, two
geneses united, a snapshot chain and a mixed store over a
`conformance/dag.py` one (`change_vectors.rs`).

19. **A name is its genesis, event and view.** `append(event)` writes a
    function of its genesis, `event`, and the structural heads of `event`'s
    entity. Adding objects of other entities, which do not carry `event`
    (law 20), changes no name. `change.rs::name_ignores_other_entities`.
20. **Append is idempotent.** Appending an event whose print the genesis
    holds writes nothing and answers the first object carrying it. Replaying
    any sequence of appends onto the store they produced leaves its object
    set unchanged, the replay after a rejection included (§3).
    `change.rs::replay_is_a_no_op`,
    `change.rs::replay_after_rejection_writes_nothing`.
21. **Independence is structural.** Every dep is a write to its change's
    todo, so `deps` never leave a todo, changes to different todos are
    concurrent, and a store written todo by todo is the store written in
    time order. `change.rs::deps_name_one_todo`,
    `registers.rs::deps_name_one_todo`.
22. **No stored byte moves.** Every `conformance/dag.py` store, and every
    generated store of `Sealed` and `Woven`, derives, linearises and
    verifies exactly as before, and reads exactly as before wherever no
    register has two candidates. `dag.py`'s `env` changed exactly where law
    24 says it must: at a todo whose state is in conflict, it is the
    candidate set. The existing `dag.rs`, `tips.rs`, `fold_laws.rs` and
    vector suites.
23. **Geneses are disjoint.** Every object has one genesis, and no edge
    crosses geneses. The files of two prodromes united verify clean, and
    fold, and view, to the union of the per-genesis folds keyed by
    `(genesis, todo)`. `change.rs::no_edge_crosses_geneses`.
24. **A conflict prices as its most urgent candidate.** With one candidate
    per register, every reading is as it was, bit for bit. Otherwise an
    entry's value is the least over its worlds. Agreeing twins are one
    candidate. `fold_laws.rs::one_candidate_reads_as_before`,
    `fold_laws.rs::conflict_is_its_most_urgent_world`,
    `registers.rs::agreeing_twins_are_one_candidate`.
25. **The linearisation decides no value.** Folding any linear extension of
    the DAG gives the same entries; only `stream`'s order may differ.
    `fold_laws.rs::any_linear_extension_folds_alike`.
26. **`Least` is a semilattice with `Absent` as identity.** It is
    commutative, associative and idempotent, and `Least([t]) = t`.
    `normalize` and `compile` preserve its reading (laws 5, 13), and it
    round-trips (law 1). `fpl_laws.rs::least_is_a_semilattice`, with `Least`
    drawn by `a_term()` so laws 1, 5, 13 and 14 cover it.
27. **A claim settles nothing it is not trusted to.** A claiming change,
    whatever its deps, leaves every confirmed frontier as it was, and the
    confirmed price under a conflict is the least over binding candidates
    only. `fold_laws.rs::claim_never_settles`.
28. **A snapshot attests its closure.** Its name changes if any object in
    its closure does, `verify` reports an object it attests that the store
    lacks, and on a `previous` chain each closure contains the one before.
    `change.rs::snapshot_commits_to_closure`,
    `change.rs::snapshot_chain_grows`.
29. **Placement is not identity.** Moving a change's file between two stores
    of one genesis changes no name. A change re-proposed over the same
    heads is the same object, and over moved heads it has the same
    `event_id`. Checked against two plain stores, a base and a store staged
    over it: `change.rs::accept_is_a_same_name_move`,
    `change.rs::reproposal_is_recognised`.

Laws 30–32 are §6's register types (`docs/design-register-types.md`, its
laws 2 to 4), on generated values and DAGs, with a state machine in the
tests beside the vocabulary's orders. That §4's registers read byte for
byte as before is law 22 and every vector suite, unchanged.

30. **An order is a partial order.** Each value type's `≤` is reflexive,
    antisymmetric and transitive.
    `order_laws.rs::every_order_is_a_partial_order`.
31. **A reading is the completion.** A register reads the maximal values of
    its frontier's values, each once, and one value exactly when one is
    greatest; under the discrete order on events that is the candidates.
    `order_laws.rs::a_reading_is_the_maximal_values`,
    `order_laws.rs::the_discrete_reading_is_the_candidates`,
    `order_laws.rs::a_note_reading_is_the_candidates`,
    `bodies.rs::a_flag_reads_its_greatest_body`.
32. **An inflationary reading is a homomorphism, for any object set.** An
    inflationary register reads the maximal values of all its writes. For
    any object sets `h₁` and `h₂`, written honestly or not, `read(h₁ ∪ h₂)
    = max(read(h₁) ∪ read(h₂))`; so where `h₁ ⊆ h₂`, every value that `h₁`
    reads is `≤` a value that `h₂` reads, and the reading never falls as
    objects arrive. An append to an inflationary register whose value is
    not `≥` the reading it supersedes is refused, and through the store's
    own append the refusal writes nothing; a receipt takes the same write
    built as a change, and `verify` finds it `Below`, exactly the writes
    whose value is not `≥` that of every write to the register they rest
    on. In a history that appends wrote, the reading is the frontier's
    reading, write for write.
    `order_laws.rs::an_inflationary_reading_is_a_homomorphism`,
    `review.rs::the_append_refuses_a_move_back`,
    `review.rs::the_reading_of_a_union_is_the_join_of_the_readings`,
    `climb.rs::an_inflationary_register_reads_the_greatest_of_all_its_writes`,
    `climb.rs::an_inflationary_reading_is_a_homomorphism_of_any_object_sets`,
    `climb.rs::verify_finds_each_write_below_what_it_rests_on`,
    `climb.rs::verify_finds_below_what_the_pairwise_check_finds`,
    `climb.rs::an_honest_reading_is_the_frontier_reading`,
    `climb.rs::a_write_below_its_reading_is_taken_and_does_not_lower_it`,
    `climb.rs::a_sole_inflationary_register_reads_the_greatest_of_all_its_writes`.

Law 33 is the design's law 1, over three schemas: the todo schema, a
second one in the tests (`review.rs`), a machine priced by a flat term per
phase and nothing else, and a third (`note.rs`), an application schema at
the generic event of `schema::headed` with one register, so the law is
seen to ask nothing of a schema. The
design's law 5 is law 34, over any `Price`, and law 24 is it for the todo
through the entry; its law 6 is law 22.

33. **A reading is a function of the object set.** Every parents-first
    permutation of a history, every duplication of its objects, and every
    partition into two replicas folded apart and then merged read the same,
    register by register, under any schema. And the route agrees with its
    names: one write joins exactly the registers its schema says it writes,
    and each register type values exactly those writes.
    `schema_laws.rs::a_todo_reading_is_a_function_of_the_object_set`,
    `schema_laws.rs::a_review_reading_is_a_function_of_the_object_set`,
    `schema_laws.rs::a_note_reading_is_a_function_of_the_object_set`,
    `schema_laws.rs::a_todo_write_joins_the_registers_it_names`,
    `schema_laws.rs::a_review_write_joins_the_registers_it_names`,
    `schema_laws.rs::a_note_write_joins_the_registers_it_names`,
    `bodies.rs::a_flag_reading_is_a_function_of_the_object_set`,
    `bodies.rs::a_flag_write_joins_the_registers_it_names`.
34. **A conflict prices as `Least` over its candidates.** Under any schema
    with a `Price`, a reading whose candidates price nothing has no price,
    one priced candidate is the price written as it, and otherwise the
    price's value at every instant is the least of the candidates' values,
    `∅` the top: below each, and attained. A todo's moment with nothing
    first written is its reading's terms. A todo's function, where it has
    one, reads at the instant `flatten` folds at as the price of the reading
    there, and as `∅` where the reading has none.
    `fold_laws.rs::the_entry_is_the_composition_of_the_folds_it_names`,
    `schema_laws.rs::a_todo_conflict_prices_as_the_least_of_its_candidates`,
    `schema_laws.rs::a_review_conflict_prices_as_the_least_of_its_candidates`,
    `declared_links.rs::a_declared_conflict_prices_as_the_least_of_its_candidates`.

The design's law 7 is law 35: replicas, wherever each is held.

35. **Sync is the join.** Between any two replicas, on disk or in memory, a
    sync whose wire is cut takes nothing; a sync of a down-set and then a
    whole one leaves the receiver reading what a fresh store reads of the
    union of both directories, a second sync takes nothing, and two
    replicas synced into a third in either order read the same. A store in
    memory answers every append of any history as a store on disk does,
    byte for byte. An overlay reads and appends as a store given its own
    objects and its base's, its base reads as one given only what reached
    it, and its flush leaves the base reading the union.
    `replica.rs::sync_is_the_join`,
    `replica.rs::a_store_in_memory_appends_what_a_disk_store_appends`,
    `replica.rs::an_overlay_reads_as_its_union_until_it_is_flushed`.
    The law kit's `prodrome::laws::synced` checks the join clauses;
    `replica.rs::sync_is_the_join` and `kit.rs::the_kit_holds_for_todos`
    run it.

Laws 36 and 37 are §3's deps and §6.6's supersession, on two writers whose
replicas in memory sync in between and whose events are dated anywhere.

36. **A change rests on what its writer saw.** Each append descends from
    every write to its entity its writer held, in any register, and from no
    other: happens-before within an entity is what the deps say, for one
    writer and across writers.
    So a writer's own successive writes to one entity stream in the order
    it wrote them, whatever their registers and instants.
    `causal.rs::a_change_rests_on_what_its_writer_saw`,
    `causal.rs::a_note_change_rests_on_what_its_writer_saw`,
    `causal.rs::an_add_then_a_complete_stream_in_the_order_written`.
37. **Supersession is per register.** Each register's frontier is its
    writes that no other write TO IT descends from: a write descending from
    a write in another register supersedes nothing there.
    `causal.rs::a_change_rests_on_what_its_writer_saw`.

Law 38 is §7's next change, over generated terms, environments, instants
and observations.

38. **A next change is never late.** The observed value is constant on
    `[now, at)`; where the answer is exact it differs at `at`; it is never
    later than the first change an hourly sampling finds; and it is a
    function of its arguments, so every instant of an exact step answers
    that step's end. A mean with a member that has no value answers as the
    mean without that member.
    `observe.rs::every_term_is_constant_until_its_answer`,
    `observe.rs::an_exact_term_answers_its_next_step`,
    `observe.rs::the_answer_is_never_later_than_a_sampled_change`,
    `observe.rs::every_instant_of_a_step_answers_its_end`,
    `observe.rs::a_mean_with_an_absent_member_answers_its_step`,
    `observe.rs::a_member_with_no_value_changes_no_next_change`,
    `observe.rs::a_binding_between_two_microseconds_hides_no_change`.

Law 39 is the design's law 10: nests of histories, over generated nests of
two and three levels.

39. **A nest flattens to a history.** Histories keyed by path form a monad:
    `join ∘ unit = id`, `join ∘ fmap unit = id`, `join ∘ join = join ∘ fmap
    join`, `fmap` a functor and `join` natural, `bind` is `join ∘ fmap`;
    reading the joined history at a path where no key begins another is
    reading the history held there; and a join restricted to chosen values
    reads as the parent plus exactly them, as `accept` of a down-set of an
    overlay's objects leaves its base reading as one given exactly those.
    Over histories held in registers, the join holds every object of every
    level once under its name, reading it at a held register's path reads
    as the inner replica does, a pointer reads as the union of its maximal
    writes' heads, an outer write's past reaches an inner object only
    through heads it or a write beneath it named, and the memoised fold of
    the join's algebra is the join and recomputes after a deep write
    exactly the spine it moved.
    `nest.rs::unit_is_a_unit_of_join`, `nest.rs::join_is_associative`,
    `nest.rs::fmap_is_a_functor_and_join_is_natural`,
    `nest.rs::bind_is_the_monads`, `nest.rs::reading_commutes_with_join`,
    `nest.rs::a_restricted_join_reads_as_the_parent_plus_the_chosen`,
    `replica.rs::accepting_chosen_objects_reads_as_the_parent_plus_them`,
    `nest_histories.rs::three_levels_flatten_and_read_as_their_parts`,
    `nest_histories.rs::concurrent_pointers_read_as_the_union_of_their_histories`,
    `nest_histories.rs::the_memoised_fold_recomputes_only_the_spine_a_write_moved`.

Law 40 is §3's reading of a store that is not closed under parents, over
two writers' changes and over legacy chains, with any objects removed.

40. **A store reads the largest down-set it holds.** The interior of a set
    of objects is exactly the objects no removed object is beneath; it is
    never more than the set, idempotent, monotone, meet-preserving and the
    whole of a history. A store holding any subset of a history, read cold,
    or by a handle that held more and that a hold of the lock passed since
    the subset was laid out, reads its objects, its fold and its tips as a
    store given only that subset's interior. And quarantine is that
    reading: an object damaged on disk is set aside by `fsck`, named in its
    report and kept byte for byte, and the store reads the history without
    it and everything resting on it. The `dated` and `below` findings of
    `verify` of a set are those of its history, whatever is missing or
    damaged and whatever groups are incomplete.
    `down_set.rs::the_interior_is_the_largest_down_set`,
    `arriving.rs::the_history_rules_read_the_interior`, and over every
    store of record, `store_laws/reading.rs::a_store_reads_its_largest_down_set`,
    `store_laws/reading.rs::quarantine_is_the_down_set_without_what_rests_on_it`.

Law 41 is a set of prodromes (§3, §7.2), over generated sets of todo
prodromes, each a replica of its own genesis.

41. **A set of prodromes is a prodrome.** A set is a nest keyed by
    genesis: its join holds every object once and reads at each member's
    genesis as that member reads alone, whatever the other members hold
    (disjointness); the set a synced replica holds is the union of the sets
    synced into it, and a set of sets flattens associatively, in its
    history and its content name. Its reading is the product of its
    members': a qualified reference reads, through the set, what it reads
    through its member alone and what that member's view prices the entity
    at, by genesis or by a declared name, and under any environment of the
    term it lands in; one to a store or an entity the set lacks reads `∅`;
    a term with no qualified reference links alike under any set; a loop
    across members reads `∅` as a loop within one does, and returns to the
    node where it started; a view
    prices a qualified reference to another prodrome of its DAG as that
    prodrome's view prices the entity; and a
    proposal priced by the todo it serves, through the set, prices as that
    todo's own view does and moves exactly when that todo's history does.
    `sets.rs::each_member_reads_in_the_set_as_alone`,
    `sets.rs::a_set_of_sets_is_associative`,
    `sets.rs::a_set_reads_as_the_product_of_its_members`,
    `sets.rs::a_qualified_ref_reads_what_its_member_reads`,
    `sets.rs::a_qualified_ref_to_what_the_set_lacks_is_absent`,
    `sets.rs::a_loop_across_prodromes_reads_absent`,
    `sets.rs::an_unqualified_term_links_alike_under_any_set`,
    `sets.rs::a_view_prices_a_qualified_ref_through_its_replicas_set`,
    `sets.rs::a_proposal_prices_as_the_todo_it_serves`,
    `wasm/src/reference.rs::a_qualified_ref_links_through_the_stores_it_is_given`,
    `wasm/src/reference.rs::a_node_links_to_the_json_of_its_standings`.

Law 42 is who wrote an object (§3's signatures and keys, §5's proof),
over generated histories of writes, keys added and revoked by a root or
by nobody, and honest, unregistered and forged signatures of any object.

42. **A proof is a reading of the history.** The objects a history proves,
    with keys read structurally or under roots, are a function of its
    object set: a replica that received them one at a time in any order,
    or two halves joined by sync, proves what the whole proves. A
    signature proves only for its key's actor, only where it verifies,
    and only beneath every revocation of its key that counts. Under a
    policy that does not require signatures, signatures and keys change no
    entry of any reading. Under one that does, an object the history does
    not prove claims (one that no signature that verifies covers among
    them) and every other stands as the wrapped policy says, so the reading
    is the wrapped policy's with exactly those claims, through replicas
    that received the objects in any order; and a history whose every
    write is signed by its actor's registered key reads as the wrapped
    policy reads it, with no finding.
    `signatures.rs::a_proof_is_a_function_of_the_object_set`,
    `signatures.rs::signatures_change_no_reading_under_a_policy_that_does_not_require_them`,
    `signatures.rs::under_proven_an_unproven_object_claims_in_any_arrival_order`,
    `signatures.rs::a_history_signed_throughout_reads_as_the_wrapped_policy`,
    `sign.rs::a_registered_key_proves_what_it_signs_for_its_actor_only`,
    `sign.rs::a_forged_signature_proves_nothing`,
    `sign.rs::a_revocation_keeps_exactly_what_it_rests_on`,
    `sign.rs::under_roots_a_key_counts_where_a_root_signed_it`.

Law 43 is what an object rests on (§3), over generated histories of
several prodromes holding changes, snapshots, keys added and revoked, and
signatures, with the order stated from the objects' fields apart from the
implementation's `parents_of`.

43. **Every reader reads one causal order.** An object rests on the edges
    it names and the genesis it names. The tips of a history, of each of
    its prodromes and of a store in memory that received its objects in
    any order are exactly the objects nothing rests on, so a genesis is a
    head only when nothing is begun from it; the linearisation and a
    replica's parents-first walk are linear extensions of the order; the
    closure of an object is its down-set; and the history a set lacking a
    genesis holds is everything that does not rest on it. A snapshot that
    names its genesis among its tips verifies and attests what one naming
    only its heads attests.
    `rests_on.rs::the_heads_are_what_nothing_rests_on`,
    `rests_on.rs::every_order_puts_what_an_object_rests_on_first`,
    `rests_on.rs::a_closure_is_the_down_set_and_a_genesis_bears_its_prodrome`,
    `rests_on.rs::a_genesis_is_beneath_its_first_change`,
    `rests_on.rs::a_snapshot_naming_its_genesis_as_a_tip_attests_as_it_did`.

Law 44 is law 40 read in a replica that is not a store, over generated
histories of the declared proposal schema read at a newer schema under
which every `Tagged` fails to parse, as a store migrated away from does.

44. **A reading is total over what a replica holds.** What a set of
    prints leaves out of its history is every name it holds or its
    objects rest on that is no object there, a print that is not one or a
    parent no print is, each with exactly the objects resting on it; the
    history is the objects none of those names. The wasm exports read
    that history: adding unparseable prints, and what rests on them, to a
    held set changes no reading of the objects that do not rest on them;
    every reading answers what it left out, naming exactly the unparseable
    prints and everything above them; and a store on disk holding the same
    bytes reports as unread exactly those prints, in the same words.
    `down_set.rs::the_interior_is_the_largest_down_set`,
    `wasm/exports/src/unread.rs::an_unreadable_print_changes_no_reading_of_what_does_not_rest_on_it`,
    `unread.rs::what_is_left_out_is_exactly_the_unreadable_and_what_rests_on_them`,
    `unread.rs::a_store_and_a_page_name_the_same_unreadable_objects`.

Law 45 is law 44 read in the store of record, over generated histories of
the declared proposal schema read at it or at a newer schema, with any
files damaged in place, removed, or joined by prints that are no object.

45. **The store of record reads totally, as a replica does.** A store on
    disk holding a set of files, read by a fresh handle, or by one that
    held other files first and that a hold of the lock passed since a door
    changed the files, holds exactly what a replica handed the same
    prints by their keeper of record holds (a store reads its own files as
    their keeper; from a stranger, a husk among them is unread, §3): the same history (the interior of the prints), the same
    objects waiting outside it and the same unread prints, so the same
    fold, heads, events and ancestry, and the same `excluded`. A write
    refuses exactly when a print is unread, naming the first.
    Over every store of record:
    `core/tests/all/store_laws/reading.rs::a_store_reads_as_a_replica_holding_its_prints`,
    `store_laws/reading.rs::quarantine_is_the_down_set_without_what_rests_on_it`,
    `store_laws/reading.rs::a_print_changed_under_a_held_name_is_read_again`,
    `store_laws/script.rs::every_step_of_a_script_keeps_the_laws_of_a_store_of_record`.

Law 46 is a digest (design §6.5), over generated sets of lines, each
resting on up to two before it and given in any order and any number of
times, generated summaries of any cost on any share of the nodes, and
generated costs of the lines, under waters from none to unbounded. It
reads no object: a digest is a reading of lines a host holds, with
summaries the host records. A line's parents and measure are functions of
its name. The caller gives two costs, each a function of a node's name:
what a line costs in a view (`line(node)`, for example `Node::bytes`, the
line's `Leaf::bytes`), and what a summarised inner node costs
(`summarized(name)`, the summary's length). A node without a summary
cannot close.

`digest::view` takes two WATERS, a high water and a low water at or under
it (`Waters::new(high, low)`; `Waters::at(budget)` makes both the budget).
The view is a REPLAY of the log: the lines arrive in the tree's order, and
each line, on its arrival, becomes a part of its own at the end. After
each arrival, if the parts cost more than the high water, the replay
makes a MERGE: it makes one admissible closing at a time, the one started
at the most due node first, while the parts cost more than the low water
and an admissible closing exists. The due of a node at an arrival is its
age (the lines that have arrived since its first line, its first line
included) over its size (the lines it spans), compared exactly; of two as
due, the one that starts first closes. Only a settled node can close: a
node all of whose lines arrived before the line that just arrived. A
closing, and when it is admissible, are as law 46 states. The view is the
parts after the last arrival. Under equal waters, a merge is the loop of
law 46: it closes while the view is over the budget (law 88).

46. **A digest's view is a decaying cut of a tree that only grows.** The
    tree over a set of lines is a function of the set, its leaves the
    lines in causal order, concurrent ones by name, and a cycle refused; a
    line appended renames only nodes holding the last line, and one
    arriving late a logarithmic number. A view's parts tile the log in
    order and cost what their lines and summaries cost. A closing is a
    settled node with, leftward, the node at its level over each lower
    part before it that decay forces beside it, admissible when all are
    summarised and every leftward prefix of it costs less than the parts
    it replaces, so a forced node that would not lower the cost closes
    only on the start's account. A view never costs more than its high
    water or its lines, whichever is more, and fits its high water unless
    no closing is admissible; it is greedy, and does not seek a fit that
    needs a coarser node to the left; what it says is waiting is pending,
    and writing what it names, round after round, ends with the view under
    its high water or with every node it could close summarised and no
    closing admissible. Its parts' levels never rise toward the present. Zooming
    every part down to the lines reads the log back. An appended line only
    coarsens the past, every part before it lying within a part after it
    and none renamed, and, with lines of one cost `b` and summaries of one
    cost `s ≤ b`, from a view that fitted with nothing waiting, the new
    parts are at most `1 + ⌈b / s⌉` stretches of adjacent parts at one
    level, the line and one per closing. `pending` is exactly the settled
    nodes with no summary whose children are lines or summarised. The
    measure folded through `memo::fold` is the plain one, and
    `digest::read` is a sound key: reads of one name answer alike, and a
    summary recorded or a line's cost changed moves it. The tree,
    `pending` and the view are functions of the set of lines, and the view
    of the tree, the two costs and the two waters, whatever order the
    lines were given in. The tree over lines given in order is the tree over
    the same lines where each rests on the one before, and a line given again
    adds nothing. The walk of a tree's nodes meets each node before its
    children, in the log's order, and the nodes of the same lines as a node
    are the nodes beneath it that have its span. `digest::view` answers what a reference view
    answers that makes each closing as this law states it, line by line,
    under summaries drawn at random and under summaries that a compactor
    wrote first, under any two waters and any costs of the lines.
    `memo_balance.rs::an_append_renames_only_the_spine`,
    `digest.rs::a_view_tiles_the_log`,
    `digest.rs::a_view_fits_its_budget_unless_no_closing_lowers_it`,
    `digest.rs::a_summary_longer_than_its_lines_never_closes`,
    `digest.rs::a_closing_decay_forces_closes_with_it`,
    `digest.rs::a_dear_start_does_not_close_on_a_forced_nodes_account`,
    `digest.rs::following_waiting_fits_the_budget_or_nothing_lowers`,
    `digest.rs::a_view_decays`,
    `digest.rs::zooming_every_part_reads_the_log`,
    `digest.rs::a_digest_is_a_function_of_the_set_of_lines`,
    `digest.rs::a_cycle_is_refused`,
    `digest.rs::an_ordered_log_is_a_chain`,
    `digest.rs::the_nodes_are_in_the_logs_order`,
    `digest.rs::pending_is_what_can_be_summarised`,
    `digest.rs::an_appended_line_only_coarsens_the_past`,
    `digest.rs::a_late_line_renames_a_logarithmic_spine`,
    `digest.rs::a_digest_read_through_memo_is_the_plain_one`,
    `digest.rs::the_view_is_the_reference_view`.

Law 47 is a pull that names its replica by a frontier token (§3), over
two writers' histories over one shared history. A store of record keeps
one, two or three frontiers and answers two replicas and another writer.
The replicas write, post, and pull one piece at a time, and the pieces of
one pull interleave with every other step. The store of record can
forget every frontier it recorded and can go back to what it held after
an earlier post, and a replica can go back to an earlier state of its own.

47. **A pull by a frontier token is the pull from its tips.** A replica
    follows two rules. It names a token only after it takes the whole
    piece that named it. It names nothing once it holds less than its
    token's frontier, for example after it goes back to an earlier state.
    Each piece of each pull, and each post, records one frontier. The
    store of record holds a token when it recorded the token and neither
    let it go nor forgot it since. It lets a token go when the kept number
    of other distinct frontiers of the store are recorded after the token
    was last recorded.
    (a) An answer reaches exactly the closure of its token's tips when the
    store of record holds the token, the tips held under it are the tips
    the token names, and the store holds every one of those tips. It
    reaches nothing otherwise. The answer lacks the other objects, in the
    store's linear order (§3: Kahn's algorithm over parents with a
    min-heap on the name). A piece sends a prefix of them.
    (b) Each frontier that an answer records is the tips of what the
    answer reaches joined to what it sends, or, for a post, to what the
    replica posted and the objects those rest on. So every frontier names
    only objects that the replica holds, and no answer leaves out an
    object that the replica lacks (safe).
    (c) A piece falls back to nothing when, after its token was last
    recorded, the store of record forgot its frontiers, the store went
    back to an earlier state that lacks one of its token's tips, or the
    store of record recorded the kept number of other distinct frontiers
    of the store. A pull with no other step between its pieces falls back
    at most once and ends, with the replica holding every object of the
    store (complete). In general, a pull ends only while fewer than the
    kept number of other distinct frontiers are recorded between each two
    of its pieces, and while the store gains fewer objects between two
    pieces than a piece sends. Two cases do not end: with a kept number
    of 3, a writer that posts 3 times between each two pieces lets every
    token go, so every piece falls back and sends the same first objects;
    and with pieces of one object, a writer that posts one object between
    each two pieces keeps the number of lacking objects the same.
    (d) A pull from a known token whose closure is every object of the
    store sends nothing and records the same token (quiet). Its tips are
    then the store's tips, so the store of record answers it from its
    record and the store's tips alone: it reaches every object without a
    walk of the objects, and records the token's tips with the count of
    every object.
    (e) A store of record that stops between two writes of a record keeps
    only tokens that read as unknown or as the tips they name. It removes
    the tokens it lets go, then writes the list of the tokens it keeps,
    and writes the new tips last, so it never keeps tips that the list
    does not name.
    `frontier.rs::a_pull_by_frontier_token_is_the_pull_from_its_tips`,
    `frontier.rs::a_record_stopped_at_any_write_reads_as_unknown_or_as_recorded`,
    `frontier.rs::a_record_whose_tips_are_not_its_token_s_reads_as_unknown`,
    `frontier.rs::a_pull_whose_token_is_let_go_between_its_pieces_does_not_end`,
    `frontier.rs::a_pull_whose_store_gains_a_piece_between_its_pieces_does_not_end`,
    `frontier.rs::a_token_at_the_store_s_tips_reaches_everything_and_lacks_nothing`.

Law 48 is a mergeable tag set (`tags`), over notes tagged with labels.
Three replicas each hold a membership store and an alias store, each begun
by one genesis. Each replica writes the events that its own tag set
returns for an add, a removal or a rename, and the replicas take in each
other's objects in any order.

48. **A tag set is an observed-remove set where an add wins, read through
    its aliases.** A host gives the type of a target, the type of a tag,
    and the field name of each, which differ from each other and from
    `at`, `actor` and `to`. A membership event prints as
    `Added(<target>, <tag>, at, actor)` or
    `Removed(<target>, <tag>, at, actor)`. Its key is the pair of the
    target and the tag, so each pair has one register, and the register
    reads the greatest value of its frontier under `Off < On`. An alias
    event prints as `Aliased(<tag>, at, actor, to)` or
    `Unaliased(<tag>, at, actor)`, and no tag is an alias of itself. Its
    register is discrete. The chosen alias of a tag is the alias of the
    write with the least object name in its register's frontier. A tag set
    reads one prodrome of each store. It follows each name's chosen alias
    to the end of the chain. Every name of a ring of chosen aliases, and
    every name whose chain enters the ring, reads as the least name of the
    ring.
    (a) The tag set is a function of the two prodromes' object sets: a
    union of replicas commutes, associates and is idempotent, and every
    replica that has taken in the others' objects reads it. After any
    history, each name reads as a name that reads as itself, a name and
    the name that its chosen alias points to read alike, and the name
    that a name reads as has no alias or is the least name of a ring.
    (b) After two replicas write apart, renames included, and merge in
    either direction, a pair reads as the one replica that wrote it after
    the fork left it. Where both did, it is on if either left it on: a
    removal takes off only the adds that its writer saw. A target carries
    the spelling of every name whose pair is on.
    (c) A rename writes aliases and no membership. On a replica that holds
    any merged history, after a rename, every target that carried the
    renamed tag, or the tag that the new name stood for, carries the new
    name, and every other tag stays where it was. The rename settles the
    disagreements on the names it writes, and the same rename again writes
    nothing.
    (d) A target that one replica tags under a name that another replica
    renamed meanwhile carries the new name after the merge. A merge can
    bring back a removed tag through another name: when one replica merges
    `gold` into `red` while another removes `red` from a target that
    carries both, the target carries `red` after the merge, because the
    removal did not see the add of `gold`. Two renames into each other are
    a ring, read as its least name until a later rename settles it. Two
    renames of one tag apart are a disagreement that every replica reads
    alike.
    (e) An event's name is its key, `at`, `actor` and body. So when one
    actor adds a tag, removes it and adds it again with one `at`, the
    second add is the first add's event, the store writes nothing for it,
    and the tag stays off.
    (f) The writers of a pair are the actors of the writes on its frontier
    that hold its presence.
    `tags.rs::merging_is_commutative_associative_and_idempotent`,
    `tags.rs::every_name_reads_through_its_chosen_alias`,
    `tags.rs::an_add_and_a_remove_apart_merge_the_same_way_in_either_order`,
    `tags.rs::a_rename_keeps_every_membership`,
    `tags.rs::a_filter_shows_exactly_the_notes_with_every_chosen_tag`,
    `tags.rs::a_tag_under_the_old_name_lands_in_the_renamed_tag`,
    `tags.rs::a_merge_concurrent_with_a_removal_brings_the_tag_back`,
    `tags.rs::two_renames_into_each_other_read_as_the_least_name_until_one_settles_them`,
    `tags.rs::two_renames_of_one_tag_apart_are_a_disagreement_every_replica_reads_alike`,
    `tags.rs::an_add_again_in_one_tick_is_the_first_add`,
    `tags.rs::the_writers_are_those_of_the_frontier_s_presence`.

Law 49 is a table of signature checks (`sign::Checks`), over generated
signed histories with forged signatures among them, read under either
reading of the keys.

49. **A table of signature checks means the check.** A table keeps
    whether each `Signed` object verifies under that object's content
    name, which covers the signed object's name, the key and the
    signature. The table computes the name from the object it is given,
    so a check of one object never answers for another. It keeps a
    bounded number of checks and drops the least recently used. Each
    check through the table answers what the object's own check answers:
    a table that holds a true check for one object answers false for a
    different object that does not verify. A proof read through a table,
    small or large, warm or cold, read once or again, is the proof read
    without one.
    `signatures.rs::a_proof_through_a_table_of_checks_is_the_plain_proof`,
    `signatures.rs::a_table_holding_a_true_check_answers_false_for_a_forged_signature`.

Law 50 is the cover of a span of a digest's lines (`digest::Tree::cover`),
over generated logs and spans.

50. **A cover tiles exactly its span.** The cover of a span of lines is the
    largest nodes of the tree that lie within the span, in order. They
    meet end to start and together span it, and every node of the tree
    that lies within the span lies within one of them. A span that is
    empty or that reaches past the last line has no cover.
    `digest.rs::a_cover_tiles_exactly_its_span`.

Laws 51 to 58 are the cache (`memo`), over the generated trees, edits and
algebras of `core/tests/all/memo_fold.rs`, and over generated pairs. A second handle on one
file stands for a second process, because `flock` locks an open file
description.

51. **Reading through a kept cache is computing the function.** For every
    tree and algebra, a fold through an empty cache, a warm cache in
    memory, a warm file, a file that a new handle opened, a file that a
    second handle wrote while the first was open, and memory in front of a
    file answers the plain fold. A warm file that a new handle opened hits
    at the root. Two writers that fold, forget and settle at once leave a
    file whose every pair is a value of the function.
    `memo_file.rs::a_kept_cache_reads_as_the_function`,
    `memo_file.rs::two_writers_at_once_leave_one_cache`,
    `memo_entities.rs::a_map_of_entities_is_entries_of_the_one_cache`,
    `memo_entities.rs::each_entity_reads_as_the_map_would`.
52. **A dropped, cut short, damaged or foreign entry is a miss.** After a
    file is cut short, has bytes flipped or put in, and holds records of
    the same keys that another program wrote in another form, every key
    reads as a miss or as its own value. It never reads as another value or
    as a finding, and no read stops with an error. A file cut within its
    header opens as an empty cache.
    `memo_file.rs::a_bad_entry_is_a_miss`,
    `memo_file.rs::a_header_cut_short_is_an_empty_cache`.
53. **An entry under another name of the function is never a hit.** The
    same code under a name that covers another input computes every node
    of a tree, through a file that holds every node under the first name.
    `memo_file.rs::another_name_is_never_a_hit`.
54. **A stop leaves a subset.** After a stop at any point of an append, a
    forget or a compaction, the file reads as a cache that holds a subset
    of the pairs that were written. A stop leaves a prefix of the new bytes
    over the old, or any mix of the two, at any length between theirs.
    `memo_file.rs::a_stop_leaves_a_subset`.
55. **After a forget, no byte of a forgotten value is in the file.** After a
    forget through memory in front of a file, while a second handle holds
    the same pairs, the file holds no forgotten value, and every other
    value still reads. The forgotten keys miss through the front and
    through the second handle. A forget writes no zeros past the next mark,
    so a damaged length does not reach the record after it.
    `memo_file.rs::a_forget_erases`,
    `memo_file.rs::a_forget_reaches_no_record_after_the_next_mark`.
56. **`join` on files is the union.** The join of two files holds the union
    of their pairs, as the join of the same pairs in memory does, and the
    joined file opened again holds it too.
    `memo_file.rs::join_on_files_is_the_union`.
57. **Every holder is one relation.** In memory, in a file, as a cache over
    a file, and as memory in front of a file, a holder reads each key as
    the pairs added and not removed or forgotten, also after the file is
    opened again. `add` answers a finding exactly when a key comes to hold
    a second value. The keys and their count are the relation's. Two
    holders over one file add, remove, forget and open the file again. Each
    writes at once and reads the other only at a sync. After every step, a
    third holder reads the file as the model; after a sync, each of the two
    reads every key as the model does. A removal reaches every record of
    its key, a copy that the other holder wrote included. A holder that
    kills its newest record cuts no record that another holder appends
    after it. A holder whose index names a place where another holder's
    compaction put another record of the same key reads no value from that
    record, and it appends its own pair. Three holders over one file obey
    the same law.
    `memo_file.rs::every_holder_is_one_relation`,
    `memo_file.rs::two_holders_over_one_file_are_one_relation`,
    `memo_file.rs::three_holders_over_one_file_are_one_relation`,
    `memo_file.rs::a_dead_tail_cuts_no_record_of_another_holder`,
    `memo_file.rs::a_holder_reads_no_record_that_a_compaction_moved`.
58. **A policy bounds the file.** Under a policy that keeps at most `c`
    keys, a file holds at most `c` keys after every insert and after it is
    opened again. It is never longer than its header, twice its live
    records, 64 KiB of dead records and one buffer of 256 KiB of new
    records. `memo_file.rs::a_policy_bounds_the_file`.
59. **A kept fact of a DAG is the fresh one.** A DAG in memory keeps its
    tips and its linear order once a reader asks for them, and lets both go
    when its objects change. After any sequence of the DAG's own operations
    that change its objects (an extend, a grow, a forget, a settle, and a
    move to its interior), with each fact asked for before and after every
    step, the kept tips and the kept order, or the refusal to order, equal
    those of a DAG read fresh from the same objects.
    `dag_steps.rs::a_kept_fact_is_the_fresh_one`.

Laws 60 to 63 are the record of a store's heads (§3), over generated
scripts of writes by three handles of one store of record and of other
doors, run over every store of record.

60. **Recorded equals derived.** After any sequence of `init`, `append`,
    several appends under one decision, a receive and `quarantine`, by
    handles that take turns under the lock, the record on disk parses and
    equals the store's tips and the count of the objects of its history, so
    `heads()` serves it.
    `store_laws/script.rs::every_step_of_a_script_keeps_the_laws_of_a_store_of_record`.
61. **A served record is the derived one.** Stop a write of the store at
    any instant, by a killed process (every step done so far is visible)
    or by a power loss (a prefix of the durable steps persists, and the
    unsynced record can be lost or cut at any byte). Then a record that
    `heads()` serves equals the derived heads. A placement that fails after
    the removal leaves no record, also when a later write of the same hold
    succeeds.
    `store_laws/stops.rs::a_served_record_is_the_derived_one`,
    `store_laws/stops.rs::a_failed_placement_leaves_the_memory_as_a_cold_read`.
62. **Another door's objects read as the older heads.** Objects that a
    program adds to `objects/` without the store read as the older heads
    until a hold of the lock that lists (every hold of a store opened as
    shared; `record_heads()` or `fsck` in any store), or a deletion of the
    record, and as the derived heads after each.
    `store_laws/script.rs::every_step_of_a_script_keeps_the_laws_of_a_store_of_record`,
    `store_laws/script.rs::another_door_s_objects_read_as_the_older_heads`.
63. **A record that names an absent head is not served.** After another
    door removes a head's file, `heads()` answers the derived heads, and
    `verify` reports the record and the derived heads.
    `store_laws/script.rs::every_step_of_a_script_keeps_the_laws_of_a_store_of_record`,
    `store_laws/script.rs::a_record_naming_an_absent_head_is_not_served`.
    The bytes of the record are its canonical print, and no proper prefix,
    conflicted text, unknown field or other print of a value reads:
    `record.rs::tests::the_record_is_its_canonical_print_and_nothing_else_reads`.

Law 64 is law 47's reach, read as positions in the store's linear order,
over the generated two-writer histories, with pieces in the store's order,
posts of any names, and a store that grows between two pieces.

64. **A reach in positions is the reach in names.** For any token whose
    tips the store holds, the answer reaches the closure of those tips: the
    reach contains exactly those names, and its length is their count. The
    answer lacks the other objects, in the store's linear order. Each
    `record` and each `record_with` records the tips of what the answer
    reaches joined to what was sent (for `record_with`, with what that
    rests on), and the count of that set. The specification is the walk
    over names.
    `frontier_reach.rs::a_reach_in_positions_is_the_reach_in_names`.
65. **A DAG's heads are what its store records.** After any script of
    writes of law 60, the heads that the store's history derives as a
    `Dag` (`Dag::heads`) are the heads that the store records and serves,
    and so are the heads of a DAG read fresh from exactly the objects of
    that history. The scripts include `quarantine` of any object, so the
    history can leave objects out.
    `store_laws/script.rs::every_step_of_a_script_keeps_the_laws_of_a_store_of_record`.

Law 66 is §3's rule for "a dep another dep of the same change rests on",
read as positions in the linear order, over generated DAGs held in memory
under names that the test chooses.

66. **The deps rule in positions is the rule in names.** For every change
    of a DAG, `verify` reports the dep `d` as beneath the dep `o` exactly
    when `d` is in the closure of the parents of `o`, dep by dep in the
    order of the change's deps, each after the finding that `d` is not a
    write to the change's entity, if there is one. The DAGs include chains,
    changes of several deps, redundant deps, deps that no object holds, and
    cycles. In a DAG with a cycle, a dep on the cycle is in the closure of
    its own parents, so `verify` reports it as beneath itself. The
    specification is the closure.
    `redundant_deps.rs::the_deps_rule_is_the_closure_rule`,
    `redundant_deps.rs::a_dep_on_a_cycle_lies_beneath_itself`.

Law 67 is §2's printable set, over every Unicode scalar value, over the
conformance vectors, and over generated text.

67. **The print of a string is a function of its text alone.** The
    printable set has the SHA-256 and the size that §2 states. For every
    Unicode scalar value, a character is in the set exactly when its
    General_Category in Unicode 16.0.0 is not Cc, Cf, Cs, Co, Cn, Zl, Zp
    or Zs, or it is SPACE. For any text, the characters outside ASCII that
    the print writes as themselves are exactly the printable ones, and the
    print parses back to the text. The printer writes every stored object
    and term in the conformance vectors byte for byte as the vector holds
    it.
    `printable.rs::the_printable_set_has_the_digest_of_the_spec`,
    `printable.rs::the_printable_set_is_the_one_of_unicode_16`,
    `printable.rs::a_later_assignment_prints_as_an_escape`,
    `printable.rs::every_print_in_the_vectors_is_unchanged`,
    `printable.rs::a_print_writes_as_itself_what_unicode_16_calls_printable`.

Law 68 is a script of steps over three replicas (`laws::script`), over
the todo schema, the tag set's two schemas and the proposal schema, whose
state and tags are inflationary. Three actors each hold a
replica: a store in memory, an overlay over one, or a store on disk.

68. **A script keeps every invariant after every step.** A step is one of
    these: an append, signed by the actor's current key, unsigned, given a
    signature that does not verify, written with a dep on a write to
    another entity, or, where the append refuses it as below the reading of
    an inflationary register, written as a change on the entity's heads and
    received, by the actor or by another replica under the actor's name; a receipt of chosen objects of another replica, one at a time,
    in any order and with duplicates; a sync of everything; a sync of
    every replica with every other; an offer of a print that does not hash
    to its name, that does not parse, or that rests on a print no replica
    has, beside an object that the replica lacks; a revocation of the
    actor's key, whose deps are the replica's tips, and a new key that a
    root registers and that signs every object of the actor that the
    replica holds; a revocation, by any replica and with the signature of
    either of two roots, of a key that the replica holds as registered,
    revoked already or not, whose deps are the replica's tips; a read at
    an instant, afresh or through a cache keyed
    by the instant and the name of the replica's tips; a reading recorded
    at the replica's tips; a snapshot; a forget of a key of the cache; and
    an overlay's flush. After every step these hold. (a) Each replica's
    kept fold is the fold of what it holds, and its tips and heads are its
    history's. (b) What each replica answered that it took, applied in
    order to an empty shadow, is what the replica holds, and folds alike.
    (c) `verify` finds exactly the faults of the script that the replica
    holds, and each object of a keyed actor that no signature in the
    replica proves. The script computes the second set from its own record
    of keys and revocations, with sets of names and not with the DAG. In a
    script with no fault, the union of the replicas has no finding. (d)
    Replicas that hold the same objects read alike, claimed and confirmed.
    (e) A reading recorded at a set of tips reads alike, with the policy
    taken at the down-set of the tips, in every replica that holds the
    tips, however the replica grew. (f) A reading that the cache holds is
    the fresh reading of every replica whose tips its key names. (g) No
    reading of an inflationary register falls: each entity of each replica
    reads, under the policy where everything binds, at or above what it
    read at the check before (law 32). At the
    step itself, an append or a receipt made a second time takes nothing,
    a refused receipt takes nothing, and after a sync of every replica
    with every other, every replica holds the same objects.
    A signature rests on what it signs, and a receipt takes only what the
    chosen objects rest on. So a replica can hold an object of a keyed
    actor without the signature that proves it, and `verify` reports the
    object as unsigned there until the signature arrives.
    A reading at an instant is a function of the object set and the
    instant (§6). A change dated after the instant does not change it (law
    2). A change dated at or before the instant changes it when the change
    arrives, however late. A reading at a down-set does not change.
    When one actor appends an add, a removal and the same add in one tick,
    the second add is the first add's event, so the append writes nothing
    and the removal stands (law 20). Another replica that held the same
    heads of the entity writes the same object for the add. A replica that
    held other heads writes a twin, which the removal does not supersede.
    `script.rs::every_step_of_a_todo_script_keeps_every_invariant`,
    `script.rs::an_honest_todo_script_verifies_clean`,
    `script.rs::every_step_of_a_membership_script_keeps_every_invariant`,
    `script.rs::every_step_of_an_alias_script_keeps_every_invariant`,
    `script.rs::a_late_change_moves_a_reading_at_an_instant_and_not_one_at_a_down_set`,
    `script.rs::an_add_a_remove_and_an_add_in_one_tick`,
    `script.rs::a_partial_sync_can_take_a_signed_write_without_its_signature`,
    `script.rs::a_key_revoked_twice_keeps_only_what_every_revocation_stands_behind`,
    `floored.rs::every_step_of_a_floored_script_keeps_every_invariant`,
    `floored.rs::an_honest_floored_script_verifies_clean`,
    `climb.rs::every_step_of_a_proposal_script_keeps_every_invariant`,
    `climb.rs::an_honest_proposal_script_verifies_clean`,
    `climb.rs::a_script_keeps_every_invariant_under_a_host_policy`,
    `climb.rs::a_host_checks_its_own_invariant_after_every_step`,
    `climb.rs::a_host_refusal_stops_the_script_at_its_step`.

Law 69 is the codec's two forms of a read (`literal::codec`), over
generated values and generated values changed in up to four places.

69. **A read of a field accepts what a read of its value accepts.** A
    read of a value alone (`Literal::from_value`) and a read of the value
    of a named field (`Literal::from_field`, which `Fields::get` and a
    derived read call) accept the same values, and read each one as the
    same value. Only the words of a refusal differ. A refusal of a field
    names the field, and keeps the kind of the refusal that it leads. A
    refusal's words are not stored, and no reader depends on them. `Fields` accepts exactly the
    calls and fields that it accepted when it worded its own refusals, and
    so do the readers of this repository that read through it.
    `fields.rs::fields_accepts_what_it_accepted`,
    `fields.rs::every_reader_accepts_what_it_accepted`,
    `fields.rs::a_refusal_within_a_field_keeps_its_kind`.

Law 70 is §3's append and §3's `verify` on one write, over generated
appends to the floored review schema (`core/tests/schemas/floored.rs`) and
to the proposal schema. The floored review schema refuses a write by a rule
that its order does not state: a merge stands only on a review. A schema
whose refusal is its order admits every value on the empty reading, so its
first writes cannot show what an append asks of a first write. The script
machine (law 68) checks the same law over the floored review schema, with
faults and without.

70. **The append refuses exactly what `verify` finds.** For every schema,
    an append of a write asks the schema's refusal (`Product::grows`) of
    the product of every write to the entity that the writer holds, and
    `verify` asks it of the product of the writes to the entity beneath
    the write. The deps of an appended write are the heads of its entity,
    so the two products hold the same writes in every inflationary
    register, and the refusal reads only those registers. For the first write to an
    entity, the product is the empty product, and both ask the refusal of
    it. So an append takes a write exactly when `verify` finds nothing for
    the write in the store that results, and a store that appends alone
    wrote verifies clean. A write that the append refuses, built as a
    change on its entity's heads and received, is the one write that
    `verify` finds `Below`.
    `floored.rs::the_append_refuses_what_verify_finds_in_a_floored_review`,
    `floored.rs::the_append_refuses_what_verify_finds_in_a_proposal`,
    `floored.rs::a_merge_as_the_first_write_is_refused`,
    `floored.rs::every_step_of_a_floored_script_keeps_every_invariant`,
    `floored.rs::an_honest_floored_script_verifies_clean`.

71. **A husked store reads as its whole for a holder with no key.** For
    any history and any set of its objects, the store with those objects
    husked folds as the store with them whole: the same registers by
    object name, the same tips, and under every name the same event once
    each sealed part is read as the name of its key. The handle that
    husked holds the DAG and the fold that a fresh handle reads.
    `husk.rs::a_husked_store_reads_as_its_whole_for_a_keyless_holder`.

72. **A husk changes only the named files.** `husk(names)` replaces the
    file of each named object whose event holds a sealed part with its
    husk's print. Every other file is byte-identical. The heads, the
    record of heads, the linear order and every object's parents do not
    change, and `verify` is clean. A second `husk` of the same names
    changes nothing.
    `store_laws/husks.rs::a_husk_changes_only_the_named_prints`.

73. **A dropped part is never taken back.** After `husk`, no sequence of
    operations of any replica (a store on disk, a store in memory, an
    overlay) makes a sealed part of a husked object readable from it: an
    append of each whole event again, one by one or as a run, a sync, a
    receipt or an adoption from a replica that holds every whole, as a
    stranger or as the keeper of record, and an overlay whose own layer
    holds the wholes over a base that takes the husks, and its flush. Each
    husked name keeps its husk's print, its `print` answers nothing, and no
    event of the DAG or of the fold under it holds a sealed part, in the
    handle and in a fresh one. An overlay answers its base's print only
    where the base holds the name as an object, so where the base's file is
    damaged it answers its own whole, and where the base takes a husk of the
    overlay's own whole it answers the husk at once, with no read of the
    overlay between. A replica in a page that holds a keeper's husk reads
    it and appends over it, since it reads its own history as its keeper's,
    and never signs its name (law 80).
    `store_laws/husks.rs::a_dropped_part_is_never_taken_back`,
    `husk.rs::an_overlay_answers_its_own_whole_over_a_damaged_base`,
    `husk.rs::an_overlay_answers_the_base_s_husk_without_a_read_between`,
    `wasm/exports/src/husk.rs::a_replica_reads_a_keepers_husk_and_never_signs_it`.

74. **A replica of a husked store reads as it.** A replica that pulls from
    a store that holds husks, as from its keeper of record, on disk or in
    memory, holds the same husks and reads as the store reads, and
    `verify` is clean on both stores. A pull from the same store as from a
    stranger, and a replica at a schema without husks, refuse a husk as
    tampered and take nothing.
    `store_laws/husks.rs::a_replica_of_a_husked_store_reads_as_it`,
    `husk.rs::a_schema_without_husks_reads_a_husk_as_tampered`, and the
    vectors of `conformance/husk.py`
    (`husk.rs::the_husk_vectors_read_as_frozen`).

75. **A stop at each step of a husking leaves the whole or the husk.** The
    replacement of one file is three steps: the temp written, the temp
    synced, and the rename over the whole. A stop after each step leaves
    under the name the old bytes until the rename and the new bytes after
    it, and a fresh handle reads the old object until the rename. A stop
    after the temp is written, in full or cut short, leaves the whole and
    a temp that `verify` reports; a stop after the rename, or after the
    directory sync, leaves the husk. In no state does the name read as
    neither. `husk` replaces the file by a rename and never writes it in
    place.
    `store.rs::a_stop_at_each_step_of_a_replacement_leaves_the_old_or_the_new_file`,
    `store_laws/stops.rs::a_stop_at_each_step_leaves_the_whole_or_the_husk`,
    `husk.rs::a_husk_replaces_its_file_by_a_rename`.

76. **A run of appends writes what appends one by one write.** For every
    history, `append_all` of its events answers the names that one
    `append` after another answers, and leaves the same files and the same
    heads. For a refused event at any place in the run, the run stops
    there: it answers the names of the events before it and places them as
    one append after another places them, and places none after it. A
    write of an object the store holds outside its history, with the same
    bytes, writes nothing; with other bytes it is refused as a collision.
    `store_laws/husks.rs::a_run_writes_what_appends_one_by_one_write`,
    `husk.rs::writing_a_waiting_object_again_writes_nothing`.

77. **A signature proves no husk.** For any sequence of receipts from a
    party whose word is not taken, into a store in memory or on disk, from
    a party that holds a true signature of every change by the key a root
    registered to its actor and forged husks under some of their names, no
    object reads as proven or vouched for whose bytes the receiver did not
    hash to its name, and no forged husk is taken. From the keeper of
    record the same husks are taken: the proof's standing of each is
    `Vouched`, and the policy that requires signatures binds each, on the
    keeper's word.
    `store_laws/husks.rs::a_signature_proves_no_husk`.

78. **A husk is exactly one print.** For any husk's print, the print with a
    comment before it, with a space after any comma, or with two of its
    fields swapped is tampered, from every party.
    `husk.rs::a_husk_is_exactly_one_print`.

79. **A failed placement leaves the memory as a cold read.** After a
    placement fails, the decision's memory equals a fresh handle's reading
    of the files: an object that was not placed is not held, and the same
    append again writes it. Once the cause is gone, the run completes as in
    a store where it never failed.
    `store_laws/stops.rs::a_failed_placement_leaves_the_memory_as_a_cold_read`.

80. **No signature is made over a name whose whole the signer does not
    hold.** For any history, any set of its objects husked and
    any set of its objects removed, `Secret::sign_whole` signs exactly the
    objects the history holds whole, and refuses every name held as a husk,
    in the history or waiting outside it, and every name not held. A page's
    `sign` refuses a husk's name, and signs a whole the replica holds.
    `husk.rs::no_signature_over_a_name_whose_whole_is_not_held`,
    `wasm/exports/src/husk.rs::a_replica_reads_a_keepers_husk_and_never_signs_it`.

Law 81 is §3's report of a local file that the store's `.gitignore` does
not name.

81. **A local file that the `.gitignore` does not name is reported.**
    `verify` reports each of `.heads` and `.writes` that is there and that
    no line of the store's `.gitignore` names exactly (`/.heads`,
    `/.writes`), and nothing when both lines are there, in any order and
    beside any other line.
    `store.rs::tests::verify_names_a_local_file_that_the_gitignore_does_not`.

Laws 82 and 83 are §3's durable batch, over every store of record and at
each step of a placement.

82. **The next hold removes what a stopped write left.** After a write
    stops between staging its bytes and renaming them, killed or failed,
    `verify` reports each temp it left, and the next hold of the lock (a
    decision, `record_heads()` or `fsck`), in a store opened either way,
    removes every such temp, changes no print and leaves a stray. A staging or a sync that fails removes the temps it
    made and places nothing; a failed sync of the directory leaves every
    print renamed. At each of these faults, laws 61 and 79 hold inside the
    hold.
    `store_laws/stops.rs::a_hold_removes_what_a_stopped_write_left`,
    `store.rs::tests::a_fault_at_each_step_of_a_placement_keeps_laws_61_and_79`,
    and in a store opened as its program's alone,
    `store.rs::tests::a_store_alone_removes_a_killed_batch_s_temps`.
83. **One sync stands for each file only where it reports a lost write.**
    One `syncfs` is taken only under Linux 5.8 or later; under an earlier
    kernel, or a release that does not parse, each file is synced.
    `store/syncfs.rs::tests::one_sync_only_where_syncfs_reports_a_lost_write`.

Laws 84 to 86 are §3's doors of a store, over every store of record, each
opened as shared and as its program's alone.

84. **A store that is its program's alone keeps every law with no door.**
    After every step of a script of writes and reads with no door (appends,
    runs of appends under one hold, receipts, `record_heads`, `fsck`), by
    three handles of a store opened as shared or as alone, laws 45, 60 and
    65 hold. A change of a handle's doors forgets the mark that it keeps,
    so its next read lists.
    `store_laws/script.rs::every_step_of_a_script_without_doors_keeps_the_laws`.
85. **A door that a store said it lacks is found and loses nothing.** In a
    store opened as alone, an object that arrives by a door is not read as
    history by a handle that has read the store, also under its own holds;
    `verify` reports `Finding::StaleHeads` until a handle that has read
    the object holds the lock; a fresh handle reads the object; and after
    such a hold (a fresh handle's write, `record_heads()` or `fsck`),
    every handle reads it, and the object's bytes are the door's.
    `store.rs::tests::an_object_by_a_door_a_store_said_it_lacks_is_found_and_never_lost`.
86. **The doors change no stored byte.** The same writes to a store opened
    as shared and to one opened as alone leave the same objects and the
    same record of heads, and a store reads the same when it is opened the
    other way. The mark of the last hold differs, since it is random in
    both; `.gitignore` and `.gitattributes` are the store's constants.
    `store.rs::tests::the_doors_change_no_stored_byte`.

Law 87 is §6.7's existence of a todo, read by every list.

87. **A todo exists from its first event, whatever its kind.** On any log
    and at any moment `t`, under each policy: a row's `begun` is the least
    instant of the events that name its todo; the rows that exist at `t`
    are exactly the todos that an event dated at or before `t` names, a
    `Created`, a content record or any other kind; and every row whose
    outcome binds at `t` exists at `t`. A list keeps
    exactly these rows, open and closed.
    `fold_laws.rs::an_item_exists_from_its_first_event_whatever_its_kind`;
    at the command line,
    `cli/tests/verbs.rs::an_item_made_by_content_records_alone_is_listed`.

Laws 88 to 91 are a digest's view under two waters (design §6.5, the
replay above law 46), over the generated logs, summaries and costs of
law 46. They list what a reader that keeps the view's text as a cached prefix
may rely on. An appended line is one that has seen every line, so it
comes last in the tree's order. A MERGE, seen from outside, is an arrival
after which a part other than the new line differs. Law 132 gives where
a merge ends.

88. **Equal waters are one budget.** Under `Waters::at(b)`, the view is
    the view that, after each arrival, closes while it costs more than
    `b`. So a caller that passes one budget as both waters gets the view
    of law 46 under that budget.
    `digest_waters.rs::equal_waters_are_the_view_under_one_budget`.
89. **Between merges, a view changes only at its end.** When an appended
    line that costs `c` arrives at a view that costs `v`, and
    `v + c ≤ high`, the new view is the old view's parts, each the same
    node, and one more part at the end: the line itself, alone. It costs
    `v + c`. No part grows: a part is a node, and only a merge makes a
    node a part. So a reader that prints one line for each part keeps the
    whole old text as a prefix of the new one.
    `digest_waters.rs::between_merges_an_arrival_adds_one_part_at_the_end`.
90. **Merges are rare.** Over a run of appended lines whose costs sum to
    `R`, with `high > low`, the merges are at most
    `⌊R / (high − low)⌋ + 1 + S`, where `S` counts the merges after which
    the view costs more than the low water (no closing was admissible,
    for example because a summary is missing). Proof: after a merge that
    ends at or under the low water, no closing is made until the view
    costs more than the high water again. Only arrivals raise the cost,
    so the arrivals up to the next merge, that merge's arrival included,
    add more than `high − low`. These stretches of arrivals do not
    overlap. When every summary that a merge needs is present, `S` is
    zero. A merge makes at most one closing for each node of the tree, so
    the closings of all merges together cost what the closings of one
    budget cost, and each merge pays for at least `high − low` bytes of
    arrivals.
    `digest_waters.rs::merges_are_rare`.
91. **A late summary can change the view on both sides of its node.** A
    summary recorded for a settled node `x` changes no view of a prefix
    of the log that ends at or before `x`'s last line, because the replay
    reads it only after the line after `x` arrives. From that arrival on,
    it can change any part. It can close parts before `x`: the closing at
    `x` forces the nodes of `x`'s level over the lower parts before it.
    The smallest case is a log whose tree has two settled chunks `a` and
    then `x`, and the last line, with `a` summarised dearer than its
    lines and `x` without a summary: nothing closes; once `x` is
    summarised, `x` and `a` close together. It can also open parts before
    `x`: a merge that closed an older, coarser node is no longer needed
    once `x` has closed. No rule that keeps the parts before `x` is
    consistent with law 46: when the parts before `x` are below its level
    and only the closing at `x` lowers the cost, keeping them refuses the
    closing that law 46 requires, or breaks decay. So a reader whose
    summaries arrive late loses its cached prefix from the first part
    that the replay changes. A reader that reads the view under the
    summaries it held at its last merge keeps law 89 between merges.
    `digest_waters.rs::a_late_summary_changes_no_view_before_its_node_settles`,
    `digest_waters.rs::a_late_summary_closes_a_part_before_its_node`,
    `digest_waters.rs::a_late_summary_can_open_a_part_before_its_node`.

92. **The evaluator is total over every term that a program can build.**
    For every term that the smart constructors build, with spans and
    instants anywhere in what they admit, every reading instant of the time
    axis (§7, "The time axis") and every environment, `fulfillment`,
    `explained`, `next_change`, the sampling of a series and the `flatten`
    of a log that holds the term as a spec return, and each number that
    they give is in `[0, 1]`. The print of the term parses as the term, and
    its normal form reads as it does. `Shift(δ, a)` read at `t` is `a` read
    at `t + δ`, with the sum stopped at the ends of the axis.
    `conformance/axis.py` holds seven such readings, with the values that the
    rule gives.
    `axis_vectors.rs::every_reading_past_an_end_of_the_axis_is_the_rules`,
    `total.rs::the_evaluator_is_total_over_every_constructible_term`,
    `total.rs::a_series_over_any_window_is_in_the_unit_interval`,
    `total.rs::a_log_holding_any_such_spec_flattens`,
    `total.rs::a_shift_reads_its_body_at_the_sum_stopped_at_the_ends`.

Laws 93 to 98 are §7.2's loops of references, which read `∅` where and when
they stand and heal by an ordinary revise (`docs/design-loops-heal.md`).
The definition of a standing at one instant, section 1.2 of that note, is
the code `fpl::standing` under the feature `oracle`, and the laws use it as
their oracle. The generators draw loops through same-instant reads, through
each constructor that moves time, across two stores, and references to keys
that no event names, with knots on a grid so that loops stand at some
instants and not at others.

93. **A todo priced as another reads it at every instant.** In any store, at
    every instant `t`: (a) where `p`'s standing at `t` is a value and the
    piece in force of `p`'s function at `t` is `Ref(x)`, `p` reads at `t`
    what `x` reads: the same number, or `∅` where `x` reads `∅` or is
    `OnLoop`; (b) where that piece is a `Least` of references, `p` reads the
    least of the members' values that are numbers, and `∅` where none is a
    number; (c) `p`'s standing at `t` is `OnLoop` exactly when its walk at
    `t` returns to it, and its row holds a loop path exactly then. A piece
    that the walk of `p` at `t` does not reach decides nothing.
    `fold_laws.rs::a_todo_priced_as_another_reads_its_row`,
    `fold_laws.rs::an_earlier_piece_decides_nothing`.
94. **The schedule is the definition.** For every generated set of stores
    whose links build no term deeper than the bound (§7.2, "Depth"),
    every node `x` and every instant `s`, `link(x)` read at `s` equals the
    standing of `x` at `s` (§7.2): the
    same case, the same set of unknown nodes and of the findings of the
    calls that did not expand (§7.5), and, for a value, the same number to
    1e-9 or `∅`. The instants fall on the knots of the generator's
    grid, between them, and at each knot of the schedule and the microsecond
    before it. Each named input of the note, sections 1 to 4, is a case.
    `link_laws.rs::a_link_reads_the_standing_at_every_instant` on
    `common::standing::a_set_with_loops()`, which draws moved reads on the
    scale of the grid of knots, and every test of `standing_cases.rs` and
    `loop_vectors.rs`. `link_laws.rs::the_set_generator_draws_the_shapes_of_the_link`
    counts, over fixed draws, loops through a moved read and across the two
    stores, two loops that share a node, a moved read that lands in an
    interior stretch of its target, and a same-instant read of a node that
    does not link on some stretches only. The stores hold bodies, and their
    functions hold calls (`common::calls`): calls that link, a call of each
    finding, a finding that spreads through a reference, a call on a node
    on a loop, and a call of a body that only the other store holds, read
    through a `RefIn`; the census counts each. The generator draws whole
    histories, so the law runs at 20,000 cases before a change to the link
    is ready.
95. **A loop heals by a revise.** (i) Let a write at `r` give a todo `y` a
    spec that holds no reference, and descend from every spec write of `y`
    that the store holds. Then `y` is not `OnLoop` at any instant `s ≥ r`
    before the next write that changes `y`'s spec. (ii) A todo that is not
    `OnLoop` at `s` reads the evaluation of its piece in force at `s`: with
    a checklist, a completion or a conflict, it reads what those give, and it
    does not link where its walk meets an unknown node. On
    `common::a_log_with_loops()` and on `common::two_writers_with_loops()`,
    synced, each then repaired by `common::a_repair()`.
    `fold_laws.rs::a_revise_with_no_reference_leaves_no_loop`. The law is
    over sequences, so it runs at 20,000 cases before a change is ready.
96. **A reading is local in time.** Replace a piece of a node's function,
    where the walk of a row at `t` does not reach that piece (neither at `t`
    by same-instant reads nor behind a moved read): the row's standing at
    `t` stays the same.
    `link_laws.rs::a_piece_that_no_walk_reaches_decides_nothing`, which
    replaces every piece not in force at `t` of every function of a set with
    no moved read by a loop and an unknown todo, and
    `fold_laws.rs::an_earlier_piece_decides_nothing`.
97. **Readers agree.** Two readers who hold the same objects read, under the
    same policy and at the same instant, the same standings and the same
    loop paths, whatever the order in which the objects arrived: two
    writers synced in either order, the union of two clones as files, and
    any linear extension of the DAG (law 25).
    `fold_laws.rs::readers_of_one_object_set_read_one_loop`. The law is over
    sequences, so it runs at 20,000 cases before a change is ready. The
    command line and the WebAssembly module, two readers of the directory
    `core/tests/fixtures/todos-defined`, read each row alike, calls and the
    findings of calls that do not expand included:
    `wasm/src/defined.rs::the_module_reads_each_row_as_the_command_line`,
    `verbs.rs::a_store_with_definitions_lists_as_recorded`.
98. **A store with no loop reads as before.** Where the link of release 0.10
    links a term (no loop and no unknown todo in any piece of any function
    that it reaches), `link` gives one `Term` stretch with the same closed
    term, byte for byte, and every row reads as in 0.10. The tests keep the
    substitution of 0.10 as their oracle (`common::standing::link_010`).
    `link_laws.rs::a_set_with_no_loop_links_as_before`,
    `fold_laws.rs::a_store_with_no_loop_reads_as_before`.

The readers of a link read each stretch: `Linked::fulfillment` and
`Linked::explained` the standing at an instant, `observe::linked_next_change`
a change of what a view sees, which is law 38 over a link (a loop is seen as
`∅`, so a knot between a loop and a term that reads `∅` is no change),
`breaks::linked_series_knots` the knots of each `Term` stretch with a span
for each stretch that does not link, and `chain::compile_linked` each
stretch with its own links (§7.1).
`link_laws.rs::a_next_change_of_a_link_is_never_late`, and the tests of
`linked_readers.rs`.

99. **The hash of a term identifies its syntax.** For all terms `a` and `b`
    that a program can build, with the smart constructors or without them:
    if `a == b`, then `hash(a) == hash(b)`, where `==` is the equality of
    the reference's `Term`. For terms that hold no `nan`, if `hash(a) ==
    hash(b)`, then `a == b`, except for a collision of SHA-256. `hash` is
    total. `hash(parse(print(t))) == hash(t)` for every term `t` that
    prints and whose instants and spans are whole microseconds, which is
    every term that the parse builds. So `Flat(value=-0.0)` and
    `Flat(value=0.0)` have one hash, although they are two prints and two
    objects. Two orders of one list of members hash apart.
    `conformance/hash.py` holds the bytes and the hashes of fourteen terms
    (§7.4).
    `term_hash.rs::every_layer_has_the_bytes_and_the_hash_that_the_spec_gives`,
    `term_hash.rs::equal_terms_hash_alike`,
    `term_hash.rs::terms_that_differ_in_one_field_hash_apart`,
    `term_hash.rs::two_orders_of_one_member_list_hash_apart`,
    `term_hash.rs::minus_zero_and_zero_hash_alike`,
    `term_hash.rs::the_hash_holds_every_instant_and_span_of_its_types`,
    `term_hash.rs::a_fold_over_a_hashed_term_is_memoised_by_its_hash`,
    `total.rs::the_hash_is_total_over_every_constructible_term`.

Laws 100 to 103 are the laws of bodies, calls and expansion (§7.5). A
generator draws a DAG of up to three bodies from the terms of
`an_open_term()`, with parameters of all six sorts, a `Ref` of an entity
parameter, nested calls, a call inside an argument and a term parameter
beneath a `Shift`, and a call of the last body with the values that its
parameters replaced or fresh values of each sort. A second implementation,
in the tests, substitutes in the literal, and the parse of the result builds
the substituted term.

100. **A call reads as its body with its arguments.** For every body `b` with
    hash `h` and every list `a` of arguments that fits the count and the
    sorts of `b`: `expand(Call(h, a))` equals the expansion of `b` with `a`
    in place of its parameters, each layer rebuilt by its smart
    constructor. Where a smart constructor or a sort refuses a value, the
    call is `Unfit`, or a call in one of its arguments is, and the
    expansion keeps the finding. The links of `Call(h, a)` and of the substituted term
    read the same at every instant in every environment. A term with no
    call expands to itself.
    `expansion.rs::a_call_reads_as_its_body_with_its_arguments`,
    `expansion.rs::a_term_with_no_call_expands_to_itself`,
    `expansion.rs::a_normal_form_drops_no_finding`,
    `expansion.rs::mk_call_refuses_what_the_parse_of_a_call_admits`, and,
    for every field of every construct, the crate's own
    `holed::a_term_whose_every_field_is_a_parameter_fills_back`.
101. **A limit never changes a number.** The gas of a term, computed over
    its calls, equals the number of nodes of its plain expansion, also where
    a body is not held. For every limit, at every instant, a call reads what
    it reads under no limit, or it does not link with a `TooLarge` finding
    whose gas is more than the limit. The family `d0 = not`, `d_{k+1}(x) =
    d_k(d_k(x))` on one node costs 4, 10, 46, 766, 196,606,
    12,884,901,886 and 55,340,232,221,128,654,846 nodes.
    The layers that `expand` builds, those that it drops included, are at
    most the gas of the term with each call whose gas is more than the
    limit counted as one node: a call that does not fit, a call of no body,
    and a call that drops its argument build none of what they hold.
    `expansion.rs::the_gas_is_the_size_of_the_plain_expansion`,
    `expansion.rs::a_limit_never_changes_a_number` (each limit is the gas of
    one call of the plain expansion, inner calls included, or one less),
    `expansion.rs::the_work_of_expand_is_at_most_the_gas_that_it_compared`,
    `expansion.rs::a_call_that_does_not_expand_builds_none_of_what_it_holds`,
    `expansion.rs::a_schedule_whose_filled_instants_do_not_increase_is_unfit`,
    `expansion.rs::the_bodies_and_calls_have_the_vectors_bytes_and_readings`.
102. **Expansion is independent of the order of the bodies.** Two sets of
    bodies that hold the same bodies, given in any two orders, expand every
    term alike, and the links of every term in them are equal.
    `expansion.rs::the_expansion_is_independent_of_the_order_of_the_bodies`.
    The law is over sequences, so it runs at 20,000 cases before a change
    is ready.
103. **A hash names one body.** The print of a body parses to the body, with
    its hash. Two bodies have one hash exactly when they are equal, except
    for a collision of SHA-256, and two bodies that differ only in the sort
    of one parameter have two hashes. The admission of a body accepts
    exactly the bodies that keep the three rules of §7.5, and its refusal
    names the first rule that fails, in their order.
    `expansion.rs::a_hash_names_one_body`,
    `expansion.rs::mk_body_admits_exactly_the_bodies_of_its_rules`,
    `expansion.rs::the_parse_of_a_body_reports_the_first_rule_that_fails`,
    `expansion.rs::a_body_cannot_call_itself`.
    `conformance/bodies.py` holds seven bodies and eleven calls with their
    bytes, hashes, expansions, readings and findings.
104. **A snapshot does not follow.** The snapshot of a node in a reading
    (§7.2, "A snapshot") holds no reference, no call, no `After` and no
    `Recur`; it prints, and its print parses to the same term; and against
    no environment it reads, at every instant, what the node reads in that
    reading under the environment of its member. Written as the price of a
    todo `s` from an instant `w`, it reads that value at every instant from
    `w` on, after any later write to the entity that it was taken from, to
    any entity that the entity read, and after any `Defined` that arrives,
    in any order and through any sync, and it reads it where the other
    store is absent, where a `RefIn` to that store reads `∅`. Two readers who
    hold the object read it alike, whatever else they hold. A node has no
    snapshot exactly where its link has a stretch on a loop or a stretch
    that does not link, the first of which the refusal names, or where the
    term is deeper than the bound of §7, "Depth", or holds an instant that
    the grammar does not print, or whose print nests deeper than
    `TERM_NESTING`. Each qualified reference that the walk of the node
    meets at any instant and that names no node of the set is reported
    beside the term. The law is over sequences, so it runs at
    20,000 cases before a change to snapshots is ready.
    `snapshot.rs::a_snapshot_does_not_follow`,
    `snapshot.rs::a_long_run_of_snapshots`,
    `snapshot.rs::a_snapshot_compiles_without_the_final_normal_form`,
    `snapshot.rs::a_snapshot_deeper_than_the_bound_is_refused_with_its_depth`,
    `snapshot_vectors.rs::every_snapshot_reads_its_value_and_does_not_follow`,
    `cli/tests/snapshot.rs`, and, across the command line and the
    WebAssembly module, `wasm/src/defined.rs::the_module_reads_each_snapshot_as_the_command_line`.
    `conformance/snapshot.py` holds the snapshot of the worked case of the
    design note of definitions, its print and its readings.

Laws 105 to 107 are the forms that the declared schema language (§6, law
112) gained after it was first released. A schema that uses none of them
keeps its text and its name.

105. **A real is its print.** For every finite float, the real of that
    float prints as a term's number prints (§2), and the parse of the print
    gives the same bits; `-0.0` is the real `0.0`, which prints `0.0`. The
    parse of a real field refuses an integer literal, `-0.0` and a literal
    that is not finite. `Total()` over reals is the order of the numbers,
    and two reals are equal under it exactly when their prints are equal.
    A schema that declares none of the forms of laws 105 to 107 keeps its
    name.
    `declared_real.rs::a_real_prints_and_parses_back_to_its_bits`,
    `declared_real.rs::a_literal_that_is_no_real_is_refused`,
    `declared_real.rs::total_over_reals_is_the_order_of_the_numbers`,
    `declared.rs::a_schema_without_the_new_forms_keeps_its_name`.

106. **A least value is a bottom.** `Total(least=b)` admits an
    inflationary register over an integer or a real, in a canonical text
    that holds `b` in its canonical print; `Total()` refuses one under the
    bottom law, by a refusal that names `least`; a least value of the other
    kind than the field is refused under the typing law. Over every script
    of writes and receipts by two replicas, an inflationary register under
    `Total(least=b)` reads `b` before any write and never reads lower after
    one: a write below `b` does not parse, the append refuses a write below
    the replica's reading and takes every other, and once the replicas have
    synced both read the greatest value written. Two writers who write `x`
    and `y` read `max(x, y)`. A register that is not inflationary also
    refuses a write below `b`.
    `declared_least.rs::an_inflationary_total_needs_a_least_value`,
    `declared_least.rs::an_inflationary_count_never_reads_below_its_least`,
    `declared_least.rs::two_writers_read_the_greater`,
    `declared_least.rs::a_write_below_the_least_value_is_refused`.

107. **A reference is checked against what the store holds.** Over every
    script of writes and receipts by two replicas at a declared schema with
    a `Reference(to=E)` field in a list and a `Reference()` field: an append
    refuses an event whose `Reference(to=E)` names a held object that is no
    `E` event, and takes every other event, also one whose reference names
    an object the store does not hold. After every step, `verify` at each
    replica reports exactly each `Reference(to=E)` to an object it does not
    hold and each `Reference(to=E)` to a held object that is no `E` event,
    which only a receipt brings, and no `Reference()`. Once the replicas
    have synced, neither reports a reference to an object that either
    wrote. A store whose schema declares only `Reference()` fields reports
    nothing, whatever they name: an object held, one not held, or one of
    any kind. A `Reference(to=E)` whose `E` is no event of the schema is
    refused under the typing law.
    `declared_reference.rs::verify_reports_each_reference_that_a_store_does_not_meet`,
    `declared_reference.rs::a_plain_reference_is_never_a_finding`,
    `declared_reference.rs::a_citation_names_a_measurement`.

Laws 108 to 110 are the laws of a composed schema (§4, "A composed
schema").

108. **A side reads as its schema alone.** Over every script of appends of
    events of either schema by two replicas at `Both<A, B>`, of signatures
    of either side's events by a registered key, and of syncs between them
    in any order, beside two replicas at `A` alone and two at `B` alone
    that take each append and each signature of their schema and sync
    alike: after every step, an append is taken at the composed replica
    exactly when the replica of its schema takes it, under the same name;
    the fold of each side's nodes equals the fold of that schema's replica,
    with no write and no signature of the other schema; and the composed
    registers of each entity read as the registers of its schema. Once the
    replicas have synced, the composed registers of each entity list the
    registers and the inflationary registers of the entity's schema, and
    read each register with the same reading, frontier and conflicts, at
    every instant, under every policy and under the policy that requires
    signatures, also where a write joins one register alone; two composed
    registers are equal exactly when the registers of the schema over the
    same writes are equal; and `verify` finds at the composed replica what
    it finds at the two replicas of the schemas alone. In the legacy
    prodrome, over chains of `Sealed` events of both schemas on two
    branches and `Woven` merges, every event of a side is in its entity's
    stream, and each register's frontier is its writes that no other write
    to it descends from through the whole DAG (law 37). Two writers who
    write one entity of `B` without seeing each other give a conflict in
    `B`'s register (laws 31 and 37), and none in `A`. The append refuses a
    write of either side below the reading of an inflationary register (law
    70), and `verify` finds such a write whichever schema's object is first
    by name. Every invariant of law 68 holds over a script of a composed
    schema.
    The law has one exception. Where an event's reference (§3) holds the
    name of an object of the other schema, the composed append refuses the
    event as a reference to an object of another kind, and the replica of
    the schema alone takes it as a reference to an object that it does not
    hold.
    `both.rs::each_side_of_a_composed_store_reads_as_its_schema_alone`,
    `both.rs::each_side_of_a_legacy_chain_reads_its_writes_through_the_other_side`,
    `both.rs::every_step_of_a_composed_script_keeps_every_invariant`,
    `both.rs::two_writers_who_mark_one_item_unseen_conflict_on_its_side`,
    `both.rs::an_untrusted_writer_claims_on_either_side`,
    `both.rs::a_composed_store_holds_its_inflationary_side_to_its_reading`,
    `both.rs::a_reference_to_the_other_side_is_refused_where_the_side_alone_takes_it`.
    The law holds for the store of todos with definitions (§4): over a log
    of todo events and `Defined` events by two writers, with syncs halfway
    and at the end, the todo side lists the rows of the store of todos
    alone, read with the same bodies, at every instant of the log, and each
    name reads the same writes, confirmed and claimed, as a store of
    definitions alone.
    `definitions.rs::each_side_of_a_store_of_todos_reads_as_its_schema_alone`,
    `definitions.rs::a_defined_prints_and_parses_and_a_refused_body_is_unread`.

109. **A composed vocabulary is disjoint, and a print holds no side.**
    `Union::new` refuses two vocabularies where one schema names an event
    with a name that the other admits, and where both nest a constructor of
    one name with different fields. It admits two vocabularies that nest a
    constructor with the same fields. The print of an event of either side
    is the print of the event at its own schema, and the parse at the union
    reads it back to the same event, on its side.
    `both.rs::a_union_refuses_a_shared_name`,
    `both.rs::a_print_holds_no_side`.

110. **A reader of one side reads as before.** For every todo log that two
    writers append, with syncs between them, to two replicas of a store of
    todos and to two replicas of `Both<todo, B>` with events of `B` between
    the todo events: each todo event has the same object in both stores,
    and at each replica and every instant of the log, the todo side's nodes
    give `view::entries` the entries of the store of todos, at the types of
    the todo schema, and the same environment of `Bind` for each prodrome.
    The directory of a store of todos that holds no husk, written by changes
    or as a legacy chain, opened at `Both<todo, B>`, reads every object with
    its own bytes, `verify` finds what it finds at the todo schema, and the
    todo side lists the same entries.
    `both.rs::a_reader_of_todos_reads_the_todo_side_of_a_composed_store`,
    `both.rs::a_store_of_todos_opened_at_a_composed_schema_reads_as_before`.
    The store of todos that the command line of release 0.11.0 wrote,
    `core/tests/fixtures/todos-0.11`, opened at `Both<todo, Definitions>`,
    reads every object with its own bytes, verifies as before, and lists
    the same rows; the command line of this release answers `list`, `list
    --json`, `show` and `verify` on it byte for byte as release 0.11.0
    answered. After the first `Defined`, a program at the todo schema alone
    reads that object as a print that does not parse and refuses every
    write, and the composed store takes every write.
    `definitions.rs::a_store_of_todos_written_before_definitions_opens_at_the_composed_schema`,
    `verbs.rs::a_store_written_by_release_0_11_reads_as_it_did`.

111. **The short form holds no content.** A store whose every text field,
    name of an entity, actor, number and instant, and the path of the
    store, is a marker that appears nowhere else is broken in each way that
    a finding reports (§3, "A finding is a value"), and a cycle is read as
    a DAG. The short form of every finding holds no marker. It is a kind
    followed by names of objects and of files of the store, and the
    findings cover every kind. Against `conformance/finding.py`, each tiny
    store has exactly its findings, each by its short form, and by its
    sentence where the sentence names no path of the machine.
    `finding_kinds.rs::the_short_form_holds_no_content`,
    `finding_kinds.rs::the_finding_vectors_read_as_frozen`.

Law 112 is a schema declared as data (§6), against its twin written as
code and on generated declarations.

112. **A declared schema is its interpretation.** A declared schema
    equivalent to one written as code prints every event alike, so holds
    the same objects under the same names, and reads every register's
    frontier and maximal writes alike, at every moment, over every
    generated history; through a store it writes, refuses and answers as a
    twin alike, and syncs as any replica. Each declared order is a partial
    order over generated values. A lawful declaration is admitted in its
    canonical print, which parses and prints back the same and is named by
    its hash; a declaration with one defect is refused under exactly the
    law the defect breaks.
    `declared.rs::a_declared_schema_reads_every_history_as_its_rust_twin`,
    `declared.rs::a_declared_store_appends_as_its_rust_twin`,
    `declared.rs::a_declared_reading_is_a_function_of_the_object_set`,
    `declared.rs::every_declared_order_is_a_partial_order`,
    `declared.rs::a_lawful_schema_is_admitted_in_its_canonical_print`,
    `declared.rs::a_broken_schema_is_refused_under_the_law_it_breaks`,
    `nest_histories.rs::a_nest_of_declared_proposals_flattens_and_reads_as_its_parts`.

Law 113 checks the first steps of a walk (§7.2) against the path of a loop.

113. **A walk starts at the steps of the piece in force.** For every
    generated set of stores, every node `x` whose function `F(x)` the set
    holds, and every instant `s`: where `x` is on a loop at `s`, the first
    step of `loop_path(stores, x, s)` is one of `steps(stores, F(x), x's
    prodrome, s)`, with the same node and the same kind of read; and where
    `F(x)` is a schedule, its steps at `s` are the steps of its piece in
    force at `s`. Generator: `a_set_with_loops()`.
    `link_laws.rs::the_first_steps_of_a_walk_start_its_path`.

Law 114 checks the rows of one store read through other stores (§7.2)
against the reading of the union of their objects, over generated stores
whose todos read each other across stores and copies of a store that
diverged.

114. **The rows of one store read through other stores as the union.** For
    every generated store `N`, every set of copies of other stores whose
    geneses `N` does not hold, where two copies of one store can hold
    events that the other does not, every instant `t` and every policy:
    let `O` be `fold::stores` over the union of the objects of the copies.
    Then `view::stores_with(N, t, policy, O)` is `fold::stores` over the
    union of `N` and the copies, so two copies of one store are one member,
    their objects joined. And `view::entries_with(N, t, policy, O)` gives
    each row of `N` the entry that `view::entries` gives the same node over
    that union: the same value, the same refusal, the same path of a loop
    and the same function. It lists no row of another store. With no other
    store, `entries_with` is `entries`. A member of `O` whose genesis `N`
    holds is not read: the set holds `N`'s own reading of it.
    `sets.rs::entries_with_reads_each_row_as_the_union_does`,
    `sets.rs::a_prodrome_of_the_nodes_shadows_its_other_copy`.

Law 115 checks the lacks of a walk (§7.2) against the definition of a
standing, over the set generator of law 94 with a store or an entity left
out of the set.

115. **A walk names the stores that its set lacks.** For every generated
    set of stores, with the second store, one entity of it, or nothing
    left out, every node `x` that the set holds and every instant `s`:
    each lack among `steps(stores, F(x), x's prodrome, s)` is one of
    `lacks(stores, x, s)`; and where `x` is on no loop at `s`, a set that
    also holds each entity that `lacks` names, with a function that reads
    a key that no store holds, gives `x` the standing of the definition
    with exactly one more unknown node for each store that holds a lacked
    entity, the lacked entities that were unknown nodes no longer unknown, and the
    same calls that did not expand. Generator: `a_set_that_lacks()`.
    `link_laws.rs::a_walk_names_the_stores_that_its_set_lacks`.

116. **An append prints each object once.** For any two replicas that
    wrote histories and joined, and any run of appends over them in any
    order, with twins among the events, `append_all` answers the names that
    this rule gives for each event in turn: the first object in the
    linearisation, among those held, whose event prints as the event does
    (§3, twins), or else the name of the change that an append of the event
    alone writes. It places the same objects. The number of prints that the
    run makes is at most three for each event of the run, and one for each
    object held before it.
    `twins.rs::an_append_prints_each_object_once`.

117. **The links of one set answer as a link made alone.** For every
    generated set of stores and every sequence of questions to one
    `Links` of the set, a node asked again included, each answer equals
    the answer of a value made for that question alone: `Links::link(x)`
    equals `link(x, stores)`, `Links::link_term(F(x), x's prodrome)` equals
    `link_term(F(x), x's prodrome, stores)`, and `Links::lacks(x, s)`
    equals `lacks(stores, x, s)`. The value keeps what it built between
    questions, so a reading that links every row builds each schedule
    once. Generator: `a_set_with_loops()` and a sequence of up to 15
    questions.
    `link_laws.rs::the_links_of_a_set_answer_as_a_link_made_alone`.
118. **A reading calls exactly the bodies that it holds.** Over every script
    of law 68's machine at `Both<todo, Definitions>`, with `Defined` events
    of three names and nine bodies and calls of each shape among the
    writes, faults among them, and syncs in any order: after every step,
    at every replica, and at every instant, a row whose walk reaches a call
    of a body that the replica does not hold does not link, with
    `Undefined`, whoever wrote the call, and every other row reads as
    before. The bodies that arrived since the step before change only the
    readings of rows that did not link, and no row reads one number before
    and another after. Two replicas that hold one object set read every
    row alike. Every invariant of law 68 holds over the script. Against
    `conformance/define.py`, each store of todos with definitions reads its
    rows, the finding of each row that does not link, and the confirmed and
    claimed bodies of each name.
    The law is over sequences, so it runs at 20,000 cases before a change
    to definitions is ready.
    `definitions.rs::a_reading_calls_exactly_the_bodies_that_it_holds`,
    `definitions.rs::a_long_run_of_held_bodies`,
    `definitions.rs::a_call_read_through_a_ref_in_calls_the_bodies_of_its_own_prodrome`,
    `definitions.rs::two_writers_who_define_one_name_unseen_conflict`,
    `definitions.rs::the_limit_of_a_reading_is_its_policys`,
    `define_vectors.rs::every_store_with_definitions_reads_its_rows_and_its_names`.

119. **Every term that a program is given is within the bound.** Each node
    of a term holds the depth of its definition (§7, "Depth"). The smart
    constructors build a term of each of three shapes (a `Least`, a `Shift`
    and a `Piecewise` of an `Offset`, one layer for each step) at the bound,
    and refuse it one level deeper, with the depth. The parse gives a term
    of depth 128 and refuses one of 129. `mk_body` admits a draft of 192
    levels and refuses one of 193. For every generated term, the normal form
    is no deeper, and the chain compiler is at most one level deeper for
    each `After` on a path. `children` gives the children of `traverse`, in
    its order. On a stack of one MiB: a call of `n(k)`, the body that calls
    `n(k-1)` twice, expands where its nesting, `3 · 2^k` levels over a
    `Flat`, is within the bound, and is `TooDeep` beyond it; a linear chain
    of bodies, `b(k) = Call(b(k-1), (Arg(0),))`, of 189 to 193 and of 5,000
    bodies, expands exactly where its nesting `n + 2` is within the bound,
    and is `TooDeep` beyond it, alike through `expand`, `mk_call` and the
    link of a store, and names the body at its bottom where that body is not
    held; a chain of drafted arguments, each body passing its argument on
    inside one more `Offset`, expands exactly where `2n + 2` is within the
    bound; `k` shifts around a call over `m` shifts expand exactly where
    `k + m + 2` is within the bound, and no expanded term is deeper than the
    bound, also around a call below 192 shifts; a call too deep inside an
    argument of another call names the call of the term outside it; and a
    nest of 95 schedules around a finding, each directly in the next,
    expands, holds the finding, and its row does not link.
    `depth.rs::the_smart_constructors_keep_the_bound`,
    `depth.rs::the_parse_gives_no_term_deeper_than_the_literal`,
    `depth.rs::the_normal_form_never_makes_a_term_deeper`,
    `depth.rs::an_open_term_holds_its_depth`,
    `depth.rs::a_call_that_nests_too_deep_does_not_expand`, and each test of
    `depth_calls.rs`; the generated sets of law 94 call `n8`, and their links
    agree with the definition there.
120. **A bound never changes a number.** For chains of todos of the three
    shapes of law 119, of 191, 192, 193, 194 and 3,000 todos, each todo
    one layer over a reference to the next, at instants before, at and
    after the knots of the schedules: the link of each probed todo reads a
    closed term within the bound, with the value of the term of its depth
    built by hand, where that depth is within the bound, and it does not
    link, with the finding `tooDeep` and no unknown node or call, where the
    depth is beyond. A term that reads a todo of such a chain links or does
    not link alike. On a stack of one MiB, the rows of a chain of 3,000
    todos read so through `view::entries`, through `prodrome list` and
    `prodrome show`, and through the wasm export `link_nodes`; each row of a
    ring of 3,000 todos reads its loop of 3,000 steps through
    `view::entries` and `link_nodes` (and of 1,200 through `prodrome list`,
    which prints every path), and `lacks` walks it. A row that lacks a node
    and reads too deep holds both findings and prints both. A conflict that
    the chain compiler makes one level deeper in a member does not link
    through a `RefIn`, and links at home, where it is not compiled. The
    test of law 94 checks that no generated link is too deep.
    `depth.rs::a_chain_deeper_than_the_bound_does_not_link`,
    `depth.rs::a_term_that_reads_a_chain_too_deep_does_not_link`, each test
    of `depth_readers.rs`,
    `cli/tests/verbs.rs::a_long_chain_and_a_long_ring_list_and_show_on_one_mib`,
    `wasm/src/reference.rs::the_links_of_a_long_chain_and_a_long_ring_answer_on_one_mib`.
121. **No reader overflows a stack of one MiB at the bound.** On a thread
    with a stack of one MiB, for each shape of law 119 at the bound, every
    reader returns: the print, the hash, the parse of the deepest literal,
    `Closed::of`, the clone, the comparison, the drop, the normal form, the
    fulfillment, the explanation, the breakpoints, the next change, the
    chain compiler, and the link of the chain whose head is at the bound;
    and the expansion of two calls that nest to the bound, and each reader
    of their closed terms; and the JSON of a term at the bound, its print,
    its read, and the JSON of its explanation. The test runs the crates that
    read a term optimized, as a release build does (`Cargo.toml`, and §7,
    "Depth"), and `core/examples/term_depth.rs` measures the depth at which
    each reader overflows.
    `depth.rs::no_reader_overflows_a_stack_of_one_mib_at_the_bound`,
    `wasm/exports/src/json.rs::a_term_at_the_bound_crosses_on_a_stack_of_one_mib`.

Law 118 is the law of the bodies that a reading holds (§4, "The schema of
definitions", and §7.5, "The bodies of a prodrome").

Law 122 is the law of a call by name (§4, "A call by name").

122. **A later definition of a name changes no reading of a call, and a
    policy over names changes only the words.** Over every script of three
    replicas, two of one store of todos with definitions and one of
    another prodrome that defines the same words with other bodies, whose
    steps are a `Defined` of a word, read by the command line's own reader
    of a body (a body can call a word, and a `Defined` can be dated before
    the write that it replaces), a write of a todo's price as a call by
    word, built by the command line's own `--call` under the writer's
    policy, and a sync of one replica into another, under two policies, one
    that does not trust the only writer of some `Defined` events and one
    that trusts every writer: after every step, every number of every row
    at every instant is equal under the two policies; each row of a replica
    that the step brought no todo event reads, at every instant at which it
    linked before the step, the value that it read before it; a call by
    word holds the hash that the word named at the write; and the words of
    each reading are true of its names: the stated words of a spec write
    the spec again, a word with `?` is a word whose register reads the body
    among others, the word of a `was` line gave the body by a write that
    the policy binds, and each word of a body of a prodrome is a word of
    that prodrome. A text that reads as a hash is no word. The law is over
    sequences, so it runs at 20,000 cases before a change to names is
    ready.
    `cli/tests/words.rs::a_later_define_changes_no_reading_of_a_call`,
    `cli/tests/words.rs::a_long_run_of_later_defines`,
    `cli/tests/verbs.rs::a_later_define_changes_no_call`,
    `define_vectors.rs::every_store_with_definitions_reads_its_rows_and_its_names`.

Law 123 is about what the fold of a store keeps for each entity, so that an
append need not read the entity's whole stream: the heads, and the writes of
the reading of each inflationary register. An append reads only these. By
law 32, a product of the writes of the readings reads each inflationary
register with the same values as the product of every write, so the two
refuse alike.

123. **An append answers what the scan of its entity answers.** For any
    script of appends, partial receipts and syncs by three writers, with
    twins and faults among the writes, under any policy and any schema, a
    composed schema included, each append answers what the definition of
    §3 answers over every write to the entity that the writer holds: the
    first twin in the linearisation; a refusal in the store's words where
    the event names a held object of another constructor than its field
    requires; a refusal in the same words where the product of every write
    to the entity refuses the event (`Product::grows`); and otherwise the
    name of the change whose deps are the writes to the entity that no
    other such write descends from. And after every step, in every
    replica and for every entity, the heads that the fold keeps are those
    writes, and the product of the writes that the fold keeps reads each
    inflationary register with the same values as the product of every
    write: also after a husk replaces a whole, under the declared schema,
    and in the legacy prodrome, where a write placed before later writes
    moves their positions. The script machine of law 68 checks the law at
    every append and every step of every script.
    `append_basis.rs::a_composed_append_answers_what_the_scan_answers`,
    `append_basis.rs::a_floored_append_answers_what_the_scan_answers`,
    `append_basis.rs::a_proposal_append_answers_what_the_scan_answers`,
    `husk.rs::a_husked_store_reads_as_its_whole_for_a_keyless_holder`,
    `declared_least.rs::an_inflationary_count_never_reads_below_its_least`,
    `both.rs::each_side_of_a_legacy_chain_reads_its_writes_through_the_other_side`.
124. **Every term within the bound crosses the JavaScript boundary on a
    stack of one MiB.** On a thread with a stack of one MiB, for every
    generated term of a depth up to the bound, at or near the bound for
    most of the terms, built from a leaf of each kind (each constructor
    with no child, a reference, a qualified reference, and a call with a
    number, an instant, a span or an entity), under a `Piecewise` or not,
    by one layer for each level, each layer one of the constructors with a
    child or a call in its literal form, with a `Piecewise` over some
    layers, or one such layer and `Piecewise` repeated at every level: the JSON of the term reads
    back as the term through each reader that an export of the reference
    boundary reads a term with, as a term, in the specs of `link`, in the
    `stores` of `link_in`, `link_node` and `link_nodes`, and, where the
    term is closed, as a link of one stretch and as a stretch of a link of
    two. A term one level beyond the bound, which only `Term::new` builds,
    is refused by each reader with the bound in the refusal; a text one
    level deeper than the JSON of any term within the bound is refused with
    the bound, an empty array or object counted; a text of offsets just
    within that limit is refused with the number of layers; and a text just
    within it, of arrays or of objects, in a field of a member of `stores`
    that holds no term is refused as that field. No refusal overflows. The
    path of 193 `Piecewise` layers and 193 calls of §7.2, over a call with
    a number and over a `Curve`, reads as a term and in `stores`, and in a
    link it nests exactly 1,162 levels and is refused only because a call
    is not closed; one level deeper, it is refused with the bound by each
    of the three. A key given twice in a member of `stores` is refused. For
    three shapes at
    the bound whose JSON nests deeper than `serde_json` reads, `link`,
    `link_in` and `link_node` answer the term, and the link that
    `link_nodes` answers goes back into `fulfillment`, which reads the
    value of the term, and into `next_change`, `explain`, `compile` and
    `series_knots`, which answer.
    `wasm/exports/src/json_text.rs::every_term_within_the_bound_crosses_on_one_mib`,
    `wasm/exports/src/json_text.rs::the_deepest_path_reads_at_the_bound_and_not_beyond`,
    `wasm/exports/src/json_text.rs::a_term_beyond_the_bound_is_refused_with_the_bound`,
    `wasm/exports/src/json_text.rs::a_key_given_twice_is_refused`,
    `wasm/src/reference.rs::a_term_at_the_bound_crosses_every_export_on_one_mib`.

Law 125 is the `Term()` field of a declared schema (§6, "A schema may be
declared"). A schema that declares no `Term()` keeps its text, its name and
every reading, and laws 105 to 107 and 112 hold over schemas with term
fields: their tests declare one and draw its terms from the generator of
law 125.

125. **A term field holds a term.** For every term of the smart
    constructors, with references, calls, `0.0` and `-0.0`, the parse of an
    event whose `Term()` field is the canonical print of the term gives that
    term and that print, the event prints back the same text, and a store
    writes it as an object whose parse gives the same event; so does a list
    of terms. A term in positional form parses, and the event prints it in
    the canonical form. The parse refuses each literal that a smart
    constructor refuses, in the field or deeper, with the words of the
    constructor after the name of the field. Under `Discrete()` two terms
    are one value exactly when their prints are equal, also where their
    hashes are equal, and under `Inclusion()` two lists are one value
    exactly when they hold the same prints, which print alike in any order;
    both are partial orders. Two writers who state two terms of one entity
    at once read, after a sync, one value where the terms print alike and a
    conflict where they do not, and each replica reads the same prints. An
    event with a term field gives no reference to the append or to
    `verify`; a store writes and reads a call that no store's bodies hold
    and one whose expansion is deeper than the bound, so it expands no
    call; and a reader that links the term steps to each node that it
    names, names each store that the set lacks, and reads `∅` for a node on
    a loop. Where a field is a term, an event that takes the name of any of
    the 24 constructors of §7 is refused under the unique law, a register
    over a term under `Total()` under the typing law, and an inflationary
    one under `Discrete()` under the bottom law. Such a schema nests the
    constructors of §7 with the fields of the todo schema, so the two
    compose (law 109).
    `declared_term.rs::a_term_field_round_trips_byte_for_byte`,
    `declared_term.rs::a_refused_term_is_refused_in_the_words_of_its_constructor`,
    `declared_term.rs::the_orders_over_terms_compare_prints`,
    `declared_term.rs::concurrent_terms_read_by_their_prints`,
    `declared_term.rs::a_term_field_names_no_object_and_a_reader_links_it`,
    `declared_term.rs::a_term_field_keeps_the_laws_of_admission`,
    `declared_term.rs::a_term_field_composes_with_the_todo_schema`,
    `declared.rs::a_lawful_schema_is_admitted_in_its_canonical_print`,
    `declared.rs::a_broken_schema_is_refused_under_the_law_it_breaks`.
    `conformance/declared_term.py` holds events of a schema of aims, each
    with its canonical print, its object and the object's name, or its
    refusal: the record of issue 136, a positional form, `0.0` and `-0.0`,
    a `RefIn`, a call, a list, three refusals by a smart constructor, a
    term written as a string, and the bound of law 126 in a field and in a
    list: `declared_term.rs::the_term_vectors_read_as_frozen`.

Law 126 is the append's bound on the nesting of an object (§3,
"Appending writes a `Change`").

126. **A store writes only an object that a reader parses.** An append
    refuses an event whose object would print nesting deeper than the 128
    levels that the parser reads, with the nesting of the object, and
    writes nothing; it writes every event within the bound, and the object
    parses back to the event. A todo's `SpecRevised` that a program built
    with a spec nesting 126 levels is written by the store in memory and by
    the store on disk, and one nesting 127 levels is refused. A declared
    event whose term nests 126 levels in a field, or 125 in a list, is
    written, and one level more parses as an event and is refused by the
    append.
    `readable.rs::a_store_writes_only_an_object_that_a_reader_parses`,
    `declared_term.rs::a_term_field_is_written_as_deep_as_a_reader_parses`,
    `declared_term.rs::the_term_vectors_read_as_frozen`.

Law 127 is a pull that a store of record answers in several pieces (§3,
"A pull in pieces"), over generated DAGs of todo events where each object
rests on none, one or two earlier objects, over generated groupings and
over generated schedules. A grouping gives each object the entity of its
event, a digit of its name, a run of places in the order, the object
itself, or one group for every object. A pull starts from nothing, or from
the frontier of a piece that sent a drawn number of objects. The law is
over sequences, so it runs at 20,000 cases before a change to the cut.

127. **A pull in pieces is cut only between groups.** The cut of a list of
    lacking objects by a grouping and a schedule gives pieces with these
    properties. (a) The pieces, joined in order, are the list that is cut, in
    its order, and no piece is empty. (b) No group has an
    object on each side of a cut. (c) Each piece but the last holds at
    least its size of the schedule, and each piece without its last block
    holds less than its size. (d) A replica that applies the pieces in
    order holds the parents of each object before it takes the object, and
    after the last piece it holds every object of the store. A schedule
    refuses a ceiling below its first size, and its sizes grow by the
    growth up to the ceiling.
    `pieces.rs::a_pull_in_pieces_is_cut_between_groups`,
    `pieces.rs::a_schedule_grows_to_its_ceiling`.
Laws 128 to 130 are about the crate `prodrome-json`, a reader of JSON
for a program, such as a WebAssembly module, that reads the answers of a
server into typed values. The reader reads no store, and no stored byte
depends on it. It reads a text in two steps. The first step checks the
text once and writes a tape, which is a list of one node for each value
of the text. The second step, `FromJson::read`, reads a typed value from
the tape. `#[derive(FromJson)]` writes the second step for a struct or an
enum from its declaration and its `#[serde(...)]` options, and it refuses
an option that it does not read when the program compiles. The oracle of
the laws is `serde_json`, with the feature `float_roundtrip`, so that both
readers round each number to the nearest `f64`.

128. **The tape reads JSON as `serde_json` does.** The tape accepts a
    text exactly where `serde_json` reads the text as a
    `serde_json::Value`, and it reads each accepted text as that value:
    the same strings, the same members with the last value of a key that
    an object gives twice, and the same numbers, where an integer in the
    range of `u64` or of `i64` is an integer, and any other number is the
    nearest `f64`. The texts are generated: valid texts with escapes,
    surrogate pairs and lone surrogates, characters of several bytes,
    numbers beyond the ranges of `u64` and of `f64`, and whitespace; the
    same texts after up to three changes to their bytes; texts at the
    bound of 127 levels of nesting; and texts at the edges of the grammar.
    `json_tape.rs::the_tape_reads_a_text_as_serde_json_reads_it`,
    `json_tape.rs::the_tape_refuses_a_changed_text_as_serde_json_refuses_it`,
    `json_tape.rs::the_tape_nests_as_deep_as_serde_json`,
    `json_tape.rs::the_tape_agrees_with_serde_json_at_the_edges`.

129. **A derived read reads what serde prints.** For generated values of
    types that derive serde's `Serialize` and `Deserialize` and
    `FromJson`, and that together use each option of `#[serde]` that the
    derive reads, the read of the text that `serde_json` prints for a
    value, compact or pretty, gives the value, and the value that serde's
    `Deserialize` gives. A key that the type does not declare is passed
    over, except in a type marked `deny_unknown_fields`. Such a type sees
    the keys that serde's read gives it. A flattened struct, and a
    flattened enum that serde tags beside its content, see only the keys
    that they declare. A flattened enum that serde tags inside its object
    sees the keys that the outer struct and the earlier flattened fields
    do not take. The content of a variant that serde tags inside its
    object does not hold the tag.
    `json_read.rs::a_derived_read_reads_what_serde_prints`,
    `json_read.rs::a_derived_read_passes_over_an_unknown_key`,
    `json_read.rs::a_flattened_field_sees_the_keys_that_remain`,
    `json_read.rs::a_derived_type_reads_inside_a_hand_written_read`.

130. **A derived read refuses with the path of the value.** A read
    refuses an object that lacks a required field, with the path of the
    object and the name of the field. A field of type `Option` is
    required, and only a field marked `default` or `skip_serializing_if`,
    or a field of a struct marked `default`, may be missing. A read
    refuses a value of a wrong shape and an integer outside the range of
    its type with the path of the value, as in `[0].text: expected a
    string, found an integer`. It refuses a name that no variant of an
    enum has, where serde writes the name outside the content, inside it
    or beside it, with the path of the name; it refuses a variant marked
    `skip`; it refuses an unknown key under `deny_unknown_fields`, in a
    struct, in the content of a newtype variant and in a flattened enum,
    and a key given twice for one field; and it refuses a value that the
    conversion of `try_from` refuses, with the conversion's message.
    serde refuses each of these values too, except the missing `Option`
    field, which serde reads as `None`.
    `json_read.rs::a_missing_field_is_refused_with_its_path`,
    `json_read.rs::a_wrong_shape_is_refused_with_its_path`,
    `json_read.rs::an_unknown_arm_is_refused_with_its_path`,
    `json_read.rs::a_skipped_variant_and_a_refused_conversion_are_refused`,
    `json_read.rs::a_field_given_twice_is_refused`.

Law 131 is §3's check of arriving objects, over generated histories at a
declared schema with an inflationary register and a checked reference.
A history holds several geneses, changes that name any object as their
genesis and any objects as their deps, events dated in any order under a
policy that confirms one of two actors, signatures that verify and
signatures that do not, keys, levels that can fall, and citations that
name any object or a name that no object has. Each object is named by the
hash of its print. A cut splits the history: the DAG holds the objects
before it, and the objects after it arrive, with some objects before it
that arrive again. The law is over sequences, so it runs at 20,000 cases
before a change to the check.

131. **The check of arriving objects is `verify` of the union.** For every
    history and every cut, the findings of `would_find` are, as a
    multiset, the findings of `verify` of the history with the arriving
    objects added whose object is an arriving object that the history does
    not hold, apart from `unsigned`. Where an object that arriving objects
    rest on does not arrive, `would_find` refuses exactly when `verify` of
    the history with the arriving objects added finds a `broken` parent.
    `arriving.rs::the_check_of_arrivals_is_verify_of_the_union`,
    `arriving.rs::the_check_refuses_an_arrival_whose_parent_is_missing`.

132. **A merge ends at the low water, or where no closing lowers the
    view.** This law is about a digest's view under two waters, as laws
    88 to 91 are, over the same generated logs, summaries, line costs and
    waters. When an appended line that costs `c` arrives at a view that
    costs `v`, and `v + c > high`, the new view costs at most the low
    water, or no closing that the new view may still make lowers its
    cost. A closing lowers the cost when all its nodes have a summary and
    each leftward prefix of it costs less than the parts that it replaces
    (law 46). So a reader may rely on this: after a merge, the view stays
    over the low water only when a summary is missing, or when no summary
    is shorter than what it replaces. With law 89, the law gives a reader
    the whole cycle of the view: an arrival that does not pass the high
    water adds a part at the end, and an arrival that passes it brings
    the view down to the low water, as far as the summaries allow.
    `digest_waters.rs::a_merge_ends_at_the_low_water_unless_no_closing_lowers`.

Law 133 is the price of a declared entity (§6, "The price of a declared
entity"), which makes each entity of a declared schema a node of a set of
stores (§7.2).

133. **A term of a register is an edge of the graph of references.** For
    generated stores of aims, whose terms name aims of their own store, of
    a second store and of a store that no set holds, as a term or in a
    list: the member of each store maps each aim to the term that its
    register holds, or to `Least` over the distinct terms of its list, and
    to `Absent` for an empty list. In the set of the home store alone, of
    both stores, and of both stores with a store whose registers hold no
    term, a node is on a loop exactly where its references return to it;
    `lacks` names exactly each qualified reference to a store or an entity
    that the set does not hold, met by the walk, which does not enter a
    node on a loop; the link is `Unknown` with exactly the unheld nodes
    that its unqualified references name, met by that walk; and a set that
    fetches the second store steps to each of its aims that a term names.
    The store whose registers hold no term, with a term field that no
    register writes, gives each entity `Absent`: it adds no step, no lack
    and no loop, and no link of the other stores changes with it. A loop
    through a todo and a declared entity is on a loop at the instant of the
    entity's term, and a later term that names no todo ends the loop from
    its instant on. Two writers who state two terms of one entity at once
    give it `Least` over both, and its walk steps to the references of
    each.
    `declared_links.rs::a_term_of_a_register_is_a_node_of_the_set`,
    `declared_links.rs::a_loop_through_a_declared_record_heals_as_a_todos`.

Law 134 is a group (§3, "A group"), over the generated histories and
arriving objects of law 131, put as the files of a store on disk at a
declared schema. The arriving objects are posted as one unit: a group
where they are two or more. A post can lack the print of one object, or
lack one object and its print, so that the rest rest on a missing name.
The law is over sequences, so it runs at 20,000 cases before a change to
admission or to the reading of a group.

134. **A group is admitted whole, and read whole, or not at all.** A
    store takes every object of a unit or none. It takes the unit exactly
    when the post holds a print of each object that the history lacks,
    and the check of arriving objects refuses and finds nothing of them;
    then a fresh handle reads every object of the unit in the history.
    Each refusal names an object of the unit. A refused unit leaves every
    file of the store byte for byte as it was, but `.writes`. A store
    whose files hold the history, the record of a group and any of its
    members reads, by a fresh handle and by a handle that read the
    history before, every member in the history or none, and every member
    only where all are there; the same admission later completes the
    group. A write of a group that fails at each of its steps (the
    record, the staging of a member, the sync of the batch, the rename of
    a member, the sync of the directory) leaves a store whose hold and
    fresh handles read every member or none, and none before the last
    rename.
    `group.rs::a_unit_is_taken_whole_or_refused_whole`,
    `group.rs::a_refused_unit_leaves_the_store_byte_identical`,
    `group.rs::a_reading_shows_no_part_of_a_group`,
    `store/src/store.rs::a_group_cut_at_each_step_of_its_write_reads_whole_or_not_at_all`.

Laws 135 to 137 are the list of several stores (§6, item 8). They are over
generated stores whose todos share keys, each served by one or two copies
that share a prefix of its history and then diverge, and an address that
holds two stores at once. Each address has a pin of any store, of its own
genesis, or of a genesis that it does not hold, and revises make todos read
todos of other stores by genesis. The laws are over the order of the
addresses and over sets of stores, so they run at 20,000 cases before a
change to the list.

135. **The list keeps each store's items apart.** No two rows of the list
    have one node. Each row's part holds the row's prodrome, and the list
    shows the part. The rows of each store are the rows that
    `view::entries_with` gives the union of the store's addresses, read
    through the set of the list, each with the same entry. So a todo never
    merges with a todo of the same key in another store, and with no
    reference across stores, each store's rows read as the store alone.
    `join.rs::the_list_keeps_each_stores_items_apart`.

136. **The list does not depend on the order of its addresses.** For every
    permutation of the addresses, the rows are the same rows in the same
    order, each with the same entry, the same waits and the same rows that
    wait on it. Each address goes into the store of the same addresses, or
    into no store with the same geneses held, and the stores have the same
    parts, each with the same objects and the same listing.
    `join.rs::the_list_does_not_depend_on_the_order_of_its_addresses`.

137. **A wait across stores resolves only when its store is loaded.** For
    a list `L` of stores and a store `j` that `L` does not hold, let `L'`
    be `L` with `j`. Each row of `L` has, in `L'`, waits on the same stores
    and keys in the same order. A wait on a todo of `j` is `Elsewhere` in
    `L`. In `L'` it is `Loaded` where `j` has a row of that key, and
    `Unheld` otherwise. Every other wait is the same. A row whose function
    is the reference alone reads `∅` in `L`, and in `L'` it reads the value
    of the row that it waits on, where that row exists. In each list, the
    rows that a row names as waiting on it are exactly the rows whose waits
    name it as `Loaded`, in the list's order.
    `join.rs::a_wait_across_stores_resolves_only_when_its_store_is_loaded`.
Law 138 is §3's order of a name, over the writes of generated scripts, put
as the files of a store on disk. A script is a list of writes: an append, a
run of appends, an adoption of objects from another store, and a group of
two to four objects. A fault cuts some writes at a step. The law is over
sequences, so it runs at 20,000 cases before a change to the order of a
write.

138. **A name appears only where its content is whole.** Before each step
    of each write of a script, and after the write, whether the write was
    cut by a fault or not, a fresh handle and a handle that read the store
    before read the files and find that: no file of `objects/` reads as
    unread; each tip of the record of heads is an object that loads; each
    record of a group reads; and no member of a group is in the history
    while a member is missing. The steps of each write follow this order:
    the staging of each file, the sync of the bytes, the rename of each
    file, and the sync of the directory; the record of heads is written
    only after a sync of a directory, or where the hold placed nothing. A
    write that renames a file before the sync of its bytes, or that gives
    a file its name before its bytes are whole, breaks the law.
    `store/src/store/publish.rs::tests::a_name_appears_only_where_its_content_is_whole`,
    `store/src/store/publish.rs::tests::the_order_refuses_a_name_before_its_bytes_are_synced`.

Law 139 is the frontier of an entity (§3, "The frontier of an entity"),
over generated worlds and scripts. A world is a pool of objects, each with
an entity and the names that it rests on. A name can be a name that no
object has, the name of the object itself, or a name that makes a cycle. A
script is a list of holds and forgets of the objects of the pool, in any
order, with repeats. The law is over sequences, so it runs at 20,000 cases
before a change to `Rests`.

139. **The kept frontier is the frontier of what is held.** After each step
    of a script, for each entity, the frontier that `Rests` gives is the
    frontier computed from the set of held objects alone, by the definition
    in §3. The tips that it gives are the held objects that no held object
    rests on. A name is awaited exactly when a held object rests on it and
    it is not held. Two orders of the same holds give the same frontiers.
    A store's memory, after any looks, admissions and forgettings of its
    files, has the tips of its history (`core/tests/all/memory.rs`,
    `core/tests/all/tips.rs`). That holds where a file is gone from a group
    of two objects that rest on neither: the history then holds neither
    member, and the memory's tips are those of a fresh handle.
    `rests.rs::the_kept_frontier_is_the_frontier_of_what_is_held`,
    `rests.rs::the_order_of_the_holds_does_not_show`,
    `rests.rs::a_missing_name_turns_the_heads_into_what_the_entity_lacks`,
    `memory.rs::a_gone_member_takes_its_group_out_of_the_tips`.

Law 140 is the command line's `restate` (§6, item 6), over generated bodies
and both directions of a join. The law runs at 20,000 cases before a change
to the content register is ready.

140. **A restate settles the content register.** Two copies of a store each
    add the todo `x` with a content record, under one id and with different
    bodies, and one copy takes the objects of the other. The todo reads
    `conflict:content`. `restate x --body B` appends one content record. The
    store gives it the deps that it gives each write (§3): every head of
    `x`. So the record descends from both records, and the register holds
    only it (item 6). The todo then reads the body `B`, and no
    `conflict:content`. The record writes no spec and no state, so a
    `conflict:spec` stays until a `revise` settles it. On a todo with no
    conflict, a `restate` changes the body and the detail as an edit does,
    and the detail that it does not give is empty. A `restate` of an id that
    the store does not hold, and a `restate` with an empty body, write no
    object.
    `verbs.rs::restate_settles_the_content_conflict_of_two_copies_that_added_one_id`,
    `verbs.rs::law_140::restate_settles_a_content_conflict_for_any_bodies`,
    `verbs.rs::restate_edits_the_text_of_a_todo_with_no_conflict`,
    `verbs.rs::restate_is_refused_on_an_unknown_id_and_on_an_empty_body`.

Law 141 is the manifest (§3, "The manifest"), over generated stores whose
objects are written, removed and damaged between the writes of the manifest.

141. **The manifest and `verify` agree on the files of `objects/`.** For every
    store on disk, `manifest()` writes `index.json` as the sorted array of
    the names of the files of `objects/` that are named like an object, and
    the file is byte for byte `["<name>","<name>"]` and a newline. Then
    `verify` reports no manifest finding. After a file of `objects/` is
    added, `verify` reports `unlisted` for each added name and nothing else
    of the manifest. After a file is removed, `verify` reports `unheld` for
    each removed name and nothing else of the manifest. A file that is not
    an array of object names gives one `manifest` finding and no other
    finding of the manifest. A store with no `index.json` has no finding of
    the manifest, and `manifest()` changes no file of `objects/` and no
    finding of any other kind. A reader of `index.json` reads
    the file as exactly the names that `objects/` held when it was written.
    `manifest.rs::law_141_the_manifest_and_verify_agree_on_the_files_of_objects`,
    `manifest.rs::a_store_with_no_manifest_verifies_as_before`,
    `verbs.rs::manifest_writes_the_sorted_names_of_the_objects`,
    `verbs.rs::verify_refuses_an_object_that_the_manifest_does_not_list`,
    `verbs.rs::verify_refuses_a_name_that_the_manifest_lists_and_the_store_lacks`,
    `finding_kinds.rs::the_finding_vectors_read_as_frozen`.

Laws 142 to 145 are the sealed slots (§3, "A sealed slot"), over the
deposit schema of the tests, whose events hold slots. Laws 143 and 145 run
over generated histories, and ran at 20,000 cases before the change was
ready.

142. **An open after a seal is the identity while the key is kept.** For
    any secret, nonce and content, a slot that a live key seals opens to the
    content under the same key, live or expired, also after a print and a
    parse of the slot, and a read of the keyring answers the content. The
    key is live exactly before its end. Another key does not open the slot,
    and a box with one byte changed does not authenticate. A fixed secret,
    nonce and content print one fixed slot, which a second implementation
    of the cipher computes.
    `slot.rs::an_open_after_a_seal_is_the_identity_while_the_key_is_kept`,
    `slot.rs::a_fixed_seal_prints_its_fixed_box`.

143. **After an erasure, no reading recovers the content.** For any history
    of slots sealed under three keys, and any of the keys, `erase` husks
    exactly the changes whose every slot is under that key. After it, a
    read of each slot under the key answers the name of the key, in the
    handle and in a fresh one, and each other slot opens. A husked file
    holds no box of the key, and no file holds a content in the clear. The
    keyring reads the key as destroyed and refuses to keep it again. Every
    name, the tips and the linear order stay, `verify` is clean, and a
    second `erase` husks nothing.
    `slot.rs::after_an_erasure_no_reading_recovers_the_content`.

144. **A reseal changes the sealed bytes and not the content.** For any two
    keys, a slot that the first seals and the second reseals prints
    differently, names the second key, and opens to the same content,
    whether the first key is live or expired.
    `slot.rs::a_reseal_changes_the_sealed_bytes_and_not_the_content`.

145. **A husk and its sealed slots fold to the same state.** For any
    history of slots and any key, the store after the erasure of the key
    folds as the store with every change whole: the same registers by
    object name and the same tips, in the handle that erased and in a fresh
    one.
    `slot.rs::a_husk_and_its_sealed_slots_fold_to_the_same_state`.

Laws 146 to 151, and 157, are the value of a plan and the price of a todo (§7.6),
over generated courses, environments, plans and trees whose references name
four todos. Law 147 holds where doing a todo never lowers a reading of the
tree, so its trees hold no todo under the gate of a `Gate`, and its courses
read a number at every instant.

146. **A course does not return from missed.** For any course, environment
    and instants `s ≤ t`, if the course answers `Missed(r)` at `s`, it
    answers `Missed(r)` at `t`. A `Missable` course answers `Ongoing`
    exactly at the instants up to and at its deadline.
    `plan_laws.rs::law_146_a_course_does_not_return_from_missed`.

147. **Doing a todo never lowers the value.** For any plan, a todo that is
    done in the plan on any day has a value at least that of the plan
    without it.
    `plan_laws.rs::law_147_doing_a_todo_never_lowers_the_value`.

148. **Doing a todo after its deadline changes nothing.** For any tree, a
    plan in which a `Missable` todo is done after its deadline has the value
    of the plan without it.
    `plan_laws.rs::law_148_doing_a_todo_after_its_deadline_changes_nothing`.

149. **Retired.** Law 165 holds the bounds of a price, and it replaces this
    law.

150. **Retired.** Law 165 holds the bounds of a price, and it replaces this
    law.

151. **A constant tree has its constant as its value.** A tree that reads
    the number `c` at every instant has the value `c` at every exponent.
    `plan_laws.rs::law_151_a_constant_tree_has_its_constant_as_its_value`.

Laws 152 and 153 are `Mean` (§7), over generated closed terms, weights,
exponents and environments. `conformance/hash.py` holds the bytes of its
stored encoding (law 99).

152. **A `Mean` with every weight 1 reads as `Conj`.** For any terms `t₁ …
    tₙ` with `n ≥ 1`, any `p` in `[-32, 0]`, environment and instant,
    `Mean([Member(1, t₁) … Member(1, tₙ)], p)` reads bit for bit as
    `Conj([t₁ … tₙ], p)`, `∅` included.
    `mean.rs::law_152_a_mean_with_every_weight_1_reads_as_conj`.

153. **Scaling every weight keeps the reading.** For any `Mean` and any
    factor `c > 0`, the `Mean` whose every weight is multiplied by `c`
    reads as the first, to a relative error of 1e-12, and is `∅` exactly
    where the first is.
    `mean.rs::law_153_scaling_every_weight_keeps_the_reading`.

154. **The translation of an authored term reads as the term.** For any
    priority `p` in `[0, 1]`, the course `Open(translate(Flat(p)))` answers
    as `Open(Flat(p))` at each of the seven instants of a plan. For any
    decay `Decay(s, e, D, L)` with `e ≤ s ≤ 0.98`, with or without a start
    date, the course `Missable` over its translation with the deadline `D`
    answers as the course over the decay, to 1e-12, at each of the seven
    instants, except where the decay reads 0.98: there the translation
    reads `0.98 + 0.02·e`. The gap is at most 0.0196, and it is 0.001 for
    the end 0.05 (0.981 against 0.980).
    `plan_laws.rs::law_154_the_translation_reads_as_the_authored_term`.

Laws 155 and 156 are a pull that names the replica's tips (§3, "A
frontier token"), over the generated two-writer histories, with names of
the store's objects drawn by place in its linear order. The tips of a pull
can include names that the store does not hold, such as the replica's own
writes that it has not posted.

155. **The answer to tips is the answer to their token.** For any names of
    the store's objects, the tips of their closure are the tips that the
    store of record recorded under a token. The answer to a pull that names
    those tips reaches the same objects as the answer to a pull that names
    the token, and lacks the same objects in the same order.
    `frontier_reach.rs::law_155_the_answer_to_tips_is_the_answer_to_their_token`.

156. **A pull by tips lacks what is outside their closure.** For any names
    of the store's objects, and any number of names that the store does not
    hold, the answer to the pull that names all of them as tips reaches the
    closure of the names that the store holds. It lacks the other objects of
    the store in the store's linear order. It reaches every object, and so
    lacks none, when the names include every tip of the store.
    `frontier_reach.rs::law_156_a_pull_by_tips_lacks_what_is_outside_their_closure`.

157. **The price of todos together is at most the price of a part.** Where
    doing a todo never lowers a reading of the tree, for any plan and any
    todos `X` and any part `Y` of `X`, the price of `X` together is at most
    the price of `Y` together. The price of the one todo of a set of one is
    the price of that todo.
    `plan_laws.rs::law_157_the_price_of_todos_together_is_at_most_the_price_of_a_part`.

158. **A group is read back from its term.** For any exponent in `[-32, 0]`
    and any distinct members, each with a weight above 0 and an offset in
    `[0, 1]`, the group that its term gives is the group, and so is the
    group that the print of its term parses to. Attaching the members that
    the group holds changes nothing. The rule of the group names each member
    in the order of the term.
    `plan_groups.rs::law_158_a_group_is_read_back_from_its_term`.

159. **The groups come from the terms in force alone.** For any fold and any
    instant, the groups that a reader builds from the term in force of each
    open todo have the same root, the same group for each todo, and the same
    groups directly above each todo, as the plan of the fold.
    `plan_groups.rs::law_159_the_groups_of_the_terms_in_force_are_the_groups_of_the_plan`.

Laws 161 to 166 are the reading of a tree over situations that actions move
(§7.6), over generated courses, actions, bounds, likelihoods, worlds,
environments, plans and trees whose references name four situations. Laws
161, 165 and 172 hold where every move of the action is a gain, and where
each course reads a number at every instant. Where a course reads `∅`, a
mean leaves the situation out, and a gain gives it a number that the mean
counts, which can lower the mean. Laws 161, 165 and 172 also hold where
doing an action never lowers a reading of the tree, so their trees hold no
situation under the gate of a `Gate`.

160. **Retired.** Law 173 states the price of each todo of a store by its
    effects, and it replaces this law.

161. **Doing a gain never lowers a level.** For any plan and any world, an
    action whose moves all raise, with any likelihoods, that is added to the
    plan on a day that is not after its deadline, or moved to such a day,
    does not lower the level of any situation at any instant, and does not
    lower the value of a tree with no situation under a `Gate`. This holds for
    any judgments, writes of moves, completions and missed deadlines before
    now, which are the same for both plans. The expected
    value of the plan with the action done now is at least the value of the
    plan without it.
    `plan_laws.rs::law_161_doing_a_gain_never_lowers_a_level`.

162. **Doing an action late changes nothing.** For any tree, plan and world,
    and for any bound and likelihood, adding an action on a day after its
    deadline changes no level and no value.
    `plan_laws.rs::law_162_doing_an_action_late_changes_nothing`.

163. **The order of the actions does not matter.** The level of a situation
    at an instant, and the value, in a world, are functions of the set of
    pairs of an action and a day. A plan that is built from the pairs in one
    order reads as the plan that is built from them in another order, and so
    does its expected value.
    `plan_laws.rs::law_163_the_order_of_the_actions_does_not_matter`.

164. **An action that moves nothing has the price 1.** An action that moves no
    situation that the tree names has the price 1, in any plan, for any likelihood. The price is 1 to
    within the rounding of the sum of the worlds.
    `plan_laws.rs::law_164_an_action_that_moves_nothing_has_the_price_1`.

165. **A price lies between the value and 1.** Where every move of an action
    raises, and doing an action never lowers the value, the price of an
    action that the plan does not do is at least the value of the plan and at
    most 1, for any likelihoods.
    `plan_laws.rs::law_165_a_price_lies_between_the_value_and_1`.

166. **A miss holds until a later gain.** An action with a deadline that is
    not done by its deadline, or whose move fails in the world, holds each
    situation that it moves at or below its missed level, or at `∅`, at every
    instant after the deadline, until a gain that is done after the deadline raises
    the situation. The deadline is after the judgment of the situation, and no
    action that raises the situation recurs.
    `plan_laws.rs::law_166_a_miss_holds_until_a_later_gain`.

Laws 167 and 168 are the effects register of a todo (§4, §6).

167. **An `EffectsRevised` prints and parses back to itself.** For every
    `Effects`, with both constructors, each bound, each likelihood in `(0,
    1]`, and an empty tuple of moves, the canonical print of an
    `EffectsRevised` parses to the same event. The parse refuses a level
    outside `[0, 1]`, a share or a likelihood outside `(0, 1]`, a move without its
    likelihood, a `missed` above the level of an `AtLeast` bound, and a
    `moves` tuple that is unsorted or holds a situation twice. The file
    `conformance/effects.py` holds the rows of the print.
    `registers.rs::effects_revised_prints_and_parses_back` and
    `registers.rs::the_effects_vectors_read_as_frozen`.

168. **Concurrent revisions are both candidates.** A todo whose effects
    register has two heads reads both effects as its candidates, and
    `conflicts` of its row names the writes of the two heads. A revision
    written over the heads replaces them. A todo that no `EffectsRevised`
    wrote reads the one candidate `Open(moves=())`. The file
    `conformance/effects.py` holds the rows of the fold.
    `registers.rs::concurrent_effects_are_both_candidates` and
    `registers.rs::the_effects_vectors_read_as_frozen`.

Laws 169 to 172 are the price of an action by its effects (§7.6), over the
same generated trees and actions as laws 161 to 166, and law 173 is the
reading of a store by them.

169. **A price lies between the plan and the inverse of the mix.** For any
    action, with gains and costs, any plan and any likelihoods, the price
    is at least `value(P)` and at most `1 / E(x)`, where
    `E(x) > 0`. The price is above 1 exactly where `E(x) < value(P)`: doing
    the action now costs value.
    `plan_laws.rs::a_price_lies_between_the_plan_and_the_inverse_of_the_mix`.

170. **A cost holds until a later gain.** An action that is done on day `k`
    holds each situation that it lowers, in a world where the move holds, at
    or below its done level at every instant from `now + k` on, until a gain
    that is done after day `k` raises the situation. No action that raises the
    situation recurs.
    `plan_laws.rs::a_cost_holds_until_a_later_gain`.

171. **Doing moves only what it moves.** Adding an action to a plan, on any
    day, leaves unchanged, in every world, the level of each situation that
    the action does not move.
    `plan_laws.rs::doing_moves_only_what_it_moves`.

172. **A likelihood never raises the price of a gain.** For an action that
    the plan does not do, whose moves all raise, over a tree with no
    situation under a `Gate`, raising the likelihood of one move never raises
    the price. Where the moves share one likelihood `p`, `E(x)
    = p · value(P with x done now) + (1 − p) · value(P)`.
    `plan_laws.rs::a_likelihood_never_raises_the_price_of_a_gain`.

173. **A store prices an action by its effects in force.** For any set of
    moved todos, the price of each open todo that acts, under the empty plan,
    is the price of the kernel over the tree of the root, the situations of
    the store, and the actions that the effects in force of the todos give,
    with their moves to the todos that are open (law 248). A group and a moved todo with no effects have no price.
    `plan_groups.rs::under_stated_each_open_action_has_the_price_of_the_kernel`.

Laws 190 to 193 are the entries of a todo (§4, §6).

190. **An `EntryRevised` prints and parses back to itself.** For every kind,
    each state, any note and any words with a visible character, the
    canonical print of an `EntryRevised` parses to the same event. The parse
    refuses a kind that is not `note`, `decision` or `rule`, a state that
    is not `in_force` or `retired`, blank words, an id that is not 64
    lowercase hex digits, and a missing `state`. The file
    `conformance/entries.py` holds the rows of the print.
    `entries.rs::entry_revised_prints_and_parses_back` and
    `entries.rs::the_entry_vectors_read_as_frozen`.

191. **The register of an entry holds the writes that no other write to the
    entry descends from.** For a run of revisions of several entries, each
    written over the writes that its writer held, the entries in force are
    the candidates of the heads of each entry that leave it in force, the
    entries with a conflict are those with two heads, and the join of the
    writes in any order gives the same registers.
    `entries.rs::an_entry_register_holds_the_writes_that_nothing_in_it_descends_from`.

192. **A retirement and a revision over the same heads are a conflict, and
    neither is lost.** The register of the entry names both writes, the
    revision stays in force, and a write over both heads settles the entry
    in the state of that write. The file `conformance/entries.py` holds the
    rows of the fold.
    `entries.rs::a_retirement_and_a_revision_over_the_same_heads_are_a_conflict`
    and `entries.rs::the_entry_vectors_read_as_frozen`.

193. **An entry reaches exactly the todos below it.** The context of a todo
    holds an entry in force of an ancestor exactly where the ancestor is
    above the todo through the groups that name it and the situations that
    its effects move, at the length of the shortest way up. The list is
    nearest first and in id order at one distance, and a retired entry
    reaches no todo.
    `entries.rs::an_entry_reaches_exactly_the_todos_below_it`.

Laws 194 to 198 are the plan over a set of stores (§7.6).

194. **One store is an instance.** For a universe of one store `S` and any
    group `O` of `S`, the reading of each group of `S` and the price of each
    action of `S` under `O` are the reading and the price of the kernel over
    the tree of `O`, with the todos named by their keys alone, as the plan of
    one store named them. The actions hold their moves to the open todos. The
    values are equal to the last bit. Where `S` has a
    root, `O` can be the root.
    `plan_groups.rs::law_194_one_store_is_an_instance`.

195. **A referrer changes nothing.** Adding a store `R` that no store of the
    universe names leaves unchanged the reading of each node, the root of each
    store, and the price of each action of the universe under each objective
    of the universe.
    `plan_groups.rs::law_195_a_referrer_changes_nothing`.

196. **A qualified member is its term, qualified.** Let `O` be a group with a
    member `RefIn(h, k)`, where `k` is a group of `h` whose members are
    situations. Replacing that member with the term of `k`, in which each
    unqualified reference is qualified by `h`, leaves the value of `O` and the
    price of each action unchanged.
    `plan_groups.rs::law_196_a_qualified_member_is_its_term_qualified`.

197. **The absent store is the identity.** If the store `h` is not a member of
    the universe, the reading of `O` is the reading of `O` with each member
    that names `h` removed, at every depth, and each price is that of the
    group with those members removed. The lacks of the reading name `h` where
    the tree of `O` reaches a member that names `h`, and name it nowhere else.
    `plan_groups.rs::law_197_the_absent_store_is_the_identity`.

198. **An action outside the objective has the price 1.** If the tree of `O`
    names no situation that an action `a` moves, then `price_U(a, O) = 1`.
    `plan_groups.rs::law_198_an_action_outside_the_objective_has_the_price_1`.

199. **The prices of a batch are the prices of the definition.** For any
    tree, any actions with gains, costs, deadlines and likelihoods, any plan
    `P` and any sets `X_1 … X_m` of actions, the batched price of `X_i` is,
    bit for bit, `value(P)` divided by `E(X_i)`, with the price 1 where
    either is not counted or `E(X_i)` is 0 (§7.6). A key that names no action
    is allowed in a set. The batch reads each value and each level once, and
    it multiplies the factors in the order that the definition uses. So no
    bound other than equality is needed. The sign of a zero level is the one
    case that `Least` leaves open, and no price shows it.
    `plan_laws.rs::law_199_the_prices_of_a_batch_are_the_prices_of_the_definition`.

Law 200 is §7's next change with a horizon, over generated terms on and off
the exact fragment, links, environments, instants, observations and horizons
before, at and after the answer without a horizon.

200. **A horizon changes no answer that a caller keeps.** Let `plain` be the
    next change of a behaviour and `before` any instant. The next change with
    the horizon `before` is `plain` where `plain` is before `before`.
    Otherwise it is not before `before` and not after `plain`. So for every
    answer `held` at `before`, `held.sooner(with horizon)` equals
    `held.sooner(plain)`, including the `exact` flag where `plain` is at
    `before`. With no horizon the answer is `plain`.
    `observe.rs::a_horizon_keeps_what_sooner_keeps`,
    `observe.rs::a_bound_is_never_past_the_horizon`,
    `link_laws.rs::a_horizon_of_a_link_keeps_what_sooner_keeps`.

Law 201 is law 44 for an object that the remote refused, over generated
histories of the declared proposal schema, each with any objects marked as
refused, with words.

201. **A replica does not believe what the remote refused.** Let `held` be
    the objects that a replica holds, and `refused` the objects among them
    that the remote refused, each with its words. Let `doubted` be `refused`
    and every object of `held` that rests on one of them, through parents or
    deps. Every reading of the replica, less what it says it left out, is
    the reading of a replica that holds `held` less `doubted` and has no
    refusal. What the reading says it left out names each object of
    `refused` once, with the words of its refusal, and beside it the
    objects that rest on it, so that the objects named and the objects
    resting on them are exactly `doubted`. A refused object that rests on
    another refused object is named by itself, and it is not among the
    objects resting on the other.
    `wasm/exports/src/refused.rs::a_replica_reads_what_it_holds_less_what_the_remote_refused`.

Laws 202 to 206 are the gaps of a plan (§7.6), over generated trees,
situations, actions with gains, costs, deadlines and likelihoods, plans and
steps.

202. **A situation outside the tree has the pull 1.** If the tree names no
    reference to the situation `s`, the pull of `s` is 1, for every plan and
    every step.
    `plan_laws.rs::law_202_a_situation_outside_the_tree_has_the_pull_1`.

203. **A pull lies between 1 and the inverse of the value.** For every tree,
    the pull of each situation is at most `1 / value(P)`. Over a tree with no
    situation under the gate of a `Gate`, a rise never lowers the value, and
    the pull is at least 1.
    `plan_laws.rs::law_203_a_pull_lies_between_1_and_the_inverse_of_the_value`.

204. **Under "all of", a higher level has no higher pull.** Over a tree that
    is a `Mean` of the situations with a negative exponent, and with the
    levels of the other situations fixed, the pull of a situation does not
    rise as its level rises. The strict mean gives the most to its lowest
    member.
    `plan_laws.rs::law_204_under_all_of_a_higher_level_has_no_higher_pull`.

205. **A cover is a share that a likelihood never lowers.** Each cover lies
    in `[0, 1]`. The cover of a situation that no action raises, of the
    actions that can be done now, is 0. Raising the likelihood of one move
    never lowers a cover.
    `plan_laws.rs::law_205_a_cover_is_a_share_that_a_likelihood_never_lowers`.

206. **The pulls of a batch are the pulls of the definition.** For any tree,
    any actions with gains, costs, deadlines and likelihoods, any plan `P`
    and any step, the pull of each situation is, bit for bit, the value of
    `P` with the rise divided by `value(P)`, with the pull 1 where the two
    are equal or either is not counted. With law 199, the value that each
    pull divides by is the dividend of each price of the batch.
    `plan_laws.rs::law_206_the_pulls_of_a_batch_are_the_pulls_of_the_definition`.

Law 207 is the price in the command line's JSON.

207. **A row's price is the number that `list` prints.** In a store with one
    root, each row of `list --json` and `show --json` has the key `price`.
    Its value is the number of the price column of `list`, at full
    precision, so that the column is the value rounded to three places, or
    `null` where the column holds `∅` or `—`. The column holds the price of
    the todo, or its level where it has no price. A row has the key `level`
    where the work of other todos changes the level of the todo, so that the
    level is not the row's `value`. A store with no root, or with several,
    adds no key `price` to a row. The number of the column is then the
    `level` of the row, and its `value` where it has no `level`.
    `verbs.rs::json_rows_carry_the_price_that_the_list_prints`,
    `verbs.rs::a_goal_shows_the_level_that_finished_work_gives`.

Law 208 is the effects in the command line's `show`.

208. **`show` names the effects in force as the literals that `effects`
    takes.** The line `effects` of `show` and the key `effects` of `show
    --json` give each candidate of the effects register, in the print of §4.
    A todo that no `EffectsRevised` wrote has no line, and the key holds the
    one literal `Open(moves=())`. Given as the argument of `effects`, a
    literal that `show` prints writes the same effects.
    `verbs.rs::show_names_the_effects_in_force_as_the_literals_that_effects_takes`.

Law 209 is a write of a replica in a page (§3, "A replica"), over generated
histories of notes, read at a schema whose reader keeps no part of one
field of each note.

209. **A replica's write does not print an admitted object again.** Let a
    replica in a page hold the prints that the page sent it, read at a
    schema whose reader can keep less than a print holds, so that the print
    of an object that it read can differ from the bytes that it admitted.
    An append to the replica writes the same object, under the same name
    and with the same print, as an append to a store at that schema that
    received the same prints. So the append does not depend on whether each
    admitted object prints again to its name, and the new change names the
    admitted objects as its deps.
    `wasm/exports/src/lossy.rs::a_replica_appends_over_the_prints_it_admitted`,
    `wasm/exports/src/lossy.rs::a_write_rests_on_the_name_that_the_replica_admitted`.

Laws 210 to 220 are the link reading of a gain (§7.6), over generated
shares, links and situations. The level `B` at the judgment, the
fulfillment `φ` at the judgment and the fulfillment `f` are generated in
`[0, 1]`, and the share `c` in `(0, 1]`. A situation has up to five links. A
tolerance of `1e-9` bounds the rounding of each equality.

210. **A link at its anchor reads the judged level.** The level at `f = φ`
    is `B`.
    `plan_laws.rs::link_reading::law_210_a_link_at_its_anchor_reads_the_judged_level`.

211. **The share of a level takes the situation to the level.** For `D > L`
    and `φ < 1`, the share that the writer computes lies in `(0, 1]`, and the
    link reads `D` at `f = 1`.
    `plan_laws.rs::link_reading::law_211_the_share_of_a_level_takes_the_situation_to_the_level`.

212. **A link does not fall.** The level does not fall as `f` rises. Where it
    is above 0, it is a line in `f`.
    `plan_laws.rs::link_reading::law_212_a_link_does_not_fall`.

213. **A link reads a level.** For any `B`, `c`, `φ` and `f`, the level
    lies in `[0, 1]`.
    `plan_laws.rs::link_reading::law_213_a_link_reads_a_level`.

214. **A judgment that counts the action as done leaves no gain.** Where
    `φ = 1`, the link never takes the situation above `B`, and no share takes
    it to a higher level.
    `plan_laws.rs::link_reading::law_214_a_judgment_that_counts_the_action_as_done_leaves_no_gain`.

215. **The level at the judgment is the judged level.** At the instant of
    the anchor, the level of the situation is `B`, whatever the links and
    the plan.
    `plan_laws.rs::link_reading::law_215_the_level_at_the_judgment_is_the_judged_level`.

216. **A new link leaves the present level, and a rise never lowers it.**
    Adding a link of an action that is done once, and that the plan does not
    do, leaves the level now as it was. Raising the fulfillment of any one link never lowers the
    level.
    `plan_laws.rs::link_reading::law_216_a_new_link_leaves_the_present_level`,
    `plan_laws.rs::link_reading::law_216_raising_a_fulfillment_never_lowers_the_level`.

217. **The order of the links does not matter.** The level is the same for
    each order of the actions of a situation.
    `plan_laws.rs::link_reading::law_217_the_order_of_the_links_does_not_matter`.

218. **Several links read a level.** For any links, plan and instant, the
    level of the situation lies in `[0, 1]`.
    `plan_laws.rs::link_reading::law_218_the_level_with_several_links_is_a_level`.

219. **No link gives no effect.** Where no action gains the situation, the
    level is the least of the course and the done levels of the costs that
    are done.
    `plan_laws.rs::link_reading::law_219_no_link_gives_no_effect`.

220. **A gain that is done once reads the judged level, then its level.**
    For one link whose fulfillment is 0 before the plan does the action and
    1 after, the level is `B` before the day of the action, and
    `1 − (1 − B)(1 − c)` from that day on.
    `plan_laws.rs::link_reading::law_220_a_gain_done_once_reads_the_judged_level_and_then_its_level`.

221. **The empty plan writes nothing.** A rewrite with a plan that names no
    object writes no file, renames no object, and leaves the store verified.
    `rewrite.rs::the_empty_plan_writes_nothing`.

222. **Leaving out a set closed upward renames nothing.** If `U` holds each
    object that rests on an object of `U`, a rewrite that leaves out exactly
    `U` leaves out each object of `U`, keeps the bytes of every other object
    under its name, and leaves the store verified.
    `rewrite.rs::leaving_out_an_up_closed_set_renames_nothing`.

223. **The order of two survivors is the order of their originals.** For two
    objects that stay in the store, one rests on the other after the rewrite
    if and only if it rested on the other before.
    `rewrite.rs::the_order_of_survivors_is_the_order_of_their_originals`.

224. **A rename that its dependencies cause keeps the event.** An object that
    the plan does not name, and that the rewrite writes again because an
    object it rests on changed its name, has the `event_id` that it had.
    `rewrite.rs::a_renamed_dependent_keeps_its_event_id`.

225. **A rewritten store verifies.** After any rewrite, `verify` reports no
    finding of a store that verified before.
    `rewrite.rs::a_rewritten_store_verifies`.

226. **A dry run answers what the rewrite answers.** For any store and plan,
    the dry run writes nothing, and its answer is the answer of the rewrite
    that follows it.
    `rewrite.rs::a_dry_run_answers_as_the_rewrite_does`.

227. **A rewrite signs again with the keys that it holds.** An object that
    stays has the signatures that it had. An object that the rewrite writes
    again has a signature by each key that `sign` holds and that signed it
    before, and no other signature.
    `rewrite.rs::a_rewrite_signs_again_with_the_keys_it_holds`.

228. **A husk that a rewrite writes again is a husk.** The file under the new
    name of each such husk is the print of a husk, and it does not hash to
    its name. The store holds no other file that does not hash to its name.
    `rewrite.rs::a_husk_written_again_is_a_husk`.

Law 229 is §7's cut of a term to the instants from one on, over generated
terms of every constructor, terms with a `Piecewise` of several pieces under
the layers that read a child at other instants, environments, observations,
horizons, and instants before, at and after each knot and anchor.

229. **A term from an instant on reads as the term.** For every closed term
    `x`, instant `now`, environment and instant `t >= now`,
    `onward(x, now)` reads at `t` what `x` reads at `t`, and
    `onward(onward(x, now), t) = onward(x, t)`. So `observed`, `next_change`
    and `next_change_before` from `t` answer for `onward(x, now)` what they
    answer for `x`.
    `observe.rs::a_term_cut_from_now_reads_as_the_term_from_now`.

Laws 230 to 233 and law 239 are the own fulfillment of a todo and the reading of
a group. A todo's *course* reads how bad it is that the todo stays open: the
percent p for a plain todo, `translate` of a `Decay` for a todo with a deadline,
and 1 for a done todo. A *part* is a reference to a todo in a group, with an
offset d, and it reads `m = d + (1 - d) x` where x is the value of the todo. The
price of a todo is the value of the plan with the todo's course set to done,
divided by the value as it is. A todo moves only itself, with likelihood 1.

230. **Two parts of one group with the same offset rank by their own
    fulfillment.** The todo with the lower percent has the lower price.
    `own_fulfillment.rs::law_230_two_parts_of_one_group_rank_by_their_own_fulfillment`.

231. **A price depends only on the course and the tree.** Swapping the courses of
    two todos swaps their prices, and a todo that is not in the group changes no
    price.
    `own_fulfillment.rs::law_231_a_price_depends_only_on_the_course_and_the_tree`.

232. **The gain of a deadline todo does not fall as the deadline nears.**
    When the offset d of its part is under 1, the gain rises strictly from the
    instant `deadline - lead` on. A todo with d = 1 has the gain 0 at every
    instant.
    `own_fulfillment.rs::law_232_a_deadline_todo_gains_more_as_the_deadline_nears`.

233. **A done todo reads 1, and a missed todo reads p in every plan.** So the
    gain of a missed todo is 0 and its price is 1.
    `own_fulfillment.rs::law_233_a_done_todo_reads_one_and_a_missed_todo_reads_its_percent`.

234. **Retired.** The law was about a goal whose function holds a judged level and its links.
    A group holds parts only (§7.6).

235. **Retired.** The law was about the verb `migrate-links`. Law 252 states the move
    of a store.

236. **Retired.** The law was about a writer that turned effects into links. Law 251
    states what the writer of a link writes.

237. **Retired.** The law was about a goal whose function holds a judged level and its links.
    The level of a goal lies in [0, 1] for any number of links (law 218).

238. **Retired.** The law was about a goal whose function holds a judged level and its links.
    A goal reads its judged level at its judgment (law 215).

239. **The lower mapped value has the higher gain.** Of two todos in one group
    with the same percent and the same course shape, the todo with the lower
    m has the higher gain.
    `own_fulfillment.rs::law_239_the_lower_mapped_value_has_the_higher_gain`.

240. **Retired.** The law was about a goal whose function holds a judged level and its links.
    A new link leaves the present level as it was (law 216).

241. **Retired.** The law was about the offsets that `migrate-links` wrote. Law 252
    states the level that each of these offsets gives.

242. **An answer at fixed heads is the function at those heads.** The tips
    of the objects below some heads are those heads, and the objects below
    the tips of a history that holds the parents of its objects are that
    history. So a key by heads is a key by the objects read. The answer that
    a table holds at fixed heads is the value of the function at those heads,
    in any order of arrival and any number of arrivals of one answer. A key
    with no answer is a miss.
    `answers.rs::law_242_an_answer_at_heads_is_the_function_at_heads`.

243. **The newest answers to a question do not depend on arrival.** The
    newest answers are the kept answers whose heads no other kept answer's
    history strictly contains, listed in the order of their heads. Two
    tables that hold the same answers, however they arrived, give the same
    newest answers.
    `answers.rs::law_243_the_newest_answers_do_not_depend_on_arrival`.

Laws 244 to 250, 253, 254 and 266 are the goals of a store and the work on them (§7.6), over
goals with several linked todos, judgments, completions, cancellations and
deadlines. The mean of a group reads each member at 0.001 or above, and the
laws compare the levels up to that bound and up to `1e-9`.

244. **A goal reads what its link says.** Let a person say, with the writer of
    a link, that the goal reads `D` with the todo done. The goal then reads `D`
    where the todo is done at that instant. This holds for every history before
    the link: done and missed work, costs and judgments, and also for a todo
    that recurs. While a todo that is done once is open, its link changes no
    level. The writer refuses a level that is not above the present one.
    `goal_work.rs::law_244_a_goal_reads_what_its_link_says`,
    `plan_laws.rs::link_reading::law_244_a_share_takes_the_situation_to_the_level_that_was_said`,
    `goal_work.rs::a_link_says_a_level_against_the_level_at_its_write`.

245. **A judgment ends the work before it.** After a judgment, the goal reads
    the judged level, whatever was completed, cancelled or missed before it,
    and also where the judged level is the level of the judgment before.
    `goal_work.rs::law_245_a_judgment_ends_the_work_before_it`,
    `goal_work.rs::a_judgment_at_the_same_level_is_a_judgment`.

246. **Writes of different todos commute.** The level of a goal does not
    depend on the order in which one store receives the writes of different
    todos, and replicas that write them apart and then join read that level.
    So a judgment and a link commute, and no order of links or completions
    matters.
    `goal_work.rs::law_246_writes_of_different_todos_commute`.

247. **Equal work on the lower goal gains at least as much.** Of two goals
    under one mean, each with work that raises it by the same amount, the
    work on the lower goal has a price that is not higher.
    `goal_work.rs::law_247_equal_work_on_the_lower_goal_gains_at_least_as_much`,
    `goal_work.rs::the_work_on_a_goal_far_from_done_comes_first`.

248. **A settled goal reads 1, and no action moves it.** A goal that is
    completed or cancelled reads 1, whatever work was finished or missed, or
    lowered it, before or after its settlement. The levels and the prices of
    a store are those of the store whose todos do not name the settled goal.
    A todo that moves settled goals only has the price 1.
    `goal_work.rs::law_248_a_settled_goal_reads_1_and_no_action_moves_it`.

249. **A missed deadline takes the goal to the missed level.** Right after a
    deadline that passed undone, the goal reads the lesser of its level before
    the deadline and the missed level, and `∅` where that level is `∅`, for
    every history before it. This holds
    also where the todo is closed afterwards. A todo that is cancelled by its
    deadline changes nothing. The law is stated over todos that are done once:
    the factor of a todo that recurs applies after the miss, so where its
    fulfillment rose since the judgment, the goal can read above the missed
    level.
    `goal_work.rs::law_249_a_missed_deadline_takes_the_goal_to_the_missed_level`.

250. **Work after a miss gains.** Let a goal fall to the missed level `M`. A
    todo whose link holds the share `c` and that is done after the miss takes
    the goal to `1 − (1 − M)(1 − c)`, on whatever day the link was written.
    `goal_work.rs::law_250_work_after_a_miss_gains`,
    `goal_work.rs::a_goal_is_repaired_from_its_missed_level`.

Laws 251 and 252 are the two writers of the work of a todo (§7.6), over generated
scripts of writes: the verb `link`, and the function `migrate::migrate`, whose
events the verb `migrate-work` appends.

251. **A link writes the effects of its todo.** After any writes of `link`, the
    effects of each todo hold the last link to each goal and the deadline of the
    todo. Each link holds the share that takes the goal from its level at the
    write to the level that was said. The function of each goal and the instant
    of its judgment stay as they are.
    `work.rs::law_251_a_link_writes_the_effects_of_its_todo`.

252. **`migrate` keeps each link and each level.** Take a store whose goals
    are in the form of `migrate-links`: the mean of a judged level J and of one
    mean of the links, each link under an offset d. Append the events that
    `migrate::migrate` gives for it, in their order. The effects of each todo
    then hold one link for each link of the latest group of each goal
    with d < 1, with the share `1 − d`. For d = 0 the share is the one of the
    level that the owner of the store gives, and the function refuses a link with
    no level. A link with d = 1 closes nothing, so the effects hold it only where
    the owner gives it a level, with the share of that level. The missed level
    of a link and its deadline are those of the todo. The function of each goal
    is its own reading, at the level that the work finished since the judgment
    gives. A second call gives no event. The function reads no field of a payload
    but the function of the todo. `prodrome migrate-work` gives the rows that a
    host gets when it appends the events itself.
    `migrate_work.rs::law_252_migrate_keeps_each_link_and_each_level`,
    `work.rs::law_252_migrate_work_appends_the_events_of_migrate`.

253. **A write of the effects of a todo is local.** The effects of a todo
    written again as they are, and a link of the todo to a second goal, change
    the level of no other goal, on every day of a plan and for every history.
    They change no price where the second goal is not in the tree. A new
    deadline of the todo changes no level until the earlier of the two
    deadlines.
    `goal_work.rs::law_253_a_write_of_the_effects_of_a_todo_is_local`.

254. **A judgment at the present level changes nothing.** A judgment of a goal
    at the level that the goal has at that instant changes no level and no price
    from then on, whatever was done or missed before it, and whatever is done or
    missed after it. The law is stated over goals whose own reading is flat and
    over todos that are done once, for a judgment that is at the instant of no
    deadline. No link that is written after the judgment is of a todo that was
    done, or whose deadline passed, before the judgment: the judgment did not
    count such a link.
    `goal_work.rs::law_254_a_judgment_at_the_present_level_changes_nothing`,
    `goal_work.rs::a_link_keeps_its_gain_when_something_else_is_written`.

255. **A copy of a replica in a page is the replica it was.** Take any
    interleaving of copies of replicas and writes to them. Each holder reads
    (`verify`, `tips`), and answers each write, refusals among the answers, as
    a replica made alone that makes the writes of that holder. A write names a
    genesis or none, so the genesis that an earlier write named is part of
    what a copy holds.
    `held_twice.rs::a_clone_is_the_replica_it_was_and_shares_no_write`.

256. **The knots of a reading are the reading.** Take the series of an
    objective under a plan over `[from, to]` (§7.6). It has a knot at `from`
    and at `to`, and each knot holds the reading at its instant. Where the
    series is exact, the line between two knots that are more than a second
    apart is the reading too, and no line joins a number and `∅`. A jump of a
    situation that the tree reads at the instant of the reading has a knot on
    each side, also where the series is sampled.
    `plan_laws.rs::law_256_the_knots_of_a_reading_are_the_reading`.

257. **An account ends at the level.** For each todo and each group of a set,
    the level of its account (§7.6) is the level that the plan of the set
    reads for it, and neither has a level where the plan has none. The account
    of a group holds the account that each member has alone.
    `plan_groups.rs::law_257_an_account_ends_at_the_level`.

Laws 258 to 261 are about the wanted order of §3, "The wanted order". The
list of the objects that a pull lacks is in the linear order, and a host
that sends it in pieces gives a list of wanted names first. Laws 258, 259
and 261 run over the DAGs of law 127 and over drawn lists of wanted names,
which hold names that the replica holds, names that the store does not have,
and names that come twice. Law 260 runs over signed histories whose
functions name other todos. Laws 258 and 261 run at 20,000 cases before a
change to the wanted order.

258. **A wanted order is a causal order of the lacking objects.** The list of
    the wanted order is a permutation of the list that the answer lacks, and
    each object comes after its parents, or the replica holds them. So each
    prefix, joined to what the replica holds, is closed under parents.
    `wanted.rs::law_258_a_wanted_order_is_a_causal_order_of_the_lacking_objects`.

259. **Each wanted name adds what it rests on.** For each `k`, what the first
    `k` wanted names rest on, less what the replica holds, is a prefix of the
    list. The `k`-th name adds the part of it that is not yet listed, in the
    linear order. After the last name come the objects that no name reaches,
    in the linear order.
    `wanted.rs::law_259_each_wanted_name_adds_what_it_rests_on`.

260. **A todo that a prefix holds whole reads as in the store.** Take a prefix
    of the list that a replica with no object gets. Say that it holds the key
    objects (the signatures, and the keys that are added and revoked), each
    object of a todo, and each object of the todos that the functions of this
    todo name, and that these name in turn. Then the row of the todo that the
    prefix reads, under the policy that requires signatures, is the row that
    the store reads.
    `wanted.rs::law_260_a_todo_that_a_prefix_holds_whole_reads_as_in_the_store`.

261. **A pull that stops continues the wanted order.** A pull that records
    the token of each piece, stops after any piece, and asks again with the
    last token and the same wanted names, gets the rest of the first list. So
    it ends with the objects of a pull that did not stop.
    `wanted.rs::law_261_a_pull_that_stops_continues_the_wanted_order`.

262. **The lines of a level give the price.** Take the series of a goal with no
    todo done, and the series with one todo done now (§7.6). At the instant of
    the reading they hold the levels `now` and `done` that `Plan::moved_with`
    gives for the goal. Take a root, and a todo whose effects have one candidate
    and only certain moves. The price of the todo is then the mean of the first
    series over the days of the plan, divided by the mean of the second.
    `goal_work.rs::law_262_the_lines_of_a_level_give_the_price`.

263. **A stranger's texts are a set.** Take any list of texts, and a replica
    in a page opened on it as a stranger's. It answers as a replica opened on
    any reordering of the list with repeats. A text that is no object changes
    no answer about the history: only `verify` and `excluded` name it, under
    the hash of its bytes. A lone half of a surrogate pair is one such text.
    `wasm/exports/src/exchange.rs::law_263_a_strangers_texts_are_a_set`.

264. **An answer brings the sendable part.** Take two replicas `A` and `B`
    of a history, husks included, and the names that `B` lists: its `hold`
    and `unsendable` together. What `A`'s `since` answers to these names,
    joined to `B`, holds what `B` joined with the sendable part of `A`
    holds (§3). A name that `B` holds keeps its print. The answer of `A` to
    more names has no more objects. When each side holds the sendable part
    of the other, neither answer has an object. With no husk, `hold` is the
    tips and `unsendable` is empty. Two sides that take turns, each of which
    answers while a message brought an object or it has one for the other,
    stop.
    `wasm/exports/src/exchange.rs::law_264_an_answer_brings_the_sendable_part`,
    `wasm/exports/src/exchange.rs::law_264_two_sides_that_take_turns_end`.

265. **A snapshot is one tip.** Take a replica in a page, with husks and
    missing parents, and a genesis `g` that it holds. After `snapshot(g)` the
    objects of `g` have one tip, whose name `snapshot` answers, and no reading
    changes. A second `snapshot(g)` writes nothing. With no husk in the history
    of `g`, `hold` has one name for `g` and `unsendable` has none. With a husk
    there, `hold` does not change, and `unsendable` holds the snapshot. Two
    sides that take turns as in law 264, and write a snapshot at some of their
    turns, stop.
    `wasm/exports/src/exchange.rs::law_265_a_snapshot_is_one_tip_and_changes_no_reading`,
    `wasm/exports/src/exchange.rs::law_265_two_sides_that_write_snapshots_still_end`.

266. **Todos read at once are the todos read alone.** Read what the todos of
    a set do for their goals in one call (§7.6). For each candidate of the
    effects of an open todo, the answer is the answer of a reading where the
    todo holds that candidate alone. The level just after a deadline is the
    level that the series of the goal with no todo done has at that instant
    (law 256).
    `goal_work.rs::law_266_todos_read_at_once_are_the_todos_read_alone`.
267. **A missed todo reads as done at its deadline.** For an open todo past its
    deadline, the level with the todo done (§7.6) is the level of the goal in
    the store that also holds the doing at the deadline: a completion, or a
    pass where the todo recurs. After a judgment of the goal that was made
    after the deadline, the level with a todo that is done once done is the
    level now.
    `goal_work.rs::law_267_a_missed_todo_reads_as_done_at_its_deadline`.

268. **A plan reads the link of a todo at every instant.** Take an open todo
    that links or is on a loop at the instant of the plan. At each instant, its
    course (§7.6) reads what the standing of the todo reads there (§7.2): the
    value of the term, and `∅` on a loop or where the todo does not link. A
    course with a deadline reads, from the deadline on, what the spec in
    force reads there.
    `course_laws.rs::law_268_a_plan_reads_the_link_of_a_todo_at_every_instant`,
    `link_laws.rs::law_268_the_whole_link_reads_the_standing_at_every_instant`.

269. **Letters that arrive again join the two sets.** Take two holders of
    parts of one history, husks and waiting objects included, and letters of
    any size limit that are lost, repeated and reordered while both write. Let
    each holder refuse some of the objects, or all of them. Once each letter
    arrives and either holder begins, or both at one moment, the answers end
    (§3, "An exchange"). Each then holds what it held joined with all that it
    takes of the sendable part of the other. Where a holder refuses objects,
    the limit must have room for these objects, for all that rests on them,
    and for one print more. Where neither refuses, the set is the one that
    `sync` in both directions gives.
    `exchange.rs::law_269_letters_that_arrive_again_join_the_two_sets`,
    `exchange.rs::law_269_two_clones_exchange_as_they_sync`.

270. **Two that want nothing end.** Two holders of one set of whole objects
    exchange two letters, and then the reader of the last one owes nothing.
    This holds for two empty sets also. The first letter carries prints,
    because its writer heard no report. The second carries none.
    `exchange.rs::law_270_two_that_want_nothing_end`.

271. **What is reached only grows.** No report removes an object from the
    reached part of a set that keeps its objects. The reached names are the
    union of the names of the reports, in any order. To hear a report twice,
    with no answer between, is to hear it once.
    `exchange.rs::law_271_what_is_reached_only_grows`.

272. **A lost store is sent again.** When a holder loses its store and
    starts empty, its next report says less. Once the letters arrive, it holds
    again each object that the other can send. An old letter that arrives
    after the loss changes neither, unless it carries an object that its
    reader does not have (law 279).
    `exchange.rs::law_272_a_lost_store_is_sent_again`,
    `exchange.rs::law_272_an_old_letter_hides_no_loss`.

273. **A signed report opens for its reader and names its writer.** It opens
    with the key of the reader that it was signed for, and with no other. A
    change of the report, of its word, of the key or of the signature closes
    it. It gives the key that signed, so a report by a third writer is not one
    of the other holder's. A letter parses from its print and from no other
    text.
    `exchange.rs::law_273_a_report_opens_for_its_reader_and_names_its_writer`.

274. **A stranger's text is read in its one form.** `read_text` answers an
    object exactly for the object's canonical print, under the hash of the
    text. A page opened on a stranger's texts takes the same texts. An object
    that a reader keeps in part is taken, and an exchange sends the print that
    was taken.
    `exchange.rs::law_274_a_strangers_text_is_read_in_its_one_form`,
    `wasm/exports/src/stranger.rs::a_page_takes_the_texts_that_the_library_takes`,
    `wasm/exports/src/lossy.rs::an_exchange_sends_the_text_that_a_lossy_reader_took`.

275. **A signature under one word verifies under no other.** A signature of
    an object, of a report or of bytes verifies as none of the other two,
    also where the bytes are the name of the object or the print of the
    report.
    `exchange.rs::law_275_a_signature_under_one_word_verifies_under_no_other`.

276. **A proof that grows is the proof of the whole.** Take a history that
    grows in any order and in parts of any size, key objects, revocations and
    signatures among them. `Proof::grow` with the names that `Dag::grow`
    answers gives, after each part, the proof that `Proof::of` gives of the
    whole set. `Proof::grow` checks signatures through a table of checks
    (law 49), and the proof does not depend on the table: proofs under
    different registrars can share one, which can already hold some of the
    answers and can keep any number of them, none included.
    `signatures.rs::law_276_a_proof_that_grows_is_the_proof_of_the_whole`.

277. **A plan reads the deadline of the spec in force.** Take a store, and a
    todo that is revised to `d0` and then to `d`. At each instant from the
    second revision on, the course of the todo and its own deadline are those
    of the store where the todo was revised to `d` alone. The two stores hold
    different functions of the todo before the second revision, so the law
    takes stores in which no term reads the todo at such an instant, and in
    which the same todos link (§7.2). Where `d` is a `Decay` that ended before
    the plan, and the todo has no sub-todos, the todo is missed and reads the
    end level of `d`. If its effects move no todo, its price is 1.
    `course_laws.rs::law_277_a_plan_reads_the_deadline_of_the_spec_in_force`.

278. **No miss raises the reading of a goal.** Take a store and a goal. Move
    the deadline of an action that is not done, and that has passed, to after
    the instant that is read. The goal then reads at least what it read, and
    it reads `∅` exactly where it read `∅`. The tree holds no situation under
    the gate of a `Gate`.
    `plan_laws.rs::law_278_no_miss_raises_the_reading_of_a_goal`.

279. **One that begins gets what is owed.** Take two holders as in law 269
    that can lose their stores. Let letters be lost, repeated and late, and let
    either holder begin, or both at one moment, one time or more. Once no more
    letters are lost, and those still on their way have arrived in any order,
    each holds what law 269 says. In particular, a letter that was lost is
    sent again when the other holder begins, and its writer need not begin.
    A letter on its way can carry an object that its writer lost since. The
    arrival of that letter is like a write by its reader. Each holder that
    then owes begins once more, and each holds what law 269 says of the two
    sets with that object.
    Where neither refuses an object, one that still owes begins once more, and
    then neither owes.
    `exchange.rs::law_279_one_that_begins_gets_what_is_owed`,
    `exchange.rs::law_279_a_lost_letter_goes_again_when_the_other_begins`,
    `exchange.rs::law_279_a_lost_answer_goes_again_when_the_other_begins`,
    `exchange.rs::law_279_one_more_letter_that_begins_ends_what_is_owed`.

280. **The answers end.** Take two holders of parts of a history of `n`
    objects, any number of letters on their way, any refusals, a fixed limit
    for each holder, and stores that were lost before. After the last letter
    that begins has arrived, each holder sends at most `2n + 1` answers to
    each run that it hears. After the last new object has arrived too, it
    sends at most `n + 1` to each run. So with one run of each holder, the two
    send at most `4n + 2` and `2n + 2` answers. The bound counts each answer
    once, also where it arrives twice. Where one holder begins and no other
    letter is on its way, at most `3n + 3` letters go.
    `exchange.rs::law_280_the_answers_end`,
    `exchange.rs::law_269_letters_that_arrive_again_join_the_two_sets`.

281. **The word of a letter costs no byte.** A letter that begins is one byte
    shorter than the same letter with the word `Report`, which an earlier
    build wrote, and an answer has the same length. A letter with the word
    `Report` is refused, and the refusal names the word.
    `exchange.rs::law_281_the_word_of_a_letter_costs_no_byte`.

282. **Two short texts for one todo are a conflict.** Where no record writes
    the content register of a todo, the register is in conflict exactly where
    the `Created` events with a text, none of which descends from another,
    state two or more texts, and it names for each text the first of those by
    name. Where a record writes it, law 37 alone decides the conflict (§6,
    "The text of a todo"). The reading does not depend on the order in which
    the writes arrive, and a record that descends from every write leaves no
    conflict. `content.rs::law_282_two_texts_for_one_todo_are_a_conflict`,
    and the rows of `conformance/content.py`
    (`content.rs::every_content_vector_reads_the_conflict_it_states`).

283. **An object put is an object received.** Let a caller `put` an object
    into a replica: a store on disk, a store in memory or an overlay (§3, "A
    replica"). The replica then is as if it had received the object's name
    from a stranger, where the only print offered is the object's. If the
    replica takes the object, `put` answers its name. If it refuses, as it
    does where it lacks a parent of the object, `put` refuses, and the replica
    does not change. To put an object that the replica holds changes nothing.
    `replica.rs::law_283_an_object_put_is_an_object_received`.

284. **A store of one history takes no second one.** Take a store on disk, a
    store in memory and an overlay, each empty and each with a handle that
    names no genesis, and any script that begins histories by `init` and `put`,
    appends, and moves objects between them by `put`, `accept`, `sync`, `admit`
    and a flush. After each step, each of them holds the objects of at most one
    history (§3, "One history or several"). A receipt whose objects are of the
    history held, or that arrives in an empty replica, takes the union, as law
    35 states. A receipt that begins a second history is refused, and the
    replica does not change. `init` begins a history in an empty store on disk,
    and a store that holds an object refuses it. An append into an empty replica is refused,
    and the replica does not change. A store whose handle names a genesis takes
    the union of them all, so laws 35, 61 and 62 hold for it as they are.
    `one_history.rs::law_284_a_store_of_one_history_takes_no_second_one`.

285. **The order of arrival says nothing.** Take the letters that are on their
    way to a holder, from any number of runs of the other. The holder hears
    them one after another and sends nothing between. What it then knows does
    not depend on their order.
    `exchange.rs::law_285_the_order_of_arrival_says_nothing`.

286. **A signature from outside completes the same print.** Take a letter or
    the name of an object, and a key. Complete its unsigned print with the
    signature that RFC 8032 gives for the text. The result is, byte for byte,
    the print that signing with the key gives.
    The unsigned print reads back from its three texts, and those of a print
    that says no object and no report are refused.
    `exchange.rs::law_286_an_unsigned_print_that_a_key_completes_is_the_signed_print`.

## 10. Non-goals

A clock in the merge; a second evaluator; a rendering as a source of truth;
multi-tenancy; a hosted service.
