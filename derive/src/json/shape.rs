//! The shape of a type that derives `FromJson`: how serde prints the type,
//! read once from the declaration and its `#[serde(...)]` options. A value
//! of [`Read`] is a type that the derive can read, so the code generation
//! refuses nothing.

use proc_macro2::{Ident, Span};
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::{Data, DeriveInput, Error, Fields, Result, Type};

use super::attrs::{Attrs, Fill, Place};
use super::case::Case;

/// A type that derives `FromJson`, with its shape.
pub struct Derived {
    pub ident: Ident,
    pub read: Read,
}

/// How the derive reads a type.
pub enum Read {
    /// A struct with named fields, from an object.
    Members(Members),
    /// A struct with no field or with two or more unnamed fields, from an
    /// array of its fields.
    Tuple(Vec<Type>),
    /// A unit struct, from `null`.
    Unit,
    /// A struct that serde prints as its one field: a newtype, or a struct
    /// marked `transparent`.
    Wrapper(Wrapper),
    /// A type that serde reads as another type and converts: `from` or
    /// `try_from`.
    Convert(Convert),
    /// An enum.
    Sum(Sum),
}

/// The fields of a struct or a variant with named fields.
pub struct Members {
    pub fields: Vec<Field>,
    pub unknown: Unknown,
    /// Where a missing field comes from, for the fields without a fill of
    /// their own: `#[serde(default)]` on the struct.
    pub fallback: Fallback,
}

/// What a read of an object does with a key that the type does not declare.
#[derive(Clone, Copy)]
pub enum Unknown {
    Pass,
    Refuse,
}

/// Where the struct's missing fields come from.
pub enum Fallback {
    /// Nowhere: a missing field is refused.
    Refuse,
    /// From a value of the struct, which `fill` gives.
    Struct(Fill),
}

/// A named field.
pub struct Field {
    pub ident: Ident,
    pub ty: Type,
    pub source: Source,
}

/// Where a field's value comes from.
pub enum Source {
    /// The member `name`, and where it is missing, `absent`.
    Member { name: String, absent: Absent },
    /// No member: the field is marked `skip`.
    Skipped(Origin),
    /// The members of the object: the field is marked `flatten`.
    Flattened,
}

/// What a read does where the member of a field is missing.
pub enum Absent {
    Refused,
    Filled(Origin),
}

/// Where a value that a read does not read comes from.
pub enum Origin {
    /// The field's own fill.
    Own(Fill),
    /// The field of the value of the struct that `#[serde(default)]` on the
    /// struct gives.
    Struct,
}

/// A struct that serde prints as its one field.
pub struct Wrapper {
    pub ty: Type,
    pub build: Wrap,
}

/// How a wrapper is built from its field.
pub enum Wrap {
    /// `Self(field)`.
    Tuple,
    /// `Self { field, rest }`, where each other field is skipped.
    Named {
        field: Ident,
        rest: Vec<(Ident, Origin)>,
        fallback: Fallback,
    },
}

/// A type that serde reads as `from` and converts.
pub struct Convert {
    pub from: Type,
    pub how: How,
}

pub enum How {
    From,
    TryFrom,
}

/// An enum, by where serde writes the name of a variant.
pub enum Sum {
    /// As a string, or as the key of an object of one member: the default.
    External(Vec<Variant<Form>>),
    /// As the member `tag` of the variant's object: `tag = "..."`.
    Internal {
        tag: String,
        variants: Vec<Variant<Inside>>,
    },
    /// As the member `tag`, beside the member `content`:
    /// `tag = "...", content = "..."`.
    Adjacent {
        tag: String,
        content: String,
        unknown: Unknown,
        variants: Vec<Variant<Form>>,
    },
    /// Nowhere: `untagged`.
    Untagged(Vec<Variant<Form>>),
}

/// The options of an enum that say where serde writes the name of a
/// variant.
enum Tagging {
    External,
    Internal { tag: String },
    Adjacent { tag: String, content: String },
    Untagged,
}

/// A variant that serde reads, with its fields `form`.
pub struct Variant<F> {
    pub ident: Ident,
    pub name: String,
    pub form: F,
}

