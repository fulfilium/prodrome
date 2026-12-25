//! `#[derive(Literal)]`: the stored form of a type, written from the type.
//! `#[derive(FromJson)]`: the read of a type from JSON, written from the
//! type and its `#[serde(...)]` options.
//! `#[derive(Product)]`: the product of a struct of registers.
//!
//! A type that a store holds needs a `Literal` impl
//! (`prodrome::literal::codec::Literal`): its constructors with their field
//! names, a print and a read. This derive writes all three from the type
//! declaration. `prodrome-data` and `prodrome-core` re-export it, so a
//! program writes `#[derive(prodrome::literal::codec::Literal)]`.
//!
//! See [`macro@Literal`] for the forms, the options and the rule for
//! stored names.

#![forbid(unsafe_code)]
#![warn(clippy::pedantic)]

mod attribute;
mod expand;
mod json;
mod options;
mod product;
mod shape;

use proc_macro::TokenStream;
use syn::{parse_macro_input, DeriveInput};

/// Writes `Literal` for a record, a sum or a newtype.
///
/// # The forms
///
/// - **A record**, a struct with named fields, is one constructor. Its
///   literal is a call `Name(field=value, ...)` with every stored field in
///   declaration order. The derive also writes `Record`, which gives the
///   constructor as data (`Record::CONSTRUCTOR`), the field values, and a
///   read of a call whatever its name (`Record::from_call`). A unit struct
///   is a constructor with no fields.
/// - **A sum**, an enum, has one constructor for each variant. A variant
///   has named fields or none, and its constructor is its own. A variant
///   can instead hold one record or one sum, its one unnamed field, or a
///   `Box` of one: it prints and reads as the calls of that type, with its
///   constructors, so
///   a variant that holds a sum prints several constructors. A read
///   refuses a call of a name that no variant has. Two variants whose
///   constructors have one name are refused when the program compiles.
/// - **A body of an event**, an enum with `#[literal(key = "name")]`, is a
///   sum, and the body of events of `schema::headed` whose key is stored as
///   `name`. Each constructor's fields are `name`, `at` and `actor`, then the
///   variant's fields. The derive also writes
///   `prodrome::schema::headed::Stored`, the stored form that the host's
///   `Body` impl requires. See "A body of an event".
/// - **A newtype**, a struct with one unnamed field, prints and reads as
///   its field.
/// - **A record with a sum**, a struct with named fields of which one is
///   marked `#[literal(sum)]`, has one constructor for each variant of that
///   field's enum. Each constructor's fields are the struct's other fields
///   in declaration order, then the variant's fields. A field marked
///   `#[literal(tail)]` is not in front: it prints after the variant's
///   fields, so the order is the head fields, the variant's fields, then the
///   tail fields, each in declaration order. A read reads the variant first,
///   so a call of an unknown name is refused before any field. The derive
///   also writes `Sum`, so a variant of a sum can hold the record.
///
/// Each field prints and reads through its type's `Literal` impl, whether
/// that impl is derived or written by hand. A derived type is a `Literal`
/// like any other, so a hand-written impl can hold it too.
///
/// # A type with parameters
///
/// A type with type parameters derives. Each impl bounds each type
/// parameter by `Literal`, so `Reply<C>` is a `Literal` where `C` is one,
/// and `Reply<String>` prints as the same sum with `String` in place of
/// `C`. The table of constructors is an array, and the compiler must know
/// its length without the parameter. The derive therefore refuses a variant
/// that holds a type that names a parameter, and a field marked `sum` whose
/// type names one. A body of an event, with `key`, has no parameters.
///
/// ```
/// use prodrome::literal::codec::Literal;
///
/// #[derive(Literal)]
/// enum Reply<C> {
///     Said { content: C },
///     Declined { why: String },
/// }
///
/// assert_eq!(
///     prodrome::literal::print_literal(&Reply::Said { content: 3_u32 }.to_value()),
///     "Said(content=3)"
/// );
/// ```
///
/// # Stored names
///
/// The name of a constructor and the names of its fields are in every
/// stored object, and the hash of an object is the hash of its print. A
/// changed name is therefore a changed stored form, and objects of the old
/// form no longer read.
///
/// The rule: a stored name is the Rust identifier (without `r#`), unless
/// `#[literal(rename = "...")]` gives one. To rename the Rust item and keep
/// the stored form, give the old name with `rename`. Every derived type
/// gives its constructors as data in `Literal::CONSTRUCTORS`, each with its
/// stored fields in print order. A schema pins the constructors of all its
/// types in one test, so that a rename that changes a stored name fails the
/// test. The reference schema of `prodrome-core` does this in
/// `core/tests/all/derive.rs`.
///
/// # Options
///
/// - `#[literal(rename = "Name")]` on a struct, a variant or a named field:
///   the stored name.
/// - `#[literal(default)]` on a field: a call that lacks the field reads as
///   the `Default` of the type that the field reads as. The print always
///   holds the field.
/// - `#[literal(skip)]` on a field: the literal does not hold the field, and
///   a read sets it to its type's `Default`.
/// - `#[literal(with = path)]` on a field: the field prints with
///   `path::to_value(&field) -> Value` and reads with
///   `path::from_field(Value, &dyn Display) -> Result<T, ProdromeError>`.
///   `prodrome::literal::codec::text_field` and
///   `prodrome::literal::codec::blank_field`
///   are two such modules. With the feature `json` of the crate,
///   `prodrome::literal::codec::json_field` is a third: it stores any serde
///   value as its JSON text in one string field.
/// - `#[literal(sum)]` on one field of a struct: the field's enum names the
///   constructor (see "A record with a sum").
/// - `#[literal(tail)]` on a field of a struct that has a field marked `sum`:
///   the field prints after the fields of the variant, and not before them.
/// - `#[literal(crate = path)]` on a struct or an enum: the path of the
///   crate that holds the codec, in the code that the derive writes. The
///   default is `::prodrome`, the name of `prodrome-core`. A program that
///   depends on `prodrome-data` alone gives `prodrome_data` here. A program
///   that imports `prodrome-core` under another name, for example with
///   `package = "prodrome-core"` in its manifest, gives that name.
/// - `#[literal(key = "name")]` on an enum: the enum is the body of an event
///   whose key is stored as `name` (see "A body of an event").
/// - `#[literal(new = path)]` on a struct: a read calls
///   `path(field, ...) -> Result<Self, ProdromeError>` with the stored fields
///   in print order, so that a smart constructor checks the value. With
///   `new`, a field may read as another type than its own: the type that
///   its `with` module returns.
///
/// # Refusals
///
/// The derive refuses a type that has no literal form, with a message that
/// says what to write: a struct with two or more unnamed
/// fields, a variant with unnamed fields other than one record, an enum
/// with no variants, a union, two constructors of a sum with one name, two
/// fields of a constructor with one name, a stored name that the literal
/// grammar cannot read, two fields marked `sum` in one struct, a held type
/// or a sum field whose type names a type parameter, a body of an event
/// with a parameter, and a field name that is both one of the struct's and
/// one of a variant's. Two of
/// these refusals are checks that the compiler evaluates, because the
/// derive of one type does not see the declaration of another: a field
/// name that is both the struct's and a variant's, and two constructors of
/// one name where a variant holds a record or a sum. The message names the field,
/// or the sum.
///
/// ```compile_fail
/// #[derive(prodrome::literal::codec::Literal)]
/// enum Shape {
///     Circle(u32, u32),
/// }
/// ```
///
/// ```compile_fail
/// use prodrome::literal::codec::Literal;
///
/// #[derive(Literal)]
/// struct Draft {
///     to: String,
/// }
///
/// #[derive(Literal)]
/// #[literal(rename = "Draft")]
/// struct Reply {
///     to: String,
/// }
///
/// #[derive(Literal)]
/// enum Proposal {
///     New(Draft),
///     Answer(Reply),
/// }
/// ```
///
/// ```compile_fail
/// use prodrome::literal::codec::Literal;
///
/// #[derive(Literal)]
/// struct Wrapped<T> {
///     value: T,
/// }
///
/// #[derive(Literal)]
/// enum Reply<T> {
///     Held(Wrapped<T>),
/// }
/// ```
///
/// ```compile_fail
/// #[derive(prodrome::literal::codec::Literal)]
/// enum Verdict {
///     Accept,
///     #[literal(rename = "Accept")]
///     Approve,
/// }
/// ```
///
/// ```compile_fail
/// use prodrome::literal::codec::Literal;
///
/// #[derive(Literal)]
/// enum Shape {
///     Opened { at: String },
/// }
///
/// #[derive(Literal)]
/// struct Line {
///     at: String,
///     #[literal(sum)]
///     shape: Shape,
/// }
/// ```
///
/// ```compile_fail
/// use prodrome::literal::codec::Literal;
///
/// #[derive(Literal)]
/// enum Question {
///     Forget,
/// }
///
/// #[derive(Literal)]
/// enum Query {
///     Forget,
/// }
///
/// #[derive(Literal)]
/// enum Said {
///     Asked(Question),
///     Queried(Query),
/// }
/// ```
///
/// # A record
///
/// ```
/// use prodrome::literal::codec::{Literal, Record};
/// use prodrome::literal::{print_literal, Value};
///
/// /// A comment on a review, by `ada`.
/// #[derive(Debug, PartialEq, Literal)]
/// #[literal(rename = "Comment")]
/// struct Remark {
///     author: String,
///     lines: Vec<String>,
///     #[literal(default)]
///     resolved: bool,
/// }
///
/// let remark = Remark {
///     author: "ada".to_owned(),
///     lines: vec!["one".to_owned()],
///     resolved: false,
/// };
/// assert_eq!(
///     print_literal(&remark.to_value()),
///     "Comment(author='ada', lines=('one',), resolved=False)"
/// );
/// assert_eq!(Remark::CONSTRUCTOR, ("Comment", &["author", "lines", "resolved"][..]));
/// assert_eq!(Remark::from_value(remark.to_value()), Ok(remark));
///
/// // A call that lacks `resolved` reads it as `false`.
/// let short = Value::call(
///     "Comment",
///     vec![
///         ("author".to_owned(), Value::str("ada")),
///         ("lines".to_owned(), Value::Tuple(vec![])),
///     ],
/// );
/// assert!(!Remark::from_value(short).expect("a comment").resolved);
/// ```
///
/// # A sum
///
/// ```
/// use prodrome::literal::codec::Literal;
/// use prodrome::literal::print_literal;
///
/// /// What a reviewer decided.
/// #[derive(Debug, PartialEq, Literal)]
/// enum Verdict {
///     Accept,
///     Revise { reason: String },
/// }
///
/// let verdict = Verdict::Revise { reason: "typo".to_owned() };
/// assert_eq!(print_literal(&verdict.to_value()), "Revise(reason='typo')");
/// assert_eq!(print_literal(&Verdict::Accept.to_value()), "Accept()");
/// assert_eq!(
///     Verdict::CONSTRUCTORS,
///     &[("Accept", &[][..]), ("Revise", &["reason"][..])]
/// );
/// assert_eq!(Verdict::from_value(verdict.to_value()), Ok(verdict));
/// ```
/// # A sum whose variant holds a record
///
/// ```
/// use prodrome::literal::codec::{Literal, Record};
/// use prodrome::literal::print_literal;
///
/// /// A mail that a proposal would send.
/// #[derive(Debug, PartialEq, Literal)]
/// #[literal(rename = "Email")]
/// struct Draft {
///     to: String,
/// }
///
/// /// What a proposal would do.
/// #[derive(Debug, PartialEq, Literal)]
/// enum Proposal {
///     Email(Draft),
///     Dropped,
/// }
///
/// let proposal = Proposal::Email(Draft { to: "ada".to_owned() });
/// assert_eq!(print_literal(&proposal.to_value()), "Email(to='ada')");
/// assert_eq!(Proposal::CONSTRUCTORS, &[Draft::CONSTRUCTOR, ("Dropped", &[][..])]);
/// assert_eq!(Proposal::from_value(proposal.to_value()), Ok(proposal));
/// ```
///
/// # A sum whose variant holds a sum
///
/// ```
/// use prodrome::literal::codec::Literal;
/// use prodrome::literal::print_literal;
///
/// /// What a question asks for.
/// #[derive(Debug, PartialEq, Literal)]
/// enum Ask {
///     AskedForget { topic: String },
///     AskedRetract,
/// }
///
/// /// What a conversation says: the constructors of `Ask`, and one more.
/// #[derive(Debug, PartialEq, Literal)]
/// enum Said {
///     Asked(Ask),
///     Stopped,
/// }
///
/// let said = Said::Asked(Ask::AskedForget { topic: "tea".to_owned() });
/// assert_eq!(print_literal(&said.to_value()), "AskedForget(topic='tea')");
/// assert_eq!(
///     Said::CONSTRUCTORS,
///     &[
///         ("AskedForget", &["topic"][..]),
///         ("AskedRetract", &[][..]),
///         ("Stopped", &[][..]),
///     ]
/// );
/// assert_eq!(Said::from_value(said.to_value()), Ok(said));
/// ```
///
/// # A record with a sum
///
/// ```
/// use prodrome::literal::codec::Literal;
/// use prodrome::literal::print_literal;
///
/// /// What a line of a log says.
/// #[derive(Debug, PartialEq, Literal)]
/// enum Shape {
///     Opened { title: String },
///     Paused,
/// }
///
/// /// A line of a log: the fields of every line, and its shape.
/// #[derive(Debug, PartialEq, Literal)]
/// struct Line {
///     actor: String,
///     #[literal(sum)]
///     shape: Shape,
/// }
///
/// let line = Line {
///     actor: "ada".to_owned(),
///     shape: Shape::Opened { title: "draft".to_owned() },
/// };
/// assert_eq!(print_literal(&line.to_value()), "Opened(actor='ada', title='draft')");
/// assert_eq!(
///     Line::CONSTRUCTORS,
///     &[("Opened", &["actor", "title"][..]), ("Paused", &["actor"][..])]
/// );
/// assert_eq!(Line::from_value(line.to_value()), Ok(line));
/// ```
///
/// # A body of an event
///
/// An enum with `#[literal(key = "name")]` is the body of an event of
/// `schema::headed`: an `Event<Said>` prints as `Constructor(name, at, actor,
/// <variant's fields>)`. The derive writes `Sum` and `Stored`, which hold how
/// the event prints and reads. The host writes `Body`: the key's type, the
/// registers, `writes`, `asks` and `admits`. The key is one field whose type
/// is a `Literal`.
///
/// ```
/// use std::convert::Infallible;
///
/// use prodrome::event::Actor;
/// use prodrome::fold::sole::{One, Only, Whole};
/// use prodrome::literal::codec::Literal;
/// use prodrome::literal::{print_literal, Datetime};
/// use prodrome::schema::headed::{Body, Event, Stored};
/// use prodrome::schema::Schema;
///
/// /// What an event says of its note.
/// #[derive(Debug, Clone, PartialEq, Literal)]
/// #[literal(key = "note")]
/// enum Said {
///     Titled { title: String },
///     Viewed,
/// }
///
/// impl Body for Said {
///     type Key = String;
///     type Register = Only;
///     type Registers<'a> = One<'a, Whole<Event<Said>>>;
///     type Refusal = Infallible;
///
///     fn writes(&self) -> impl Iterator<Item = Only> {
///         Some(Only).into_iter()
///     }
/// }
///
/// let at = Datetime::new(2026, 10, 1, 12, 0, 0, 0).expect("a date");
/// let ada = Actor::new("ada").expect("an actor");
/// let event = Event::of("n1".to_owned(), at, ada, Said::Titled { title: "tea".to_owned() });
/// assert_eq!(
///     print_literal(&Schema::to_value(&event)),
///     "Titled(note='n1', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', title='tea')"
/// );
/// assert_eq!(
///     Said::EVENTS,
///     &[
///         ("Titled", &["note", "at", "actor", "title"][..]),
///         ("Viewed", &["note", "at", "actor"][..]),
///     ]
/// );
/// ```
#[proc_macro_derive(Literal, attributes(literal))]
pub fn derive_literal(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    shape::Derived::parse(&input)
        .map_or_else(syn::Error::into_compile_error, |derived| {
            expand::expand(&derived)
        })
        .into()
}

