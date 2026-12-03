//! The code that `#[derive(FromJson)]` writes for a [`Derived`] shape: for
//! each type, a list of reads over the functions of `prodrome_json`, which
//! are not generic over the type.

use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote};
use syn::Type;

use super::attrs::Fill;
use super::shape::{
    Absent, Convert, Derived, Fallback, Field, Form, How, Inside, Members, Origin, Read, Source,
    Sum, Unknown, Variant, Wrap, Wrapper,
};

/// The path of the crate that the written code calls.
fn krate() -> TokenStream {
    quote!(::prodrome_json)
}

/// The impls of `FromJson`, and of `FromMembers` where the type reads from
/// the members of an object, for `derived`.
pub fn expand(derived: &Derived) -> TokenStream {
    let j = krate();
    let ident = &derived.ident;
    match &derived.read {
        Read::Members(members) => from_members(ident, &members_body(members, &quote!(Self), None)),
        Read::Tuple(types) => from_json(ident, &tuple_body(types, &quote!(Self))),
        Read::Unit => from_json(ident, &quote!(__at.null().map(|()| Self))),
        Read::Wrapper(wrapper) => from_json(ident, &wrapper_body(wrapper)),
        Read::Convert(Convert { from, how }) => {
            let read = quote!(<#from as #j::FromJson>::read(__at));
            from_json(
                ident,
                &match how {
                    How::From => quote!(#read.map(<Self as ::core::convert::From<#from>>::from)),
                    How::TryFrom => quote! {
                        #read.and_then(|__v| {
                            <Self as ::core::convert::TryFrom<#from>>::try_from(__v)
                                .map_err(|__e| #j::Refused::message(&__e))
                        })
                    },
                },
            )
        }
        Read::Sum(sum) => sum_impls(ident, sum),
    }
}

/// `impl FromJson` with `body`, an expression over `__at`.
fn from_json(ident: &Ident, body: &TokenStream) -> TokenStream {
    let j = krate();
    quote! {
        impl #j::FromJson for #ident {
            fn read(__at: #j::At<'_>) -> ::core::result::Result<Self, #j::Refused> {
                #body
            }
        }
    }
}

/// `impl FromMembers` with `body`, statements over `__o`, and an
/// `impl FromJson` that reads an object by it.
fn from_members(ident: &Ident, body: &TokenStream) -> TokenStream {
    let j = krate();
    let read = from_json(
        ident,
        &quote!(<Self as #j::FromMembers>::read_in(__at.object()?)),
    );
    quote! {
        #read
        impl #j::FromMembers for #ident {
            fn read_in(__o: #j::Obj<'_>) -> ::core::result::Result<Self, #j::Refused> {
                #body
            }
        }
    }
}

