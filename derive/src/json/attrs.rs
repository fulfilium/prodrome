//! The options that `#[serde(...)]` gives one item, as `#[derive(FromJson)]`
//! reads them. The derive reads only the options that it honours, and it
//! refuses every other option, so that an option that changes what serde
//! prints cannot pass without the build failing.

use proc_macro2::Span;
use syn::meta::ParseNestedMeta;
use syn::{Attribute, Error, ExprPath, LitStr, Result, Type};

use super::case::Case;
use crate::attribute::{self, set, Table};

/// Where an attribute `#[serde(...)]` stands. Each place admits its own
/// options.
#[derive(Clone, Copy)]
pub enum Place {
    /// A struct with named fields.
    Record,
    /// A struct with unnamed fields, or a unit struct.
    Tuple,
    /// An enum.
    Sum,
    /// A variant of an enum.
    Variant,
    /// A named field of a struct or of a variant.
    Field,
    /// An unnamed field.
    Inner,
}

/// The name of one option.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Key {
    Rename,
    RenameAll,
    Tag,
    Content,
    Untagged,
    DenyUnknownFields,
    Default,
    TryFrom,
    From,
    Into,
    Transparent,
    Skip,
    SkipSerializingIf,
    Flatten,
    With,
}

impl Table for Key {
    type Place = Place;

    const ATTRIBUTE: &'static str = "serde";
    const ALL: &'static [Key] = &[
        Key::Rename,
        Key::RenameAll,
        Key::Tag,
        Key::Content,
        Key::Untagged,
        Key::DenyUnknownFields,
        Key::Default,
        Key::TryFrom,
        Key::From,
        Key::Into,
        Key::Transparent,
        Key::Skip,
        Key::SkipSerializingIf,
        Key::Flatten,
        Key::With,
    ];
    const UNKNOWN: &'static str =
        "#[derive(FromJson)] does not read this option of #[serde], so it could change \
         what serde prints without a change to the read: implement `FromJson` by hand, \
         or use only `rename`, `rename_all`, `tag`, `content`, `untagged`, \
         `deny_unknown_fields`, `default`, `try_from`, `from`, `into`, `transparent`, \
         `skip`, `skip_serializing_if` and `flatten`";

    fn word(self) -> &'static str {
        match self {
            Key::Rename => "rename",
            Key::RenameAll => "rename_all",
            Key::Tag => "tag",
            Key::Content => "content",
            Key::Untagged => "untagged",
            Key::DenyUnknownFields => "deny_unknown_fields",
            Key::Default => "default",
            Key::TryFrom => "try_from",
            Key::From => "from",
            Key::Into => "into",
            Key::Transparent => "transparent",
            Key::Skip => "skip",
            Key::SkipSerializingIf => "skip_serializing_if",
            Key::Flatten => "flatten",
            Key::With => "with",
        }
    }

    fn applies_to(self) -> &'static str {
        match self {
            Key::Rename => "a struct, an enum, a variant, or a named field",
            Key::RenameAll | Key::DenyUnknownFields => "a struct with named fields, or an enum",
            Key::Tag | Key::Content | Key::Untagged => "an enum",
            Key::Default => "a struct with named fields, or a named field",
            Key::TryFrom | Key::From | Key::Into => "a struct or an enum",
            Key::Transparent => "a struct",
            Key::Skip => "a variant, or a named field",
            Key::SkipSerializingIf | Key::Flatten => "a named field",
            Key::With => "a field",
        }
    }

    fn admits(place: Place) -> &'static [Key] {
        match place {
            Place::Record => &[
                Key::Rename,
                Key::RenameAll,
                Key::DenyUnknownFields,
                Key::Default,
                Key::TryFrom,
                Key::From,
                Key::Into,
                Key::Transparent,
            ],
            Place::Tuple => &[
                Key::Rename,
                Key::TryFrom,
                Key::From,
                Key::Into,
                Key::Transparent,
            ],
            Place::Sum => &[
                Key::Rename,
                Key::RenameAll,
                Key::Tag,
                Key::Content,
                Key::Untagged,
                Key::DenyUnknownFields,
                Key::TryFrom,
                Key::From,
                Key::Into,
            ],
            Place::Variant => &[Key::Rename, Key::Skip],
            Place::Field => &[
                Key::Rename,
                Key::Default,
                Key::Skip,
                Key::SkipSerializingIf,
                Key::Flatten,
                Key::With,
            ],
            Place::Inner => &[Key::With],
        }
    }

    fn place_words(place: Place) -> &'static str {
        match place {
            Place::Record => "a struct with named fields",
            Place::Tuple => "a struct with unnamed fields or none",
            Place::Sum => "an enum",
            Place::Variant => "a variant",
            Place::Field => "a named field",
            Place::Inner => "an unnamed field",
        }
    }
}

