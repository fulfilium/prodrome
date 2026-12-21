# Catalogue of the public items of the Prodrome library

This file is generated. Do not edit it. To write it again, run
`python3 scripts/catalogue.py`. A flake check fails when it is stale.

A line is `signature // first line of the documentation`. A line under an
`impl` line is an associated item of that type. The facade crate `prodrome`
re-exports the modules of the other crates under the same names, for example
`prodrome::store` is the module `store` of `prodrome-store`. Before you write
a type or a function, look here for one that does the job.

## prodrome-core

Re-exports from prodrome_dag: answers, dag, policy, registers, sign
Re-exports from prodrome_data: change, genesis, literal, text_literal, topo, word_literal
Re-exports from prodrome_declared: declared
Re-exports from prodrome_digest: digest
Re-exports from prodrome_fpl: breaks, chain, fpl, observe, plan
Re-exports from prodrome_memo: memo
Re-exports from prodrome_nest: nest
Re-exports from prodrome_reading: context, fold, groups, join, link, names, schema, sides, todo, view, waits, words
Re-exports from prodrome_slot: slot
Re-exports from prodrome_store: rewrite, snapshot, store
Re-exports from prodrome_tags: tags
Re-exports from prodrome_term: definitions, schedule, term, word
Re-exports from prodrome_todo: composed, event, group, payload, reference

## prodrome-dag

Re-exports from prodrome_data in fold: fold::*
Re-exports from prodrome_data in policy: policy::*
Re-exports from prodrome_data in registers: Stamp
Re-exports from prodrome_data in sign: sign::*

### answers
struct Question { function, arguments } // A question
struct Asked { question, heads } // The key of an answer
struct Answer<V> { heads, value } // A value and the tips of the history…
struct Answers<V> // A table of answers
  impl<V: Clone + Eq> Answers<V>
    fn new() -> Self
    fn insert(&mut self, asked: &Asked, value: V) -> Result<(), Finding>
    fn get(&mut self, asked: &Asked) -> Lookup<V>
    fn newest<E>(&mut self, dag: &Dag<E>, question: &Question) -> Vec<Answer<V>>

### dag
struct Dag<E> // A set of named prints read at the…
  fn husks(&self) -> &BTreeSet<Hash>
  fn form(&self, name: &Hash) -> Form
  fn refuse(&mut self, refused: BTreeMap<Hash, String>)
  fn groups(&self) -> &BTreeSet<Group>
  fn interior(&self) -> Dag<E>
  fn whole(&self) -> Result<&Dag<E>, ProdromeError>
  fn tips(&self) -> BTreeSet<Hash>
  fn heads(&self) -> Heads
  fn closure(&self, seeds: impl IntoIterator<Item = Hash>) -> BTreeSet<Hash>
  fn above(&self, seeds: impl IntoIterator<Item = Hash>) -> BTreeSet<Hash>
  fn excluded(&self) -> Vec<Excluded>
  fn linearise(&self) -> Result<&[Hash], ProdromeError>
  fn reach(&self) -> Result<Reach<'_>, ProdromeError>
  fn geneses(&self) -> BTreeSet<Hash>
  fn key(&self, genesis: &Hash) -> Genesis
  fn genesis_of(&self, name: &Hash) -> Option<Hash>
  fn tips_in(&self, prodrome: &Genesis) -> BTreeSet<Hash>
  impl<E: Schema> Dag<E>
    fn from_prints(schema: &E::Vocabulary, prints: impl IntoIterator<Item = (Hash, Result<Vec<u8>, ProdromeError>)>, sender: Sender) -> Dag<E>
    fn nodes(&self) -> Result<Vec<Node<E>>, ProdromeError>
    fn verify(&self, policy: &impl Policy<E>) -> Vec<Finding>
fn decode<E: Schema>(schema: &E::Vocabulary, name: &Hash, bytes: &[u8], sender: Sender) -> Result<Stored<E>, Unread> // Rehashes a stored print against its…
fn read_print<T>(name: &Hash, bytes: &[u8], parse: impl FnOnce(&str) -> Result<T, ProdromeError>, husk: impl FnOnce(&Other<'_>) -> Option<T>) -> Result<T, Unread> // Reads the print `bytes` that is…
enum Absent { NotHeld, Unread, Refused } // Why a name is no object of a history
struct Excluded { name, why, resting } // A name that the history of a set of…
enum Finding { Io, Unread, Uncanonical, Garbage, Leftover, Quarantined, Unignored, Broken, Cycle, Dated, Stranger, Crossing, Foreign, Redundant, Incomplete, Forged, Unsigned, Below, Unmet, StaleHeads, Manifest, Unlisted, Unheld } // One result of `verify` about a…
  fn short(&self) -> Short<'_>
  fn object(&self) -> Option<&Hash>
struct Short<'f>(_) // A finding printed as its kind and…
enum Unread { Io, Tampered, NotText, Unparsed } // Why a named print is not an object
  fn refusal(&self, name: &Hash) -> ProdromeError
enum Frontier { Heads, Lacks } // What an entity's held objects say…
struct Group // The names of two or more objects…
  fn new(members: BTreeSet<Hash>) -> Result<Group, ProdromeError>
  fn members(&self) -> &BTreeSet<Hash>
  fn print(&self) -> String
  fn name(&self) -> Hash
  fn read(name: &Hash, bytes: &[u8]) -> Result<Group, ProdromeError>
struct Heads // The tips of a history and the count…
  fn tips(&self) -> &BTreeSet<Hash>
  fn count(&self) -> usize
  fn print(&self) -> String
  fn parse(text: &str) -> Result<Heads, ProdromeError>
struct Reach<'d> // A set of objects of one DAG, held…
  fn len(&self) -> usize
  fn is_empty(&self) -> bool
  fn contains(&self, name: &Hash) -> bool
  fn iter(&self) -> impl Iterator<Item = &'d Hash> + '_
enum Unmet { Unheld, Mistyped } // Why the history does not meet a…
  fn explain(&self, field: &str, named: &Hash) -> String
struct Rests<K> // The objects held, each with its…
  impl<K: Ord + Clone> Rests<K>
    fn new() -> Rests<K>
    fn hold(&mut self, entity: K, name: Hash, rests_on: impl IntoIterator<Item = Hash>)
    fn forget(&mut self, name: &Hash)
    fn frontier(&self, entity: &K) -> Frontier
    fn tips(&self) -> BTreeSet<Hash>
    fn awaited(&self, name: &Hash) -> bool

### fold
fn read<'a, E: Schema>(stream: &'a [Stamp<E>], at: Option<Instant>, policy: &impl Policy<E>) -> E::Registers<'a> // An entity's registers at `at`…

### policy
trait Policy<E: Schema> // A deployment's answer to SPEC §5
  fn standing(&self, object: &Hash, event: &E) -> Standing
  fn confirms(&self, object: &Hash, event: &E) -> bool
  fn limit(&self) -> u128
  fn at(&self, history: &Dag<E>) -> Option<Self>
struct Proven<P> // The policy that requires signatures…
  fn new<E: Schema>(policy: P, roots: impl IntoIterator<Item = PublicKey>, history: &Dag<E>) -> Proven<P>
  fn proof(&self) -> &Proof

### registers
struct Folded<E: Schema> // The state the fold carries,…
  impl<E: Schema> Folded<E>
    fn local(&self) -> bool
    fn descends(&self, later: &Hash, earlier: &Hash) -> bool
    fn stream(&self, genesis: &Genesis, key: &E::Key) -> &[Stamp<E>]
    fn entities(&self) -> impl Iterator<Item = (&E::Key, &[Stamp<E>])>
    fn insert(&mut self, node: &Node<E>) -> Result<(), Elsewhere>
struct Elsewhere // The refusal of `Folded::insert`
type Genesis = Option<Hash> // Which prodrome
type Prodrome<E> = BTreeMap<<E as Schema>::Key, Vec<Stamp<E>>> // One prodrome's entities, each with…
struct Node<E> // What the fold reads of a stored…
  fn genesis(&self) -> &Genesis
  fn into_event(self) -> Option<Arc<E>>
  impl<A, B> Node<Both<A, B>> where A: Schema<Vocabulary: Listed>, B: Schema<Vocabulary: Listed>,
    fn left(nodes: Vec<Self>) -> Vec<Node<A>>
    fn right(nodes: Vec<Self>) -> Vec<Node<B>>
fn extend<E: Schema>(state: &Folded<E>, nodes: &[Node<E>]) -> Folded<E> // Applies `nodes`, parents first, to…
fn since<'a, E: Schema>(state: &Folded<E>, nodes: &'a [Node<E>]) -> Vec<&'a Node<E>> // The nodes `state` has not folded…
fn deps_for<E: Schema>(state: &Folded<E>, genesis: &Genesis, event: &E) -> Result<Vec<Hash>, ProdromeError> // The deps of a change
fn heads<E: Schema>(stream: &[Stamp<E>]) -> Vec<Hash> // The writes of one entity's stream…

### sign
struct Secret(_) // A signing key of a device
  fn new(seed: &str) -> Result<Secret, ProdromeError>
  fn sign(&self, object: &Hash) -> Signed
  fn sign_whole<E>(&self, dag: &Dag<E>, object: &Hash) -> Result<Signed, ProdromeError>
enum Registrar { Anyone, Roots } // Which `KeyAdded` and `KeyRevoked`…
enum Proved { Proven, Vouched, Unsigned } // The answer of a `Proof` for one…
struct Proof // The objects of a history that…
  fn of<E: Schema>(dag: &Dag<E>, registrar: &Registrar) -> Proof
  fn through<E: Schema>(dag: &Dag<E>, registrar: &Registrar, checks: &Checks) -> Proof
  fn standing(&self, object: &Hash) -> Proved
  fn proves(&self, object: &Hash) -> bool
  fn keyed(&self, genesis: &Genesis, actor: &Actor) -> bool
struct Checks(_) // A bounded table of the results of…
  fn new(capacity: usize) -> Checks
  fn verifies(&self, signed: &Signed) -> bool

## prodrome-data

Re-exports from prodrome_derive in literal::codec: Literal

### (root)
text_literal! // Implements `Literal` for each type…
word_literal! // Implements `Literal` for each type…
headed_constructors! // Builds the table of the…

### change
struct Change<E> { genesis, deps, event } // `Change(genesis, deps, event)`

### event
struct Hash // An object's name
  fn new(text: impl Into<String>) -> Result<Hash, ProdromeError>
  fn of_digest(digest: [u8; 32]) -> Hash
  fn to_digest(self) -> [u8; 32]
  fn to_hex(self) -> String
enum Envelope<E> { Sealed, Woven, Genesis, Change, Snapshot, Signed, KeyAdded, KeyRevoked } // The stored object (SPEC §3), which…
  fn shared_event(&self) -> Option<&Arc<E>>
  fn genesis(&self) -> Option<&Hash>
  impl<E: Schema> Envelope<E>
    fn from_value(schema: &E::Vocabulary, value: Value) -> Result<Envelope<E>, ProdromeError>
fn parents_of<E>(envelope: &Envelope<E>) -> Vec<Hash> // The names that an object rests on,…
fn mk_woven<E: Schema>(parents: Vec<Hash>, event: Option<E>) -> Result<Envelope<E>, ProdromeError> // Refuses fewer than two parents (one…
const ENVELOPE_SIGNATURES: &[(&str, &[&str])] // The envelope constructors and their…
struct EventVocabulary<'v, E: Schema> // The vocabulary that a stored object…
fn canonical<E: Schema>(event: &E) -> String // A fold sorts by this print to break…
fn event_id<E: Schema>(event: &E) -> Hash // The name of an event apart from the…
fn canonical_envelope<E: Schema>(envelope: &Envelope<E>) -> String // The object's bytes, whose sha256 is…
fn seal_hash<E: Schema>(envelope: &Envelope<E>) -> Hash // The name of an object at append time
fn parse_envelope<E: Schema>(schema: &E::Vocabulary, text: &str) -> Result<Envelope<E>, ProdromeError> // Parses one stored object through…
fn parse_event<E: Schema>(schema: &E::Vocabulary, text: &str) -> Result<E, ProdromeError> // The inverse of `canonical`, through…
struct Lifecycle { todo, at, actor, note } // The fields of `Completed`,…