/// The fields of a variant.
pub enum Form {
    Inside(Inside),
    Tuple(Vec<Type>),
}

/// The fields of a variant that serde can tag inside its content.
pub enum Inside {
    Unit,
    Newtype(Type),
    Struct(Members),
}

impl Derived {
    /// The shape of `input`.
    ///
    /// # Errors
    ///
    /// A type that the derive cannot read, and an option of `#[serde]` that
    /// the derive does not read or that does not apply. Each message says
    /// what to write instead.
    pub fn parse(input: &DeriveInput) -> Result<Derived> {
        let ident = input.ident.clone();
        if !input.generics.params.is_empty() {
            return Err(Error::new(
                input.generics.span(),
                format!(
                    "#[derive(FromJson)] does not support a generic type: implement \
                     `FromJson` for `{ident}` by hand, or derive it for a type without \
                     parameters"
                ),
            ));
        }
        let read = match &input.data {
            Data::Struct(data) => {
                let place = match &data.fields {
                    Fields::Named(_) => Place::Record,
                    Fields::Unnamed(_) | Fields::Unit => Place::Tuple,
                };
                let attrs = Attrs::read(&input.attrs, place)?;
                match convert(&attrs)? {
                    Some(convert) => {
                        check_fields(&data.fields)?;
                        Read::Convert(convert)
                    }
                    None => struct_read(&ident, &attrs, &data.fields)?,
                }
            }
            Data::Enum(data) => {
                let attrs = Attrs::read(&input.attrs, Place::Sum)?;
                let convert = convert(&attrs)?;
                let tagging = tagging(&attrs)?;
                let unknown = unknown(&attrs);
                let mut variants = Vec::new();
                for variant in &data.variants {
                    variants.extend(self::variant(variant, attrs.rename_all, unknown)?);
                }
                match convert {
                    Some(convert) => Read::Convert(convert),
                    None => Read::Sum(sum(tagging, unknown, variants)?),
                }
            }
            Data::Union(data) => {
                return Err(Error::new(
                    data.union_token.span(),
                    format!("serde does not derive a union: make `{ident}` an enum"),
                ))
            }
        };
        Ok(Derived { ident, read })
    }
}