/// Writes `prodrome_json::FromJson` for a struct or an enum, from the
/// declaration and its `#[serde(...)]` options, so that a read accepts the
/// text that serde's `Serialize` prints for the type.
///
/// `prodrome-json` re-exports the derive, so a program writes
/// `#[derive(prodrome_json::FromJson)]`. The code that the derive writes
/// calls `::prodrome_json`.
///
/// # The forms
///
/// - A struct with named fields reads from an object. The derive also
///   writes `FromMembers`, the read from the members of an object, so that
///   another struct can hold the struct in a field marked `flatten`.
/// - A struct with one unnamed field reads as its field. A struct with two
///   or more unnamed fields reads from an array of its fields, and a unit
///   struct reads from `null`.
/// - An enum reads as serde tags it: by default a string for a unit
///   variant, or an object of one member whose key names the variant;
///   with `tag`, the member `tag` of the variant's object, and the derive
///   also writes `FromMembers`; with `tag` and `content`, the member `tag`
///   beside the member `content`, and the derive also writes
///   `FromMembers`; with `untagged`, the first variant that reads the value.
///
/// # The rules of a read
///
/// - A read refuses a value of a wrong shape, with its path, as in
///   `[0].text: expected a string, found a number`.
/// - A read refuses a missing field, an `Option` field included. A field
///   marked `default` or `skip_serializing_if` may be missing, and reads as
///   its default; under `default` on the struct, every field may be
///   missing.
/// - A read passes over an unknown key, except under
///   `deny_unknown_fields`, where it refuses the key as serde does. It
///   refuses a key given twice for one field.
/// - A type under `deny_unknown_fields` sees the keys that serde's read
///   gives it. A flattened struct, and a flattened enum with `tag` and
///   `content`, see only their own keys. A flattened enum with `tag` alone
///   sees the keys that the outer struct and the earlier flattened fields
///   do not take, so the order of the flattened fields matters. The
///   content of a variant of an enum with `tag` alone does not hold the
///   tag.
/// - A read refuses a name that no variant has.
///
/// # The options
///
/// The derive reads `rename`, `rename_all`, `tag`, `content`, `untagged`,
/// `deny_unknown_fields`, `default`, `try_from`, `from`, `into` (with
/// `from` or `try_from` of the same type), `transparent`, `skip`,
/// `skip_serializing_if` and `flatten`. It refuses every other option of
/// `#[serde]` when the program compiles, because an option that it does
/// not read could change what serde prints. It refuses `with`: give such a
/// field a type with a hand-written `FromJson`. It refuses a generic type.
///
/// ```compile_fail
/// #[derive(prodrome_json::FromJson)]
/// struct Row {
///     #[serde(alias = "name")]
///     who: String,
/// }
/// ```
///
/// ```compile_fail
/// #[derive(prodrome_json::FromJson)]
/// struct Row {
///     #[serde(with = "a_module")]
///     who: String,
/// }
/// ```
///
/// # An example
///
/// ```
/// use prodrome_json::{from_str, FromJson};
///
/// /// Who said a line.
/// #[derive(Debug, PartialEq, FromJson)]
/// #[serde(tag = "who", rename_all = "lowercase")]
/// enum Speaker {
///     Ada,
///     Guest { name: String },
/// }
///
/// /// A line of a page.
/// #[derive(Debug, PartialEq, FromJson)]
/// struct Row {
///     index: u32,
///     text: String,
///     #[serde(default, skip_serializing_if = "Option::is_none")]
///     at: Option<f64>,
///     #[serde(flatten)]
///     who: Speaker,
/// }
///
/// let rows: Vec<Row> = from_str(
///     r#"[{"index": 0, "text": "hi", "who": "ada"},
///         {"index": 1, "text": "yo", "at": 1.5, "who": "guest", "name": "cy"}]"#,
/// )
/// .expect("two rows");
/// assert_eq!(rows[1].who, Speaker::Guest { name: "cy".to_owned() });
///
/// let refused = from_str::<Vec<Row>>(r#"[{"index": 0, "text": 1, "who": "ada"}]"#);
/// assert_eq!(
///     refused.map_err(|refused| refused.to_string()),
///     Err("[0].text: expected a string, found an integer".to_owned())
/// );
/// ```
#[proc_macro_derive(FromJson, attributes(serde))]
pub fn derive_from_json(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    json::Derived::parse(&input)
        .map_or_else(syn::Error::into_compile_error, |derived| {
            json::expand(&derived)
        })
        .into()
}