### fold
struct Climb<'a, E: Schema> // One inflationary register
  impl<'a, E: Schema> Climb<'a, E>
    fn join_by<V: Inflationary>(&mut self, stamp: &'a Stamp<E>, value: impl Fn(&'a Stamp<E>) -> V)
    fn grows<'s, R>(&'s self, event: &'s E) -> Result<(), ProdromeError>
    fn climbed_by<V: Inflationary>(&self, earlier: &Self, value: impl Fn(&'a Stamp<E>) -> V) -> Result<(), ProdromeError>
    fn climbed<R>(&self, earlier: &Self) -> Result<(), ProdromeError>
struct Frontier<'a, E: Schema>(_) // The writes to one register that no…
  impl<'a, E: Schema> Frontier<'a, E>
    fn read<V: Order>(&self, value: impl Fn(&'a Stamp<E>) -> V) -> Vec<&'a Stamp<E>>
    fn candidates(&self) -> Vec<&'a Stamp<E>>
fn grows<'v, V: Inflationary + 'v>(superseded: impl IntoIterator<Item = &'v V>, value: &V) -> Result<(), ProdromeError> // The refusal of an append
fn maximal<T: Copy, V: Order>(items: &[T], value: impl Fn(T) -> V) -> Vec<T> // The items whose values are maximal,…
struct Discrete<T>(T) // The default order
trait Inflationary: Order // A register type's declaration that…
trait Order // A partial order on a register's…
struct Total<T>(T) // A total order
trait Product<'a>: Default + Clone + Debug + PartialEq // An entity's registers
  fn of(key: &<Self::Schema as Schema>::Key) -> Self
  fn of_stream(stream: &'a [Stamp<Self::Schema>]) -> Self
  fn of_writes(stream: &'a [Stamp<Self::Schema>], writes: impl IntoIterator<Item = &'a Stamp<Self::Schema>>) -> Self
  fn registers(&self) -> Vec<<Self::Schema as Schema>::Register>
  fn join(&mut self, stamp: &'a Stamp<Self::Schema>)
  fn join_to(&mut self, register: <Self::Schema as Schema>::Register, stamp: &'a Stamp<Self::Schema>)
  fn reading(&self, register: <Self::Schema as Schema>::Register) -> Vec<&'a Stamp<Self::Schema>>
  fn readings(&self, registers: &[<Self::Schema as Schema>::Register]) -> Vec<&'a Stamp<Self::Schema>>
  fn grows(&self, event: &Self::Schema) -> Result<(), ProdromeError>
  fn climbed(&self, earlier: &Self) -> Result<(), ProdromeError>
  fn climbing(&self) -> Vec<<Self::Schema as Schema>::Register>
  fn conflicts(&self) -> BTreeMap<<Self::Schema as Schema>::Register, Vec<Hash>>
type GrowSet<T> = BTreeSet<T> // A grow-only set, joined by union
trait Register: Default // A join-semilattice
trait RegisterType<E: Schema> // One register's type in a schema
  fn value(event: &E) -> Option<Self::Value<'_>>

### fold::sole
trait Sole: RegisterType<Self::Schema> + Sized + 'static // The type of the one register of…
  type Held<'a>: Hold<'a, Self>
trait Hold<'a, R: Sole>: Default + Clone + Debug + PartialEq // How `One` holds the register of the…
  fn join(&mut self, stamp: &'a Stamp<R::Schema>)
  fn grows(&self, event: &R::Schema) -> Result<(), ProdromeError>
  fn climbed(&self, earlier: &Self) -> Result<(), ProdromeError>
  fn climbing(&self) -> Vec<Only>
struct One<'a, R: Sole>(_) // The registers of one entity at the…
struct Whole<E>(_) // The register type whose value is…
struct Bodies<B>(_) // The register type whose value is…

### genesis
struct Genesis { label, nonce } // `Genesis(label, nonce)`

### husk
trait Husking: Schema // A schema whose events hold sealed…
  type Seal: Ord
  type Husks: Vocabulary + Default
  fn drop_sealed(&self) -> Option<Self>
  fn read_dropped(value: Value) -> Result<Self, ProdromeError>
  fn sealed_under(&self) -> impl Iterator<Item = &Self::Seal>
struct Husk<E>(_) // An event with every sealed part…
  impl<E: Husking> Husk<E>
    fn of(event: &E) -> Option<Self>
    fn read(text: &str) -> Result<Self, NotAHusk>
    fn opens(&self, live: impl Fn(&E::Seal) -> bool) -> bool
struct HuskObject<E> // The whole's `Change` with its event…
  impl<E: Husking> HuskObject<E>
    fn of(change: &Change<E>) -> Option<Self>
    fn read(name: &Hash, text: &str) -> Result<Self, NotAHusk>
    fn of_other(other: &Other<'_>) -> Result<Self, NotAHusk>
  fn object(&self) -> &Envelope<E>
enum Form { Whole, Husk } // Which print an object was read from
enum Stored<E> { Whole, Husk } // What a name holds
enum Hashed<'t> { Whole, Other } // A print hashed once against its name
struct Other<'t> // A print that does not hash to its…
enum Sender { Stranger, Keeper } // Whose word a receipt takes for a…

### instant
type Instant = NaiveDateTime // A naive local time
struct FplError(String) // A refusal of malformed text
fn instant_of(at: Datetime) -> Instant // The grammar's `datetime` as an…
fn datetime_of(t: Instant) -> Result<Datetime, ProdromeError> // The inverse of `instant_of`
fn iso(t: Instant) -> String // The text of Python's…
fn parse_iso(s: &str) -> Result<Instant, FplError> // The inverse of `iso`

### level
struct Level(_) // A number in `[0, 1]`
  const ONE: Level
  fn new(value: f64) -> Result<Level, FplError>
  fn get(self) -> f64
struct Likelihood(_) // A number in `(0, 1]`
  const CERTAIN: Likelihood
  fn new(value: f64) -> Result<Likelihood, FplError>
  fn get(self) -> f64

### literal
enum ProdromeError { Parse, Invalid, Store, Io } // Every refusal in the core
  fn within(self, context: &dyn std::fmt::Display) -> Self
struct Int // An integer
  fn new(negative: bool, digits: &str) -> Result<Int, ProdromeError>
  fn as_i64(&self) -> Option<i64>
struct Finite(_) // A finite float (SPEC §2)
  const ONE: Finite
struct Datetime // A naive local datetime, with no…
  fn new(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32, microsecond: u32) -> Result<Datetime, ProdromeError>
  fn isoformat(self) -> String
struct Timedelta // A duration, normalised as CPython…
  fn new(days: i64, seconds: i64, microseconds: i64, milliseconds: i64, minutes: i64, hours: i64, weeks: i64) -> Result<Timedelta, ProdromeError>
struct Call { name, fields } // A constructor call, with its fields…
  fn take(&mut self, name: &str) -> Option<Value>
enum Value { None, Bool, Int, Float, Str, Datetime, Timedelta, Tuple, Call } // One expression of the grammar (SPEC…
enum Signature<'a> { Fields, Owned, AnyKeywords } // What a constructor name admits
trait Vocabulary // The closed set of constructor names…
struct Table(&'static [codec::Constructor]) // A vocabulary over a static table
  fn find(&self, name: &str) -> Option<Signature<'static>>
struct Open // Admits any constructor name in…
fn print_literal(value: &Value) -> String // The canonical print (SPEC §2)
fn print_str(text: &str) -> String // CPython's `repr(str)` (SPEC §2)
const MAX_DEPTH: usize // How deep a literal may nest before…
fn parse_literal(text: &str, vocabulary: &dyn Vocabulary) -> Result<Value, ProdromeError> // Parses exactly the grammar of SPEC…
fn nesting(value: &Value) -> usize // The nesting of the print of `value`
fn readable(value: &Value) -> Result<&Value, ProdromeError> // `value`, where the parser reads its…

### literal::codec
type Constructor = (&'static str, &'static [&'static str]) // A constructor's name and its fields…
trait Literal: Sized // A type with one stored literal…
  const CONSTRUCTORS: &'static [Constructor]
  fn from_value(value: Value) -> Result<Self, ProdromeError>
  fn from_field(value: Value, context: &dyn Display) -> Result<Self, ProdromeError>
fn record(constructor: Constructor, values: Vec<Value>) -> Value // The call of `constructor` with…
fn headed(head: Vec<(&'static str, Value)>, body: Constructor, values: Vec<Value>) -> Value // The call of `body`'s constructor…
fn tailed(head: Vec<(&'static str, Value)>, body: Constructor, values: Vec<Value>, tail: Vec<(&'static str, Value)>) -> Value // The call of `body`'s constructor…
struct Fields // The fields of a call of one…
  fn among(value: Value, sum: &str, constructors: &[Constructor]) -> Result<Self, ProdromeError>
  fn of(value: Value, constructor: Constructor) -> Result<Self, ProdromeError>
  fn call(&mut self) -> &mut Call
  fn get<T: Literal>(&mut self, name: &str) -> Result<T, ProdromeError>
fn arm(value: &Value) -> Result<&str, ProdromeError> // The constructor name of a call,…
fn no_arm(sum: &str, name: &str) -> ProdromeError // The refusal of a constructor `name`…
fn text<T>(value: Value) -> Result<T, ProdromeError> // Reads a leaf whose literal is its…
fn word<T>(value: &Value, all: impl IntoIterator<Item = T>, print: fn(&T) -> &str) -> Result<T, ProdromeError> // Reads the first value of `all`…
fn tuple(value: Value, context: &dyn Display) -> Result<Vec<Value>, ProdromeError> // The items of `value`, the value of…
fn assert_pinned(constructors: &[Constructor], pinned: &str) // Checks that `constructors` spell…
fn call(value: Value) -> Result<Call, ProdromeError> // # Errors
trait Record: Literal // A type whose literal is a call of…
  fn values(&self) -> Vec<Value>
  fn from_call(call: &mut Call) -> Result<Self, ProdromeError>
trait Sum: Literal // An enum whose variants are…
  fn arm(&self) -> (Constructor, Vec<Value>)
  fn position(&self) -> usize
  fn from_arm(call: &mut Call) -> Result<Self, ProdromeError>

### literal::codec::blank_field
fn to_value<T: AsRef<str>>(value: &Option<T>) -> Value // The text of `value`, or `''`

### literal::codec::json_field
fn to_value<T: Serialize>(value: &T) -> Value // The JSON text of `value`, as a…
fn from_field<T: DeserializeOwned>(value: Value, context: &dyn Display) -> Result<T, ProdromeError> // # Errors

### literal::codec::text_field
fn from_field(value: Value, context: &dyn Display) -> Result<String, ProdromeError> // # Errors

### literal::printable
const UNICODE_VERSION: &str // The version of Unicode whose…
fn is_printable(c: char) -> bool // Whether the print of a string…
fn digest() -> Hash // The SHA-256 of the printable set,…

### moves
enum Bound { AtLeast, AtMost } // Where doing a todo holds a situation
struct Move { bound, likelihood } // What doing a todo does to one…
struct Outcome // The move of a todo that has a…
  fn done(self) -> Move
  fn missed(self) -> Level
fn mk_outcome(done: Move, missed: Level) -> Result<Outcome, FplError> // The outcome with the move `done`…

### payload
fn required(call: &mut Call, name: &str) -> Result<Value, ProdromeError> // Removes the field `name` from…
fn string_or_empty(call: &mut Call, name: &str) -> Result<String, ProdromeError> // A string field where `""` means…

### policy
const LIMIT: u128 // The default limit of the gas of one…
enum Standing { Binds, Claims } // The answer of a policy for one event
  fn and(self, other: Standing) -> Standing
struct Everything // The policy under which every event…
struct Untrusted(_) // The reference policy (SPEC §5, "The…
  fn none() -> Untrusted
  fn actors(&self) -> &BTreeSet<Actor>

### schema
trait Schema: Clone + PartialEq + Debug + Send + Sync + 'static // A store's event type
  type Vocabulary: Vocabulary + Clone + Debug + Send + Sync
  type Key: Clone + Ord + Debug + Send + Sync
  type Register: Copy + Ord + Debug + Send + Sync + 'static
  fn registers(vocabulary: &Self::Vocabulary) -> Vec<Self::Register>
  type Registers<'a>: Product<'a, Schema = Self>
  fn to_value(&self) -> Value
  fn from_value(vocabulary: &Self::Vocabulary, value: Value) -> Result<Self, ProdromeError>
  fn writes(&self) -> impl Iterator<Item = Self::Register>
  fn references(&self) -> Vec<Reference<'_>>
  fn asks(&self) -> bool
  fn husk(_print: &Other<'_>) -> Option<HuskObject<Self>>
  fn filled(&self) -> Self

### schema::both
struct Both<A: Schema, B: Schema> // An event of the schema `A` or of…
  impl<A: Schema, B: Schema> Both<A, B>
    fn of(event: Side<A, B>) -> Both<A, B>
    fn side(&self) -> &Side<A, B>
struct Registers<'a, A, B> where A: Schema<Vocabulary: Listed>, B: Schema<Vocabulary: Listed>, // The registers of an entity of…
enum Collision { Event, Fields } // Why two vocabularies do not compose
trait Listed: Vocabulary // A vocabulary that lists the names…
  fn events(&self) -> Vec<&str>
  fn nested(&self) -> Vec<&str>
struct Union<L, R> // The vocabulary of a composed schema
  impl<L: Listed, R: Listed> Union<L, R>
    fn new(left: L, right: R) -> Result<Union<L, R>, Collision>
  fn side(&self, name: &str) -> Option<Side<(), ()>>

### schema::headed
struct Event<B: Body> // One event
  impl<B: Body> Event<B>
    fn new(key: B::Key, at: Datetime, actor: Actor, body: B) -> Result<Self, B::Refusal>
  impl<B: Body<Refusal = Infallible>> Event<B>
    fn of(key: B::Key, at: Datetime, actor: Actor, body: B) -> Self
trait Body: Clone + PartialEq + Debug + Send + Sync + 'static // The part of an event that a schema…
  type Refusal: Display
  const NAME: &'static str
  const EVENTS: &'static [Constructor]
  const NESTED: &'static [Constructor]
  fn nested(name: &str) -> Option<Signature<'static>>
  fn nested_names() -> Vec<&'static str>
  fn writes(&self) -> impl Iterator<Item = Self::Register>
  fn asks(&self) -> bool
  fn admits(_key: &Self::Key, _body: &Self) -> Result<(), Self::Refusal>
  fn fields(&self) -> (Constructor, Vec<Value>)
  fn parse(fields: &mut Fields) -> Result<Event<Self>, ProdromeError>
trait KeyFields: Clone + Ord + Debug + Send + Sync // The fields of a key, at the start…
struct Constructors<B>(_) // The vocabulary of `Event<B>`
trait Stored: Body + Sum // A body whose events print as…
  const KEY: &'static str
  const HEADED: &'static [Constructor]
  fn headed_arm(&self) -> (Constructor, Vec<Value>)
  fn parse_event(fields: &mut Fields) -> Result<Event<Self>, ProdromeError>

### schema::reference
struct Reference<'e> { field, named, to } // A field of an event that names, by…

### schema::side
enum Side<L, R> { Left, Right } // A value of `L` or a value of `R`
  fn left(self) -> Option<L>
  fn right(self) -> Option<R>
  fn as_ref(&self) -> Side<&L, &R>

### segment
struct Segment(_) // One step of a path
  fn new(text: impl Into<String>) -> Result<Segment, ProdromeError>

### sign
struct Signed { object, key, signature } // The detached signature by `key` of…
  fn verifies(&self) -> bool
struct KeyAdded { genesis, actor, key } // `KeyAdded(genesis, actor, key)`
struct KeyRevoked { genesis, deps, actor, key } // `KeyRevoked(genesis, deps, actor,…
fn mk_key_revoked(genesis: Hash, deps: Vec<Hash>, actor: Actor, key: PublicKey) -> Result<KeyRevoked, ProdromeError> // A revocation with its deps sorted

### snapshot
struct Snapshot { genesis, tips, previous } // `Snapshot(genesis, tips, previous)`

### stamp
struct Stamp<E: Schema> { name, event, .. } // One object that carries an event,…
  impl<E: Schema> Stamp<E>
    fn descends(&self, earlier: &Stamp<E>) -> bool

### topo
fn linear<'k, K: Ord + ?Sized>(rests_on: &BTreeMap<&'k K, Vec<&'k K>>) -> Result<Vec<&'k K>, &'k K> // The crate's one causal order
fn components<K: Ord + Clone, I: IntoIterator<Item = K>>(keys: impl IntoIterator<Item = K>, mut edges: impl FnMut(&K) -> I) -> Vec<Vec<K>> // The strongly connected components…

## prodrome-declared

### (root)
struct Declaration(_) // An admitted declared schema
  fn admit(text: &str) -> Result<Declaration, Refusal>
  fn name(&self) -> &Hash
  fn key(&self) -> &str
  fn registers(&self) -> impl Iterator<Item = Slot>
  fn register_name(&self, slot: Slot) -> &str
  fn inflationary(&self, slot: Slot) -> bool
  fn holds_terms(&self, slot: Slot) -> bool
  fn value<'d>(&'d self, slot: Slot, datum: &'d Datum) -> Valued<'d>
  fn least(&self, slot: Slot) -> Option<&Datum>
struct Slot(_) // A register of a declared schema, by…
enum Law { Grammar, Canonical, Unique, Key, Stamp, Typed, PartialOrder, Bottom } // A law of admission
struct Refusal { law, detail } // Why a declared schema was not…
enum Datum { Text, Integer, Real, Instant, Reference, Alternative, List, Term } // A field's value, of one of the…
struct Declared // An event of a declared schema
  fn data(&self) -> &[Datum]
  fn written(&self, slot: Slot) -> Option<&Datum>
struct Key(_) // The entity of a declared event
struct Registers<'a> // An entity's registers under a…
  fn written(&self, slot: Slot) -> Vec<(&'a Stamp<Declared>, &'a Datum)>
struct Event { name, fields } // One event constructor
struct Form { key, events, registers } // A declared schema as written,…
  fn parse(text: &str) -> Result<Form, Refusal>
  fn print(&self) -> String
enum Least { Integer, Real } // The least value of a…
enum Poset { Discrete, Total, TotalFrom, Machine, Inclusion } // A register's order (design §3)
struct Register { name, order, inflationary, writes } // A register
enum Type { Text, Integer, Real, Instant, Reference, ReferenceTo, Enum, List, Term } // A field's type, which constrains…
struct Write { event, field } // The event `event` writes its field…
struct Valued<'d> // A value of a declared register…
  impl Valued<'_>
    fn value(&self) -> Datum
struct Real(_) // A finite 64-bit float that is not…
  fn new(value: f64) -> Result<Real, ProdromeError>
struct TermDatum // The value of a `Term()` field
  fn term(&self) -> &Term
  fn print(&self) -> &str

## prodrome-derive

### (root)
#[derive(Literal)] // Writes `Literal` for a record, a…
#[derive(FromJson)] // Writes `prodrome_json::FromJson`…

## prodrome-digest

### (root)
trait Measure: Clone + Eq // The monoid that every node carries…
  fn empty() -> Self
  fn join(&self, other: &Self) -> Self
struct Leaf<M> { name, parents, bytes, measure } // A line of the log
struct Node<M> // A node of the tree
  fn name(&self) -> &Hash
  fn span(&self) -> Range<usize>
  fn level(&self) -> usize
  fn bytes(&self) -> u64
  fn measure(&self) -> &M
  fn children(&self) -> &[Node<M>]
  fn is_leaf(&self) -> bool
struct Tree<M> // The summary tree over a nonempty log
  fn root(&self) -> &Node<M>
  fn lines(&self) -> usize
  fn settled(&self, node: &Node<M>) -> bool
  fn cover(&self, span: Range<usize>) -> Option<Vec<&Node<M>>>
struct Cycle(Hash) // A log whose lines rest on one…
fn tree<M: Measure>(leaves: Vec<Leaf<M>>) -> Result<Option<Tree<M>>, Cycle> // The tree over the set of `leaves`,…
struct Measured(_) // The measure as an algebra for…
fn read<M>(tree: &Tree<M>, line: impl Fn(&Node<M>) -> u64, summarized: impl Fn(&Hash) -> Option<u32>) -> Hash // The name of the tree as read under…
struct Part { node, span } // A part of a view
  fn handle(&self) -> String
struct View { parts, bytes, waiting } // A cut through the tree under two…
fn pending<M>(tree: &Tree<M>, summarized: impl Fn(&Hash) -> Option<u32>) -> Vec<Hash> // The nodes whose summary can be…
fn zoom<M>(tree: &Tree<M>, name: &Hash) -> Option<Vec<Part>> // The children of `name` as parts
fn view<M>(tree: &Tree<M>, line: impl Fn(&Node<M>) -> u64, summarized: impl Fn(&Hash) -> Option<u32>, waters: Waters) -> View // The view of the log under the two…
struct Waters // The high water and the low water of…
  fn new(high: u64, low: u64) -> Option<Waters>
  fn at(budget: u64) -> Waters
  fn high(&self) -> u64
  fn low(&self) -> u64

## prodrome-fpl

Re-exports from prodrome_data in plan: Bound, Level, Likelihood, Move, Outcome, mk_outcome
Re-exports from prodrome_term in fpl: Closed, fpl::*

### breaks
struct Breaks { slopes, jumps, exact } // Where a term changes slope, where…
fn breakpoints(term: &Closed) -> Breaks // The breakpoints of `term`
struct Knot { at, value } // One point of a drawn curve
struct Unlinked { from, to, nodes } // A span of a window, `[from, to]`,…
struct Series { knots, exact, unlinked } // A term's fulfillment over a window,…
fn series_knots(term: &Closed, from: Instant, to: Instant, env_at: impl Fn(Instant) -> Env) -> Series // The curve the graph draws for one…
fn linked_series_knots(linked: &Linked, from: Instant, to: Instant, env_at: impl Fn(Instant) -> Env) -> Series // The curve the graph draws for a…

### chain
enum ChainError { Cycle } // A refusal from `compile_chain` or…
enum Link { Pending, Completed, Moot } // One `After` node, as the compiler…
  fn event(&self) -> &str
  fn grade(&self) -> f64
  fn at(&self) -> Option<Instant>
  fn fields(&self) -> Fields<Infallible>
struct Compiled // A term with every `After` and…
  fn term(&self) -> &Closed
  fn into_term(self) -> Closed
  fn links(&self) -> &[Link]
  fn moot(&self) -> impl Iterator<Item = &Link>
  fn fulfillment(&self, now: Instant) -> Option<f64>
  fn explain(&self, now: Instant) -> Explanation
  fn notes(&self) -> BTreeMap<String, Note>
fn compile(term: &Closed, env: &Env) -> Compiled // The term compiled against the…
fn compile_linked(linked: &Linked, env: &Env) -> Linked<Compiled> // A link compiled against the…
fn compile_chain(functions: &BTreeMap<String, Closed>, env: &Env) -> Result<BTreeMap<String, Compiled>, ChainError> // One `Compiled` for each todo of the…
fn compile_linked_chain(functions: &BTreeMap<String, Linked>, env: &Env) -> Result<BTreeMap<String, Linked<Compiled>>, ChainError> // `compile_chain` over links
fn chain_order(functions: &BTreeMap<String, Closed>) -> Result<Vec<String>, ChainError> // The todos of the chain in…

### fpl
const WITHIN_SAMPLES: i64 // The number of intervals of a…
fn holds_absent(term: &Closed) -> bool // Whether `term` holds an `Absent`,…
fn power_mean(values: &[f64], p: f64) -> f64 // The power mean of `values` with…
fn offset(x: f64, delta: f64) -> f64 // The offset `[φ]_δ` in its corrected…
fn bound<'e>(env: &'e Env, event: &str, now: Instant) -> impl Iterator<Item = Option<Outcome>> + 'e // The bindings of `event` as of…
fn last_tended(env: &Env, todo: &str, now: Instant) -> Option<Instant> // The latest tending of `todo` at or…
fn phase(period: Delta, anchor: Instant, now: Instant) -> Instant // The instant at which a `Periodic`…
fn fulfillment(term: &Closed, now: Instant, env: &Env) -> Option<f64> // The fulfillment of a closed term at…
fn min_fulfillment(composed: f64, n: usize, p: f64) -> f64 // The Minimum Fulfillment Bound…
fn member_shares(values: &[f64], p: f64) -> Vec<f64> // Each member's share of…
enum Scalar { Text, Float, Int, Bool } // A note's leaf
enum Note { One, Many, Maps } // The reference's `Note` as a closed…
struct Explanation { value, notes, node } // The term's own shape, with each…
fn wire_key(name: &str, span: bool) -> String // A field's key in the notes and on…
fn scalar<A>(slot: &Slot<A>) -> Option<Scalar> // A leaf field as a note's scalar, or…
fn scalars<A>(fields: &Fields<A>) -> BTreeMap<String, Scalar> // Every leaf field, keyed by…
fn explained(term: &Closed, now: Instant, env: &Env) -> Explanation // The explanation of `term` at `now`
enum Lack { Store, Entity } // Why a `RefIn(store, entity)` names…
fn link(node: &Node, stores: &Stores) -> Linked // The link of `node` in `stores`…
fn link_term(term: &Term, prodrome: &Prodrome, stores: &Stores) -> Linked // The link of `term`, a term that is…
struct Linked<T = Closed>(_) // The answer of a link
  impl<T: PartialEq> Linked<T>
    fn new(standings: Schedule<Standing<T>>) -> Linked<T>
    fn map<U: PartialEq>(&self, mut f: impl FnMut(&T) -> U) -> Linked<U>
  fn at(&self, at: Instant) -> &Standing<T>
  fn schedule(&self) -> &Schedule<Standing<T>>
  fn stretch(&self, at: Instant) -> (&Standing<T>, Option<Instant>)
struct Links<'s> // The links of the nodes of one set…
  fn new(stores: &'s Stores) -> Links<'s>
  fn stores(&self) -> &'s Stores
  fn link(&mut self, node: &Node) -> Linked
  fn link_term(&mut self, term: &Term, prodrome: &Prodrome) -> Linked
enum Standing<T = Closed> { Term, OnLoop, Unknown } // What a linked term reads at one…
  fn same_case<U>(&self, other: &Standing<U>) -> bool
  fn map<U>(&self, f: impl FnOnce(&T) -> U) -> Standing<U>
fn weighted_power_mean(members: impl IntoIterator<Item = (f64, f64)>, p: f64) -> Option<f64> // The power mean of `members`, each a…
struct Node { prodrome, key } // A todo as a link names it
  fn new(prodrome: Prodrome, key: impl Into<String>) -> Node
  fn shown_from(&self, home: &Prodrome) -> String
enum Prodrome { Legacy, Genesis } // A prodrome as a node names it
fn onward(term: &Closed, from: Instant) -> Closed // `term` cut to the instants from…
fn nesting(term: &Term) -> usize // The nesting of the print of `term`…
fn snapshot(links: &mut Links<'_>, node: &Node) -> Result<Taken, Unsnapped> // The snapshot of `node` in the set…
struct Stretch { from, until } // The instants of one stretch of a…
struct Taken // A snapshot
  fn term(&self) -> &Term
  fn into_term(self) -> Term
  fn lacks(&self) -> &[(Instant, Lack)]
  fn reads(&self) -> &BTreeSet<Node>
enum Unsnapped { OnLoop, Unlinked, TooDeep, Unprintable, Nests } // Why a node has no snapshot
const TERM_NESTING: usize // The greatest nesting (SPEC §2) of…
type Library = BTreeMap<Prodrome, Bodies> // The bodies of each prodrome, which…
struct Member { specs, env } // One prodrome as a reference reads…
struct Stores // The set of prodromes that a link…
  fn new() -> Stores
  fn with(mut self, prodrome: Prodrome, member: Member) -> Stores
  fn defining(mut self, prodrome: Prodrome, bodies: Bodies) -> Stores
  fn limited(mut self, limit: u128) -> Stores
  fn bodies(&self, prodrome: &Prodrome) -> &Bodies
  fn limit(&self) -> u128
  fn named(mut self, name: impl Into<String>, genesis: Hash) -> Stores
  fn member(&self, prodrome: &Prodrome) -> Option<&Member>
  fn members(&self) -> impl Iterator<Item = (&Prodrome, &Member)>
  fn function(&self, node: &Node) -> Option<(&Term, &Env)>
  fn target(&self, home: &Prodrome, store: Option<&str>, key: &str) -> Option<Node>
  fn reach(&self, home: &Prodrome, store: Option<&str>, key: &str) -> Result<Node, Lack>
enum Nesting { Within, TooDeep } // Whether the link of a row would…
struct Unknown { nodes, calls, nesting } // The nodes that a walk meets and…
  fn node(node: Node) -> Unknown
  fn call(call: Unexpanded) -> Unknown
  fn too_deep() -> Unknown
  fn is_empty(&self) -> bool
  fn extend(&mut self, other: Unknown)
fn lacks(stores: &Stores, node: &Node, at: Instant) -> Vec<Lack> // The qualified references that the…
fn loop_path(stores: &Stores, from: &Node, at: Instant) -> Option<Path> // The path of a loop through `from`…
fn returns(stores: &Stores, node: &Node, at: Instant) -> bool // Whether `node` is on a loop at `at`
fn steps(stores: &Stores, term: &Term, home: &Prodrome, at: Instant) -> Vec<First> // The first steps of the walk of…
enum First { Step, Lack } // What the walk of a term meets first…
struct Path { from, steps } // The path of a loop (section 1.4)
enum Read { SameInstant, Moved } // The two modes of the walk, and so…
struct Step { to, read } // One step of a path

### observe
enum Rounding { Down, Nearest, Up } // How a value between two steps is…
struct Observation // A quantisation of `[0, 1] ∪ {∅}`
  const PERCENT: Observation
  const fn new(levels: NonZeroU32, rounding: Rounding) -> Observation
  fn observe(self, value: Option<f64>) -> Option<u32>
struct NextChange { at, exact } // When a behaviour's observed value…
  fn sooner(self, other: NextChange) -> NextChange
fn next_change(term: &Closed, now: Instant, env: &Env, observation: Observation) -> NextChange // The first instant after `now` at…
fn next_change_before(term: &Closed, now: Instant, env: &Env, observation: Observation, before: Option<Instant>) -> NextChange // `next_change` for a caller that has…
fn observed(term: &Closed, from: Instant, env: &Env, observation: Observation) -> Option<Schedule<Option<u32>>> // The observed value of `term` from…
enum Seen { Value, Unknown } // What a view observes of a link at…
fn linked_next_change(linked: &Linked, now: Instant, env: &Env, observation: Observation) -> NextChange // The first instant after `now` at…
fn linked_next_change_before(linked: &Linked, now: Instant, env: &Env, observation: Observation, before: Option<Instant>) -> NextChange // `linked_next_change` with a…
fn linked_observed(linked: &Linked, from: Instant, env: &Env, observation: Observation) -> Option<Schedule<Seen>> // What `observation` sees of `linked`…

### plan
const HORIZON: [u32; 7] // The days after now at which a plan…
const PLAN_EXPONENT: f64 // The exponent of the mean over the…
type Key = Node // A situation or an action as a tree…
fn leaf(key: &Key) -> Result<Term, FplError> // The leaf of a tree that names `key`
type Situations = BTreeMap<Key, Course> // The course of each situation that…
type Plan = BTreeMap<Key, u32> // The actions that are done in a…
struct Objective<'a> { tree, situations, actions, env, envs, now, exponent } // The state against which a program…
  impl Objective<'_>
    fn value(&self, plan: &Plan) -> Option<f64>
    fn value_in(&self, plan: &Plan, world: &World) -> Option<f64>
    fn value_with(&self, gains: Gains, plan: &Plan, world: &World) -> Option<f64>
    fn price(&self, plan: &Plan, action: &Key) -> f64
    fn price_of(&self, plan: &Plan, left: &[Key]) -> f64
    fn prices_of(&self, plan: &Plan, lefts: &[&[Key]]) -> Vec<f64>
    fn expected(&self, plan: &Plan, left: &[Key]) -> Option<f64>
    fn expected_with(&self, gains: Gains, plan: &Plan, left: &[Key]) -> Option<f64>
    fn level(&self, plan: &Plan, situation: &Key, at: Instant) -> Option<f64>
    fn level_in(&self, plan: &Plan, situation: &Key, at: Instant, world: &World) -> Option<f64>
    fn level_with(&self, gains: Gains, plan: &Plan, situation: &Key, at: Instant, world: &World) -> Option<f64>
    fn reading(&self, plan: &Plan, at: Instant) -> Option<f64>
    fn reading_in(&self, plan: &Plan, at: Instant, world: &World) -> Option<f64>
enum Action { Open, Due } // What an action does
  fn raising(key: &Key, course: &Course) -> Result<Action, FplError>
struct Actions // The actions of an objective by key,…
  fn keys(&self) -> impl Iterator<Item = &Key>
  fn iter(&self) -> impl Iterator<Item = (&Key, &Action)>
  fn replacing(&self, key: &Key, action: Action) -> Actions
enum Fulfillment { Once, Recurring } // How the fulfillment of an action…
fn due(deadline: Instant, lead: Delta) -> Result<Course, FplError> // The course of a todo that is due at…
fn progress(f: f64) -> Result<Course, FplError> // The course of an open todo whose…
enum Answer { Ongoing, Missed } // What a course answers at an instant
  fn reading(self) -> Option<f64>
enum Course { Open, Missable } // The course of a situation
  fn answer(&self, at: Instant, env: &Env) -> Answer
struct Anchors { judged, fulfillments } // What the link reading reads beside…
enum Gains<'a> { Floor, Link } // How a reading gives the level of a…
struct Judgment { at, level } // A judgment of a situation
struct Gap { situation, pull, cover } // The pull and the cover of one…
struct Step(_) // The rise of a level that a pull…
  const DEFAULT: Step
  fn new(value: f64) -> Result<Step, FplError>
  fn get(self) -> f64
fn level(b: f64, links: impl IntoIterator<Item = (Link, f64)>) -> f64 // The level of a situation that was…
struct Link // One link of a situation, at the…
  fn new(b: f64, d: f64, phi: f64) -> Option<Link>
fn translate(term: &Closed) -> Option<Closed> // The leaf of the todo's own state,…
enum Holds { Nothing, AtLeast } // Which moves of one action hold
  fn holds(self, likelihood: Likelihood) -> bool
struct World(_) // Which moves hold, for each action…
  fn with(mut self, action: Key, holds: Holds) -> World
  fn holds(&self, action: &Key, likelihood: Likelihood) -> bool
  fn mix(actions: &Actions, keys: &[Key]) -> Vec<(World, f64)>

## prodrome-json

Re-exports from prodrome_derive: FromJson

### (root)
trait FromJson: Sized // A type that reads from a value of a…
  fn read(at: At<'_>) -> Result<Self, Refused>
trait FromMembers: Sized // A type that reads from the members…
  const CLAIMS: &'static [&'static str]
  fn read_in(members: Obj<'_>, view: View<'_>) -> Result<Self, Refused>
fn from_str<T: FromJson>(text: &str) -> Result<T, Refused> // The value of the JSON text `text`,…
fn from_slice<T: FromJson>(bytes: &[u8]) -> Result<T, Refused> // The value of the JSON text in…
struct Arm<'t> // A variant of an enum, as a text…
  fn name(self) -> &'t str
  fn unit(self) -> Result<(), Refused>
  fn read_with<T>(self, read: fn(At<'t>) -> Result<T, Refused>) -> Result<T, Refused>
  fn unknown(self, expected: &'static [&'static str]) -> Refused
struct Arr<'t> // An array of a tape
  fn len(self) -> usize
  fn is_empty(self) -> bool
  fn items(self) -> Items<'t>
  fn exact<const N: usize>(self) -> Result<[At<'t>; N], Refused>
struct Items<'t> // The items of an array, in order
struct At<'t> // One value of a `Tape`
  fn read<T: FromJson>(self) -> Result<T, Refused>
  fn item<T: FromJson>(self, index: usize) -> Result<T, Refused>
  fn shape(self) -> Shape
  fn expected(self, expected: Shape) -> Refused
  fn null(self) -> Result<(), Refused>
  fn present(self) -> Option<At<'t>>
  fn boolean(self) -> Result<bool, Refused>
  fn number(self) -> Result<Number, Refused>
  fn str(self) -> Result<&'t str, Refused>
  fn array(self) -> Result<Arr<'t>, Refused>
  fn object(self) -> Result<Obj<'t>, Refused>
  fn arm(self) -> Result<Arm<'t>, Refused>
enum Number { Unsigned, Negative, Float } // A number of a text, as the tape…
enum Claimed<'c> { Empty, Also } // The keys of an object that other…
  impl Claimed<'_>
    fn holds(self, key: &str) -> bool
enum View<'c> { Whole, Flattened } // How a read through…
  fn claimed(self) -> Claimed<'c>
struct Members<'t> // The members of an object, in the…
struct Obj<'t> // An object of a tape
  fn len(self) -> usize
  fn is_empty(self) -> bool
  fn members(self) -> Members<'t>
  fn slots(self, names: &'static [&'static str], slots: &mut [Option<At<'t>>], unknown: Unknown, view: View<'_>) -> Result<(), Refused>
  fn get<T: FromJson>(self, slot: Option<At<'t>>, name: &'static str) -> Result<T, Refused>
  fn get_or_else<T: FromJson>(self, slot: Option<At<'t>>, name: &'static str, absent: impl FnOnce() -> T) -> Result<T, Refused>
  fn tag(self, key: &'static str, claimed: Claimed<'_>) -> Result<&'t str, Refused>
  fn unknown_tag(key: &'static str, arm: &str, expected: &'static [&'static str]) -> Refused
  fn arm(self, names: &'static [&'static str; 2], unknown: Unknown, view: View<'_>) -> Result<Arm<'t>, Refused>
enum Unknown { Pass, Refuse } // What a read of the members of an…
enum Problem { Syntax, Expected, Range, Length, Missing, Duplicate, Unknown, Arm, Untagged, Message } // What was refused
struct Refused(_) // A refused text or value
  fn message(message: &dyn fmt::Display) -> Refused
  fn within(mut self, step: Step) -> Refused
  fn problem(&self) -> &Problem
  fn path(&self) -> impl Iterator<Item = &Step>
enum Shape { Null, Boolean, Number, Integer, String, Char, Array, Object, Variant } // The shape of a JSON value, as a…
enum Step { Index, Field, Key } // One step of a path, from an array…
enum Syntax { End, ExpectedValue, ExpectedKey, ExpectedColon, ExpectedCommaOrClose, Trailing, Number, OutOfRange, ControlCharacter, Escape, Surrogate, TooDeep, NotUtf8, TooLong } // The ways in which a text is not one…
struct Tape<'t> // A JSON text, checked once, as a…
  fn new(text: &'t str) -> Result<Tape<'t>, Refused>
  fn from_bytes(bytes: &'t [u8]) -> Result<Tape<'t>, Refused>
  fn root(&self) -> At<'_>
const DEPTH: usize // The most levels of arrays and…

## prodrome-memo

### (root)
fn name<'a>(own: &[u8], children: impl IntoIterator<Item = &'a Hash>) -> Hash // The content name of a node, over…
struct Namer(_) // A `name` that a caller builds one…
  fn new(own: &[u8]) -> Namer
  fn child(&mut self, child: &Hash)
  fn finish(self) -> Hash

### balance
const WIDEST: usize // The most nodes that one chunk holds
fn balance<T: Tree>(elements: Vec<T>, mut chunk: impl FnMut(Vec<T>) -> T) -> Option<T> // `elements` as one balanced tree,…

### cache
struct Key { function, argument } // What an entry tabulates
struct Finding { key } // A key that holds more than one value
enum Lookup<V> { Miss, Hit, Finding } // What a key holds
  fn values(self) -> Vec<V>
trait Evict // Which entries a cache drops
  fn touched(&mut self, key: &Key)
  fn forgot(&mut self, key: &Key)
  fn learn(&mut self, keys: impl Iterator<Item = Key>)
  fn victim(&mut self, held: usize) -> Option<Key>
struct Keep // The policy that drops nothing
struct Lru // At most `capacity` keys, the least…
  fn new(capacity: usize) -> Lru
struct Cache<V, E = Keep, H = Memory<V>> // The pairs of a `Holder` under an…
  fn new(evict: E) -> Self
  impl<V: Clone + Eq, E: Evict, H: Holder<V>> Cache<V, E, H>
    fn held(holder: H, evict: E) -> Self
    fn get(&mut self, key: &Key) -> Lookup<V>
    fn insert(&mut self, key: Key, value: V) -> Result<(), Finding>
    fn join(&mut self, other: &mut impl Holder<V>) -> Vec<Finding>
    fn remove(&mut self, key: &Key) -> bool
    fn forget(&mut self, doomed: &BTreeSet<Key>) -> Result<(), ProdromeError>
    fn keys(&self) -> impl Iterator<Item = Key> + '_
    fn pairs(&mut self) -> Vec<(Key, V)>
    fn findings(&mut self) -> Vec<Finding>
    fn len(&self) -> usize
    fn is_empty(&self) -> bool
    fn settle(&mut self) -> Result<(), ProdromeError>

### file
const SLACK: u64 // The dead bytes that a file may…
const BATCH: usize // The length in bytes of the buffer…
struct File<V> // The pairs of a cache, in one file
  fn open(path: impl Into<PathBuf>) -> Result<File<V>, ProdromeError>

### fold
trait Tree // A node of a content-addressed tree,…
  fn name(&self) -> &Hash
  fn children(&self) -> impl Iterator<Item = &Self>
trait Algebra<T: ?Sized> // An algebra over a tree
  type Out
  fn name(&self) -> &Hash
  fn apply(&self, node: &T, children: Vec<Self::Out>) -> Self::Out
enum Outcome { Hit, Computed, Finding } // What became of one node a fold…
struct Visit { name, depth, outcome } // One node a fold looked at
struct Counts { hits, computed, findings } // How many nodes at one depth had…
struct Report // What a fold looked at
  fn visits(&self) -> &[Visit]
  fn names(&self, outcome: Outcome) -> impl Iterator<Item = &Hash>
  fn by_depth(&self) -> Vec<Counts>
fn fold<T, A, H>(algebra: &A, tree: &T, cache: &mut H) -> (A::Out, Report) // The algebra folded over `tree`…

### front
struct Front<V, E, B> // The holder `B`, read through a…
  impl<V: Clone + Eq, E: Evict, B: Holder<V>> Front<V, E, B>
    fn new(evict: E, back: B) -> Self

### holder
trait Holder<V> // A set of (key, value) pairs, read…
  fn get(&mut self, key: &Key) -> Lookup<V>
  fn add(&mut self, key: Key, value: V) -> Result<(), Finding>
  fn remove(&mut self, key: &Key) -> bool
  fn forget(&mut self, doomed: &BTreeSet<Key>) -> Result<(), ProdromeError>
  fn keys(&self) -> impl Iterator<Item = Key> + '_
  fn len(&self) -> usize
  fn is_empty(&self) -> bool
  fn settle(&mut self) -> Result<(), ProdromeError>
struct Memory<V> // The pairs in memory

## prodrome-nest

### (root)
fn pointer<E: Nests>(stream: &[Stamp<E>], register: E::Register) -> BTreeSet<Hash> // The reading of a held register
struct Heads<I> // The value of a register that holds…
  fn names(&self) -> &BTreeSet<Hash>
  fn to_value(&self) -> Value
  fn from_call(call: &mut Call, name: &str) -> Result<Heads<I>, ProdromeError>
trait Nests: Schema<Key: AsRef<str>> // A schema of which some registers…
  const HELD: &'static [Self::Register]
  fn segment(register: Self::Register) -> &'static str
  fn heads(&self, register: Self::Register) -> Option<&BTreeSet<Hash>>
struct History<T>(_) // A history keyed by path
  impl<T: Ord> History<T>
    fn unit(value: T) -> History<T>
    fn fmap<U: Ord>(self, mut f: impl FnMut(T) -> U) -> History<U>
    fn bind<U: Ord>(self, f: impl FnMut(T) -> History<U>) -> History<U>
    fn union(mut self, other: History<T>) -> History<T>
    fn only(self, mut chosen: impl FnMut(&Path, &T) -> bool) -> History<T>
    fn accept(self, at: &Path, inner: History<T>, chosen: impl FnMut(&Path, &T) -> bool) -> History<T>
    fn values(&self) -> impl Iterator<Item = &T>
  impl<T: Ord + Clone> History<T>
    fn at(&self, path: &Path) -> History<T>
  impl<T: Ord> History<History<T>>
    fn join(self) -> History<T>
struct Holding<'l, E: Nests> // A level whose schema holds…
  impl<'l, E: Nests> Holding<'l, E>
    fn new(dag: Arc<Dag<E>>) -> Holding<'l, E>
    fn holds(mut self, register: E::Register, level: &'l dyn Level) -> Holding<'l, E>
struct Leaf<E: Schema> // A level whose schema holds no…
  impl<E: Schema> Leaf<E>
    fn new(dag: Arc<Dag<E>>) -> Leaf<E>
trait Level // One level of a nest
  fn nest(&self, heads: &BTreeSet<Hash>) -> Result<Nest, ProdromeError>
struct Nest // A tree of content-addressed…
  fn name(&self) -> &Hash
  fn own(&self) -> &History<Hash>
  fn held(&self) -> &BTreeMap<Path, Nest>
  fn flatten(&self) -> History<Hash>
  fn below(&self, heads: &BTreeSet<Hash>) -> BTreeSet<Hash>
  fn past(&self, name: &Hash) -> Option<BTreeSet<Hash>>
struct Set<'l, E: Schema> // A set of prodromes
  impl<'l, E: Schema> Set<'l, E>
    fn new(dag: Arc<Dag<E>>, member: &'l dyn Level) -> Set<'l, E>
struct Path(_) // A key in a nest
  fn root() -> Path
  fn then(&self, rest: &Path) -> Path
  fn strip(&self, prefix: &Path) -> Option<Path>

## prodrome-reading

Re-exports from prodrome_dag in fold: fold::*
Re-exports from prodrome_data in schema: schema::*
Re-exports from prodrome_fpl in groups: Anchors, Gap, Step
Re-exports from prodrome_todo in fold: Kind, Registers, Write
Re-exports from prodrome_todo in todo: todo::*

### context
type Reached = (usize, TodoId, Entry) // The distance from the todo to the…
fn context<P: Payload>(groups: &Groups, home: &Store, prodrome: &Prodrome<TodoEvent<P>>, todo: &TodoId, at: Instant, policy: &impl Policy<TodoEvent<P>>) -> Vec<Reached> // The entries in force at `at` of…
fn cut(context: Vec<Reached>, budget: usize) -> Vec<Reached> // The entries of `context` that fit…

### fold
fn readings<'a, E: Schema>(stream: &'a [Stamp<E>], at: Option<Instant>, policy: &impl Policy<E>) -> Schedule<E::Registers<'a>> // An entity's registers as a schedule…
fn env<E: Bind>(prodrome: &Prodrome<E>, at: Instant, policy: &impl Policy<E>) -> Env // The environment at `at` that FPL…
fn specs<P: Payload>(prodrome: &Prodrome<TodoEvent<P>>, at: Instant, policy: &impl Policy<TodoEvent<P>>) -> BTreeMap<TodoId, Vec<Term>> // Each todo's candidate specs at `at`…
fn content<P: Payload>(prodrome: &Prodrome<TodoEvent<P>>, at: Instant) -> BTreeMap<TodoId, Vec<Authored<P>>> // Each todo's candidate records at…
fn flatten<E: History>(prodrome: &Prodrome<E>, at: Instant, policy: &impl Policy<E>) -> Result<BTreeMap<E::Key, Term>, FplError> // Each entity's history as of `at`,…
fn price<E: Price>(registers: &E::Registers<'_>) -> Result<Option<Term>, FplError> // The price of a reading (design §4)
fn link_specs<'a, K: AsRef<str> + 'a>(functions: &BTreeMap<K, Term>, known: impl IntoIterator<Item = &'a K>) -> BTreeMap<String, Term> // The functions of `flatten` in the…
fn member<E: History + Bind>(prodrome: &Prodrome<E>, at: Instant, policy: &impl Policy<E>) -> Result<fpl::Member, FplError> // One prodrome in the form that a…
fn stores<E: History + Bind>(folded: &Folded<E>, bodies: &Library, at: Instant, policy: &impl Policy<E>) -> Result<fpl::Stores, FplError> // The prodromes of a replica as a set…
fn bodies<A>(nodes: &[Node<Both<A, Definitions>>]) -> Library // The bodies of each prodrome (SPEC…
fn prodrome_of(genesis: Option<&prodrome_data::event::Hash>) -> fpl::Prodrome // The prodrome that `genesis` begins

### groups
type Located = (Prodrome, TodoId) // A todo of a set of stores
fn located<P: Payload>(entry: &Entry<TodoEvent<P>>) -> Located // The todo that `entry` is in a set…
enum Root { Missing, One, Several } // The group of a store that no group…
enum Shape { Leaf, Loop, Lacking, Group } // A group, with each member below it
  fn at(&self) -> Option<&Located>
  fn term(&self) -> Result<Term, FplError>
  fn lacks(&self) -> Vec<Lack>
struct Plan // The groups of a set of stores, the…
  fn read_with<P: Payload>(set: &[Entry<TodoEvent<P>>], objective: &Located, now: Instant, moves: &Moves, against: &Stores) -> Result<Plan, FplError>
  fn gaps_with<P: Payload>(set: &[Entry<TodoEvent<P>>], objective: &Located, now: Instant, moves: &Moves, against: &Stores, step: Step) -> Result<BTreeMap<Located, Gap>, FplError>
  fn anchors_with<P: Payload>(set: &[Entry<TodoEvent<P>>], now: Instant, moves: &Moves, against: &Stores) -> Anchors
  fn read_unpriced<P: Payload>(set: &[Entry<TodoEvent<P>>], now: Instant, moves: &Moves, against: &Stores) -> Result<Plan, FplError>
  fn root(&self, store: &Prodrome) -> Root
  fn group(&self, at: &Located) -> Option<&Group>
  fn groups_of(&self, at: &Located) -> impl Iterator<Item = &Located>
  fn shape(&self, at: &Located) -> Option<Shape>
  fn price(&self, at: &Located) -> Option<f64>
  fn reading(&self, at: &Located) -> Option<f64>
  fn lacks(&self, at: &Located) -> Vec<Lack>
fn in_force(spec: &Term, now: Instant) -> &Term // The term in force at `now` of the…
struct Moves(_) // The todos that the effects in force…
  fn of<P: Payload>(entries: &[Entry<TodoEvent<P>>]) -> Moves
  fn is_empty(&self) -> bool
  fn contains(&self, at: &Located) -> bool
struct Groups // The groups among some todos, the…
  fn of<'a>(stores: &Stores, terms: impl IntoIterator<Item = (Located, &'a Term)>) -> Groups
  fn read<P: Payload>(entries: &[Entry<TodoEvent<P>>], now: Instant, stores: &Stores) -> Groups
  fn root(&self, store: &Prodrome) -> Root
  fn group(&self, at: &Located) -> Option<&Group>
  fn nodes(&self) -> impl Iterator<Item = &Located>
  fn groups_of(&self, at: &Located) -> impl Iterator<Item = &Located>

### join
enum Pin { Any, Genesis } // Which store the person who wrote an…
struct Address<E> { dag, pin } // One address of a list
enum Placed { In, Unpinned } // Where an address goes in the list
struct Store { first, others } // One store of the list
  fn addresses(&self) -> impl Iterator<Item = usize> + '_
enum Listing { Listed, BesideLegacy } // Whether the list shows the rows of…
struct Part { store, genesis, prodrome, objects, listing } // One prodrome of a store
struct Grouped<E> { placed, stores, parts, union } // The addresses, grouped
fn group<E: Schema>(addresses: Vec<Address<E>>) -> Grouped<E> // The addresses, grouped into stores…
enum Wait { Loaded, Unheld, Elsewhere } // What a reference in force of a row…
struct Line<E: Row> { part, entry, waits, by } // One row of the list
  impl<E: Row + Bind> Line<E>
    fn node(&self) -> Node
struct Listed<E: Row> { set, lines } // The rows of the list, and the set…
fn list<E>(grouped: &Grouped<E>, t: Datetime, policy: &impl Policy<E::Side>) -> Result<Listed<E::Side>, ProdromeError> // Every entity of every listed…

### link
const DEFAULT_PERCENT: f64 // The percent that a todo with no…
enum Refused { NoSuchTodo, Costs, Store, Fpl } // A refusal of the writer
struct Mover { todo, effects } // The effects in force of a todo,…
struct Links<P> { events, written, defaulted, kept } // The writes that replace the effects…
fn movers<P: Payload>(rows: &[Entry<TodoEvent<P>>]) -> Vec<Mover> // The todos with effects in force,…
fn costs(movers: &[Mover]) -> usize // The number of cost moves (`AtMost`)…
fn offset_of(judged: f64, mv: &Move) -> f64 // The offset of the link that…
fn write<P: Payload>(rows: &[Entry<TodoEvent<P>>], at: Datetime, actor: &str, note: &str, todo: TodoId, effects: Effects) -> Result<Vec<TodoEvent<P>>, Refused> // The events that write the effects…
fn deadline_of<P: Payload>(entry: &Entry<TodoEvent<P>>, at: Datetime) -> Option<Instant> // The deadline of the own course of a…
fn link<P: Payload>(rows: &[Entry<TodoEvent<P>>], at: Datetime, actor: &str, note: &str, movers: &[Mover]) -> Result<Links<P>, Refused> // The links of `movers`, read at `at`
fn goals_of<P: Payload>(rows: &[Entry<TodoEvent<P>>], todo: &TodoId, at: Datetime) -> Vec<TodoId> // The goals whose group in force at…
fn cleared<P: Payload>(movers: &[Mover], at: Datetime, actor: &str, note: &str) -> Result<Vec<TodoEvent<P>>, ProdromeError> // The `EffectsRevised` that leaves…

### names
struct Names(_) // The names of the bodies of each…
  fn read<A>(nodes: &[Node<Both<A, Definitions>>], policy: &impl Policy<Definitions>) -> Names
  fn of(&self, prodrome: &Prodrome) -> &Named
  fn iter(&self) -> impl Iterator<Item = (&Prodrome, &Named)>
struct Named(_) // The names of the bodies of one…
  fn none() -> &'static Named
  fn reads(&self, name: &Word) -> Option<&Reads>
  fn resolve(&self, word: &Word) -> Result<&Hash, Unresolved<'_>>
  fn iter(&self) -> impl Iterator<Item = (&Word, &Reads)>
  fn naming(&self, hash: &Hash) -> Naming<'_>
  fn reads_alone(&self, hash: &Hash) -> Option<&Word>
  fn head(&self, hash: &Hash) -> Head<'_>
enum Reads { One, Conflict, Claimed } // What the register of a name reads…
struct Naming<'n> { names, conflicts, claims, was } // The names of one body in one…
enum Unresolved<'n> { Undefined, Conflict, Claimed } // Why a word names no one body
enum Head<'n> { Name, InConflict, Unnamed } // The word that a reader prints for a…

### schema
trait Price: Schema // A schema's price
  fn terms(registers: &Self::Registers<'_>) -> Result<Vec<Term>, FplError>
trait History: Price // A price that changes with the…
  fn moment(now: &Self::Registers<'_>, first: &Self::Registers<'_>, head: Option<&Term>) -> Result<Vec<Term>, FplError>
trait Bind: Schema<Key: AsRef<str>> // What an FPL `Ref` reads of an…
  fn bind(key: &Self::Key, registers: &Self::Registers<'_>, env: &mut Env)
trait Row: Schema // What a row of the list shows of an…
  type Reading: Clone + PartialEq + std::fmt::Debug
  fn disputes(confirmed: &Self::Reading, claimed: &Self::Reading) -> bool
  fn unconfirmed(registers: &Self::Registers<'_>, policy: &impl Policy<Self>) -> bool

### sides
trait Sided: Schema // A schema whose store a reader of…
  type Side: Schema
  fn on_side(event: &Self) -> Option<&Self::Side>
  fn side_vocabulary(vocabulary: &Self::Vocabulary) -> &<Self::Side as Schema>::Vocabulary
  fn sides(nodes: Vec<Node<Self>>) -> (Vec<Node<Self::Side>>, Library)
  fn names(nodes: &[Node<Self>], policy: &impl Policy<Definitions>) -> Names

### todo
struct Reading { outcome, content, effects } // What a todo's row shows (SPEC §6.7)

### view
enum Standing { Value, OnLoop, Unknown } // What an entity reads at the moment…
struct Price // An entity's fulfillment function…
  fn read(spec: Term, linked: Linked, node: &fpl::Node, stores: &Stores, now: Instant, env: &Env) -> Price
  fn spec(&self) -> &Term
  fn linked(&self) -> &Linked
  fn standing(&self) -> &Standing
struct Unlinked<'e> { nodes, home, names } // The nodes that an entity's walk…
  fn named(self, names: &'e Named) -> Unlinked<'e>
struct Loop<'e> { path, home } // The path of the loop through an…
enum Provisional { Claimed, Content, ClaimedAndContent } // The reason that a reader sees…
enum Confidence { Confirmed, Provisional } // Whether the answer for this entity…
  fn of(claimed: bool, content: bool) -> Confidence
  fn is_provisional(self) -> bool
struct Entry<E: Row> { genesis, key, reading, claim, confidence, price, conflicts, stream, begun } // One entity, as the folds see it at…
  impl<E: Row> Entry<E>
    fn value(&self) -> Result<Option<f64>, Unlinked<'_>>
    fn linked(&self) -> &Linked
    fn unlinked(&self) -> Option<Unlinked<'_>>
    fn loop_path(&self) -> Option<&Path>
    fn looped(&self) -> Option<Loop<'_>>
    fn exists_at(&self, t: Datetime) -> bool
  impl<P: Payload> Entry<TodoEvent<P>>
    fn outcome(&self) -> &Candidates
    fn content(&self) -> &[Hash]
    fn state(&self) -> String
    fn at(&self) -> String
    fn claimed(&self) -> String
fn list_order<E: Row>(a: &Entry<E>, b: &Entry<E>) -> Ordering // The list order of SPEC §6.7
fn list_order_by<E: Row, K: Ord>(number: impl Fn(&Entry<E>) -> Option<f64>, tie: impl Fn(&Entry<E>) -> K, a: &Entry<E>, b: &Entry<E>) -> Ordering // The list order of `list_order`,…
fn entries<E: Row + History + Bind>(nodes: &[Node<E>], bodies: &fpl::Library, t: Datetime, policy: &impl Policy<E>) -> Result<Vec<Entry<E>>, ProdromeError> // Every entity that the DAG mentions,…
fn stores_with<E: History + Bind>(nodes: &[Node<E>], bodies: &fpl::Library, t: Datetime, policy: &impl Policy<E>, others: &Stores) -> Result<Stores, ProdromeError> // The set of stores that the rows of…
fn entries_with<E: Row + History + Bind>(nodes: &[Node<E>], bodies: &fpl::Library, t: Datetime, policy: &impl Policy<E>, others: &Stores) -> Result<Vec<Entry<E>>, ProdromeError> // The rows of `nodes`, as `entries`…
struct Read<E: Row> { set, entries } // The rows of `entries_with`, and the…
fn read_with<E: Row + History + Bind>(nodes: &[Node<E>], bodies: &fpl::Library, t: Datetime, policy: &impl Policy<E>, others: &Stores) -> Result<Read<E>, ProdromeError> // The rows of `nodes` and the set…

### waits
enum On { Todo, Lacked } // What a reference in force names
fn on(stores: &Stores, term: &Term, home: &Prodrome, at: Instant) -> Vec<On> // The references in force of `term`,…

### words
const TODO_PREFIX: &str // The prefix of the words of a…
fn number(text: &str) -> Option<f64> // A text that a reader of `--arg`…
fn short(hash: &Hash) -> String // A hash as a reader prints it in a…
struct Shown<'a> { term, named } // A term with each call by its name…
fn word(value: &Value) -> Option<String> // The words that write the argument…
fn words(term: &Term) -> Option<Vec<String>> // The words of each argument of the…
struct Spoken<'a> { hash, named } // The word for a call of the body…
struct Finding<'a> { finding, named } // A finding of a call that did not…
struct Called<'a> { hash, named, bodies } // One body that a function calls, as…
fn calls(term: &Term) -> Vec<&Hash> // Each body that `term` calls, each…
struct Words<'a> { named, .. } // The words of a reading of one…
  fn of(stores: &'a Stores, home: Prodrome, named: &'a Named) -> Words<'a>
  fn bodies(&self) -> &'a Bodies
  fn limit(&self) -> u128
  fn shown(&self, term: &'a Term) -> Shown<'a>
  fn called(&self, hash: &'a Hash) -> Called<'a>
  fn finding(&self, finding: &'a Unexpanded) -> Finding<'a>
  fn waits(&self, term: &Term, at: Instant) -> Vec<Wait>
type Wait = (Option<String>, String) // A reference that a function reads,…

## prodrome-slot

### (root)
fn erase<E, Pol>(store: &EventStore<E, Pol>, keyring: &mut Keyring, name: &Hash) -> Result<Vec<Hash>, ProdromeError> // Destroy the key `name` in…
enum NotOpened { OtherKey, Forged } // Why a key did not open a sealed slot
struct SlotKey // A key that seals slots
  fn from_bytes(secret: [u8; 32]) -> SlotKey
  fn name(&self) -> &Hash
struct TooLong // The content is longer than the…
struct AlreadyHeld(Hash) // The keyring holds the key's name…
enum KeyState<'k> { Live, Expired, Destroyed } // The state of a key that a keyring…
struct Keyring // The keys that one holder keeps, and…
  fn keep(&mut self, key: SlotKey, until: Datetime) -> Result<Hash, AlreadyHeld>
  fn state(&self, name: &Hash, at: Datetime) -> Option<KeyState<'_>>
  fn destroy(&mut self, name: &Hash)
  fn read<'s>(&self, slot: &'s Slot) -> Result<Read<'s>, NotOpened>
  fn erasable<E: Husking<Seal = Hash>>(&self, dag: &Dag<E>, name: &Hash) -> BTreeSet<Hash>
struct Live<'k>(_) // A live key, which seals and opens
  fn opener(&self) -> Opener<'k>
  fn seal(&self, nonce: [u8; 24], content: &[u8]) -> Result<Slot, TooLong>
  fn reseal(&self, from: Opener<'_>, nonce: [u8; 24], sealed: &Sealed) -> Result<Slot, NotResealed>
enum NotResealed { NotOpened, TooLong } // Why a reseal made no slot
struct Opener<'k>(_) // A kept key, which opens what it…
  impl Opener<'_>
    fn name(&self) -> &Hash
    fn open(&self, sealed: &Sealed) -> Result<Vec<u8>, NotOpened>
enum Read<'s> { Open, Closed } // What a holder reads of a slot
struct Sealed // Content sealed under a key
  fn key(&self) -> &Hash
enum Slot { Sealed, Dropped } // A slot of an event
  fn key(&self) -> &Hash
  fn filled(&self) -> Slot
  fn dropped(&self) -> Slot
  fn from_value(value: Value) -> Result<Slot, ProdromeError>
const DROPPED: Constructor // The print of a dropped slot
const SEALED: Constructor // The print of a sealed slot

## prodrome-store

Re-exports from prodrome_data in snapshot: snapshot::*
Re-exports from prodrome_data in store: Form, Hashed, Husk, HuskObject, Husking, NotAHusk, Other, Sender, Stored

### rewrite
fn rewrite<E: Schema, Pol: Policy<E>>(store: &EventStore<E, Pol>, plan: &Plan, map: impl Fn(&E) -> E, sign: &Signers) -> Result<Moved, Refusal> // Rewrite the objects of `store` as…
fn dry_run<E: Schema, Pol: Policy<E>>(store: &EventStore<E, Pol>, plan: &Plan, map: impl Fn(&E) -> E, sign: &Signers) -> Result<Moved, Refusal> // What `rewrite` with the same…
struct Moved(_) // What a rewrite did to each object…
  fn get(&self, old: &Hash) -> Option<&Outcome>
  fn iter(&self) -> impl Iterator<Item = (&Hash, &Outcome)>
enum Outcome { Stays, Renamed, Left } // What a rewrite did to one object
enum Act { Leave, Again } // What a plan says of one object that…
struct Plan(_) // What a caller says of the objects…
  fn act(&self, name: &Hash) -> Option<Act>
enum Refusal { Store, Legacy, Grouped, Husk } // Why a rewrite wrote nothing
struct Signers(_) // The secret keys that a rewrite…

### snapshot
enum Attestation { Standing, Fresh } // What a writer attests of a prodrome
fn attest<E>(dag: &Dag<E>, genesis: Hash) -> Result<Attestation, ProdromeError> // What a writer attests of the…

### store
struct EventStore<E: Schema, Pol = Untrusted> // A store on disk at `root`, of the…
  impl<E: Schema, Pol: Policy<E>> EventStore<E, Pol>
    fn new(root: impl Into<PathBuf>, policy: Pol) -> EventStore<E, Pol>
    fn at(root: impl Into<PathBuf>, policy: Pol, schema: E::Vocabulary) -> EventStore<E, Pol>
    fn doors(&self) -> Doors
    fn with_doors(self, doors: Doors) -> EventStore<E, Pol>
    fn decide(&self) -> Result<Decision<'_, E, Pol>, ProdromeError>
    fn policy(&self) -> &Pol
    fn tips(&self) -> Result<BTreeSet<Hash>, ProdromeError>
    fn heads(&self) -> Result<Heads, ProdromeError>
    fn record_heads(&self) -> Result<Heads, ProdromeError>
    fn manifest(&self) -> Result<usize, ProdromeError>
    fn dag(&self) -> Result<Arc<Dag<E>>, ProdromeError>
    fn folded(&self) -> Result<Arc<Folded<E>>, ProdromeError>
    fn in_genesis(self, genesis: Hash) -> EventStore<E, Pol>
    fn init(&self, label: &str) -> Result<Hash, ProdromeError>
    fn append(&self, event: E) -> Result<Hash, ProdromeError>
    fn append_all(&self, events: impl IntoIterator<Item = E>) -> Result<Vec<Hash>, Stopped>
    fn husk(&self, names: impl IntoIterator<Item = Hash>) -> Result<Vec<Hash>, ProdromeError>
    fn snapshot(&self) -> Result<Hash, ProdromeError>
    fn merge(&self, parents: Option<&[Hash]>, event: Option<E>) -> Result<Hash, ProdromeError>
    fn adopt(&self, source: &EventStore<E, Pol>, digest: &Hash, sender: Sender) -> Result<Hash, ProdromeError>
    fn adopt_objects(&self, objects: &BTreeMap<Hash, String>, digest: &Hash, sender: Sender) -> Result<Hash, ProdromeError>
    fn load(&self, digest: &Hash) -> Result<Envelope<E>, ProdromeError>
    fn fsck(&self) -> Vec<Finding>
    fn ancestors(&self, digest: &Hash) -> Result<BTreeSet<Hash>, ProdromeError>
    fn concurrent(&self, a: &Hash, b: &Hash) -> Result<bool, ProdromeError>
    fn events(&self) -> Result<Vec<E>, ProdromeError>
    fn verify(&self) -> Vec<Finding>
enum Admission { Taken, Refused } // The answer to a unit
struct Refused { unit, why } // A unit that the store refused, and…
enum Unit { One, Group } // What a writer posts as one unit
  fn members(&self) -> Vec<&Hash>
enum Why { Missing, Unread, Unordered, Found } // Why a store refused a unit
struct Decision<'s, E: Schema, Pol> // The store of record under its lock,…
  impl<E: Schema, Pol: Policy<E>> Decision<'_, E, Pol>
    fn dag(&self) -> &Arc<Dag<E>>
    fn folded(&mut self) -> Result<&Arc<Folded<E>>, ProdromeError>
    fn append(&mut self, event: E) -> Result<Hash, ProdromeError>
    fn append_all(&mut self, events: impl IntoIterator<Item = E>) -> Result<Vec<Hash>, Stopped>
    fn husk(&mut self, names: impl IntoIterator<Item = Hash>) -> Result<Vec<Hash>, ProdromeError>
struct Stopped { placed, why } // A run of appends that stopped…
enum Doors { Shared, Alone } // Who may change a store's…
struct MemoryStore<E: Schema> // A replica that holds its objects…
  impl<E: Schema> MemoryStore<E>
    fn at(schema: E::Vocabulary) -> Self
    fn in_genesis(self, genesis: Hash) -> MemoryStore<E>
struct Overlay<E: Schema, B> // A replica over `base`
  impl<E: Schema, B: Replica<E>> Overlay<E, B>
    fn new(base: B) -> Overlay<E, B>
    fn in_genesis(self, genesis: Hash) -> Overlay<E, B>
    fn flush(&self) -> Result<Vec<Hash>, ProdromeError>
    fn accept(&self, chosen: BTreeSet<Hash>) -> Result<Vec<Hash>, ProdromeError>
fn verify_prints(root: &Path) -> Vec<Finding> // Checks law 1 over every file of…
fn accept<E: Schema>(from: &(impl Replica<E> + ?Sized), to: &(impl Replica<E> + ?Sized), chosen: BTreeSet<Hash>, sender: Sender) -> Result<Vec<Hash>, ProdromeError> // The restricted join `to ∪ ↓chosen`…
fn sync<E: Schema>(from: &(impl Replica<E> + ?Sized), to: &(impl Replica<E> + ?Sized), sender: Sender) -> Result<Vec<Hash>, ProdromeError> // The join `to ∪ from` (SPEC §3,…
struct Held<E: Schema> { dag, folded, tips } // What a replica holds, as of one look
trait Replica<E: Schema> // A set of objects named by the hash…
  fn schema(&self) -> &E::Vocabulary
  fn held(&self) -> Result<Held<E>, ProdromeError>
  fn tips(&self) -> Result<BTreeSet<Hash>, ProdromeError>
  fn heads(&self) -> Result<Heads, ProdromeError>
  fn kept(&self, name: &Hash) -> Option<Vec<u8>>
  fn print(&self, name: &Hash) -> Option<Vec<u8>>
  fn append(&self, event: E) -> Result<Hash, ProdromeError>
  fn receive(&self, seeds: BTreeSet<Hash>, print_of: &dyn Fn(&Hash) -> Option<Vec<u8>>, sender: Sender) -> Result<Vec<Hash>, ProdromeError>

### store::frontier
struct Token(_) // The name of a frontier
  fn of(tips: &BTreeSet<Hash>) -> Self
  fn parse(text: &str) -> Result<Self, NotAToken>
  fn to_hex(&self) -> String
struct NotAToken // A text that is not 64 lowercase hex…
enum Since { Nothing, Frontier, Tips } // What the replica holds, as its pull…
enum Reached<'d> { Everything, Known, Unknown } // What a `Since` reaches in the…
struct Unrecorded(String) // The records could not be read or…
enum Unanswered { Unrecorded, Unordered } // A pull that the store of record…
trait Records: Send + Sync // The host's place for the frontiers
  fn tips(&self, store: &str, token: &Token) -> Result<Option<BTreeSet<Hash>>, Unrecorded>
  fn keep(&self, store: &str, token: &Token, tips: &BTreeSet<Hash>) -> Result<(), Unrecorded>
  fn let_go(&self, store: &str, token: &Token) -> Result<(), Unrecorded>
  fn ring(&self, store: &str) -> Result<Vec<Token>, Unrecorded>
  fn keep_ring(&self, store: &str, ring: &[Token]) -> Result<(), Unrecorded>
const KEPT: NonZeroUsize // A number of frontiers to keep for…
struct Frontiers // The recorded frontiers of each…
  fn over(records: impl Records + 'static, kept: NonZeroUsize) -> Self
  fn remembered(kept: NonZeroUsize) -> Self
  fn answer<'a, E: Schema>(&'a self, store: &'a str, since: &Since, dag: &'a Dag<E>) -> Result<Lacking<'a, E>, Unanswered>
struct Lacking<'a, E: Schema> // A pull read against a store's…
  impl<E: Schema> Lacking<'_, E>
    fn reached(&self) -> Reached<'_>
    fn lacking(&self) -> &[(&Hash, &Envelope<E>)]
    fn record(self, sent: usize) -> Result<Recorded, Unrecorded>
    fn record_with(self, taken: impl IntoIterator<Item = Hash>) -> Result<Recorded, Unrecorded>
struct Recorded { token, count } // The frontier that an answer recorded

### store::pieces
struct Schedule // The sizes in bytes that the pieces…
  fn new(first: NonZeroUsize, growth: NonZeroUsize, ceiling: NonZeroUsize) -> Result<Self, CeilingBelowFirst>
  fn first(&self) -> NonZeroUsize
  fn after(&self, size: NonZeroUsize) -> NonZeroUsize
struct CeilingBelowFirst { first, ceiling } // A ceiling below the first size,…
fn cut<'o, T, K: Ord>(objects: &'o [T], schedule: &Schedule, bytes: impl Fn(&T) -> usize, group: impl Fn(&T) -> K) -> Vec<&'o [T]> // `objects` cut into pieces, in their…

## prodrome-tags

### (root)
trait Tagging: Clone + Debug + Ord + Send + Sync + 'static // A host's tag sets
  type Target: Literal + Clone + Ord + Debug + Send + Sync + 'static
  type Tag: Literal + Clone + Ord + Debug + Send + Sync + 'static
  const TARGET: &'static str
  const TAG: &'static str

### alias
enum Alias<S: Tagging> { Itself, As } // What a tag's name stands for
type AliasEvent<S> = Event<Alias<S>> // A tag's alias event
type AliasVocabulary<S> = Constructors<Alias<S>> // The vocabulary of the alias schema
struct OfItself<G: std::fmt::Debug>(G) // A tag given as an alias of itself
fn aliased<S: Tagging>(tag: S::Tag, to: S::Tag, at: Datetime, actor: Actor) -> Result<AliasEvent<S>, OfItself<S::Tag>> // `tag` made an alias of `to` by…
fn unaliased<S: Tagging>(tag: S::Tag, at: Datetime, actor: Actor) -> Result<AliasEvent<S>, OfItself<S::Tag>> // `tag` made a name of its own again…

### membership
enum Presence { Off, On } // Whether a tag is on a target
struct Pair<S: Tagging> { target, tag } // The key of a membership
struct Membership<S> // The body of a membership event
  fn presence(&self) -> Presence
type MembershipEvent<S> = Event<Membership<S>> // A tag put on a target or taken off…
type MembershipVocabulary<S> = Constructors<Membership<S>> // The vocabulary of the membership…
fn added<S: Tagging>(target: S::Target, tag: S::Tag, at: Datetime, actor: Actor) -> MembershipEvent<S> // `tag` put on `target` by `actor`
fn removed<S: Tagging>(target: S::Target, tag: S::Tag, at: Datetime, actor: Actor) -> MembershipEvent<S> // `tag` taken off `target` by `actor`

### set
struct TagSet<S: Tagging> // The tags on each target, and what…
  impl<S: Tagging> TagSet<S>
    fn of(memberships: &Prodrome<MembershipEvent<S>>, aliases: &Prodrome<AliasEvent<S>>) -> Self
    fn spelling(&self, name: &S::Tag) -> S::Tag
    fn names(&self, name: &S::Tag) -> BTreeSet<S::Tag>
    fn tags(&self, target: &S::Target) -> BTreeSet<S::Tag>
    fn memberships(&self) -> BTreeMap<S::Target, BTreeSet<S::Tag>>
    fn shows(&self, chosen: &BTreeSet<S::Tag>, target: &S::Target) -> bool
    fn disagreements(&self) -> Vec<Disagreement<S>>
    fn add(&self, target: &S::Target, tag: &S::Tag, at: Datetime, actor: &Actor) -> Option<MembershipEvent<S>>
    fn remove(&self, target: &S::Target, tag: &S::Tag, at: Datetime, actor: &Actor) -> Vec<MembershipEvent<S>>
    fn rename(&self, from: &S::Tag, to: &S::Tag, at: Datetime, actor: &Actor) -> Vec<AliasEvent<S>>
enum Disagreement<S: Tagging> { Aliases, Ring } // A place where concurrent renames…

## prodrome-term

Re-exports from prodrome_data in fpl: FplError, Instant, datetime_of, instant_of, iso, parse_iso

### definitions
struct Definition // What a `Defined` gives its name
type Definitions = Event<Definition> // An event of the schema of…
type DefinitionsVocabulary = Constructors<Definition> // The vocabulary of the schema of…
fn mk_defined(name: Word, at: Datetime, actor: Actor, body: Body, note: impl Into<String>) -> Definitions // The event `Defined(name, at, actor,…

### fpl
const PRIORITY_POWER: f64 // The conjunction exponent of a…
const FIRST: Instant // The first instant of the axis
const LAST: Instant // The last instant of the axis
fn parse_body(text: &str) -> Result<Body, BodyError> // The body that `text` writes,…
fn print_body(body: &Body) -> String // The canonical print of a body (SPEC…
enum BodyError { Literal, Inadmissible } // Why a text is not a body
fn checklist(own: Option<Term>, items: usize) -> Result<Option<Term>, FplError> // A todo's fulfillment function from…
fn least_of<T: Stage>(terms: Vec<T>) -> Result<T, FplError> // `Least` of the distinct `terms`, or…
fn mk_absent() -> Term // The term with no value at any…
fn mk_least(terms: Vec<Term>) -> Result<Term, FplError> // It refuses an empty `terms`, so…
fn mk_mean(members: Vec<Member<Term>>, p: f64) -> Result<Term, FplError> // The weighted power mean of…
fn mk_periodic(period: Delta, anchor: Instant, term: Term) -> Result<Term, FplError> // `term` repeated every `period` from…
fn mk_piecewise(head: Term, pieces: Vec<(Instant, Term)>) -> Result<Term, FplError> // A schedule of terms in normal form…
fn mk_recur(todo: String, anchor: Instant, term: Term, pending: Term) -> Result<Term, FplError> // `term` re-anchored to the last…
fn mk_ref(todo: String) -> Result<Term, FplError> // A reference to the fulfillment of…
fn mk_ref_in(store: String, entity: String) -> Result<Term, FplError> // A qualified reference to `entity`…
fn mk_shift(delta: Delta, term: Term) -> Result<Term, FplError> // `term` read `delta` later
fn delta_from_hours(hours: f64) -> Delta // `timedelta(hours=…)` for a float,…
fn div_delta(d: Delta, n: i64) -> Delta // `timedelta / int` — exact…
fn hours(d: Delta) -> f64 // The span in hours, as a float
fn total_seconds(d: Delta) -> f64 // `timedelta.total_seconds()`
type Delta = Duration // A signed span, printed as…
type Candidates = BTreeSet<Option<Outcome>> // A register's candidate bindings…
struct Env { outcomes, tended } // A snapshot of history (SPEC §6.1)
  fn new() -> Env
  fn bind(&mut self, event: impl Into<String>, outcome: Outcome)
enum Outcome { Completed, Cancelled } // The end of a named event that…
  fn kind(&self) -> &'static str
fn parse_term(text: &str) -> Result<Term, FplError> // The inverse of `print_term`,…
fn print_term(term: &Term) -> String // The canonical print of a term (SPEC…

### schedule
struct Schedule<A, S: Scalars = Given> // A step function of time
  impl<A, S: Scalars> Schedule<A, S>
    fn head(&self) -> &A
    fn knots(&self) -> &[(S::At, A)]
    fn pieces(&self) -> impl Iterator<Item = &A>
    fn map<B>(self, mut f: impl FnMut(A) -> B) -> Schedule<B, S>
    fn traverse<'a, B, E>(&'a self, mut f: impl FnMut(&'a A) -> Result<B, E>) -> Result<Schedule<B, S>, E>
  fn constant(value: A) -> Schedule<A>
  fn new(head: A, knots: Vec<(Instant, A)>) -> Result<Schedule<A>, Unordered>
  fn of(head: A, knots: BTreeMap<Instant, A>) -> Schedule<A>
  fn at(&self, t: Instant) -> &A
  fn since(&self, t: Instant) -> (Option<Instant>, &A)
  fn onward(&self, t: Instant) -> Schedule<(Instant, &A)>
  fn last(&self) -> &A
  fn shift(self, by: Delta) -> Schedule<A>
  fn zip<B>(self, other: Schedule<B>) -> Schedule<(A, B)>
  fn sequence(schedules: impl IntoIterator<Item = Schedule<A>>) -> Schedule<Vec<A>>
  fn normal(self) -> Schedule<A>
  fn next_change(&self, t: Instant) -> Option<Instant>
  impl<A> Schedule<Schedule<A>>
    fn join(self) -> Schedule<A>
struct Unordered { before, after } // The refusal of `Schedule::new`

### term
fn mk_body(draft: Draft) -> Result<Body, Inadmissible> // The draft as a body, where its…
struct Body // A body that `mk_body` admitted,…
  fn draft(&self) -> &Draft
  fn sorts(&self) -> &[Sort]
  fn hash(&self) -> &Hash
enum BodyF<A> { Kernel, Ref, Call, Arg } // One layer of a body
  fn traverse<'a, B, E>(&'a self, mut f: impl FnMut(&'a A) -> Result<B, E>) -> Result<BodyF<B>, E>
  fn children(&self) -> Vec<&A>
struct Draft // The fixed point `Draft ≅ BodyF…
  fn new(layer: BodyF<Draft>) -> Draft
  fn depth(&self) -> usize
  fn cata<R>(&self, mut alg: impl FnMut(BodyF<R>) -> R) -> R
enum Inadmissible { TwoSorts, Unused, Misplaced, Named, RefIn, TooDeep } // Why `mk_body` refuses a body
struct Closed // The fixed point `Closed ≅ KernelF…
  fn new(layer: KernelF<Closed>) -> Closed
  fn checked(layer: KernelF<Closed>) -> Result<Closed, FplError>
  fn depth(&self) -> usize
  fn of(term: &Term) -> Option<Closed>
  fn term(&self) -> Term
  fn printable(&self) -> Result<Term, FplError>
  fn normalize(&self) -> Closed
  fn cata<R>(&self, mut alg: impl FnMut(KernelF<R>) -> R) -> R
  fn para<R>(&self, mut alg: impl FnMut(KernelF<(&Closed, R)>) -> R) -> R
  fn any(&self, node: impl Fn(&KernelF<bool>) -> bool) -> bool
const DEPTH: usize // The greatest depth of a term that…
fn expand(term: &Term, bodies: &Bodies, limit: u128) -> Expanded // `term` with each call replaced by…
fn mk_call(bodies: &Bodies, definition: Hash, args: Vec<Argument<Term>>) -> Result<Term, Unexpanded> // A call of the body `definition`…
struct Bodies(_) // A set of bodies, each under its own…
  const fn new() -> Bodies
  fn none() -> &'static Bodies
  fn with(mut self, body: Body) -> Bodies
  fn get(&self, hash: &Hash) -> Option<&Body>
  fn iter(&self) -> impl Iterator<Item = &Body>
struct Expanded // The fixed point `Expanded ≅…
  fn new(layer: ExpandedF<Expanded>) -> Expanded
  fn depth(&self) -> usize
  fn cata<R>(&self, mut alg: impl FnMut(ExpandedF<R>) -> R) -> R
  fn try_cata<R, E>(&self, mut alg: impl FnMut(ExpandedF<R>) -> Result<R, E>) -> Result<R, E>
  fn closed(&self) -> Option<Closed>
  fn finding(&self) -> Option<Unexpanded>
enum ExpandedF<A> { Kernel, Ref, Unexpanded } // One layer of an expanded term
  fn traverse<'a, B, E>(&'a self, f: impl FnMut(&'a A) -> Result<B, E>) -> Result<ExpandedF<B>, E>
  fn children(&self) -> Vec<&A>
struct Said<'a> // A finding in the words of its…
enum Unexpanded { Undefined, Unfit, TooLarge, TooDeep } // Why a call did not expand
  fn definition(&self) -> &Hash
  fn shown<'a>(&'a self, hash: &'a dyn fmt::Display) -> Said<'a>
enum Unfit { Count, Sort, Value, Bound } // How a call does not fit its body
fn gas(term: &Term, bodies: &Bodies) -> u128 // The gas of `term` under `bodies`
enum At { Lit, Arg } // An instant field of a body
struct Given // The fields of a term that a store…
struct Hole { index, sort } // A parameter as the listing of a…
struct Holed // The fields of a body…
enum Number { Lit, Unit, Real } // A number field of a body
struct Param(u16) // The index of a parameter of a body,…
trait Scalars: Clone + Debug + PartialEq // The type of each kind of field of a…
  type Hole: Clone + Debug + PartialEq
  fn literal_number(number: f64) -> Self::Number
  fn literal_span(span: Delta) -> Self::Span
enum Sort { Term, Unit, Real, Instant, Span, Entity } // The kind of value that a parameter…
  fn name(self) -> &'static str
  fn named(name: &str) -> Option<Sort>
  fn byte(self) -> u8
enum Span { Lit, Arg } // A span field of a body

### term::functor
enum KernelF<A, S: Scalars = Given> { Flat, Decay, Curve, Conj, Least, Mean, Offset, Gate, Shift, Within, Importance, After, Recur, Periodic, Piecewise, OffsetBy, Absent } // One layer of the kernel
  impl<A, S: Scalars> KernelF<A, S>
    fn traverse<'a, B, E>(&'a self, mut f: impl FnMut(&'a A) -> Result<B, E>) -> Result<KernelF<B, S>, E>
    fn children(&self) -> Vec<&A>
    fn each_child<'a>(&'a self, mut f: impl FnMut(&'a A))
    fn kind(&self) -> &'static str
enum TermF<A> { Kernel, Ref, Call } // One layer of a term that a store…
  fn traverse<'a, B, E>(&'a self, mut f: impl FnMut(&'a A) -> Result<B, E>) -> Result<TermF<B>, E>
  fn children(&self) -> Vec<&A>
  fn each_child<'a>(&'a self, mut f: impl FnMut(&'a A))
  fn kind(&self) -> &'static str
enum Argument<A, S: Scalars = Given> { Term, Number, At, Span, Entity } // One argument of a call, as its…
  impl<A, S: Scalars> Argument<A, S>
    fn traverse<'a, B, E>(&'a self, f: impl FnOnce(&'a A) -> Result<B, E>) -> Result<Argument<B, S>, E>
struct Member<A, S: Scalars = Given> { weight, term } // A member of a `Mean`
struct CurvePoint<S: Scalars = Given> { at, value, label } // A named landmark on a `Curve`
struct Term // The fixed point `Term ≅ TermF…
  fn new(layer: TermF<Term>) -> Self
  fn depth(&self) -> usize
  fn cata<R>(&self, mut alg: impl FnMut(TermF<R>) -> R) -> R
  fn try_cata<R, E>(&self, mut alg: impl FnMut(TermF<R>) -> Result<R, E>) -> Result<R, E>
  fn para<R>(&self, mut alg: impl FnMut(TermF<(&Term, R)>) -> R) -> R
  fn any(&self, node: impl Fn(&TermF<bool>) -> bool) -> bool

### term::hash
struct Hashed // A term with its hash at each node,…
  fn of(term: &Term) -> Hashed
  fn hash(&self) -> &Hash
  fn layer(&self) -> &TermF<Hashed>
fn stored(term: &Term, object: &Hash, holder: &mut impl Holder<Hash>) -> (Hash, Outcome) // The hash of a stored term, cached…
fn own<A>(layer: &TermF<A>) -> Vec<u8> // The bytes `own(layer)`
fn body_own<A>(layer: &BodyF<A>) -> Vec<u8> // The bytes `own(layer)` of a layer…

### term::schema
enum Slot<A, H = Infallible> { Real, At, Span, Text, Nothing, Child, Children, Rows, Hash, Arguments, Arg } // One field of a layer
enum Listing<A, H> { Construct, Hole } // The listing of one layer
fn fields<A>(layer: &TermF<A>) -> (&'static str, Fields<&A>) // The constructor's name and its…
fn body_fields<A>(layer: &BodyF<A>) -> Listing<&A, Hole> // The listing of a layer of a body
fn kernel_fields<A, S: Scalars>(layer: &KernelF<A, S>) -> (&'static str, Fields<&A, S::Hole>) // The constructor's name and its…
trait FieldSource: Sized // A format's reader of the fields of…
  type Scalars: Scalars
  type Child
  fn entity(&mut self, name: &'static str) -> Result<<Self::Scalars as Scalars>::Entity, FplError>
struct Field<T> // One field as a format read it
  impl Field<String>
    fn or_default(self) -> Result<String, FplError>
enum Written<C, S: Scalars> { Kernel, Ref, RefIn, Call } // One constructor as a literal writes…
fn written<F: FieldSource>(kind: &str, source: &mut F) -> Result<Written<F::Child, F::Scalars>, FplError> // The constructor `kind`, with the…
fn build(kind: &str, source: &mut impl FieldSource<Scalars = Given, Child = Term>) -> Result<Term, FplError> // The constructor `kind`, built by…
struct Signatures(_) // The constructor names of SPEC §7…
fn signatures() -> &'static Signatures // The signatures, which the first…

## prodrome-todo

Re-exports from prodrome_data in event: Bound, Level, Likelihood, Move, Outcome, event::*, mk_outcome
Re-exports from prodrome_data in payload: payload::*

### composed
type Composed<P> = Both<TodoEvent<P>, Definitions> // The schema of a store of todos with…
type ComposedVocabulary<P> = Union<TodoVocabulary<P>, DefinitionsVocabulary> // The vocabulary of `Composed`
fn vocabulary<P: Payload>() -> Result<ComposedVocabulary<P>, Collision> // The vocabulary at which a host…

### event
struct Created { todo, at, actor, text, note } // `Created(todo, at, actor, text,…
struct SpecRevised { todo, at, actor, spec, note } // `SpecRevised(todo, at, actor, spec,…
struct Authored<P> { todo, at, actor, payload } // A content record
  impl<P: Payload> Authored<P>
    fn to_value(&self) -> Value
enum TodoEvent<P> { Created, Completed, Cancelled, Reopened, Tended, SpecRevised, EffectsRevised, EntryRevised, Authored } // The closed kinds of the todo schema…
  impl<P: Payload> TodoEvent<P>
    fn at(&self) -> Datetime
    fn kind_name(&self) -> &'static str
fn mk_record<P: Payload>(todo: &str, at: Datetime, actor: &str, payload: P) -> Result<TodoEvent<P>, ProdromeError> // A content record
enum Effects { Open, Due } // What doing a todo does to the…
  fn situations(&self) -> Vec<&TodoId>
struct EffectsRevised { todo, at, actor, effects, note } // `EffectsRevised(todo, at, actor,…
fn mk_entry_revised(todo: &str, at: Datetime, actor: &str, id: Hash, kind: &str, words: &str, state: &str, note: &str) -> Result<EntryRevised, ProdromeError> // The revision of an entry
struct Entry { id, kind, words } // An entry of a todo
enum EntryKind { Note, Decision, Rule } // What an entry is
struct EntryRevised { todo, at, actor, entry, state, note } // `EntryRevised(todo, at, actor,…
  fn in_force(&self) -> Option<&Entry>
enum EntryState { InForce, Retired } // Whether an entry reaches the todos…
trait Word: Copy + 'static // A type that a stored literal holds…
  const ALL: &'static [Self]
  fn as_str(self) -> &'static str
  fn parse(field: &str, text: &str) -> Result<Self, ProdromeError>

### group
const ALL_OF: f64 // The exponent of the rule "all of"
enum Referent { Here, In } // The todo that an edge names, as the…
  fn todo(&self) -> &TodoId
  fn store(&self) -> Option<&TodoId>
struct Edge { member, weight, offset } // A member of a group, with the two…
  fn to(member: TodoId) -> Edge
struct Group // A group
  fn new(exponent: f64, edges: Vec<Edge>) -> Result<Group, FplError>
  fn judging(&self, judged: f64) -> Result<Group, FplError>
  fn with_exponent(&self, exponent: f64) -> Result<Group, FplError>
  fn of_judged(exponent: f64, judged: f64) -> Result<Group, FplError>
  fn with(&self, edges: Vec<Edge>) -> Result<Group, FplError>
  fn without(&self, members: &[Referent]) -> Result<Group, FplError>
  fn of_term(term: &Term) -> Option<Group>
  fn term(&self) -> &Term
  fn term_with(&self, children: Vec<Term>) -> Result<Term, FplError>
  fn exponent(&self) -> f64
  fn judged(&self) -> Option<Level>
  fn edges(&self) -> &[Edge]
  fn rule(&self) -> String

### payload
trait Payload: Record + Clone + PartialEq + Debug + Send + Sync + 'static // The fields of a record (SPEC §4)…
  const VOCABULARY: &'static [Constructor]
  fn spec(&self) -> Option<&Term>
  fn checklist_len(&self) -> usize
const RECORD_PREFIX: &[&str] // The core's fields of the record…
fn record_signature<P: Payload>() -> Vec<&'static str> // The declared field order of the…
fn spec_field(call: &mut Call, name: &str) -> Result<Option<Term>, ProdromeError> // A field that is a term (SPEC §7) or…

### reference
enum NoteSite { Block, Tail, Todo, Created, Category, WaitingOn, Source, Detail, Subtodos } // Where a `Note` attaches
struct Source { sender, subject, date, hash, thread_id, message_id } // The message a todo came from
struct Note { on, lines } // A comment run attached to one field…
struct SubTodo { body, done } // A checklist item inside a todo
struct Todo { kind, created, body, spec, rationale, category, waiting_on, detail, source, subtodos, notes, note } // The reference payload
fn mk_note(on: impl AsRef<str>, lines: Vec<String>) -> Result<Note, ProdromeError> // A note on the site `on`
fn mk_subtodo(body: impl Into<String>, done: bool) -> Result<SubTodo, ProdromeError> // A checklist item
fn mk_todo(kind: impl Into<String>, created: Datetime, body: impl Into<String>, spec: Option<Term>, rationale: Vec<String>, category: impl Into<String>, waiting_on: impl Into<String>, detail: impl Into<String>, source: Option<Source>, subtodos: Vec<SubTodo>, notes: Vec<Note>, note: impl Into<String>) -> Result<Todo, ProdromeError> // Every field of this payload, in…
fn mk_authored(todo: &str, at: Datetime, actor: &str, kind: &str, created: Datetime, body: &str, spec: Option<Term>, rationale: Vec<String>, category: &str, waiting_on: &str, detail: &str, source: Option<Source>, subtodos: Vec<SubTodo>, notes: Vec<Note>, note: &str) -> Result<TodoEvent<Todo>, ProdromeError> // The whole record

### todo
const TODO_SIGNATURES: &[(&str, &[&str])] // The eight todo kinds, each with its…
struct TodoVocabulary<P> // The constructors that the todo…
struct State // The discrete register of a todo's…
struct Spec // The discrete register of a todo's…
struct EffectsOf // The discrete register of a todo's…
struct Content // The discrete register of a todo's…
struct EntryOf // The discrete register of one entry…
struct Registers<'a, P: Payload> { state, spec, content, effects, entries, tended } // One todo's registers at a moment…
  impl<'a, P: Payload> Registers<'a, P>
    fn outcomes(&self) -> Candidates
    fn spec_writes(&self) -> Vec<&'a Stamp<TodoEvent<P>>>
    fn effects_in_force(&self) -> Vec<Effects>
    fn entries_in_force(&self) -> Vec<Entry>
    fn entry_conflicts(&self) -> BTreeMap<Hash, Vec<Hash>>
    fn bind(&self, todo: &TodoId, env: &mut Env)
enum Kind { State, Spec, Content, Effects } // The registers whose frontier can…
  const ALL: [Kind; 4]
enum Write<'e, P> { State, Tend, Spec, Effects, Entry, Content } // What one event writes, once for…
  impl<'e, P: Payload> Write<'e, P>
    fn of(event: &'e TodoEvent<P>) -> impl Iterator<Item = Write<'e, P>>

## prodrome-wire

### (root)
fn json_entries<D, E, P>(rows: &Rows<D, E>, select: &Select) -> Result<Value, Ambiguous> // The answer, as a JSON object with…
struct Ambiguous(TodoId) // Two selected rows have one todo id,…
enum Select { Every, Open, One } // Which rows an answer holds
fn json_calls<E: Row>(entry: &Entry<E>, words: &Words<'_>, at: fpl::Instant) -> [(&'static str, Value); 4] // The four keys of a row that name…
fn json_definitions(names: &Names) -> Value // The names of the bodies of `names`…
fn json_entry<P: Payload>(entry: &Entry<TodoEvent<P>>, words: &Words<'_>, at: fpl::Instant) -> Value // One §6.7 entry as a JSON object…
fn json_path(looped: Loop<'_>) -> Value // The path of a loop as JSON
fn json_literal(value: &literal::Value) -> Value // A §2 literal as JSON, by the…
fn json_record<P: Payload>(record: &Authored<P>) -> Value // One content record
struct Rows<D, E: Sided<Side: Row>> // The rows (§6.7) of a DAG, as the…
  impl<D, E, P> Rows<D, E> where D: Borrow<Dag<E>>, E: Sided<Side = TodoEvent<P>>, P: Payload,
    fn of(dag: D, at: Datetime, policy: &(impl Policy<TodoEvent<P>> + Policy<Definitions>)) -> Result<Self, ProdromeError>
    fn with_stores(dag: D, at: Datetime, policy: &(impl Policy<TodoEvent<P>> + Policy<Definitions>), others: &Stores) -> Result<Self, ProdromeError>
    fn names(&self) -> &Names
    fn words(&self, entry: &Entry<TodoEvent<P>>) -> Words<'_>
    fn dag(&self) -> &Dag<E>
    fn nodes(&self) -> &[Node<TodoEvent<P>>]
    fn stores(&self) -> &Stores
    fn at(&self) -> Datetime
    fn entries(&self) -> &[Entry<TodoEvent<P>>]
