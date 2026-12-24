# Design: a derive for the literal codec

This note was written with the change, and it records the choices and the
measurements behind it. For the stored form, see `SPEC.md` section 2. The
stored form does not change.

## The problem

A type that a store holds has one stored form: a call of a constructor,
such as `Note(on='block', lines=('one',))`. Before this change, a program
wrote that form by hand, in up to four places: the type, a table of its
constructor's name and field names, a function that prints a value, and a
function that reads it back. The reference payload (`todo/src/reference.rs`)
had all four for each of its records, and an application with many stored
types repeats them for each type. When the four places disagree, a value
prints in a form that does not read back.

## Three routes

**A serde data format.** A `Serializer` and a `Deserializer` for the
literal form would let `#[derive(Serialize, Deserialize)]` do the work. This
route was not built, for three reasons:

1. The core would need `serde` as a runtime dependency. The task forbids a
   new runtime dependency of the core for the derive.
2. The refusals of a read could not keep their messages. A read of the
   reference payload refuses a missing field as `Note(...) is missing on`.
   serde reports a missing field through `Error::missing_field`, which gets
   the field's name and not the constructor's. A format can track the
   constructor in its own state, but then each message is rebuilt from the
   visitor's calls, and the order in which a smart constructor refuses (for
   example, `mk_todo` checks `body` before `kind`) is serde's order and not
   the smart constructor's.
3. serde's data model has no datetime. A `Datetime` would cross the format
   as a newtype struct with a magic name.

The size of this route in the browser's module was not measured, because
the route breaks the first constraint before its size matters. A serde
visitor is code that the hand-written codec does not have: one `Visitor`
impl, one field enum and one `MapAccess` loop for each type.

**A procedural macro of our own, on `syn` and `quote`.** This is the route
taken. The macro writes the same calls that the hand-written code made:
`codec::record` to print, and one read of each field by name. The core
already builds `syn` 2, `quote` and `proc-macro2` for `curve25519-dalek`'s
own derive, so the macro adds one crate of its own to a build and no
crate from the registry. `darling` was not used: the attribute grammar has
five options, and `syn`'s `parse_nested_meta` reads them in about 60 lines
(`derive/src/options.rs`).

**A published crate for this form.** No crate was found that prints and
parses this form. `py_literal` reads and writes Python literals, but not a
call of a constructor with keyword fields, and not a datetime. `ron` has
constructors, but it writes `Name(field: value)`, and its strings and
floats differ from CPython's `repr`, which SPEC §2 requires.

## What the derive writes

- A struct with named fields is one constructor. The derive writes
  `Literal` and `Record`. `Record` gives the constructor as data
  (`CONSTRUCTOR`), the values of the fields, and a read of a call whatever
  its name (`from_call`), which the event layer uses for a payload's record.
- An enum has one constructor for each variant. A variant has named fields
  or none, or it holds one record or one sum in its one unnamed field. A
  variant that holds a record prints and reads as the record's call:
  `Email(Draft)` prints `Email(to='ada')` when the constructor of `Draft` is
  `Email`. The record's constructor is the variant's, so `rename` does not
  apply to such a variant. The derive of the enum does not see the held
  type's constructors, so a check that the compiler evaluates refuses two
  variants whose constructors have one name (`codec::distinct`). A variant
  that holds a sum is described in "A variant that holds a sum".
- A struct with one unnamed field is a newtype, and its literal is its
  field's.

- A struct with named fields, one of which is marked `#[literal(sum)]`,
  has one constructor for each variant of that field's enum. Each
  constructor's fields are the struct's other fields, in declaration order,
  then the variant's fields: `Opened(at, actor, rests_on, title)` and
  `Closed(at, actor, rests_on, why)`. This is the shape of an event whose
  kinds share leading fields. The derive writes the trait `Sum` for every
  enum and for such a struct: the constructor and the values of a value, and
  a read of the value that a call names. The struct reads the variant first,
  then its own fields. A variant of another enum can hold the struct, as it
  holds a record. The struct's `CONSTRUCTORS` lists
  each constructor with all its fields. `const` functions in
  `codec/sum.rs` build that table when the program compiles, because the
  struct's derive does not see the enum's fields. For the same reason, a
  field name that is both the struct's and a variant's is refused by a
  check that the compiler evaluates, and not by the macro.

