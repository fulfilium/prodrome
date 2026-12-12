//! The options that `#[literal(...)]` gives one item, read once, with the
//! place of the item deciding which options apply.

use proc_macro2::Span;
use syn::{Attribute, LitStr, Path, Result};

use crate::attribute::{self, set, Table};

/// Where an attribute `#[literal(...)]` stands. Each place admits its own
/// options.
#[derive(Clone, Copy)]
pub enum Place {
    /// A struct with named fields, or a unit struct.
    Record,
    /// A struct with one unnamed field.
    Newtype,
    /// An enum.
    Sum,
    /// A variant of an enum.
    Variant,
    /// A named field of a struct or of a variant.
    Field,
    /// The one field of a newtype, or of a variant that holds a record.
    Inner,
}

/// The name of one option.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Rename,
    New,
    Default,
    Skip,
    With,
    Sum,
    Tail,
    Crate,
    Event,
}

impl Table for Key {
    type Place = Place;

    const ATTRIBUTE: &'static str = "literal";
    const ALL: &'static [Key] = &[
        Key::Rename,
        Key::New,
        Key::Default,
        Key::Skip,
        Key::With,
        Key::Sum,
        Key::Tail,
        Key::Crate,
        Key::Event,
    ];
    const UNKNOWN: &'static str = "unknown option of #[literal]: write one of `rename = \"...\"`, \
                                   `new = path`, `default`, `skip`, `with = path`, `sum`, \
                                   `crate = path` or `key = \"...\"`";

    fn word(self) -> &'static str {
        match self {
            Key::Rename => "rename",
            Key::New => "new",
            Key::Default => "default",
            Key::Skip => "skip",
            Key::With => "with",
            Key::Sum => "sum",
            Key::Tail => "tail",
            Key::Crate => "crate",
            Key::Event => "key",
        }
    }

    fn applies_to(self) -> &'static str {
        match self {
            Key::Rename => "a struct with named fields, a variant, or a named field",
            Key::New => "a struct",
            Key::Default | Key::Skip | Key::With | Key::Sum | Key::Tail => "a named field",
            Key::Crate => "a struct or an enum",
            Key::Event => "an enum",
        }
    }

    fn admits(place: Place) -> &'static [Key] {
        match place {
            Place::Record => &[Key::Rename, Key::New, Key::Crate],
            Place::Newtype => &[Key::New, Key::Crate],
            Place::Sum => &[Key::Crate, Key::Event],
            Place::Inner => &[],
            Place::Variant => &[Key::Rename],
            Place::Field => &[
                Key::Rename,
                Key::Default,
                Key::Skip,
                Key::With,
                Key::Sum,
                Key::Tail,
            ],
        }
    }

    fn place_words(place: Place) -> &'static str {
        match place {
            Place::Record => "a struct with named fields",
            Place::Newtype => "a newtype",
            Place::Sum => "an enum",
            Place::Variant => "a variant",
            Place::Field => "a named field",
            Place::Inner => "an unnamed field",
        }
    }
}

/// The options of one item. Each option holds the span that gave it, so
/// that a refusal points at the option.
#[derive(Default)]
pub struct Options {
    pub rename: Option<LitStr>,
    pub new: Option<Path>,
    pub default: Option<Span>,
    pub skip: Option<Span>,
    pub with: Option<Path>,
    pub sum: Option<Span>,
    pub tail: Option<Span>,
    /// The path of the crate of the codec, for a program that does not
    /// import it as `prodrome`.
    pub krate: Option<Path>,
    /// The stored name of the key's field, for an enum that is the body of
    /// an event.
    pub key: Option<LitStr>,
}

impl Options {
    /// The options that the attributes `attrs` give an item at `place`.
    ///
    /// # Errors
    ///
    /// An option that is unknown, given twice, or does not apply at
    /// `place`.
    pub fn read(attrs: &[Attribute], place: Place) -> Result<Options> {
        let mut options = Options::default();
        attribute::read(attrs, place, |key: Key, span, meta| {
            let word = key.word();
            match key {
                Key::Rename => set(&mut options.rename, meta.value()?.parse()?, word, span),
                Key::New => set(&mut options.new, meta.value()?.parse()?, word, span),
                Key::With => set(&mut options.with, meta.value()?.parse()?, word, span),
                Key::Default => set(&mut options.default, span, word, span),
                Key::Skip => set(&mut options.skip, span, word, span),
                Key::Sum => set(&mut options.sum, span, word, span),
                Key::Tail => set(&mut options.tail, span, word, span),
                Key::Crate => set(&mut options.krate, meta.value()?.parse()?, word, span),
                Key::Event => set(&mut options.key, meta.value()?.parse()?, word, span),
            }
        })?;
        Ok(options)
    }
}
