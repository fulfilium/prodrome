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
        Read::Members(members) => from_members(
            ident,
            &claims(members),
            &members_body(members, &quote!(Self), &quote!(__view)),
        ),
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

/// `impl FromMembers` with the keys `claims` and `body`, statements over
/// `__o` and `__view`, and an `impl FromJson` that reads a whole object by
/// it.
fn from_members(ident: &Ident, claims: &[String], body: &TokenStream) -> TokenStream {
    let j = krate();
    let read = from_json(
        ident,
        &quote! {
            <Self as #j::FromMembers>::read_in(
                __at.object()?,
                #j::View::Whole(#j::Claimed::Empty),
            )
        },
    );
    quote! {
        #read
        impl #j::FromMembers for #ident {
            const CLAIMS: &'static [&'static str] = &[#(#claims),*];

            fn read_in(
                __o: #j::Obj<'_>,
                __view: #j::View<'_>,
            ) -> ::core::result::Result<Self, #j::Refused> {
                #body
            }
        }
    }
}

/// The keys that serde's read of a struct as a flattened field takes: the
/// names of its members where it has no flattened field, and no key where it
/// has one.
fn claims(members: &Members) -> Vec<String> {
    let mut names = Vec::new();
    for Field { source, .. } in &members.fields {
        match source {
            Source::Member { name, .. } => names.push(name.clone()),
            Source::Skipped(_) => {}
            Source::Flattened => return Vec::new(),
        }
    }
    names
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

/// Statements over the object `__o`, seen as the expression `view` says,
/// that end in `Ok(ctor { fields })`. The flattened field `k` sees the
/// object as `View::Flattened(__f{k})`: the keys that `view` claims, the
/// names of the members, and the keys that the flattened fields before it
/// take, as serde's read gives each flattened field the members that remain.
fn members_body(members: &Members, ctor: &TokenStream, view: &TokenStream) -> TokenStream {
    let j = krate();
    let mut names: Vec<&str> = Vec::new();
    let mut inits = Vec::new();
    let mut flattened: Vec<&Type> = Vec::new();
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
            Source::Flattened => {
                let claimed = format_ident!("__f{}", flattened.len());
                flattened.push(ty);
                quote!(<#ty as #j::FromMembers>::read_in(__o, #j::View::Flattened(#claimed))?)
            }
        };
        inits.push(quote!(#ident: #init));
    }
    let count = names.len();
    let unknown = unknown(members.unknown);
    let fallback = fallback(&members.fallback);
    // `__f0` claims the names of the members, and `__f{k}` adds the keys of
    // the flattened field `k - 1`.
    let claimed = (0..flattened.len()).map(|k| {
        let this = format_ident!("__f{k}");
        if k == 0 {
            quote!(let #this = #j::Claimed::Also(&[#(#names),*], &__claimed);)
        } else {
            let before = flattened[k - 1];
            let last = format_ident!("__f{}", k - 1);
            quote!(let #this = #j::Claimed::Also(<#before as #j::FromMembers>::CLAIMS, &#last);)
        }
    });
    let claimed: Vec<TokenStream> = claimed.collect();
    let outer = if flattened.is_empty() {
        quote!()
    } else {
        quote!(let __claimed = #view.claimed();)
    };
    quote! {
        let mut __s: [::core::option::Option<#j::At<'_>>; #count] =
            [::core::option::Option::None; #count];
        __o.slots(&[#(#names),*], &mut __s, #unknown, #view)?;
        #fallback
        #outer
        #(#claimed)*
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
                &[tag.clone(), content.clone()],
                &quote! {
                    #(#fns)*
                    let __arm = __o.arm(&[#tag, #content], #unknown, __view)?;
                    match __arm.name() {
                        #(#arms)*
                        _ => ::core::result::Result::Err(__arm.unknown(&[#(#names),*])),
                    }
                },
            )
        }
        Sum::Internal { tag, variants } => internal_impls(ident, tag, variants),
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

/// The impls of an enum that serde tags inside its object, under the tag
/// `tag`.
fn internal_impls(ident: &Ident, tag: &str, variants: &[Variant<Inside>]) -> TokenStream {
    let j = krate();
    let names = names(variants);
    // serde reads the content of a variant from the members that
    // remain without the tag, as a whole object.
    let content = quote!(#j::View::Whole(__content));
    let arms = variants.iter().map(|Variant { ident, name, form }| {
        let read = match form {
            Inside::Unit => quote!(::core::result::Result::Ok(Self::#ident)),
            Inside::Newtype(ty) => quote! {
                <#ty as #j::FromMembers>::read_in(__o, #content).map(Self::#ident)
            },
            Inside::Struct(members) => {
                let body = members_body(members, &quote!(Self::#ident), &content);
                quote!({ #body })
            }
        };
        quote!(#name => #read,)
    });
    let without_tag = if variants
        .iter()
        .all(|variant| matches!(variant.form, Inside::Unit))
    {
        quote!()
    } else {
        quote!(let __content = #j::Claimed::Also(&[#tag], &__claimed);)
    };
    from_members(
        ident,
        &[],
        &quote! {
            let __claimed = __view.claimed();
            #without_tag
            match __o.tag(#tag, __claimed)? {
                #(#arms)*
                __other => ::core::result::Result::Err(
                    #j::Obj::unknown_tag(#tag, __other, &[#(#names),*]),
                ),
            }
        },
    )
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
            let body = members_body(members, &ctor, &quote!(#j::View::Whole(#j::Claimed::Empty)));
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
