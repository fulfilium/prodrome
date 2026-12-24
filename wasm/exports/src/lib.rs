//! The exports, generic over a schema: what a page asks of a set of objects
//! whatever its events are.
//!
//! A schema says what its events are ([`prodrome::schema::Schema`]); this
//! crate reads a set of objects at one, and every function here answers JSON
//! text, or a refusal, a string, that a module's exports throw.
//!
//! ONE MODULE, ANY SCHEMAS. `#[wasm_bindgen]` exports no generic item, so a module
//! instantiates them with [`schema!`], once per schema, each as a JS class of
//! its own name: `new Reviews(prints)` reads the objects once, and every
//! method asks its question of what was read, or writes into it (`append`,
//! `sign`, `snapshot`).
//!
//! | method     | asks                                                         |
//! | ---------- | ------------------------------------------------------------ |
//! | `verify`   | §3: do these bytes hash to these names, form one DAG, and end at which tips |
//! | `tips`     | §3: the objects' tips, and each prodrome's heads by its genesis |
//! | `since`    | §3: what to tell a side that lists names: the objects it lacks |
//! | `readings` | §6: each entity's registers, each its maximal writes          |
//! | `entries`  | §6.7, `composed` only: every todo as the folds see it        |
//! | `prices`   | §6.1, §6.4, `composed` only: the environment, every function and the bodies |
//! | `next_changes` | §7, `composed` only: when each todo's observed price next changes |
//! | `append`   | §3: an event sealed into this replica, and the object to send |
//! | `sign`     | §3: a held object signed by a device key the host passes, and the object to send |
//! | `snapshot` | §3: one tip over a prodrome, and the object to send      |
//! | `proven`   | §5: the objects a key registered to their actor signed       |
//! | `public_key` | §3, static: the public key of a device key's seed          |
//! | `declaration` | `declared` only: the schema it was admitted at          |
//!
//! WHOSE WORD THE OBJECTS ARE is the page's to say (SPEC §3). `new` takes a
//! stranger's texts, a JSON list, and computes the name of each, so a
//! stranger states no name. `fromKeeper` takes the rows `{hash, text}` of
//! the keeper of record, so a print that does not hash to its name and is a
//! husk at the schema is the object it reads as, and its row in `verify`
//! says `husk: true`. `sign` refuses a husk's name either way.
//!
//! EVERY READING IS TOTAL OVER WHAT THE REPLICA HOLDS. A print that is not
//! an object at the class's schema (one written under a constructor the
//! schema has since changed, a keeper's row whose bytes do not hash to its
//! name and are no husk) is left out of the history with everything resting on it, as a store's
//! largest down-set leaves it (SPEC law 40), and every other object reads
//! as it would had the print never arrived. So `tips`, `since`,
//! `readings`, `proven`, `entries`, `prices` and `next_changes` each answer
//! an object whose `excluded` is what was left out, `[{name, why,
//! resting}]` in name order: the print's name, why it is no object (`"failed
//! to parse: …"`, the parse's own refusal), and the names of the objects
//! resting on it through deps or parents. `verify` reports the same prints
//! as problems, by the same function ([`prodrome::dag::Dag::excluded`]).
//!
//! WHAT THE REMOTE REFUSED IS NOT BELIEVED (SPEC law 201). A page keeps each
//! object that it wrote, also one that the remote refused, and marks it: the
//! row of `fromKeeper` is `{hash, text, refused}`, where `refused` holds
//! the remote's words. A replica leaves out each refused object and each object that
//! rests on one, as it leaves out a print that is no object, so a reading
//! draws no write that the remote refused. The `excluded` of each reading
//! names the refused object once, with `"was refused by the remote: "` and
//! its words.
//!
//! A SCHEMA DECLARED AS DATA ([`prodrome::declared`]) needs no crate of its
//! own: `schema!(Name, declared)` is a class whose constructor takes the
//! schema's text beside the objects, `new Name(schema, prints)`, admits it
//! (a refusal names the law that failed) and reads the objects at it.
//!
//! A schema crosses the boundary by [`Json`]: the field its events
//! name an entity by, each register's name, and each value's JSON, a function
//! of the value so that a reading's JSON is a function of the reading. A
//! schema with a row adds [`RowJson`], its reading's JSON.
//!
//! A STORE OF TODOS IS READ AT ONE SCHEMA, [`Composed`]: the todo schema
//! composed with the schema of definitions (SPEC §4, "A store of todos with
//! definitions"), whatever the objects hold. `schema!(Todos = Record,
//! composed)` is its class. Its `entries`, `prices` and `next_changes` read
//! the todo side's nodes and the bodies of each prodrome
//! ([`prodrome::sides::Sided`]), so a call reads its value as the command
//! line reads it. A set of objects that holds no `Defined` answers every
//! export as it answers at the todo schema alone.
//!
//! A MODULE is a `cdylib` crate that depends on this one, on
//! `prodrome-core`, and on `wasm-bindgen` at the version this crate pins
//! (the version of the CLI it runs anyway); implements `Json` for each of
//! its schemas; and says, once per schema,
//! `prodrome_wasm_exports::schema!(Reviews = Review);` or, for its store
//! of todos, `prodrome_wasm_exports::schema!(Todos = Record, composed);`. It
//! builds for `wasm32-unknown-unknown` and runs `wasm-bindgen` over the
//! result, as `nix build .#prodrome-wasm` does for `prodrome-wasm`, the
//! reference module. A module exports its classes and nothing of this
//! crate's own.

/// How many cases a law runs, one rule for every test of this crate.
#[cfg(test)]
#[path = "../../../core/tests/common/cases.rs"]
mod cases;
#[cfg(test)]
mod declared;
#[cfg(test)]
mod exchange;
pub mod findings;
#[cfg(test)]
mod held_twice;
#[cfg(test)]
mod husk;
pub mod join;
pub mod json;
pub mod json_text;
pub mod linked;
#[cfg(test)]
mod lossy;
mod opening;
#[cfg(test)]
mod refused;
#[cfg(test)]
mod review;
#[cfg(test)]
mod stranger;
mod tags;
#[cfg(test)]
mod unread;
pub mod wire;

use std::borrow::Cow;
use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};

use std::sync::Arc;

pub use opening::Opening;
pub use prodrome::composed::Composed;
use prodrome::dag::{Absent, Dag, Excluded, Finding, Unread};
pub use prodrome::declared::Declared;
use prodrome::declared::{Datum, Declaration, Slot};
use prodrome::definitions::{Definitions, DefinitionsVocabulary};
use prodrome::event::{
    canonical_envelope, parents_of, parse_event, seal_hash, Envelope, Hash, TodoEvent,
};
use prodrome::fold::sole::Only;
use prodrome::fold::{prodrome_of, Kind, Product};
use prodrome::fpl::{datetime_of, instant_of, iso, print_body, print_term, Instant};
use prodrome::literal::{Datetime, Value as Literal};
use prodrome::payload::Payload;
use prodrome::policy::Everything;
use prodrome::registers::Node;
use prodrome::schema::both::{Both, Listed, Union};
use prodrome::schema::side::Side;
use prodrome::schema::{self, Bind, History, Schema};
use prodrome::sides::Sided;
use prodrome::sign::{Proof, Registrar, Secret};
pub use prodrome::store::Sender;
use prodrome::store::{Form, MemoryStore, Replica as _};
use prodrome::todo::{self, TodoVocabulary};
use prodrome::view::{list_order, Entry};
use prodrome::word::Word;
use prodrome::words::Words;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use opening::Offered;
use wire::{
    json_env, json_literal, json_next_change, json_reading, object, parse_keys, parse_moment,
    parse_names, parse_observation, parse_policy, strings, Belief, Refusal,
};

/// What a schema says to cross this boundary, beside what it says to be
/// stored. Not a bound on [`Schema`]: JSON is this boundary's business, and a
/// schema a host only stores and reads natively owes it nothing.
///
/// A row names its entity by the fields of its key, each under its name: one
/// field for most schemas, and several for a key of several fields.
///
/// The names are read off the schema VALUE, so a schema declared at run
/// time names them as its declaration does, and a Rust one as its type does.
pub trait Json: Schema {
    /// The fields an event names its entity by, in printed order, and so the
    /// fields a row names it under: `["todo"]` for the todo schema. A row
    /// whose object carries no event, such as a genesis, shows each of these
    /// fields as `""`.
    fn key_fields(schema: &Self::Vocabulary) -> Vec<&str>;