The derive refuses, with a message that says what to write: a struct with
two or more unnamed fields, a variant with unnamed fields
other than one record, an enum without variants, a union, two constructors of one sum with one name,
two fields of one constructor with one name, a stored name that the
grammar cannot read, two fields marked `sum` in one struct, a field name
that is both the struct's and a variant's, two variants that hold
types with a constructor of one name, a held type or a sum field whose type
names a type parameter, and a body of an event with a type parameter.

## The path of the core

The code that the derive writes names the core as `::prodrome`. A program
that imports `prodrome-core` under another name (`package =
"prodrome-core"` in its manifest) gives that name with
`#[literal(crate = path)]` on the type, as `#[serde(crate = "...")]` does
for serde. The option changes only the paths in the written code, so it
does not change a print or a read.

## Stored names

A constructor's name and its fields' names are in every stored object, so a
change of a name is a change of the stored form. The rule: a stored name is
the Rust identifier, unless `#[literal(rename = "...")]` gives one. Every
derived type gives its constructors as data, in `Literal::CONSTRUCTORS`. A
schema pins the constructors of its types in one test with
`codec::assert_pinned`, which compares them with a text of one
`Name(field, …)` on each line. A rename that changes a stored name fails
that test. `core/tests/all/derive.rs` pins the reference payload's four
constructors, and each schema of this repository pins its own. The conformance vectors also hold
these names, so a rename fails them too.

Names given only in attributes were not chosen. They would spell each name
twice, once as the identifier and once in the attribute, which is the
repetition that the derive removes. One pin in one test catches a rename in
one place.

## The same bytes and the same refusals

A derived read reads each field with `Literal::from_field`, which takes the
field's context, such as `Note.lines`. A leaf names the context in its
refusal, as the payload helpers did (`Note.lines must be a tuple`). The
payload helpers in `payload.rs` are reads of the same functions, and so are
`Fields::of`, `Fields::among` and `Fields::get`. A hand-written read and a
derived one therefore give the same messages. Every refusal of a field
names the field. A leaf that words its own read, such as `String`, names it
in its words (`Note.lines must be a tuple`). Any other type reads with
`from_value`, and the default `from_field` leads the refusal with the field
(`Heads.count: expected a natural number …`). A refusal inside a nested
record therefore reads as a path. A sum names its type in its
refusal, whether it is derived or written by hand with `no_arm`:
`Reject is not one of Verdict's constructors`.

The words of a refusal are not part of the stored form, and no reader may
depend on them. The language that a read accepts is part of the stored
form. When `Fields` took the derive's words, a property compared the old
`Fields` with the new one, and four readers of this repository as they
were with the same readers as they are (SPEC law 69,
`core/tests/all/fields.rs`). Over generated values and values changed in
up to four places, both accept the same values and read the same value.