/// A struct of registers is their product: the derive writes the impl of
/// `prodrome::fold::Product`, field by field.
///
/// Each field holds one register through `prodrome::fold::Hold`: a `Frontier`
/// for a value that may go back, a `Climb` for an inflationary one, or a
/// holder of the program's own. `#[register(NAME = TYPE)]` gives the
/// register's name, a variant of the schema's `Register`, and its
/// `RegisterType`. The registers are listed in the order of the fields. The
/// compiler refuses a struct that leaves out a name or that gives one name
/// twice. The page of `prodrome::fold::Product` shows an example.
///
/// The struct also derives `Debug`, `Clone`, `PartialEq` and `Default`. A
/// program that does not import the core as `prodrome` writes
/// `#[product(crate = path)]` on the struct.
///
/// A name that no field holds is an error:
///
/// ```compile_fail,E0004
/// # use prodrome::fold::{Discrete, Frontier, Product, RegisterType};
/// # use prodrome::schema::headed::{Body, Event};
/// # use prodrome::literal::codec::Literal;
/// # #[derive(Debug, Clone, PartialEq, Literal)]
/// # #[literal(key = "bed")]
/// # enum Work { Sown { crop: String } }
/// # #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
/// # enum Part { Crop, Water }
/// # impl Body for Work {
/// #     type Key = u32;
/// #     type Register = Part;
/// #     type Registers<'a> = Bed<'a>;
/// #     type Refusal = std::convert::Infallible;
/// #     fn writes(&self) -> impl Iterator<Item = Part> { std::iter::once(Part::Crop) }
/// # }
/// # struct Crop;
/// # impl RegisterType<Event<Work>> for Crop {
/// #     type Value<'e> = Discrete<&'e Work>;
/// #     fn value(event: &Event<Work>) -> Option<Discrete<&Work>> { Some(Discrete(event.body())) }
/// # }
/// #[derive(Debug, Clone, PartialEq, Default, Product)]
/// struct Bed<'a> {
///     #[register(Part::Crop = Crop)]
///     crop: Frontier<'a, Event<Work>>,
/// }
/// ```
#[proc_macro_derive(Product, attributes(register, product))]
pub fn derive_product(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    product::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[cfg(test)]
mod tests;