    /// The fields that name the entity `key`, in printed order. The default
    /// is [`Json::key_fields`], for a schema whose every event names its
    /// entity by the same fields.
    fn fields_of<'s>(schema: &'s Self::Vocabulary, _key: &Self::Key) -> Vec<&'s str> {
        Self::key_fields(schema)
    }

    /// The values of `key`'s fields, as JSON, in the order of
    /// [`Json::fields_of`].
    fn key_values(key: &Self::Key) -> Vec<Value>;

    /// A register's name, the key its reading is under.
    fn register(schema: &Self::Vocabulary, register: Self::Register) -> Cow<'_, str>;

    /// The registers of the entity `key`, which its row reads. The default
    /// is [`Schema::registers`], for a schema whose every entity has every
    /// register.
    fn registers_of(schema: &Self::Vocabulary, _key: &Self::Key) -> Vec<Self::Register> {
        Self::registers(schema)
    }

    /// The VALUE this event writes to `register`, one [`Schema::writes`]
    /// names, as JSON.
    ///
    /// A function of that value alone: two writes of one value answer the
    /// same JSON, so a reading's JSON is a function of the reading, the
    /// maximal values, and not of which writes carry them. Where a register's
    /// value is the whole event, as under the todo schema's discrete order,
    /// the event is the value.
    fn value(&self, register: Self::Register) -> Value;
}

/// What a schema with a [`schema::Row`] says more to cross this boundary: its
/// row's reading, as JSON.
pub trait RowJson: Json + schema::Row {
    /// A function of the reading alone, as [`Json::value`] is of a value.
    fn reading_json(reading: &Self::Reading) -> Value;
}

/// The todo schema, at any payload, crosses as it always has: each row names
/// its todo. Here and not in a host, which could not implement this crate's
/// trait for the core's type.
impl<P: Payload> Json for TodoEvent<P> {
    fn key_fields(_: &TodoVocabulary<P>) -> Vec<&str> {
        vec!["todo"]
    }

    fn key_values(key: &prodrome::event::TodoId) -> Vec<Value> {
        vec![json!(key.as_str())]
    }

    fn register(_: &TodoVocabulary<P>, kind: Kind) -> Cow<'_, str> {
        Cow::Owned(kind.to_string())
    }

    /// A todo register's value is the whole event that wrote it
    /// (`todo::State`, `Spec`, `Content`), so its JSON is the event's §2
    /// literal, by `wire::json_literal`'s one mapping.
    fn value(&self, _kind: Kind) -> Value {
        json_literal(&Schema::to_value(self))
    }
}

/// A schema declared as data crosses as its declaration names it: each row
/// under its key field, each register under its name, and a value as its
/// register's order sees it (a list under inclusion as its set), each
/// datum as JSON: text, an enum's alternative and a reference as strings,
/// an integer as a number, an instant as ISO, a list as an array, and a
/// term as its canonical print (SPEC §2), the string that a todo's spec
/// crosses as.
impl Json for Declared {
    fn key_fields(schema: &Declaration) -> Vec<&str> {
        vec![schema.key()]
    }

    fn key_values(key: &<Declared as Schema>::Key) -> Vec<Value> {
        vec![json!(key.as_ref())]
    }

    fn register(schema: &Declaration, slot: Slot) -> Cow<'_, str> {
        schema.register_name(slot).into()
    }

    fn value(&self, slot: Slot) -> Value {
        self.written(slot).map_or(Value::Null, |datum| {
            datum_json(&self.schema().value(slot, datum).value())
        })
    }
}

/// The schema of definitions crosses as the todo schema does: each row names
/// its definition under `name`, and the one register of a name, under
/// `definition`, holds the whole `Defined` that wrote it, as its §2 literal.
impl Json for Definitions {
    fn key_fields(_: &DefinitionsVocabulary) -> Vec<&str> {
        vec!["name"]
    }

    fn key_values(key: &Word) -> Vec<Value> {
        vec![json!(key.as_str())]
    }

    fn register(_: &DefinitionsVocabulary, _: Only) -> Cow<'_, str> {
        "definition".into()
    }

    fn value(&self, _: Only) -> Value {
        json_literal(&Schema::to_value(self))
    }
}

/// A composed schema crosses as each side crosses (SPEC §4, "A composed
/// schema"): an entity of `A` under the fields and registers of `A`, and an
/// entity of `B` under those of `B`. So a store of `A` that holds no event of
/// `B` answers at `Both<A, B>` as it answers at `A` alone.
impl<A, B> Json for Both<A, B>
where
    A: Json<Vocabulary: Listed>,
    B: Json<Vocabulary: Listed>,
{
    /// The fields of `A`: a row whose object carries no event shows them,
    /// as a store of `A` alone shows them.
    fn key_fields(schema: &Union<A::Vocabulary, B::Vocabulary>) -> Vec<&str> {
        A::key_fields(schema.left())
    }

    fn fields_of<'s>(schema: &'s Self::Vocabulary, key: &Self::Key) -> Vec<&'s str> {
        match key {
            Side::Left(key) => A::fields_of(schema.left(), key),
            Side::Right(key) => B::fields_of(schema.right(), key),
        }
    }

    fn key_values(key: &Self::Key) -> Vec<Value> {
        match key {
            Side::Left(key) => A::key_values(key),
            Side::Right(key) => B::key_values(key),
        }
    }

    fn register(schema: &Self::Vocabulary, register: Self::Register) -> Cow<'_, str> {
        match register {
            Side::Left(register) => A::register(schema.left(), register),
            Side::Right(register) => B::register(schema.right(), register),
        }
    }

    fn registers_of(schema: &Self::Vocabulary, key: &Self::Key) -> Vec<Self::Register> {
        match key {
            Side::Left(key) => A::registers_of(schema.left(), key)
                .into_iter()
                .map(Side::Left)
                .collect(),
            Side::Right(key) => B::registers_of(schema.right(), key)
                .into_iter()
                .map(Side::Right)
                .collect(),
        }
    }

    /// An event writes only the registers of its own schema, so it gives a
    /// register of the other schema no value: `null`.
    fn value(&self, register: Self::Register) -> Value {
        match (self.side(), register) {
            (Side::Left(event), Side::Left(register)) => event.value(register),
            (Side::Right(event), Side::Right(register)) => event.value(register),
            (Side::Left(_), Side::Right(_)) | (Side::Right(_), Side::Left(_)) => Value::Null,
        }
    }
}

fn datum_json(datum: &Datum) -> Value {
    match datum {
        Datum::Text(text) | Datum::Alternative(text) => json!(text),
        Datum::Reference(name) => json!(name.to_hex()),
        Datum::Integer(int) => json!(int),
        Datum::Real(real) => json!(real.get()),
        Datum::Instant(at) => json!(iso(instant_of(*at))),
        Datum::List(items) => Value::Array(items.iter().map(datum_json).collect()),
        Datum::Term(term) => json!(print_term(term.term())),
    }
}

/// A todo's reading: its candidate outcomes as the environment spells one
/// (`null` open, a conflict as the array of its candidates), and the names
/// of its candidate records.
impl<P: Payload> RowJson for TodoEvent<P> {
    fn reading_json(reading: &todo::Reading) -> Value {
        json!({
            "outcome": json_reading(&reading.outcome),
            "content": names(&reading.content),
        })
    }
}