/// Where a value comes from where a read does not read it.
#[derive(Clone)]
pub enum Fill {
    /// The `Default` of the field's type: `#[serde(default)]`.
    Default,
    /// A call of the function at the path: `#[serde(default = "path")]`.
    Path(ExprPath),
}

/// The options of one item. A flag holds the span that gave it, so that a
/// refusal points at the option.
#[derive(Default)]
pub struct Attrs {
    /// The name that serde reads, where it is not the Rust name.
    pub rename: Option<String>,
    pub rename_all: Option<Case>,
    pub tag: Option<String>,
    pub content: Option<String>,
    pub untagged: Option<Span>,
    pub deny_unknown_fields: Option<Span>,
    pub default: Option<Fill>,
    pub try_from: Option<Type>,
    pub from: Option<Type>,
    pub into: Option<Type>,
    pub transparent: Option<Span>,
    pub skip: Option<Span>,
    pub skip_serializing_if: Option<Span>,
    pub flatten: Option<Span>,
}

impl Attrs {
    /// The options that the attributes `attrs` give an item at `place`.
    ///
    /// # Errors
    ///
    /// An option that the derive does not read, an option given twice, an
    /// option that does not apply at `place`, and `with`.
    pub fn read(attrs: &[Attribute], place: Place) -> Result<Attrs> {
        let mut out = Attrs::default();
        attribute::read(attrs, place, |key: Key, span, meta| {
            let word = key.word();
            match key {
                Key::Rename => {
                    let name = names(&meta)?;
                    match name {
                        Some(name) => set(&mut out.rename, name, word, span),
                        None => Ok(()),
                    }
                }
                Key::RenameAll => match names(&meta)? {
                    Some(rule) => {
                        let case = Case::named(&rule).ok_or_else(|| {
                            Error::new(
                                span,
                                format!(
                                    "unknown rule \"{rule}\" of `rename_all`: write one of {}",
                                    Case::words()
                                ),
                            )
                        })?;
                        set(&mut out.rename_all, case, word, span)
                    }
                    None => Ok(()),
                },
                Key::Tag => set(&mut out.tag, string(&meta)?, word, span),
                Key::Content => set(&mut out.content, string(&meta)?, word, span),
                Key::Untagged => set(&mut out.untagged, span, word, span),
                Key::DenyUnknownFields => set(&mut out.deny_unknown_fields, span, word, span),
                Key::Default => {
                    let fill = if meta.input.peek(syn::Token![=]) {
                        Fill::Path(literal(&meta)?.parse()?)
                    } else {
                        Fill::Default
                    };
                    set(&mut out.default, fill, word, span)
                }
                Key::TryFrom => set(&mut out.try_from, literal(&meta)?.parse()?, word, span),
                Key::From => set(&mut out.from, literal(&meta)?.parse()?, word, span),
                Key::Into => set(&mut out.into, literal(&meta)?.parse()?, word, span),
                Key::Transparent => set(&mut out.transparent, span, word, span),
                Key::Skip => set(&mut out.skip, span, word, span),
                Key::SkipSerializingIf => {
                    literal(&meta)?.parse::<ExprPath>()?;
                    set(&mut out.skip_serializing_if, span, word, span)
                }
                Key::Flatten => set(&mut out.flatten, span, word, span),
                Key::With => Err(Error::new(
                    span,
                    "`with` gives the field a print and a read of its own, which \
                     #[derive(FromJson)] cannot see: give the field a type with a \
                     hand-written `FromJson`, and serde's `Serialize` and `Deserialize`",
                )),
            }
        })?;
        Ok(out)
    }
}

/// The string of `option = "..."`.
fn literal(meta: &ParseNestedMeta) -> Result<LitStr> {
    meta.value()?.parse()
}

fn string(meta: &ParseNestedMeta) -> Result<String> {
    Ok(literal(meta)?.value())
}

/// The name that serde reads: the string of `option = "..."`, or the
/// `deserialize` name of `option(serialize = "...", deserialize = "...")`,
/// which may be absent.
fn names(meta: &ParseNestedMeta) -> Result<Option<String>> {
    if meta.input.peek(syn::Token![=]) {
        return string(meta).map(Some);
    }
    let mut read = None;
    meta.parse_nested_meta(|inner| {
        if inner.path.is_ident("deserialize") {
            read = Some(string(&inner)?);
            Ok(())
        } else if inner.path.is_ident("serialize") {
            string(&inner).map(drop)
        } else {
            Err(inner.error("write `serialize = \"...\"` or `deserialize = \"...\"`"))
        }
    })?;
    Ok(read)
}