/// The conversion that `from` or `try_from` gives, which takes the place of
/// the type's own shape. An `into` must name the same type, or serde would
/// print another type than the one it reads.
fn convert(attrs: &Attrs) -> Result<Option<Convert>> {
    let convert = match (&attrs.from, &attrs.try_from) {
        (Some(from), None) => Some(Convert {
            from: from.clone(),
            how: How::From,
        }),
        (None, Some(from)) => Some(Convert {
            from: from.clone(),
            how: How::TryFrom,
        }),
        (None, None) => None,
        (Some(from), Some(_)) => {
            return Err(Error::new(
                from.span(),
                "give `from` or `try_from`, not both",
            ))
        }
    };
    if let Some(into) = &attrs.into {
        let same = convert.as_ref().is_some_and(|convert| {
            quote::quote!(#into).to_string() == {
                let from = &convert.from;
                quote::quote!(#from).to_string()
            }
        });
        if !same {
            return Err(Error::new(
                into.span(),
                "`into` makes serde print another type, so #[derive(FromJson)] reads it \
                 only with `from` or `try_from` of the same type",
            ));
        }
    }
    Ok(convert)
}

fn unknown(attrs: &Attrs) -> Unknown {
    match attrs.deny_unknown_fields {
        Some(_) => Unknown::Refuse,
        None => Unknown::Pass,
    }
}

/// The read of a struct without `from` or `try_from`.
fn struct_read(ident: &Ident, attrs: &Attrs, data: &Fields) -> Result<Read> {
    let fallback = match &attrs.default {
        Some(fill) => Fallback::Struct(fill.clone()),
        None => Fallback::Refuse,
    };
    if let Some(transparent) = attrs.transparent {
        return wrapper(ident, data, transparent, fallback).map(Read::Wrapper);
    }
    Ok(match data {
        Fields::Named(_) => {
            Read::Members(fields(data, attrs.rename_all, unknown(attrs), fallback)?)
        }
        Fields::Unnamed(unnamed) => {
            let types = unnamed_types(unnamed)?;
            match <[Type; 1]>::try_from(types) {
                Ok([ty]) => Read::Wrapper(Wrapper {
                    ty,
                    build: Wrap::Tuple,
                }),
                Err(types) => Read::Tuple(types),
            }
        }
        Fields::Unit => Read::Unit,
    })
}

/// The struct marked `transparent`: one field that is not skipped.
fn wrapper(ident: &Ident, data: &Fields, transparent: Span, fallback: Fallback) -> Result<Wrapper> {
    let one = || {
        Error::new(
            transparent,
            format!(
                "`transparent` reads `{ident}` as its one field: give `{ident}` exactly one \
                 field that is not marked `skip`"
            ),
        )
    };
    match data {
        Fields::Unnamed(unnamed) => match <[Type; 1]>::try_from(unnamed_types(unnamed)?) {
            Ok([ty]) => Ok(Wrapper {
                ty,
                build: Wrap::Tuple,
            }),
            Err(_) => Err(one()),
        },
        Fields::Named(_) => {
            let members = fields(data, None, Unknown::Pass, fallback)?;
            let mut read = Vec::new();
            let mut rest = Vec::new();
            for field in members.fields {
                match field.source {
                    Source::Skipped(origin) => rest.push((field.ident, origin)),
                    Source::Member { .. } | Source::Flattened => read.push(field),
                }
            }
            match <[Field; 1]>::try_from(read) {
                Ok([field]) => Ok(Wrapper {
                    ty: field.ty,
                    build: Wrap::Named {
                        field: field.ident,
                        rest,
                        fallback: members.fallback,
                    },
                }),
                Err(_) => Err(one()),
            }
        }
        Fields::Unit => Err(one()),
    }
}

/// The types of unnamed fields, each checked for options.
fn unnamed_types(fields: &syn::FieldsUnnamed) -> Result<Vec<Type>> {
    fields
        .unnamed
        .iter()
        .map(|field| {
            Attrs::read(&field.attrs, Place::Inner)?;
            Ok(field.ty.clone())
        })
        .collect()
}

/// Checks the options of each field of `data`, which the read does not
/// use.
fn check_fields(data: &Fields) -> Result<()> {
    for field in data {
        let place = match field.ident {
            Some(_) => Place::Field,
            None => Place::Inner,
        };
        Attrs::read(&field.attrs, place)?;
    }
    Ok(())
}

/// The named fields `data`, renamed by `rule`.
fn fields(
    data: &Fields,
    rule: Option<Case>,
    unknown: Unknown,
    fallback: Fallback,
) -> Result<Members> {
    let mut flattened = None;
    let mut out = Vec::new();
    for field in data {
        let ident = field
            .ident
            .clone()
            .ok_or_else(|| Error::new(field.span(), "a field of an object has a name"))?;
        let attrs = Attrs::read(&field.attrs, Place::Field)?;
        let own = attrs.default.map(Origin::Own);
        let source = if let Some(flatten) = attrs.flatten {
            if attrs.rename.is_some()
                || own.is_some()
                || attrs.skip.is_some()
                || attrs.skip_serializing_if.is_some()
            {
                return Err(Error::new(
                    flatten,
                    "a flattened field reads the members of the object: remove `rename`, \
                     `default`, `skip` and `skip_serializing_if` from it",
                ));
            }
            flattened.get_or_insert(flatten);
            Source::Flattened
        } else if attrs.skip.is_some() {
            Source::Skipped(own.unwrap_or(match fallback {
                Fallback::Refuse => Origin::Own(Fill::Default),
                Fallback::Struct(_) => Origin::Struct,
            }))
        } else {
            let name = attrs.rename.unwrap_or_else(|| {
                let rust = ident.unraw().to_string();
                rule.map_or_else(|| rust.clone(), |rule| rule.field(&rust))
            });
            let absent = match (own, attrs.skip_serializing_if, &fallback) {
                (Some(origin), _, _) => Absent::Filled(origin),
                (None, _, Fallback::Struct(_)) => Absent::Filled(Origin::Struct),
                (None, Some(_), Fallback::Refuse) => Absent::Filled(Origin::Own(Fill::Default)),
                (None, None, Fallback::Refuse) => Absent::Refused,
            };
            Source::Member { name, absent }
        };
        out.push(Field {
            ident,
            ty: field.ty.clone(),
            source,
        });
    }
    distinct(&out)?;
    if let (Some(flatten), Unknown::Refuse) = (flattened, unknown) {
        return Err(Error::new(
            flatten,
            "serde does not support `deny_unknown_fields` with a flattened field: remove \
             one of them",
        ));
    }
    Ok(Members {
        fields: out,
        unknown,
        fallback,
    })
}

/// Refuses two fields that read one member.
fn distinct(fields: &[Field]) -> Result<()> {
    let mut seen = std::collections::BTreeSet::new();
    for field in fields {
        if let Source::Member { name, .. } = &field.source {
            if !seen.insert(name.as_str()) {
                return Err(Error::new(
                    field.ident.span(),
                    format!("two fields read the member `{name}`: rename one of them"),
                ));
            }
        }
    }
    Ok(())
}

/// Where the enum writes the names of its variants.
fn tagging(attrs: &Attrs) -> Result<Tagging> {
    match (&attrs.tag, &attrs.content, attrs.untagged) {
        (None, None, None) => Ok(Tagging::External),
        (Some(tag), None, None) => Ok(Tagging::Internal { tag: tag.clone() }),
        (Some(tag), Some(content), None) => Ok(Tagging::Adjacent {
            tag: tag.clone(),
            content: content.clone(),
        }),
        (None, None, Some(_)) => Ok(Tagging::Untagged),
        (None, Some(_), None) => Err(Error::new(
            Span::call_site(),
            "`content` names the member beside the tag: give `tag` too",
        )),
        (_, _, Some(untagged)) => Err(Error::new(
            untagged,
            "an untagged enum has no tag: remove `tag` and `content`, or `untagged`",
        )),
    }
}

/// A variant, or `None` for a variant marked `skip`, which serde never reads.
fn variant(
    variant: &syn::Variant,
    rule: Option<Case>,
    unknown: Unknown,
) -> Result<Option<Variant<Form>>> {
    let attrs = Attrs::read(&variant.attrs, Place::Variant)?;
    if attrs.skip.is_some() {
        check_fields(&variant.fields)?;
        return Ok(None);
    }
    let ident = variant.ident.clone();
    let name = attrs.rename.unwrap_or_else(|| {
        let rust = ident.unraw().to_string();
        rule.map_or_else(|| rust.clone(), |rule| rule.variant(&rust))
    });
    let form = match &variant.fields {
        Fields::Unit => Form::Inside(Inside::Unit),
        Fields::Unnamed(unnamed) => match <[Type; 1]>::try_from(unnamed_types(unnamed)?) {
            Ok([ty]) => Form::Inside(Inside::Newtype(ty)),
            Err(types) => Form::Tuple(types),
        },
        Fields::Named(_) => Form::Inside(Inside::Struct(fields(
            &variant.fields,
            None,
            unknown,
            Fallback::Refuse,
        )?)),
    };
    Ok(Some(Variant { ident, name, form }))
}

/// The enum of `variants`, tagged as `tagging` says.
fn sum(tagging: Tagging, unknown: Unknown, variants: Vec<Variant<Form>>) -> Result<Sum> {
    Ok(match tagging {
        Tagging::External => Sum::External(variants),
        Tagging::Adjacent { tag, content } => Sum::Adjacent {
            tag,
            content,
            unknown,
            variants,
        },
        Tagging::Untagged => Sum::Untagged(variants),
        Tagging::Internal { tag } => Sum::Internal {
            tag,
            variants: variants
                .into_iter()
                .map(|Variant { ident, name, form }| match form {
                    Form::Inside(form) => Ok(Variant { ident, name, form }),
                    Form::Tuple(_) => Err(Error::new(
                        ident.span(),
                        "serde cannot tag a tuple variant inside its content: give the \
                         variant named fields, or one field",
                    )),
                })
                .collect::<Result<_>>()?,
        },
    })
}