/// A schema's exports, in ONE module beside every other schema's: a JS class
/// named `$name` for the schema `$schema`, which must implement
/// [`Json`]. `$name = $payload, composed` is the store of todos at the
/// payload `$payload`, opened at [`Composed`] whatever the objects hold
/// ([`Replica::composed`]), with the priced methods `entries`, `prices`
/// and `next_changes`, and the static method `join` ([`join::join`]). The
/// invoking crate depends on `wasm-bindgen` at this crate's pinned
/// version, which is the version of the `wasm-bindgen` CLI it builds its
/// module with anyway.
///
/// ```text
/// prodrome_wasm_exports::schema!(Reviews = my_host::Review);
/// prodrome_wasm_exports::schema!(Todos = my_host::Record, composed);
/// prodrome_wasm_exports::schema!(Plugins, declared);
/// ```
///
/// A macro because `#[wasm_bindgen]` exports no generic item: each method is
/// one line, a call of the generic function in this crate of the same name,
/// so a schema costs its module the monomorphised functions and nothing else.
///
/// `new Reviews(prints)` reads a stranger's texts once, and
/// `Reviews.fromKeeper(rows)` the keeper's rows (see [`Opening`]); every
/// method asks its question of what was read.
/// A refusal is the JS exception, never a panic. Call `free()` when done, or
/// let the finaliser.
#[macro_export]
macro_rules! schema {
    ($name:ident = $schema:ty) => {
        $crate::schema!(@class $name = $crate::Replica<$schema>);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $name {
            /// A stranger's texts, a JSON list, read once at this schema:
            /// each is held under the name that its bytes hash to.
            #[wasm_bindgen(constructor)]
            pub fn new(prints: &str) -> Result<$name, wasm_bindgen::JsError> {
                $crate::Opening::stranger(prints)
                    .map($crate::Replica::of)
                    .map($name)
                    .map_err(|refusal| wasm_bindgen::JsError::new(&refusal))
            }

            /// The rows `[{hash, text}]` of the keeper of record: a page
            /// that takes the sender's husks says so by this constructor
            /// (SPEC §3).
            #[wasm_bindgen(js_name = fromKeeper)]
            pub fn from_keeper(objects: &str) -> Result<$name, wasm_bindgen::JsError> {
                $crate::Opening::keeper(objects)
                    .map($crate::Replica::of)
                    .map($name)
                    .map_err(|refusal| wasm_bindgen::JsError::new(&refusal))
            }
        }
    };
    ($name:ident, declared) => {
        $crate::schema!(@class $name = $crate::Replica<$crate::Declared>);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $name {
            /// `schema`, a declared schema's text, admitted (a refusal
            /// names the law that failed), and a stranger's texts, a JSON
            /// list, read once at it.
            #[wasm_bindgen(constructor)]
            pub fn new(schema: &str, prints: &str) -> Result<$name, wasm_bindgen::JsError> {
                $crate::Opening::stranger(prints)
                    .and_then(|opening| $crate::Replica::declared(schema, opening))
                    .map($name)
                    .map_err(|refusal| wasm_bindgen::JsError::new(&refusal))
            }

            /// The same, over the rows `[{hash, text}]` of the keeper of
            /// record (SPEC §3).
            #[wasm_bindgen(js_name = fromKeeper)]
            pub fn from_keeper(
                schema: &str,
                objects: &str,
            ) -> Result<$name, wasm_bindgen::JsError> {
                $crate::Opening::keeper(objects)
                    .and_then(|opening| $crate::Replica::declared(schema, opening))
                    .map($name)
                    .map_err(|refusal| wasm_bindgen::JsError::new(&refusal))
            }

            /// The schema it was admitted at: `{name, text, key,
            /// registers}`, its content name, canonical text, key field
            /// and register names.
            pub fn declaration(&self) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::declaration(&self.0))
            }
        }
    };
    (@class $name:ident = $held:ty) => {
        #[doc = concat!("The exports of `", stringify!($held), "`.")]
        #[wasm_bindgen::prelude::wasm_bindgen]
        pub struct $name($held);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $name {
            /// §3: do these bytes hash to these names, form one DAG, and end
            /// at which tips. Every row names its entity under the schema's
            /// key.
            pub fn verify(&self) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::verify($crate::Holds::replica(&self.0)))
            }

            /// §3: the objects' tips, and each prodrome's heads by its
            /// genesis.
            pub fn tips(&self) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::tips($crate::Holds::replica(&self.0)))
            }

            /// §3: what to tell a side that lists `theirs` (a JSON array
            /// of names): `hold`, `unsendable` and, as `since`, the
            /// objects that it lacks, each `{hash, text}`.
            pub fn since(&self, theirs: &str) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::since($crate::Holds::replica(&self.0), theirs))
            }

            /// §6: every entity's registers, each its maximal writes, at
            /// `at` (ISO, or `null` for everything) under `untrusted`.
            pub fn readings(
                &self,
                at: Option<String>,
                untrusted: &str,
            ) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::readings(
                    $crate::Holds::replica(&self.0),
                    at,
                    untrusted,
                ))
            }

            /// §3: `event`, its §2 print, sealed into this replica as a
            /// `Change` over its own fold, in the prodrome `genesis` names
            /// (`null`: the one last named, or the only one). Answers
            /// `{hash, objects}`: the object's name, and `[{hash, text}]`,
            /// what the host lacks of it, empty for a twin.
            pub fn append(
                &mut self,
                event: &str,
                genesis: Option<String>,
            ) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::append(
                    $crate::Holds::written(&mut self.0),
                    event,
                    genesis,
                ))
            }

            /// §3: the held object `object` signed by the device key whose
            /// seed is `secret` (64 hex, kept by the host and passed per
            /// call), sealed into this replica as a `Signed`. Answers
            /// `{hash, objects}`, as `append` does.
            pub fn sign(
                &mut self,
                secret: &str,
                object: &str,
            ) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::sign(
                    $crate::Holds::written(&mut self.0),
                    secret,
                    object,
                ))
            }

            /// §3: a `Snapshot` of the prodrome `genesis` names, sealed
            /// into this replica: one tip over all that the prodrome
            /// holds, so that `since` lists one name for it. `genesis` is
            /// named as `append` names it. Answers `{hash, objects}`, as
            /// `append` does; `objects` is empty where nothing is new
            /// since the last snapshot.
            pub fn snapshot(
                &mut self,
                genesis: Option<String>,
            ) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::snapshot(
                    $crate::Holds::written(&mut self.0),
                    genesis,
                ))
            }

            /// §5: `{proven}`, the objects a key registered to their actor
            /// signed, key objects counted where one of `roots` (a JSON
            /// array of keys) signed them, or every one for `null`.
            pub fn proven(&self, roots: Option<String>) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::proven($crate::Holds::replica(&self.0), roots))
            }

            /// §3: the public key of the seed `secret`, to register.
            pub fn public_key(secret: &str) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::public_key(secret))
            }
        }
    };
    ($name:ident = $payload:ty, composed) => {
        $crate::schema!(@class $name = $crate::SideReplica<$crate::Composed<$payload>>);

        #[wasm_bindgen::prelude::wasm_bindgen]
        impl $name {
            /// A stranger's texts, a JSON list, read once at the store of
            /// todos with definitions (SPEC §4): each is held under the
            /// name that its bytes hash to.
            #[wasm_bindgen(constructor)]
            pub fn new(prints: &str) -> Result<$name, wasm_bindgen::JsError> {
                $crate::Opening::stranger(prints)
                    .and_then($crate::Replica::composed)
                    .map($crate::SideReplica::of)
                    .map($name)
                    .map_err(|refusal| wasm_bindgen::JsError::new(&refusal))
            }

            /// The rows `[{hash, text}]` of the keeper of record (SPEC §3).
            #[wasm_bindgen(js_name = fromKeeper)]
            pub fn from_keeper(objects: &str) -> Result<$name, wasm_bindgen::JsError> {
                $crate::Opening::keeper(objects)
                    .and_then($crate::Replica::composed)
                    .map($crate::SideReplica::of)
                    .map($name)
                    .map_err(|refusal| wasm_bindgen::JsError::new(&refusal))
            }

            /// §6.7: every todo, as the folds see it at `at` (ISO, or
            /// `null` for the latest instant the objects stamp) under
            /// `untrusted`, in list order. A call calls the bodies of its
            /// own prodrome.
            pub fn entries(
                &self,
                at: Option<String>,
                untrusted: &str,
            ) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::entries(&self.0, at, untrusted))
            }

            /// §6.1 and §6.4, per prodrome: the environment, every todo's
            /// fulfillment function, and the bodies that its calls call.
            pub fn prices(
                &self,
                at: Option<String>,
                untrusted: &str,
            ) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::prices(&self.0, at, untrusted))
            }

            /// §7, per prodrome: when each todo's price, read through
            /// `observation` (`{levels, rounding}`), next changes after `at`,
            /// so a page schedules each row's redraw then.
            pub fn next_changes(
                &self,
                at: Option<String>,
                untrusted: &str,
                observation: &str,
            ) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::next_changes(&self.0, at, untrusted, observation))
            }

            /// §6.8: the one list of several stores, at `at` under
            /// `untrusted`, of `addresses`, `[{label, pin, objects}]`: one
            /// for each address of a page's link, `pin` the genesis that
            /// the link expects there or `null`.
            pub fn join(
                addresses: &str,
                at: Option<String>,
                untrusted: &str,
            ) -> Result<String, wasm_bindgen::JsError> {
                $crate::thrown($crate::join::join::<$payload>(addresses, at, untrusted))
            }
        }
    };
}