Before the hand-written codec of the reference payload was deleted, two
properties compared it with the derived one (commit "derive Literal, and
derive the reference payload beside the hand-written codec"):

1. Over generated payloads, the derived print equals the hand-written
   print, for the record and for each record that it nests.
2. Over generated payloads changed in up to four places (a field dropped, a
   value replaced, a call renamed), the derived read equals the
   hand-written read: the same value, or the same refusal with the same
   message. Each part of the changed value was also read as a `Source`, a
   `Note`, a `SubTodo` and an `Actor`.

Both properties passed 200,000 cases each in a release build. In a sample
of 20,000 cases, 46% of the changed values read as a payload, and the rest
gave more than 60 different refusals, among them each refusal of the smart
constructors. The read of the whole payload was compared only for a call
named `Authored`, because the event layer reads a payload only from such a
call.

A record with a sum is proved the same way, against a hand-written codec
that stays in `core/tests/all/derive.rs`: a table of fields for each shape
and two matches. The two codecs print the same values, and they read the
same lines changed in up to four places, refusals and messages included.
Both properties passed 100,000 cases each in a release build. In a sample
of 20,000 changed lines, 47% read as a line, and the rest gave 26 different
refusals.

## Measurements

The figures are from this repository's build, on generated data only.

| | Before | After |
|---|---|---|
| Lines of `reference.rs`, `payload.rs` and `event.rs` | | 173 fewer |
| `prodrome_wasm.wasm`, `wasm-release`, before `wasm-bindgen` | 1,591,205 bytes | 1,592,264 bytes |
| Cold `cargo build --workspace`, dev profile, two runs | 22.2 s, 22.1 s | 21.3 s, 21.4 s |

The module grows by 1,059 bytes (0.07%). This note does not attribute the
growth to single functions. The derived reads differ from the hand-written
ones in one way: they pass each field's context as `&dyn Display` and
format it only when they refuse, and each leaf has a second read that takes
the context. The
cold build shows no cost from the new build step: the macro crate compiles
in parallel with the core's other dependencies.

## Hand-written impls that stay

- `String`, `bool`, the unsigned integers, `Datetime`, `NaiveDate`,
  `Option`, `Vec` and `BTreeSet`: the leaves and containers that a derived
  impl is built from.
- `Hash`: it holds its digest twice, as words and as text, so it is not a
  newtype.
- `Term`: the FPL signature table prints and reads a term.
- `Span` in `core/examples/memo_file.rs`: its literal is a tuple, which a
  derived impl does not write.
- `Verdict` and `Review` in `core/tests/all/codec.rs`, and `Thread` in
  `core/tests/all/derive.rs`: tests of the hand-written API, and of a
  hand-written impl that holds a derived one.

The event layer (`TodoEvent` and the envelopes) stays hand-written. It is
generic over the payload, and its record kind takes its name from the
payload.

## Additions for a host's hand-written codecs

An application that adopted the derive kept many of its stored types by
hand. Most of them read through `Fields`, whose refusals had other words
than the derive's. The types had the same shape and accepted the same
literals. The following changes let such types move to the derive. They
change no print, no stored form, and no language that a read accepts.

- `Fields` refuses in the words of `codec::read` (see "The same bytes and
  the same refusals"). There is one wording, and no second read mode.
- `#[literal(crate = path)]` names the core for a program that imports it
  under another name.
- `TodoId` is a `Literal`, so a newtype over it derives.
- A variant can hold one record (see "What the derive writes").
- `codec::assert_pinned` pins a schema's constructors in a test (see
  "Stored names").

The figures are from this repository's build, on generated data only.

| | Before | After |
|---|---|---|
| `prodrome_wasm.wasm`, `wasm-release`, before `wasm-bindgen` | 1,592,264 bytes | 1,592,267 bytes |
| Build of `prodrome-derive` after `cargo clean -p prodrome-derive`, runs 2 and 3 | 0.85 s, 0.96 s | 1.11 s, 1.04 s |
| Build of the core's test binary after a touch of `core/tests/all/derive.rs`, three runs | 10.6 s, 9.3 s, 8.5 s | 10.8 s, 9.6 s, 9.2 s |

The test binary of the second column holds more derived types and more
tests, so its build time is an upper bound of the cost. The difference is
within the spread of the runs.

## Shapes that the derive does not take

Each of these shapes still needs a hand-written impl. The list says what
the derive would need to take it.

- **A literal that is not a call.** A newtype over `Option<Hash>` derives,
  and prints `None` or the hash. An enum whose variants print `None` and a
  hash does not derive: the derive prints a variant as a call. It would
  need a variant that prints as its field's literal, and a read that tries
  the variants in order, which makes the order of the variants part of the
  stored form.
- **An integer.** A newtype over `u32`, `u64` or `usize` derives. A signed
  integer has no `Literal` impl. It needs one impl for each signed type,
  beside the unsigned ones in `codec.rs`, and no change to the derive.
- **A set read in any order.** `BTreeSet` reads only its sorted print, so
  that a set has one print. A read in any order accepts more literals,
  which is a second language. A host gives such a field its own codec with
  `#[literal(with = path)]`, which the derive takes today.
- **A type whose table of constructors depends on a type parameter.** A
  variant that holds `Wrapped<C>`, and a field marked `sum` of the type
  `Kind<A>`, take the constructors of a type that names a parameter. The
  table is an array, and the compiler must know the length of an array
  without the parameter. A table with a length that the compiler can find
  for each parameter needs a feature of Rust that is not stable.
- **A variant that names its constructor from a field.** A variant prints
  as the constructor that its own name gives. A variant whose constructor
  name is the value of one of its fields needs a new kind of table, because
  the table of constructors is fixed when the program compiles.
- **A field spread into several stored fields.** A field prints as one
  stored field. A field whose value prints as two or more fields of the
  call needs a print that returns a list of fields and a read that takes
  several fields.
- **A product form for slots.** A slot that prints as a tuple of its parts,
  and not as a call, is not a call of a constructor.
- **A body of an event with a type parameter.** The table of the body and
  its head is built from the body's own constructors, which a `const` item
  cannot name where the body has a parameter.

## A type with parameters

A type with type parameters derives. The derive gives each impl the
parameters of the type, and it adds the bound `Literal` to each type
parameter, besides the bounds that the type declares. The print and the
read of a field of the type `C` call `C`'s impl, so `Reply<String>` prints
as the same sum with a `String` in place of `C`, and the stored form of a
generic type is the form of each type that it names.

The tables are `const` items. A `const` item inside an impl cannot name the
impl's parameters. A table that holds the constructors of the variants'
own fields does not name them, because a field's type is not in the table.
A table that lists the constructors of a held type, or of the type of a
field marked `sum`, calls that type's `CONSTRUCTORS`. The length of that
list is a type of an array, so a type parameter in the held type would make
the length depend on the parameter. The derive refuses this case with a
message, and the case stays in the list above. The check of two constructors
of one name does not name the type, so it works for a generic type.

## A variant that holds a box

`Box<T>` has a `Literal` impl: it prints and reads as the `T` in it, and
its `CONSTRUCTORS` are those of `T`. A variant that holds a box needs more
than this impl. The variant calls `Sum` of the held type, and the core gives
`Sum` to every `Record` with one blanket impl. A second blanket impl of
`Sum` for `Box<S>` would overlap the first, because `Box` is a fundamental
type, and a program that depends on the core could implement `Record` for a
`Box` of its own type. The derive instead takes the type inside a variant's
`Box`, reads and prints with that type's `Sum`, and builds the variant with
`Into`, which gives a `Box` from its content. A variant `Asked(Box<S>)`
therefore has the table, the print, the position and the read of
`Asked(S)`.

## A table with a head

An event that a `Body` prints starts with a head of fields: the key, `at`
and `actor`. The derive of a record with a sum and of a body builds the
table of such constructors with the head in front of each constructor's own
fields. A hand-written schema over derived sums needs the same table for its
own head, and it must not copy the constructors. The macro
`codec::headed_constructors!` builds the table when the program compiles:

```rust
const EVENTS: &[Constructor] = headed_constructors!(
    head: ["at", "actor"],
    sums: [Ask::CONSTRUCTORS, Reply::CONSTRUCTORS],
);
```

The `sums` are lists of constructors, joined one after the other, and the
head fields are string literals. The compiler refuses a head field that is
also a field of a constructor. The derive uses this macro, so a derived
table and a hand-written one come from the same code. The `const` functions
that the macro calls (`joined`, `headed_names` and the others) stay
`#[doc(hidden)]`, and a host calls only the macro.

## A variant that holds a sum

A variant of a derived sum can hold one value whose type is a derived
record or a derived sum. The variant prints and reads as the held value's
calls. The held sum keeps its own constructors, so one variant can print
several constructors. For example, `Asked(AskKind)` prints
`AskedForget(...)`, `AskedRetract(...)` and every other constructor of
`AskKind`.

The derive of the outer sum does not see the declaration of the held type,
so it asks the held type for everything:

1. **The table.** The outer sum's `CONSTRUCTORS` is the list of the
   constructors of each variant in order. A variant with fields of its own
   gives one constructor, and a variant that holds a type gives that type's
   `CONSTRUCTORS`. `codec::joined_len` and `codec::joined` build the list
   when the program compiles, as `headed_table` builds the table of a
   record with a sum. They need no allocation and no run-time work.
2. **The print.** The variant prints with `Sum::arm` of the held value, and
   its `Sum::position` is the number of constructors of the variants before
   it, plus the position in the held value.
3. **The read.** An arm of the read matches a call whose name is in the held
   type's `CONSTRUCTORS`, and reads the call with `Sum::from_arm` of the
   held type. The held sum refuses a call whose fields do not read.
4. **The check.** `codec::distinct` runs on the joined table in a `const`
   item. Two variants whose tables share a constructor name are refused
   when the program compiles.

A held record is the case of a sum with one constructor. The core gives
every `Record` a `Sum` impl (`arm` is `CONSTRUCTOR` with `values`,
`position` is 0, and `from_arm` is `from_call`), so the derive has one code path for a held
record and a held sum, and it does not need to know which one the field's
type is. A type that implements `Record` by hand must list its constructor
in `Literal::CONSTRUCTORS`, as a derived record does. The read of a variant
that holds a type uses that list to choose the variant.

`rename` does not apply to a variant that holds a type, because the held
type gives the names. The print, the stored form and the accepted language
of every type that exists today do not change: a held record has the same
table, the same print and the same read as before.

## The body of an event

A body of `schema::headed` is a type `B: Body`. An `Event<B>` prints as
`Constructor(<key>, at, actor, <body fields>)`. A host with a body enum
wrote three items of `Body` by hand for it: `EVENTS`, `fields` and
`parse`. All three follow from the enum's `Sum` and from the stored name of
the key's field. The derive writes them from the enum:

```rust
#[derive(Literal)]
#[literal(key = "note")]
enum Said {
    Remembered { text: String },
    #[literal(rename = "Gone")]
    Forgotten { why: String },
}
```

The option `key = "name"` on an enum says that the enum is the body of
events whose key is stored as `name`. The head of each constructor is then
`name`, `at` and `actor`, followed by the variant's fields. The derive
writes `Sum` as before, and it also writes an impl of
`schema::headed::Stored`. A trait is needed because Rust has no partial
impl of `Body`: `Body` also holds `writes`, `asks`, `admits` and four
associated types, which only the host knows.

`Stored: Body + Sum` holds:

- `KEY`, the stored name of the key's field.
- `HEADED`, which the derive builds with `headed_table`, with the head
  `[KEY, "at", "actor"]` and the constructors of the sum. A `const` item
  next to the impl refuses a variant that has a field named `KEY`, `at` or
  `actor`, as the derive of a record with a sum does. The host gives
  `HEADED` to `Body::EVENTS`.
- `headed_arm`, one function of the core for every body: the constructor
  of the variant from `HEADED`, and the values of the variant's fields. The
  host gives it to `Body::fields`. A print of an event needs the
  constructor with the head, and `Sum::arm` gives the constructor without
  it. `headed_arm` finds the entry of `HEADED` with `Sum::position`, a new
  method of `Sum` that gives the place of the variant's constructor in
  `Literal::CONSTRUCTORS`. A name lookup would need a case for a missing
  name, and the position has no such case.
- `parse_event`, one function of the core for every body: it reads the body
  with `Sum::from_arm`, then the three head fields with `Fields::get`, and
  builds the event with `Event::new`. Its bound is `Self::Key: Literal`. The
  host gives it to `Body::parse`.

The host's `Body` impl forwards three items, and keeps the rest:

```rust
impl Body for Said {
    const EVENTS: &'static [Constructor] = <Self as Stored>::HEADED;
    fn fields(&self) -> (Constructor, Vec<Value>) { self.headed_arm() }
    fn parse(fields: &mut Fields) -> Result<Event<Self>, ProdromeError> {
        <Self as Stored>::parse_event(fields)
    }
    // type Key, Register, Registers, Refusal, NAME, writes, asks, admits
}
```

The key is one field with a `Literal` type. A key of several fields
(`KeyFields` implemented by hand) is not a shape of this derive: the host
writes `Body` by hand for it. A host does not call `headed_table`,
`headed_names` or `headed_len`; they stay `#[doc(hidden)]`. A host that
writes `Body` by hand, and whose events print with a head, builds its table
with `headed_constructors!` (see "A table with a head").

The refusals are the ones that the hand-written body gave. A call whose
name no variant has is refused as `<Name> is not one of <Sum>'s
constructors`, and a missing field is refused as `C(...) is missing f`.
A read reads the body first, as the read of a record with a sum does, then
`key`, `at` and `actor` in this order. A call that lacks the key and a field
of the body therefore refuses the body's field first.

### How it is tested

- A property over the derived examples: for every constructor in the
  derived table, the print of a value reads back as the same value, and the
  value prints to the same bytes (`derive.rs`).
- Golden lines for one body, written by hand and not by the derive. The
  test compares the derive's prints and reads with these lines.
- A `const` assertion is the check for two held sums that share a
  constructor name; the derive's page has a `compile_fail` example of it.

## A tail after the fields of the variant

A record with a sum stores its head fields, then the fields of the variant.
An application also has a record whose own fields come after the variant's
fields: a constructor `Opened(actor, title, words)` has the head field
`actor`, the variant's field `title`, and the trailing field `words`. The
derive could not print this order, because it printed every other field of
the struct before the variant's fields.

**The stored order.** A constructor's fields are the head fields, the
variant's fields, then the tail fields. Each list keeps the order of the
declaration.

**The macro.** `headed_constructors!` takes an optional list after `sums`:

```rust
const EVENTS: &[Constructor] = headed_constructors!(
    head: ["at"],
    sums: [Ask::CONSTRUCTORS],
    tail: ["words"],
);
```

Each constructor of `sums` has the fields `at`, its own fields, then
`words`. The compiler refuses a tail field that is also a field of a
constructor, as it refuses a head field. Without `tail`, the table is the
same as before. The `const` functions `headed_len`, `headed_names` and
`headed_table` take the tail as one more argument. They stay
`#[doc(hidden)]`.

**The derive.** `#[literal(tail)]` on a field of a struct that has a field
marked `sum` puts the field in the tail. The derive refuses `tail` in a
struct without a field marked `sum`, in a variant, and beside `sum` or
`skip`. The derive does not use the position of the field in the
declaration, because a type that exists today (`Line`, with `rests_on` after
the field marked `sum`) prints that field in the head, and its stored bytes
must not change. An explicit option leaves every existing type as it is.

**The print.** The derive writes `Sum` for the record. Its `arm` gives the
head fields, the variant's fields and the tail fields in that order, and the
print is the call of that constructor with those values.

**The read.** A read finds each field by its name in the call, so it does
not depend on the place of a field. The read of a tail field is the same
read as the read of a head field. The table, and the order of the print, are
the only places that hold the order. A smart constructor that `new = path`
names gets the fields in declaration order with the variant inserted at the
place of its field, as before.

**How the tail sits with the head.** The head and the tail are two lists
around the variant's fields. A table that holds a head, a variant and a tail
has the same names in the same order as the print. `Stored` (the body of an
event) has no tail, because an event prints its head, then the body's
fields, and nothing after them.

## A field stored as JSON text

`#[literal(with = json_field)]` stores a value of a serde type as its JSON
text in one string field. `json_field::to_value` prints
`serde_json::to_string(value)` as a string. `json_field::from_field` reads a
string, then reads its text as JSON of the field's type. The module sits
beside `text_field`, which it is modelled on.

`prodrome-data` did not depend on `serde` or `serde_json`. The module is
behind the feature `json`, which is off by default, and `prodrome-core`
forwards the feature. A build without the feature has neither crate.
`serde_json` has `float_roundtrip`, so that a float reads back as the value
that printed.

A `Serialize` impl can fail, for a map with keys that are not strings or by
its own code. `to_value` returns a `Value`, so the contract of `with` has no
place for the failure. The function calls `expect` with a message that names
the invariant. A type that derives `Serialize` over fields with string keys
does not fail.