fn unknown(unknown: Unknown) -> TokenStream {
    let j = krate();
    match unknown {
        Unknown::Pass => quote!(#j::Unknown::Pass),
        Unknown::Refuse => quote!(#j::Unknown::Refuse),
    }
}

/// The value of a field that a read does not read, from `origin`.
fn value(ident: &Ident, origin: &Origin) -> TokenStream {
    match origin {
        Origin::Own(Fill::Default) => quote!(::core::default::Default::default()),
        Origin::Own(Fill::Path(path)) => quote!(#path()),
        Origin::Struct => quote!(__default.#ident),
    }
}

/// The function that gives the value of a field that is missing.
fn absent(ident: &Ident, origin: &Origin) -> TokenStream {
    match origin {
        Origin::Own(Fill::Default) => quote!(::core::default::Default::default),
        Origin::Own(Fill::Path(path)) => quote!(#path),
        Origin::Struct => quote!(|| __default.#ident),
    }
}

/// `let __default`, the value of the struct that `#[serde(default)]` on the
/// struct gives.
fn fallback(fallback: &Fallback) -> TokenStream {
    match fallback {
        Fallback::Refuse => quote!(),
        Fallback::Struct(Fill::Default) => {
            quote!(let __default: Self = ::core::default::Default::default();)
        }
        Fallback::Struct(Fill::Path(path)) => quote!(let __default: Self = #path();),
    }
}

/// Statements over the object `__o` that end in `Ok(ctor { fields })`. Where
/// `tag` is the member of an enum's tag and the read refuses unknown keys,
/// the tag is a known key.
fn members_body(members: &Members, ctor: &TokenStream, tag: Option<&str>) -> TokenStream {
    let j = krate();
    let mut names: Vec<&str> = Vec::new();
    let mut inits = Vec::new();
    for Field { ident, ty, source } in &members.fields {
        let init = match source {
            Source::Member { name, absent: how } => {
                let slot = names.len();
                names.push(name);
                match how {
                    Absent::Refused => quote!(__o.get(__s[#slot], #name)?),
                    Absent::Filled(origin) => {
                        let absent = absent(ident, origin);
                        quote!(__o.get_or_else(__s[#slot], #name, #absent)?)
                    }
                }
            }
            Source::Skipped(origin) => value(ident, origin),
            Source::Flattened => quote!(<#ty as #j::FromMembers>::read_in(__o)?),
        };
        inits.push(quote!(#ident: #init));
    }
    if let (Some(tag), Unknown::Refuse) = (tag, members.unknown) {
        names.push(tag);
    }
    let count = names.len();
    let unknown = unknown(members.unknown);
    let fallback = fallback(&members.fallback);
    quote! {
        let mut __s: [::core::option::Option<#j::At<'_>>; #count] =
            [::core::option::Option::None; #count];
        __o.slots(&[#(#names),*], &mut __s, #unknown)?;
        #fallback
        ::core::result::Result::Ok(#ctor { #(#inits),* })
    }
}

/// An expression over `__at` that reads an array of `types` and gives
/// `ctor(items)`.
fn tuple_body(types: &[Type], ctor: &TokenStream) -> TokenStream {
    let count = types.len();
    let items: Vec<Ident> = (0..count).map(|i| format_ident!("__x{i}")).collect();
    let reads = items
        .iter()
        .enumerate()
        .zip(types)
        .map(|((i, item), ty)| quote!(#item.item::<#ty>(#i)?));
    quote! {{
        let [#(#items),*] = __at.array()?.exact::<#count>()?;
        ::core::result::Result::Ok(#ctor(#(#reads),*))
    }}
}

fn wrapper_body(Wrapper { ty, build }: &Wrapper) -> TokenStream {
    let j = krate();
    let read = quote!(<#ty as #j::FromJson>::read(__at));
    match build {
        Wrap::Tuple => quote!(#read.map(Self)),
        Wrap::Named {
            field,
            rest,
            fallback: fill,
        } => {
            let rest = rest.iter().map(|(ident, origin)| {
                let value = value(ident, origin);
                quote!(#ident: #value)
            });
            let fallback = fallback(fill);
            quote! {
                #fallback
                #read.map(|__v| Self { #field: __v, #(#rest),* })
            }
        }
    }
}

/// The impls of an enum.
fn sum_impls(ident: &Ident, sum: &Sum) -> TokenStream {
    let j = krate();
    match sum {
        Sum::External(variants) => {
            let (fns, arms) = arms(ident, variants);
            let names = names(variants);
            from_json(
                ident,
                &quote! {
                    #(#fns)*
                    let __arm = __at.arm()?;
                    match __arm.name() {
                        #(#arms)*
                        _ => ::core::result::Result::Err(__arm.unknown(&[#(#names),*])),
                    }
                },
            )
        }
        Sum::Adjacent {
            tag,
            content,
            unknown,
            variants,
        } => {
            let (fns, arms) = arms(ident, variants);
            let names = names(variants);
            let unknown = self::unknown(*unknown);
            from_members(
                ident,
                &quote! {
                    #(#fns)*
                    let __arm = __o.arm(&[#tag, #content], #unknown)?;
                    match __arm.name() {
                        #(#arms)*
                        _ => ::core::result::Result::Err(__arm.unknown(&[#(#names),*])),
                    }
                },
            )
        }
        Sum::Internal { tag, variants } => {
            let names = names(variants);
            let arms = variants.iter().map(|Variant { ident, name, form }| {
                let read = match form {
                    Inside::Unit => quote!(::core::result::Result::Ok(Self::#ident)),
                    Inside::Newtype(ty) => {
                        quote!(<#ty as #j::FromMembers>::read_in(__o).map(Self::#ident))
                    }
                    Inside::Struct(members) => {
                        let body = members_body(members, &quote!(Self::#ident), Some(tag));
                        quote!({ #body })
                    }
                };
                quote!(#name => #read,)
            });
            from_members(
                ident,
                &quote! {
                    match __o.tag(#tag)? {
                        #(#arms)*
                        __other => ::core::result::Result::Err(
                            #j::Obj::unknown_tag(#tag, __other, &[#(#names),*]),
                        ),
                    }
                },
            )
        }
        Sum::Untagged(variants) => {
            let fns = variants
                .iter()
                .enumerate()
                .map(|(i, variant)| variant_fn(ident, i, variant));
            let reads = (0..variants.len()).map(|i| format_ident!("__v{i}"));
            let count = variants.len();
            let name = ident.to_string();
            from_json(
                ident,
                &quote! {
                    #(#fns)*
                    let __reads: [fn(#j::At<'_>) -> ::core::result::Result<#ident, #j::Refused>; #count] =
                        [#(#reads),*];
                    for __read in __reads {
                        if let ::core::result::Result::Ok(__v) = __read(__at) {
                            return ::core::result::Result::Ok(__v);
                        }
                    }
                    ::core::result::Result::Err(#j::Refused::new(#j::Problem::Untagged(#name)))
                },
            )
        }
    }
}

/// The names that a text gives the variants.
fn names<F>(variants: &[Variant<F>]) -> Vec<&str> {
    variants
        .iter()
        .map(|variant| variant.name.as_str())
        .collect()
}

/// The functions and the match arms of an enum whose variant is an `Arm`
/// named `__arm`.
fn arms(ident: &Ident, variants: &[Variant<Form>]) -> (Vec<TokenStream>, Vec<TokenStream>) {
    let j = krate();
    let mut fns = Vec::new();
    let mut arms = Vec::new();
    for (i, variant) in variants.iter().enumerate() {
        let Variant {
            ident: tag,
            name,
            form,
        } = variant;
        let read = match form {
            Form::Inside(Inside::Unit) => quote!({
                __arm.unit()?;
                ::core::result::Result::Ok(Self::#tag)
            }),
            Form::Inside(Inside::Newtype(ty)) => {
                quote!(__arm.read_with(<#ty as #j::FromJson>::read).map(Self::#tag))
            }
            Form::Tuple(_) | Form::Inside(Inside::Struct(_)) => {
                fns.push(variant_fn(ident, i, variant));
                let read = format_ident!("__v{i}");
                quote!(__arm.read_with(#read))
            }
        };
        arms.push(quote!(#name => #read,));
    }
    (fns, arms)
}

/// `fn __v{i}(__at: At) -> Result<Enum, Refused>`, which reads the variant
/// from its content.
fn variant_fn(
    ident: &Ident,
    i: usize,
    Variant {
        ident: tag, form, ..
    }: &Variant<Form>,
) -> TokenStream {
    let j = krate();
    let ctor = quote!(#ident::#tag);
    let body = match form {
        Form::Inside(Inside::Unit) => quote!(__at.null().map(|()| #ctor)),
        Form::Inside(Inside::Newtype(ty)) => quote!(<#ty as #j::FromJson>::read(__at).map(#ctor)),
        Form::Tuple(types) => tuple_body(types, &ctor),
        Form::Inside(Inside::Struct(members)) => {
            let body = members_body(members, &ctor, None);
            quote! {
                let __o = __at.object()?;
                #body
            }
        }
    };
    let name = format_ident!("__v{i}");
    quote! {
        fn #name(__at: #j::At<'_>) -> ::core::result::Result<#ident, #j::Refused> {
            #body
        }
    }
}