/// The name these bytes have: sha256 of the canonical print, exactly what
/// `seal_hash` takes and what `events/objects/<name>.py` holds — UTF-8, no
/// trailing newline.
pub fn name_of(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The printable set of SPEC §2, which decides how a string prints, and so
/// the name of each object that holds the string: the version of Unicode
/// that defines the set, and the SHA-256 of the set. A page compares the
/// digest with the one of the program that wrote its objects, to know that
/// both programs print every string alike.
pub fn printable() -> String {
    json!({
        "unicode": prodrome::literal::printable::UNICODE_VERSION,
        "sha256": prodrome::literal::printable::digest().to_hex(),
    })
    .to_string()
}

/// An answer as an export returns it: a refusal is the exception a JS caller
/// catches, never a panic, which would leave the module poisoned for the rest
/// of the session.
pub fn thrown(answer: Result<String, Refusal>) -> Result<String, wasm_bindgen::JsError> {
    answer.map_err(|refusal| wasm_bindgen::JsError::new(&refusal))
}

pub fn printed(value: &Value) -> Result<String, Refusal> {
    serde_json::to_string(value).map_err(|e| format!("could not print the answer: {e}"))
}

/// One object as it was sent: the name it claims, the name its bytes have,
/// and whether the claim is a name at all.
#[derive(Clone)]
struct Sent {
    hash: String,
    computed: String,
    named: bool,
    twice: bool,
}

/// A set of objects, read once at the schema `E`: what every export below
/// asks its question of. The bytes cross from JavaScript once. The replica
/// reads them into the [`Dag`], and it keeps each print as it was sent until
/// its first write ([`append`] or [`sign`]). That write receives the history
/// into a [`MemoryStore`] from those prints, and the store keeps them.
///
/// TOTAL OVER WHAT IT HOLDS. Its history is the largest down-set of the
/// objects ([`Dag::interior`]), as a store's is (SPEC law 40): a print that
/// is not an object at this schema (a migrated-away constructor, a tampered
/// file) leaves out itself and everything resting on it, and every other
/// object reads as it would had the print never arrived. What is left out
/// is [`Dag::excluded`], the function `verify` reports by, and every
/// reading answers it beside what it read.
///
/// A VALUE (SPEC law 255): a clone holds the same set and reads it without
/// reading a print again, and a write to either is not seen by the other.
/// Before a first write the two share the prints sent. After one, the clone
/// copies the store, as [`MemoryStore`]'s `Clone` does.
#[derive(Clone)]
pub struct Replica<E: Schema> {
    /// The schema the objects are read at.
    schema: E::Vocabulary,
    sent: Vec<Sent>,
    /// Every print sent, read at the schema, and every object written
    /// since: what `verify` reports on.
    prints: Arc<Dag<E>>,
    /// The history `prints` holds, its largest down-set: what every reading
    /// reads. The same value as `prints` while nothing is excluded.
    history: Arc<Dag<E>>,
    /// The history in causal order, or why this set has no honest reading.
    nodes: Result<Vec<Node<E>>, Refusal>,
    /// What the history leaves out of `prints`, and why. An append writes
    /// over the history, so nothing it writes rests on what is left out.
    excluded: Vec<Excluded>,
    /// What a write writes into: the prints sent, or the store that the
    /// first write made of them.
    writer: Writer<E>,
}

/// What a [`Replica`] writes into.
#[derive(Clone)]
enum Writer<E: Schema> {
    /// Each print sent under its name, as it was sent, before any write.
    /// The first write receives the history from these bytes, and never from
    /// a new print of the object that the schema read from them: a schema's
    /// reader can keep less than the bytes hold, and then the new print has
    /// another hash (SPEC law 209).
    Sent(Arc<BTreeMap<Hash, Vec<u8>>>),
    /// The store that the first write made, which holds the history and
    /// every object written since, with their prints.
    Store(Box<MemoryStore<E>>),
}

impl<E: Schema> Replica<E> {
    /// A replica of what `opening` offers, at this schema. What the objects
    /// are is [`verify`]'s to say.
    ///
    /// A print that does not hash to its name is read as a husk only from
    /// the keeper of record ([`Opening::keeper`]). A stranger's texts have
    /// no names until [`Opening::stranger`] computes them (SPEC §3).
    pub fn of(opening: Opening) -> Replica<E>
    where
        E::Vocabulary: Default,
    {
        Replica::at(E::Vocabulary::default(), opening)
    }

    /// [`Replica::of`], read at the schema `schema`, a value: a declared
    /// schema admitted at run time, or a Rust schema's unit.
    pub fn at(schema: E::Vocabulary, opening: Opening) -> Replica<E> {
        let Opening { offered, sender } = opening;
        let mut seen = BTreeSet::new();
        let mut sent = Vec::new();
        let mut prints = BTreeMap::new();
        let mut refused = BTreeMap::new();
        for Offered {
            name: hash,
            bytes,
            belief,
        } in offered
        {
            let computed = Hash::of_bytes(&bytes).to_hex();
            let twice = !seen.insert(hash.clone());
            let named = match Hash::new(hash.clone()) {
                Ok(name) => {
                    if !twice {
                        prints.insert(name, bytes);
                        if let Belief::Refused(words) = belief {
                            refused.insert(name, words);
                        }
                    }
                    true
                }
                Err(_) => false,
            };
            sent.push(Sent {
                hash,
                computed,
                named,
                twice,
            });
        }
        let read = Arc::new(match sender {
            Sender::Stranger => Dag::from_texts(&schema, prints.values().cloned()),
            Sender::Keeper => {
                let named = prints.iter();
                let named = named.map(|(name, print)| (*name, Ok(print.clone())));
                Dag::from_prints(&schema, named, sender)
            }
        });
        let (history, excluded) = Replica::believed(&read, refused);
        let nodes = Replica::order(&sent, &history);
        Replica {
            schema,
            sent,
            prints: read,
            history,
            nodes,
            excluded,
            writer: Writer::Sent(Arc::new(prints)),
        }
    }

    /// The history that every reading reads, and what it leaves out of
    /// `prints`: the largest down-set of the objects, less the objects in
    /// `refused`, which the remote refused, and what rests on them (SPEC
    /// laws 44 and 201). The history is `prints` itself where nothing is
    /// left out.
    fn believed(
        prints: &Arc<Dag<E>>,
        refused: BTreeMap<Hash, String>,
    ) -> (Arc<Dag<E>>, Vec<Excluded>) {
        let refusing = (!refused.is_empty()).then(|| {
            let mut believed = Dag::clone(prints);
            believed.refuse(refused);
            believed
        });
        let read = refusing.as_ref().unwrap_or(prints);
        let excluded = read.excluded();
        let history = if excluded.is_empty() {
            Arc::clone(prints)
        } else {
            Arc::new(read.interior())
        };
        (history, excluded)
    }

    /// The history in causal order. A claimed name that is no name at all
    /// is refused, since no print is held under it to leave out: every
    /// reading refuses where [`verify`] reports it.
    fn order(sent: &[Sent], history: &Dag<E>) -> Result<Vec<Node<E>>, Refusal> {
        if let Some(Sent { hash, .. }) = sent.iter().find(|sent| !sent.named) {
            return Err(format!(
                "object {hash} does not hash to its own name (tampered/corrupt)"
            ));
        }
        history.nodes().map_err(|e| e.to_string())
    }

    /// The print of an object that this replica holds, as it holds it.
    fn print(&self, name: &Hash) -> Result<String, Refusal> {
        let bytes = match &self.writer {
            Writer::Sent(prints) => prints.get(name).cloned(),
            Writer::Store(store) => store.print(name),
        };
        bytes
            .and_then(|bytes| String::from_utf8(bytes).ok())
            .ok_or_else(|| format!("object {name} has no print"))
    }

    /// The schema the objects are read at.
    pub fn schema(&self) -> &E::Vocabulary {
        &self.schema
    }

    /// The history, read, with what it leaves out.
    ///
    /// # Errors
    ///
    /// A claimed name that is no name (`Replica::order`).
    pub fn read(&self) -> Result<Read<'_, E>, Refusal> {
        self.nodes.as_ref().map_err(Clone::clone).map(|nodes| Read {
            dag: &self.history,
            nodes,
            excluded: &self.excluded,
        })
    }
}

impl<P: Payload> Replica<Composed<P>> {
    /// [`Replica::at`] the store of todos with definitions at the payload
    /// `P` (SPEC §4, "A store of todos with definitions"): the vocabulary
    /// of [`prodrome::composed::vocabulary`], whatever the objects hold. A
    /// set of objects that holds no `Defined` reads as it reads at the todo
    /// schema alone.
    ///
    /// # Errors
    ///
    /// The payload's vocabulary does not compose with the schema of
    /// definitions ([`prodrome::composed::vocabulary`]); then
    /// [`Replica::at`]'s.
    pub fn composed(opening: Opening) -> Result<Replica<Composed<P>>, Refusal> {
        let schema = prodrome::composed::vocabulary::<P>()
            .map_err(|collision| format!("schema: {collision}"))?;
        Ok(Replica::at(schema, opening))
    }
}

impl Replica<Declared> {
    /// [`Replica::at`] a schema declared as data: `schema` is its text,
    /// admitted first.
    ///
    /// # Errors
    ///
    /// The law the schema does not keep, named; then [`Replica::at`]'s.
    pub fn declared(schema: &str, opening: Opening) -> Result<Replica<Declared>, Refusal> {
        let schema = Declaration::admit(schema).map_err(|refusal| format!("schema: {refusal}"))?;
        Ok(Replica::at(schema, opening))
    }
}

/// What a class of [`schema!`] holds its replica in: the replica alone, or a
/// [`SideReplica`]. Each method of a class reads [`Holds::replica`], and a
/// write writes through [`Holds::written`], so that a holder that keeps a
/// reading of the replica reads it again after the write.
pub trait Holds<E: Schema> {
    /// The replica, to read.
    fn replica(&self) -> &Replica<E>;

    /// The replica, to write into.
    fn written(&mut self) -> &mut Replica<E>;
}

impl<E: Schema> Holds<E> for Replica<E> {
    fn replica(&self) -> &Replica<E> {
        self
    }

    fn written(&mut self) -> &mut Replica<E> {
        self
    }
}

/// The nodes of a schema's side, and the bodies of each prodrome
/// ([`Sided::sides`]).
type Split<E> = (Vec<Node<<E as Sided>::Side>>, prodrome::fpl::Library);

/// A replica at a composed schema `E`, with what a reader of its side reads
/// of it: the side's nodes and the bodies of each prodrome
/// ([`Sided::sides`]). The split is made at the first reading that asks for
/// it, and again after a write, so each question of the side does not split
/// the nodes again.
pub struct SideReplica<E: Sided> {
    replica: Replica<E>,
    split: OnceCell<Split<E>>,
}

impl<E: Sided> SideReplica<E> {
    /// `replica`, with no split made yet.
    pub fn of(replica: Replica<E>) -> SideReplica<E> {
        SideReplica {
            replica,
            split: OnceCell::new(),
        }
    }

    /// The history read, and its side's nodes with the bodies of each
    /// prodrome.
    ///
    /// # Errors
    ///
    /// [`Replica::read`]'s.
    pub fn read(&self) -> Result<(Read<'_, E>, &Split<E>), Refusal> {
        let read = self.replica.read()?;
        let split = self.split.get_or_init(|| E::sides(read.nodes.to_vec()));
        Ok((read, split))
    }
}

impl<E: Sided> Holds<E> for SideReplica<E> {
    fn replica(&self) -> &Replica<E> {
        &self.replica
    }

    /// The replica, with the split let go: the next reading splits the
    /// nodes that the write leaves.
    fn written(&mut self) -> &mut Replica<E> {
        self.split = OnceCell::new();
        &mut self.replica
    }
}

/// What a declared replica was admitted at: its content name, canonical
/// text, key field and register names.
///
/// # Errors
///
/// None in practice: [`printed`]'s, should JSON not print.
pub fn declaration(replica: &Replica<Declared>) -> Result<String, Refusal> {
    let schema = &replica.schema;
    printed(&object(vec![
        ("name", json!(schema.name().to_hex())),
        ("text", json!(schema.text())),
        ("key", json!(schema.key())),
        (
            "registers",
            strings(
                schema
                    .registers()
                    .map(|slot| schema.register_name(slot).to_owned()),
            ),
        ),
    ]))
}

// --- §3: append ------------------------------------------------------------------

/// The prodrome that a write names.
fn named(genesis: Option<String>) -> Result<Option<Hash>, Refusal> {
    genesis
        .map(|genesis| Hash::new(genesis).map_err(|e| format!("genesis: {e}")))
        .transpose()
}

/// `event`, its §2 print at the schema `E`, sealed into `replica` as a
/// `Change` (SPEC §3): its deps from the replica's own fold, a twin of an
/// event it holds answered and nothing written, by the core's
/// [`MemoryStore`], so the object is byte for byte the one the host's store
/// would write holding what the replica holds. `genesis` names the prodrome
/// to write into, and stays named; `None` keeps the one named before, or,
/// never named, the only one.
///
/// Answers `{hash, objects}`: the object's name, and the objects to send
/// the host, `[{hash, text}]` as [`Opening::keeper`] takes them, which a store
/// adopts verified (`EventStore::adopt_objects`, or `receive`): the new
/// object, or nothing for a twin. Every reading after it reads it.
///
/// # Errors
///
/// Objects with no honest reading, as every reading refuses them; an event
/// or a genesis that does not parse; an append the store would refuse.
pub fn append<E: Schema>(
    replica: &mut Replica<E>,
    event: &str,
    genesis: Option<String>,
) -> Result<String, Refusal> {
    replica.read()?;
    let event: E = parse_event(&replica.schema, event).map_err(|e| format!("event: {e}"))?;
    write(replica, named(genesis)?, |store| {
        store.append(event).map_err(|e| e.to_string())
    })
}

/// A `Snapshot` of the prodrome `genesis` begins, sealed into `replica`
/// (SPEC §3, "`snapshot()`"): the object that the store on disk writes over
/// the same objects, by the core's [`MemoryStore::snapshot`]. `genesis` is
/// named as [`append`] names it.
///
/// Answers `{hash, objects}`, as [`append`] does. Where nothing is new since
/// the last snapshot, `hash` is its name and `objects` is empty.
///
/// # Errors
///
/// Objects with no honest reading; a genesis that does not parse, that the
/// replica does not hold, or that must be named and is not.
pub fn snapshot<E: Schema>(
    replica: &mut Replica<E>,
    genesis: Option<String>,
) -> Result<String, Refusal> {
    replica.read()?;
    write(replica, named(genesis)?, |store| {
        store.snapshot().map_err(|e| e.to_string())
    })
}

/// `secret`'s signature of the object `object` this replica holds, sealed
/// into it as a `Signed` (SPEC §3). `secret` is a device key's seed, 64
/// lowercase hex: the host keeps it where it decides (a phone in its own
/// storage) and passes it to each call, and the module holds no key.
/// Signing is deterministic, so signing again answers the same object and
/// nothing to send.
///
/// Answers `{hash, objects}`, as [`append`] does.
///
/// # Errors
///
/// Objects with no honest reading; a secret that is not a seed; an object
/// name that is not one, or that this replica does not hold whole: a husk is
/// refused, since a signature of its name would prove a whole the replica
/// never hashed (SPEC law 80).
pub fn sign<E: Schema>(
    replica: &mut Replica<E>,
    secret: &str,
    object: &str,
) -> Result<String, Refusal> {
    let read = replica.read()?;
    let object = Hash::new(object).map_err(|e| format!("object: {e}"))?;
    let signed = Envelope::<E>::Signed(
        Secret::new(secret)
            .map_err(|e| format!("secret: {e}"))?
            .sign_whole(read.dag, &object)
            .map_err(|e| format!("object: {e}"))?,
    );
    let (name, print) = (seal_hash(&signed), canonical_envelope(&signed).into_bytes());
    write(replica, None, |store| {
        store
            .receive(
                [name].into(),
                &|wanted| (*wanted == name).then(|| print.clone()),
                Sender::Stranger,
            )
            .map_err(|e| e.to_string())?;
        Ok(name)
    })
}

/// The public key of the seed `secret`: what a root registers for a device
/// in a `KeyAdded`.
///
/// # Errors
///
/// A secret that is not a seed.
pub fn public_key(secret: &str) -> Result<String, Refusal> {
    Secret::new(secret)
        .map(|secret| secret.public().into_string())
        .map_err(|e| format!("secret: {e}"))
}

/// The objects carrying an event that these prove (SPEC §5): signed by a
/// key registered to their actor, beneath every revocation of it. `roots`
/// is a JSON array of root keys, the key objects a root signed counted, or
/// `null` for every key object, as `verify` counts them. Answers `{proven}`,
/// their names in causal order.
///
/// # Errors
///
/// Objects with no honest reading; roots that are not keys.
pub fn proven<E: Schema>(replica: &Replica<E>, roots: Option<String>) -> Result<String, Refusal> {
    let read = replica.read()?;
    let registrar = match roots {
        None => Registrar::Anyone,
        Some(roots) => Registrar::Roots(parse_keys("roots", &roots)?.into_iter().collect()),
    };
    let proof = Proof::of(read.dag, &registrar);
    let proven = read
        .nodes
        .iter()
        .map(Node::name)
        .filter(|name| proof.proves(name));
    read.answer(vec![("proven", names(proven))])
}

/// Seal what `write` writes into `replica`'s store, which holds what the
/// replica holds, and answer `{hash, objects}`: the object's name and,
/// unless the host was sent it already or it was a twin, its print.
fn write<E: Schema>(
    replica: &mut Replica<E>,
    genesis: Option<Hash>,
    write: impl FnOnce(&MemoryStore<E>) -> Result<Hash, Refusal>,
) -> Result<String, Refusal> {
    let mut store = match std::mem::replace(&mut replica.writer, Writer::Sent(Arc::default())) {
        Writer::Store(store) => *store,
        Writer::Sent(prints) => {
            // The replica's own history, from the prints as they were sent,
            // read as its keeper's: a husk it holds is taken as it is held
            // (SPEC §3).
            let store = MemoryStore::at(replica.schema.clone());
            let received = store.receive(
                replica.history.tips(),
                &|name| prints.get(name).cloned(),
                Sender::Keeper,
            );
            if let Err(refusal) = received {
                replica.writer = Writer::Sent(prints);
                return Err(refusal.to_string());
            }
            store
        }
    };
    if let Some(genesis) = genesis {
        store = store.in_genesis(genesis);
    }
    // The store's objects are shared with this replica's history; let go of
    // them, so the write extends them where they are rather than copying.
    let one = Arc::ptr_eq(&replica.prints, &replica.history);
    replica.history = Arc::new(Dag::from_iter([]));
    if one {
        replica.prints = Arc::clone(&replica.history);
    }
    let appended = write(&store);
    let held = store.held();
    replica.writer = Writer::Store(Box::new(store));
    let history = held.map_err(|e| e.to_string())?.dag;
    replica.nodes = history.nodes().map_err(|e| e.to_string());
    replica.history = history;
    if one {
        replica.prints = Arc::clone(&replica.history);
    }
    let name = appended?;
    if let Some(object) = replica.history.get(&name).filter(|_| !one) {
        Arc::make_mut(&mut replica.prints).extend([(name, object.clone())]);
    }
    let mut objects = Vec::new();
    let sent = replica.sent.iter().any(|sent| sent.hash == name.to_hex());
    if let Some(object) = replica.history.get(&name).filter(|_| !sent) {
        replica.sent.push(Sent {
            hash: name.to_hex(),
            computed: name.to_hex(),
            named: true,
            twice: false,
        });
        let text = canonical_envelope(object);
        objects.push(json!({ "hash": name.to_hex(), "text": text }));
    }
    printed(&object(vec![
        ("hash", json!(name.to_hex())),
        ("objects", Value::Array(objects)),
    ]))
}

/// The history, rehashed, parsed and put in causal order — what every fold
/// reads — and what it leaves out, which every answer says.
pub struct Read<'r, E> {
    pub dag: &'r Dag<E>,
    pub nodes: &'r [Node<E>],
    pub excluded: &'r [Excluded],
}

impl<E: Schema> Read<'_, E> {
    /// This reading, for an answer with no room for what it excludes: such
    /// an answer refuses, naming the first name left out, and never drops
    /// it silently.
    ///
    /// # Errors
    ///
    /// The first name the history leaves out, and why.
    pub fn whole(self) -> Result<Self, Refusal> {
        match self.excluded.first() {
            None => Ok(self),
            Some(Excluded {
                name,
                why: Absent::NotHeld,
                ..
            }) => Err(format!("missing object {}", name.to_hex())),
            Some(Excluded { name, why, .. }) => {
                Err(format!("object {} {}", name.to_hex(), absent(name, why)))
            }
        }
    }

    /// An answer of this reading: `fields`, and `excluded`, what the
    /// history leaves out, `[{name, why, resting}]` in name order, which no
    /// reading answers without. `why` is the parse's refusal of the print
    /// (or that it does not hash to its name), `"was refused by the remote:
    /// "` and the remote's words, or `"not held"` for a parent no print is;
    /// `resting` the objects it leaves out with it, each
    /// resting on it through deps or parents.
    fn answer(&self, mut fields: Vec<(&str, Value)>) -> Result<String, Refusal> {
        let excluded = self
            .excluded
            .iter()
            .map(|out| {
                object(vec![
                    ("name", json!(out.name.to_hex())),
                    ("why", json!(absent(&out.name, &out.why))),
                    ("resting", names(&out.resting)),
                ])
            })
            .collect();
        fields.push(("excluded", Value::Array(excluded)));
        printed(&object(fields))
    }

    /// The events, in the linearisation's order — merges dropped, since a
    /// merge is structure and carries no event to fold.
    pub fn events(&self) -> impl Iterator<Item = &E> {
        self.nodes.iter().filter_map(Node::event)
    }

    /// The moment to fold at. `None` means "everything the chain holds", which
    /// is the LATEST INSTANT THE CHAIN ITSELF STAMPS and never the host's
    /// clock: a core that read a clock would let one decide who wins, which is
    /// the thing §1 forbids. A caller that means "now" says so.
    pub fn moment(&self, at: Option<Instant>) -> Result<Datetime, Refusal> {
        let instant = match at {
            Some(instant) => instant,
            None => self
                .events()
                .map(|event| instant_of(event.at()))
                .max()
                .unwrap_or_else(|| {
                    prodrome::fpl::parse_iso("0001-01-01T00:00:00").expect("a real instant")
                }),
        };
        datetime_of(instant).map_err(|e| format!("at: {e}"))
    }
}

// --- §3: verify --------------------------------------------------------------

/// One object's row on the chain page: what it claims, what this core
/// computed, and where the walk found it.
struct Row {
    hash: String,
    computed: String,
    parents: Vec<Hash>,
    kind: String,
    /// Each field that names the row's entity, with its value.
    key: Vec<(String, Value)>,
    actor: String,
    at: String,
    problem: String,
    reachable: bool,
    depth: Option<usize>,
    root: bool,
}

impl Row {
    /// The row of an object that carries no event: each key field of the
    /// schema `E` is `""`.
    fn blank<E: Json>(schema: &E::Vocabulary, hash: String, computed: String) -> Row {
        Row {
            hash,
            computed,
            parents: Vec::new(),
            kind: String::new(),
            key: E::key_fields(schema)
                .into_iter()
                .map(|field| (field.to_owned(), json!("")))
                .collect(),
            actor: String::new(),
            at: String::new(),
            problem: String::new(),
            reachable: false,
            depth: None,
            root: false,
        }
    }

    fn hash_ok(&self) -> bool {
        self.hash == self.computed
    }

    fn tampered(&self) -> String {
        format!(
            "does not hash to its own name — this browser computed {}",
            self.computed
        )
    }

    /// The four fields an event gives its row, read from the object's own
    /// bytes: its constructor, its entity, its writer and its instant. An
    /// object with no event leaves them "" and is kinded by its name.
    fn describe<E: Json>(&mut self, schema: &E::Vocabulary, envelope: &Envelope<E>) {
        self.parents = parents_of(envelope);
        self.root = matches!(
            envelope,
            Envelope::Genesis(_) | Envelope::Sealed { prev: None, .. }
        );
        match envelope.event() {
            Some(event) => {
                self.kind = match event.to_value() {
                    Literal::Call(call) => call.name,
                    _ => String::new(),
                };
                self.key = keyed::<E>(schema, event.key())
                    .into_iter()
                    .map(|(field, value)| (field.to_owned(), value))
                    .collect();
                event.actor().as_str().clone_into(&mut self.actor);
                self.at = iso(instant_of(event.at()));
            }
            None => envelope.name().clone_into(&mut self.kind),
        }
    }

    /// The row as the page reads it. A row the replica holds as a husk
    /// (SPEC §3), whose bytes do not hash to its name, says `husk: true`;
    /// every other row has no `husk` field, so a store without husks
    /// answers as it did before husks.
    fn json(&self, form: Form) -> Value {
        let mut fields = vec![
            ("hash", json!(self.hash)),
            ("computed", json!(self.computed)),
            ("hashOk", json!(self.hash_ok())),
        ];
        match form {
            Form::Husk => fields.push(("husk", json!(true))),
            Form::Whole => {}
        }
        fields.extend(vec![
            ("reachable", json!(self.reachable)),
            ("depth", json!(self.depth)),
            ("kind", json!(self.kind)),
        ]);
        fields.extend(
            self.key
                .iter()
                .map(|(field, value)| (field.as_str(), value.clone())),
        );
        fields.extend(vec![
            ("actor", json!(self.actor)),
            ("at", json!(self.at)),
            ("problem", json!(self.problem)),
        ]);
        object(fields)
    }
}

/// Each field that names the entity `key`, under its name, with its value.
fn keyed<'s, E: Json>(schema: &'s E::Vocabulary, key: &E::Key) -> Vec<(&'s str, Value)> {
    E::fields_of(schema, key)
        .into_iter()
        .zip(E::key_values(key))
        .collect()
}

/// §3's `verify`, for the set of objects a browser was handed.
///
/// The objects are read as one [`prodrome::dag::Dag`], and the answer's `tips`
/// are its tips: nobody has to tell a replica where its heads are.
///
/// The findings are the `Dag`'s, less the ones about a DIRECTORY, which a set
/// in memory has none of. A page's own wording stands where it had one: an
/// object whose bytes do not hash to its name, and a parent that was not sent.
/// The walk from the tips gives each row its depth, and what it does not
/// reach (only an object that is not one, or one caught in a cycle) is said.
pub fn verify<E: Json>(replica: &Replica<E>) -> Result<String, Refusal> {
    let dag = &replica.prints;
    let mut problems: Vec<String> = Vec::new();
    let mut rows: Vec<Row> = Vec::new();
    let mut index: BTreeMap<String, usize> = BTreeMap::new();
    for sent in &replica.sent {
        if sent.twice {
            problems.push(format!("object {} was sent twice", sent.hash));
            continue;
        }
        index.insert(sent.hash.clone(), rows.len());
        let mut row = Row::blank::<E>(&replica.schema, sent.hash.clone(), sent.computed.clone());
        if !sent.named {
            row.problem = row.tampered();
            problems.push(format!("object {} {}", sent.hash, row.problem));
        }
        rows.push(row);
    }
    for (name, object) in dag.objects() {
        rows[index[name.to_hex().as_str()]].describe(&replica.schema, object);
    }
    for finding in dag.verify(&Everything) {
        match finding {
            Finding::Unread { name, why } => {
                let row = &mut rows[index[name.to_hex().as_str()]];
                row.problem = match why {
                    Unread::Tampered(_) => row.tampered(),
                    _ => unread(&name, &why),
                };
                problems.push(format!("object {} {}", name.to_hex(), row.problem));
            }
            Finding::Broken { at, why: None } => problems.push(format!(
                "object {} is named as a parent but was not sent",
                at.to_hex()
            )),
            Finding::Broken { .. } => {}
            other => problems.push(other.to_string()),
        }
    }

    let tips: Vec<String> = dag.tips().into_iter().map(|tip| tip.to_hex()).collect();
    // Breadth first from every tip at once, so `depth` is the distance from
    // the nearest tip and the order stays tips-first the way the page reads
    // it.
    let mut order: Vec<usize> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut queue: Vec<(String, usize)> = tips.iter().map(|name| (name.clone(), 0)).collect();
    let mut cursor = 0;
    while cursor < queue.len() {
        let (name, depth) = queue[cursor].clone();
        cursor += 1;
        let Some(at) = index.get(&name).copied().filter(|_| seen.insert(name)) else {
            continue;
        };
        rows[at].reachable = true;
        rows[at].depth = Some(depth);
        order.push(at);
        for parent in rows[at].parents.clone() {
            queue.push((parent.to_hex(), depth + 1));
        }
    }

    // A genesis object says so itself: an object that did not parse names no
    // parents either, and calling that a beginning would turn a tampered tip
    // into a clean chain of one. A change with no deps is no beginning.
    let genesis: Vec<String> = order
        .iter()
        .filter(|at| rows[**at].root && rows[**at].problem.is_empty())
        .map(|at| rows[*at].hash.clone())
        .collect();
    if genesis.is_empty() && problems.is_empty() && !rows.is_empty() {
        problems.push(
            "the walk ended without reaching a genesis object (an object with no parents)"
                .to_owned(),
        );
    }

    let linearisation: Vec<String> = dag
        .linearise()
        .unwrap_or_default()
        .iter()
        .map(|name| name.to_hex())
        .collect();

    let orphans: Vec<usize> = (0..rows.len()).filter(|at| !rows[*at].reachable).collect();
    for at in &orphans {
        problems.push(format!(
            "object {} is not reachable from any head",
            rows[*at].hash
        ));
        if rows[*at].problem.is_empty() {
            rows[*at].problem = "not reachable from any head by its parents".to_owned();
        }
    }

    let listed: Vec<usize> = order.iter().copied().chain(orphans).collect();
    let verified = listed.iter().filter(|at| rows[**at].hash_ok()).count();
    printed(&object(vec![
        ("tips", strings(tips)),
        (
            "objects",
            Value::Array(
                listed
                    .iter()
                    .map(|at| {
                        let row = &rows[*at];
                        let form =
                            Hash::new(row.hash.clone()).map_or(Form::Whole, |name| dag.form(&name));
                        row.json(form)
                    })
                    .collect(),
            ),
        ),
        ("walked", Value::from(order.len())),
        ("verified", Value::from(verified)),
        ("genesis", strings(genesis)),
        ("ok", Value::Bool(problems.is_empty())),
        ("problems", strings(problems)),
        ("linearisation", strings(linearisation)),
    ]))
}

// --- §3: where a replica stands ------------------------------------------------

/// Why the print under `name` is not an object, as a page words it.
fn unread(name: &Hash, why: &Unread) -> String {
    match why {
        Unread::Tampered(computed) => format!(
            "does not hash to its own name (tampered/corrupt): its bytes hash to {}",
            computed.to_hex()
        ),
        _ => format!("failed to parse: {}", why.refusal(name)),
    }
}

/// Why `name` is no object of the history, as a page words it.
fn absent(name: &Hash, why: &Absent) -> String {
    match why {
        Absent::NotHeld => "not held".to_owned(),
        Absent::Unread(why) => unread(name, why),
        Absent::Refused(words) => format!("was refused by the remote: {words}"),
    }
}

fn names<'n>(names: impl IntoIterator<Item = &'n Hash>) -> Value {
    strings(names.into_iter().map(|name| name.to_hex()))
}

/// The objects' TIPS, those no object names as a parent, and each prodrome's
/// HEADS, its own tips, by the name of its genesis (a legacy store's by its
/// least root): the history's, beside what it leaves out.
pub fn tips<E: Schema>(replica: &Replica<E>) -> Result<String, Refusal> {
    let read = replica.read()?;
    let dag = read.dag;
    let heads = dag
        .geneses()
        .into_iter()
        .map(|genesis| {
            let heads = names(&dag.tips_in(&dag.key(&genesis)));
            (genesis.to_hex(), heads)
        })
        .collect();
    read.answer(vec![
        ("tips", names(&dag.tips())),
        ("heads", Value::Object(heads)),
    ])
}

/// What this replica tells a side that lists `theirs` (a JSON array of
/// names), as [`Dag::lack`] computes it from the history: `hold`,
/// `unsendable`, and `since`, the objects that the other side lacks, each
/// `{hash, text}`, in causal order. A name that the history does not hold
/// is passed over.
///
/// # Errors
///
/// Objects with no honest reading; `theirs` that is not a list of names.
pub fn since<E: Schema>(replica: &Replica<E>, theirs: &str) -> Result<String, Refusal> {
    let read = replica.read()?;
    let theirs = parse_names("theirs", theirs)?;
    let lack = read.dag.lack(&theirs).map_err(|e| e.to_string())?;
    let objects = lack
        .objects
        .iter()
        .map(|name| {
            replica
                .print(name)
                .map(|text| json!({ "hash": name.to_hex(), "text": text }))
        })
        .collect::<Result<Vec<_>, _>>()?;
    read.answer(vec![
        ("hold", names(&lack.hold)),
        ("unsendable", names(&lack.unsendable)),
        ("since", Value::Array(objects)),
    ])
}

// --- §6: the registers, read ---------------------------------------------------

/// Every entity's registers, read: each register [`Schema::registers`] names,
/// as its READING (design §3), the writes whose values are maximal under its
/// type's order, each `{hash, value}`. One is a value; more is a conflict;
/// none is unwritten. A schema with no valuation is read whole by this.
///
/// At `at` (ISO, or `null` for every write the objects hold) and under
/// `untrusted`, a list of actor names read as the reference policy (§5), or
/// `{untrusted, roots}`, that policy held to the actors' keys under the root
/// keys `roots` ([`wire::WirePolicy`]); so for every reading below. Per
/// entity in (genesis, key) order: `genesis` is the prodrome's, `null` for a
/// legacy one, and the entity's key is under the schema's [`Json::key_fields`].
pub fn readings<E: Json>(
    replica: &Replica<E>,
    at: Option<String>,
    untrusted: &str,
) -> Result<String, Refusal> {
    let read = replica.read()?;
    let nodes = read.nodes;
    let policy = parse_policy(untrusted, read.dag)?;
    let at = parse_moment("at", at)?;
    let state = prodrome::registers::fold(nodes);
    let mut rows = Vec::new();
    for (genesis, prodrome) in state.prodromes() {
        for (key, stream) in prodrome {
            let registers = prodrome::fold::read(stream, at, &policy);
            // The registers that the entity's schema gives it, and those
            // that its writes made, such as a todo's entry registers.
            let held: BTreeSet<E::Register> = E::registers_of(&replica.schema, key)
                .into_iter()
                .chain(registers.registers())
                .collect();
            let readings = held
                .into_iter()
                .map(|register| {
                    let reading = registers
                        .reading(register)
                        .into_iter()
                        .map(|stamp| {
                            json!({
                                "hash": stamp.name.to_hex(),
                                "value": stamp.event.value(register),
                            })
                        })
                        .collect();
                    (
                        E::register(&replica.schema, register).into_owned(),
                        Value::Array(reading),
                    )
                })
                .collect();
            rows.push(object(
                vec![("genesis", json!(genesis.map(Hash::to_hex)))]
                    .into_iter()
                    .chain(keyed::<E>(&replica.schema, key))
                    .chain([("registers", Value::Object(readings))])
                    .collect::<Vec<_>>(),
            ));
        }
    }
    read.answer(vec![("readings", Value::Array(rows))])
}

// --- §6.7 and §7: a schema's price -----------------------------------------------

/// The moment a reading of prices is taken at: `at` (ISO), or `None` for the
/// latest instant the objects stamp ([`Read::moment`]).
fn moment<E: Schema>(read: &Read<'_, E>, at: Option<String>) -> Result<Datetime, Refusal> {
    read.moment(parse_moment("at", at)?)
}

fn json_entry<E: RowJson>(
    schema: &E::Vocabulary,
    entry: &Entry<E>,
    words: &Words<'_>,
    at: Instant,
) -> Value {
    let head: Vec<(&str, Value)> =
        std::iter::once(("genesis", json!(entry.genesis.map(Hash::to_hex))))
            .chain(keyed::<E>(schema, &entry.key))
            .collect();
    object(
        head.into_iter()
            .chain([
                ("reading", E::reading_json(&entry.reading)),
                (
                    "claim",
                    entry.claim.as_ref().map_or(Value::Null, E::reading_json),
                ),
                ("unconfirmed", json!(entry.confidence.is_provisional())),
                (
                    "value",
                    match entry.value() {
                        Ok(Some(value)) => json!(value),
                        Ok(None) => json!("absent"),
                        Err(_) => Value::Null,
                    },
                ),
                (
                    "unlinked",
                    json!(entry.unlinked().map(|unlinked| unlinked.to_string())),
                ),
                (
                    "loop",
                    entry.looped().map_or(Value::Null, prodrome_wire::json_path),
                ),
                (
                    "conflicts",
                    Value::Object(
                        entry
                            .conflicts
                            .iter()
                            .map(|(register, writes)| {
                                (E::register(schema, *register).into_owned(), names(writes))
                            })
                            .collect(),
                    ),
                ),
                ("spec", json!(print_term(entry.spec()))),
                ("stream", names(&entry.stream)),
                ("begun", json!(iso(instant_of(entry.begun)))),
            ])
            .chain(prodrome_wire::json_calls(entry, words, at))
            .collect(),
    )
}

/// §6.7: every entity the objects mention, as the folds see it at `at` under
/// `untrusted`, in §6.7's list order (most urgent first, then every row with
/// no number, each by genesis and key). A row is its entity's confirmed
/// reading, the claimed one where it disputes it, whether it is provisional,
/// its price (`value` a number, `"absent"` for `∅`, `null` where it does not
/// link and `unlinked` says why), its conflicts by register, its function as
/// its §2 print, and its stream.
///
/// The rows are the entities of the side [`Sided::Side`], and a call in a
/// function calls the bodies of its own prodrome ([`Sided::sides`]). A row
/// whose call does not expand does not link, and `unlinked` gives the
/// finding (`definition not held: <hash>`, a call that does not fit its
/// body, or one that costs more than the limit). Each row adds the keys
/// of [`prodrome_wire::json_calls`], which name its calls by the names of
/// its prodrome, and the answer adds `definitions`
/// ([`prodrome_wire::json_definitions`]), as the command line's
/// `list --json` does.
pub fn entries<E>(
    replica: &SideReplica<E>,
    at: Option<String>,
    untrusted: &str,
) -> Result<String, Refusal>
where
    E: Sided<Side: RowJson + History + Bind>,
{
    let (read, (nodes, bodies)) = replica.read()?;
    let policy = parse_policy(untrusted, read.dag)?;
    let moment = moment(&read, at)?;
    let names = E::names(read.nodes, &policy);
    let prodrome::view::Read {
        set,
        entries: mut rows,
    } = prodrome::view::read_with(
        nodes,
        bodies,
        moment,
        &policy,
        &prodrome::fpl::Stores::new(),
    )
    .map_err(|e| e.to_string())?;
    rows.sort_by(list_order);
    let schema = E::side_vocabulary(&replica.replica.schema);
    let entries = rows
        .iter()
        .map(|entry| {
            let home = prodrome_of(entry.genesis.as_ref());
            let named = names.of(&home);
            json_entry(
                schema,
                entry,
                &Words::of(&set, home, named),
                instant_of(moment),
            )
        })
        .collect();
    read.answer(vec![
        ("at", Value::String(iso(instant_of(moment)))),
        ("entries", Value::Array(entries)),
        ("definitions", prodrome_wire::json_definitions(&names)),
    ])
}

/// §6.1 and §6.4, per prodrome: the environment FPL's terms read at `at`
/// under `untrusted`, and every entity's fulfillment function (`absent`
/// where it has none), in `json.rs`'s term shape: what `link`,
/// `fulfillment`, `explain` and `series_knots` take, so a page draws a price
/// without a second reading of it.
///
/// A function holds its calls as they are stored. A prodrome that holds a
/// `Defined` adds `bodies`: the §2 print of the body of each `Defined` of
/// the prodrome, of every name and every writer, by hash (SPEC §7.5, "The
/// bodies of a prodrome"). `link_nodes` reads them, so that a call links
/// to its expansion. A prodrome that holds none has no key `bodies`.
pub fn prices<E>(
    replica: &SideReplica<E>,
    at: Option<String>,
    untrusted: &str,
) -> Result<String, Refusal>
where
    E: Sided<Side: History + Bind>,
{
    let (read, (nodes, bodies)) = replica.read()?;
    let policy = parse_policy(untrusted, read.dag)?;
    let now = instant_of(moment(&read, at)?);
    read.answer(vec![
        ("at", Value::String(iso(now))),
        (
            "prices",
            Value::Array(members(nodes, bodies, now, &policy)?),
        ),
    ])
}

/// The members of [`prices`]: for each prodrome of `nodes`, its genesis,
/// its environment and every entity's function at `now` under `policy`, and
/// the bodies of its `Defined`s where it holds one.
fn members<E: History + Bind>(
    nodes: &[Node<E>],
    bodies: &prodrome::fpl::Library,
    now: Instant,
    policy: &impl prodrome::policy::Policy<E>,
) -> Result<Vec<Value>, Refusal> {
    let state = prodrome::registers::fold(nodes);
    let mut prices = Vec::new();
    for (genesis, prodrome) in state.prodromes() {
        let functions = prodrome::fold::flatten(prodrome, now, policy).map_err(|e| e.0)?;
        let functions = prodrome::fold::link_specs(&functions, prodrome.keys())
            .into_iter()
            .map(|(key, term)| (key, json::to_json(&term)))
            .collect();
        let mut member = vec![
            ("genesis", json!(genesis.map(Hash::to_hex))),
            ("env", json_env(&prodrome::fold::env(prodrome, now, policy))),
            ("functions", Value::Object(functions)),
        ];
        if let Some(held) = bodies.get(&prodrome_of(genesis.as_ref())) {
            member.push(("bodies", strings(held.iter().map(print_body))));
        }
        prices.push(object(member));
    }
    Ok(prices)
}

/// §7, per prodrome: when each entity's price, read through `observation`
/// ([`wire::parse_observation`]), next changes after `at` under `untrusted`:
/// `{at, changes: [{genesis, next: {<key>: {at, exact}}}]}`, a row's `at`
/// `null` for never ([`wire::json_next_change`]). The price is the one
/// `entries` shows: the link of the entity's node in the set of the
/// replica's prodromes, under the environment at `at`
/// ([`prodrome::observe::linked_next_change`]). A change is a change of the
/// value that the observation sees, or a change between a value and "does
/// not link". A page redraws a row at its `at` and not on a ticking clock.
///
/// # Errors
///
/// What `prices` refuses, and an observation [`wire::parse_observation`]
/// refuses.
pub fn next_changes<E>(
    replica: &SideReplica<E>,
    at: Option<String>,
    untrusted: &str,
    observation: &str,
) -> Result<String, Refusal>
where
    E: Sided<Side: History + Bind>,
{
    let (read, (nodes, bodies)) = replica.read()?;
    let policy = parse_policy(untrusted, read.dag)?;
    let observation = parse_observation(observation)?;
    let now = instant_of(moment(&read, at)?);
    let state = prodrome::registers::fold(nodes);
    let stores = prodrome::fold::stores(&state, bodies, now, &policy).map_err(|e| e.0)?;
    let mut links = prodrome::fpl::Links::new(&stores);
    let mut changes = Vec::new();
    for (genesis, prodrome) in state.prodromes() {
        let home = prodrome::fold::prodrome_of(genesis.as_ref());
        let env = prodrome::fold::env(prodrome, now, &policy);
        let next = prodrome
            .keys()
            .map(|key| {
                let node = prodrome::fpl::Node::new(home.clone(), key.as_ref());
                let linked = links.link(&node);
                let next = json_next_change(prodrome::observe::linked_next_change(
                    &linked,
                    now,
                    &env,
                    observation,
                ));
                (key.as_ref().to_owned(), next)
            })
            .collect();
        changes.push(object(vec![
            ("genesis", json!(genesis.map(Hash::to_hex))),
            ("next", Value::Object(next)),
        ]));
    }
    read.answer(vec![
        ("at", Value::String(iso(now))),
        ("changes", Value::Array(changes)),
    ])
}
