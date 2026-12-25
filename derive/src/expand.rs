//! The code that the derive writes for a [`Derived`] type: an impl of
//! `Literal`, and for a record an impl of `Record`.
//!
//! The code names the crate of the codec as `::prodrome`, or by the path
//! that `#[literal(crate = path)]` gives. The core declares
//! `extern crate self as prodrome`, so the default path works inside it.
//! `prodrome-data` gives `crate = crate` to the types that derive inside
//! it.

use proc_macro2::{Ident, TokenStream};
use quote::{format_ident, quote, ToTokens};
use syn::{parse_quote, Generics, Path};

use crate::shape::{
    Absent, Arm, Body, Build, Codec, Constructor, Derived, Field, Headed, Newtype, Record, Role,
    Shape, Side, Stored, Variant,
};

/// The impls for `derived`.
pub fn expand(derived: &Derived) -> TokenStream {
    let core = Core::at(&derived.root);
    let target = Target::of(derived, &core);
    match &derived.shape {
        Shape::Record(record) => expand_record(&core, &target, record),
        Shape::Headed(headed) => expand_headed(&core, &target, headed),
        Shape::Sum(variants) => expand_sum(&core, &target, variants),
        Shape::Body(body) => expand_body(&core, &target, body),
        Shape::Newtype(newtype) => expand_newtype(&core, &target, newtype),
    }
}

/// The type that the impls are for: its name, and its parameters, each of
/// which the impls bound by `Literal`.
struct Target<'a> {
    ident: &'a Ident,
    generics: Generics,
}

impl<'a> Target<'a> {
    fn of(derived: &'a Derived, core: &Core) -> Target<'a> {
        let codec = &core.codec;
        let mut generics = derived.generics.clone();
        for param in generics.type_params_mut() {
            param.bounds.push(parse_quote!(#codec::Literal));
        }
        Target {
            ident: &derived.ident,
            generics,
        }
    }

    /// The head of an impl of `tr` for the type: `impl<T: Literal> Tr for Name<T>`.
    fn impl_of(&self, tr: &TokenStream) -> TokenStream {
        let ident = self.ident;
        let (generics, arguments, constraints) = self.generics.split_for_impl();
        quote!(impl #generics #tr for #ident #arguments #constraints)
    }
}

/// The paths of the core's modules that the code names.
struct Core {
    /// `literal::codec`.
    codec: TokenStream,
    /// `literal`.
    literal: TokenStream,
    /// `schema::headed`.
    headed: TokenStream,
}

impl Core {
    fn at(root: &Path) -> Core {
        Core {
            codec: quote!(#root::literal::codec),
            literal: quote!(#root::literal),
            headed: quote!(#root::schema::headed),
        }
    }
}

fn expand_record(core: &Core, target: &Target, record: &Record) -> TokenStream {
    let Core { codec, literal, .. } = core;
    let record_impl = target.impl_of(&quote!(#codec::Record));
    let literal_impl = target.impl_of(&quote!(#codec::Literal));
    let name = &record.constructor.name;
    let table = table(&record.constructor);
    let prints = record.constructor.fields.iter().filter_map(|field| {
        let member = &field.ident;
        print(core, field, &quote!(&self.#member))
    });
    let reads = reads(core, &record.constructor.fields);
    let build = build(
        &record.constructor.fields,
        &[],
        &quote!(Self),
        &record.build,
    );
    quote! {
        #record_impl {
            const CONSTRUCTOR: #codec::Constructor = #table;

            fn values(&self) -> ::std::vec::Vec<#literal::Value> {
                ::std::vec![#(#prints),*]
            }

            fn from_call(
                call: &mut #literal::Call,
            ) -> ::std::result::Result<Self, #literal::ProdromeError> {
                #reads
                #build
            }
        }

        #literal_impl {
            const CONSTRUCTORS: &'static [#codec::Constructor] =
                &[<Self as #codec::Record>::CONSTRUCTOR];

            fn to_value(&self) -> #literal::Value {
                #codec::record(
                    <Self as #codec::Record>::CONSTRUCTOR,
                    <Self as #codec::Record>::values(self),
                )
            }

            fn from_value(
                value: #literal::Value,
            ) -> ::std::result::Result<Self, #literal::ProdromeError> {
                <Self as #codec::Record>::from_call(&mut #codec::call_of(value, #name)?)
            }
        }
    }
}

fn expand_sum(core: &Core, target: &Target, variants: &[Variant]) -> TokenStream {
    let Core { codec, literal, .. } = core;
    let sum_impl = target.impl_of(&quote!(#codec::Sum));
    let parts: Vec<TokenStream> = variants
        .iter()
        .map(|variant| match &variant.arm {
            Arm::Own(constructor) => {
                let table = table(constructor);
                quote!(&[#table])
            }
            Arm::Holds(held) => quote!(<#held as #codec::Literal>::CONSTRUCTORS),
        })
        .collect();
    let positions = variants
        .iter()
        .enumerate()
        .map(|(index, variant)| arm_position(core, index, variant));
    let arms_print = variants.iter().map(|variant| arm_print(core, variant));
    let arms_read = variants.iter().map(|variant| arm_read(core, variant));
    let sum = target.ident.to_string();
    let table = joined_table(core, &parts);
    let distinct = variants
        .iter()
        .any(|variant| matches!(variant.arm, Arm::Holds(_)))
        .then(|| distinct_check(core, target.ident, &table));
    let literal_impl = literal_of_sum(core, target, &table);
    quote! {
        #distinct

        #sum_impl {
            fn arm(&self) -> (#codec::Constructor, ::std::vec::Vec<#literal::Value>) {
                match self {
                    #(#arms_print)*
                }
            }

            fn position(&self) -> usize {
                const PARTS: &[&[#codec::Constructor]] = &[#(#parts),*];
                match self {
                    #(#positions)*
                }
            }

            fn from_arm(
                call: &mut #literal::Call,
            ) -> ::std::result::Result<Self, #literal::ProdromeError> {
                match call.name.as_str() {
                    #(#arms_read)*
                    other => ::std::result::Result::Err(#codec::no_arm(#sum, other)),
                }
            }
        }

        #literal_impl
    }
}

/// The impl of `Literal` for a type that is a `Sum`, with the constructors
/// of `table`: the print is the call of the value's arm, and a read is
/// `Sum::from_arm`.
fn literal_of_sum(core: &Core, target: &Target, table: &TokenStream) -> TokenStream {
    let Core { codec, literal, .. } = core;
    let literal_impl = target.impl_of(&quote!(#codec::Literal));
    quote! {
        #literal_impl {
            const CONSTRUCTORS: &'static [#codec::Constructor] = #table;

            fn to_value(&self) -> #literal::Value {
                let (constructor, values) = <Self as #codec::Sum>::arm(self);
                #codec::record(constructor, values)
            }

            fn from_value(
                value: #literal::Value,
            ) -> ::std::result::Result<Self, #literal::ProdromeError> {
                <Self as #codec::Sum>::from_arm(&mut #codec::call(value)?)
            }
        }
    }
}

/// The arm of `Sum::arm` for `variant`: its constructor and its values.
fn arm_print(core: &Core, variant: &Variant) -> TokenStream {
    let codec = &core.codec;
    let tag = &variant.ident;
    match &variant.arm {
        Arm::Own(constructor) => {
            let table = table(constructor);
            let binds = bindings(constructor);
            let prints = constructor
                .fields
                .iter()
                .enumerate()
                .filter_map(|(index, field)| print(core, field, &local(index).to_token_stream()));
            quote! {
                Self::#tag { #(#binds,)* .. } => (#table, ::std::vec![#(#prints),*]),
            }
        }
        Arm::Holds(held) => quote! {
            Self::#tag(inner) => <#held as #codec::Sum>::arm(inner),
        },
    }
}

/// The arm of `Sum::position` for `variant`, the variant at `index`: the
/// number of constructors of the variants before it, and its place in its
/// own constructors.
fn arm_position(core: &Core, index: usize, variant: &Variant) -> TokenStream {
    let codec = &core.codec;
    let tag = &variant.ident;
    let (pattern, within) = match &variant.arm {
        Arm::Own(_) => (quote!(Self::#tag { .. }), quote!()),
        Arm::Holds(held) => (
            quote!(Self::#tag(inner)),
            quote!(+ <#held as #codec::Sum>::position(inner)),
        ),
    };
    quote! {
        #pattern => {
            const BEFORE: usize = #codec::joined_len(PARTS.split_at(#index).0);
            BEFORE #within
        }
    }
}

/// The arm of `Sum::from_arm` that reads `variant` from `call`.
fn arm_read(core: &Core, variant: &Variant) -> TokenStream {
    let codec = &core.codec;
    let tag = &variant.ident;
    match &variant.arm {
        Arm::Own(constructor) => {
            let name = &constructor.name;
            let reads = reads(core, &constructor.fields);
            let build = build(
                &constructor.fields,
                &[],
                &quote!(Self::#tag),
                &Build::Fields,
            );
            quote! {
                #name => {
                    #reads
                    #build
                }
            }
        }
        Arm::Holds(held) => quote! {
            name if #codec::lists(<#held as #codec::Literal>::CONSTRUCTORS, name) => {
                <#held as #codec::Sum>::from_arm(call).map(|held| Self::#tag(held.into()))
            }
        },
    }
}

/// The table of the constructors that `parts` list, one part after the
/// other, as a `&'static [Constructor]`.
fn joined_table(core: &Core, parts: &[TokenStream]) -> TokenStream {
    let codec = &core.codec;
    quote! {{
        const PARTS: &[&[#codec::Constructor]] = &[#(#parts),*];
        const TABLE: [#codec::Constructor; #codec::joined_len(PARTS)] = #codec::joined(PARTS);
        &TABLE
    }}
}

/// A check that the compiler evaluates: the constructors of the sum have
/// distinct names. The constructors of a held type are a constant of its
/// type, which the macro does not see.
fn distinct_check(core: &Core, ident: &Ident, table: &TokenStream) -> TokenStream {
    let codec = &core.codec;
    let message = format!(
        "two variants of `{ident}` print constructors of one name, so a read could \
         not tell them apart: give one of them another name with \
         #[literal(rename = \"...\")] on its variant, or in the held type"
    );
    quote! {
        const _: () = ::std::assert!(#codec::distinct(#table), #message);
    }
}

fn expand_headed(core: &Core, target: &Target, headed: &Headed) -> TokenStream {
    let Core { codec, literal, .. } = core;
    let sum_impl = target.impl_of(&quote!(#codec::Sum));
    let sum = &headed.sum.ty;
    let sum_member = &headed.sum.ident;
    let stored: Vec<(&Field, &Stored)> = headed
        .fields
        .iter()
        .filter_map(|field| match &field.role {
            Role::Stored(stored) => Some((field, stored)),
            Role::Skipped => None,
        })
        .collect();
    let on = |side: Side| stored.iter().filter(move |(_, stored)| stored.side == side);
    let names = |side: Side| on(side).map(|(_, stored)| &stored.name).collect::<Vec<_>>();
    let printed = |side: Side| {
        on(side)
            .map(|(field, _)| {
                let member = &field.ident;
                print(core, field, &quote!(&self.#member))
            })
            .collect::<Vec<_>>()
    };
    let (head, tail) = (printed(Side::Head), printed(Side::Tail));
    let table = headed_table_of(core, &names(Side::Head), &quote!(#sum), &names(Side::Tail));
    let checks = head_checks(&table);
    let reads = reads(core, &headed.fields);
    let sum_local = format_ident!("field_sum");
    let build = build(
        &headed.fields,
        &[Inserted {
            position: headed.sum.position,
            member: sum_member,
            local: sum_local.clone(),
        }],
        &quote!(Self),
        &headed.build,
    );
    let literal_impl = literal_of_sum(core, target, &table);
    quote! {
        #checks

        #sum_impl {
            fn arm(&self) -> (#codec::Constructor, ::std::vec::Vec<#literal::Value>) {
                let values = ::std::vec![#(#head),*]
                    .into_iter()
                    .chain(<#sum as #codec::Sum>::arm(&self.#sum_member).1)
                    .chain(::std::vec![#(#tail),*])
                    .collect();
                (
                    <Self as #codec::Literal>::CONSTRUCTORS[<Self as #codec::Sum>::position(self)],
                    values,
                )
            }

            fn position(&self) -> usize {
                <#sum as #codec::Sum>::position(&self.#sum_member)
            }

            fn from_arm(
                call: &mut #literal::Call,
            ) -> ::std::result::Result<Self, #literal::ProdromeError> {
                let #sum_local = <#sum as #codec::Sum>::from_arm(call)?;
                #reads
                #build
            }
        }

        #literal_impl
    }
}

/// An enum that is the body of an event: the impls of a sum, and `Stored`,
/// whose head is the key's field, `at` and `actor`.
fn expand_body(core: &Core, target: &Target, body: &Body) -> TokenStream {
    let Core {
        literal,
        codec,
        headed,
    } = core;
    let ident = target.ident;
    let name = ident.to_string();
    let key = &body.key;
    let (at, actor) = ("at".to_owned(), "actor".to_owned());
    let names = [key, &at, &actor];
    let sum = expand_sum(core, target, &body.variants);
    let table = headed_table_of(core, &names, &quote!(#ident), &[]);
    let checks = head_checks(&table);
    quote! {
        #sum

        #checks

        impl #headed::Stored for #ident {
            const NAME: &'static str = #name;
            const EVENTS: &'static [#codec::Constructor] = #table;

            fn fields(&self) -> (#codec::Constructor, ::std::vec::Vec<#literal::Value>) {
                let (_, values) = #codec::Sum::arm(self);
                (Self::EVENTS[#codec::Sum::position(self)], values)
            }

            fn parse(
                fields: &mut #codec::Fields,
            ) -> ::std::result::Result<
                (<Self as #headed::Body>::Key, Self),
                #literal::ProdromeError,
            > {
                let body = <Self as #codec::Sum>::from_arm(fields.call())?;
                ::std::result::Result::Ok((fields.get(#key)?, body))
            }
        }
    }
}

/// The table of the constructors of the sum `sum`, each with the fields
/// `head` before its own and the fields `tail` after. The derive of one type does not see the declaration
/// of another, so the macro builds the table when the program compiles.
fn headed_table_of(
    core: &Core,
    head: &[&String],
    sum: &TokenStream,
    tail: &[&String],
) -> TokenStream {
    let codec = &core.codec;
    quote! {
        #codec::headed_constructors!(
            head: [#(#head),*],
            sums: [<#sum as #codec::Literal>::CONSTRUCTORS],
            tail: [#(#tail),*],
        )
    }
}

/// A check that the compiler evaluates: no variant of the sum has a field
/// named like one of the head fields of `table`. The table's own evaluation
/// refuses it, and no impl needs the table before the program uses it.
fn head_checks(table: &TokenStream) -> TokenStream {
    quote! {
        const _: () = {
            let _ = #table;
        };
    }
}

fn expand_newtype(core: &Core, target: &Target, newtype: &Newtype) -> TokenStream {
    let Core { codec, literal, .. } = core;
    let literal_impl = target.impl_of(&quote!(#codec::Literal));
    let inner = &newtype.inner;
    let build = match &newtype.build {
        Build::Fields => quote!(::std::result::Result::Ok(Self(inner))),
        Build::New(path) => quote!(#path(inner)),
    };
    quote! {
        #literal_impl {
            fn to_value(&self) -> #literal::Value {
                <#inner as #codec::Literal>::to_value(&self.0)
            }

            fn from_value(
                value: #literal::Value,
            ) -> ::std::result::Result<Self, #literal::ProdromeError> {
                let inner = <#inner as #codec::Literal>::from_value(value)?;
                #build
            }

            fn from_field(
                value: #literal::Value,
                context: &dyn ::std::fmt::Display,
            ) -> ::std::result::Result<Self, #literal::ProdromeError> {
                let inner = <#inner as #codec::Literal>::from_field(value, context)?;
                let built: ::std::result::Result<Self, #literal::ProdromeError> = #build;
                built.map_err(|refused| refused.within(context))
            }
        }
    }
}

/// The constructor as a `Constructor`: its name, and its stored fields in
/// print order.
fn table(constructor: &Constructor) -> TokenStream {
    let name = &constructor.name;
    let fields = constructor
        .fields
        .iter()
        .filter_map(|field| match &field.role {
            Role::Stored(stored) => Some(&stored.name),
            Role::Skipped => None,
        });
    quote!((#name, &[#(#fields),*]))
}

/// The local variable that holds the field at `index` of a constructor.
fn local(index: usize) -> Ident {
    format_ident!("field_{index}")
}

/// The pattern that binds each field of a variant to its local variable.
fn bindings(constructor: &Constructor) -> impl Iterator<Item = TokenStream> + '_ {
    constructor.fields.iter().enumerate().map(|(index, field)| {
        let member = &field.ident;
        let local = local(index);
        quote!(#member: #local)
    })
}

/// The value of a stored field, printed from the reference `place`; none
/// for a skipped field.
fn print(core: &Core, field: &Field, place: &TokenStream) -> Option<TokenStream> {
    let codec = &core.codec;
    let ty = &field.ty;
    match &field.role {
        Role::Stored(stored) => Some(match &stored.codec {
            Codec::Literal => quote!(<#ty as #codec::Literal>::to_value(#place)),
            Codec::With(path) => quote!(#path::to_value(#place)),
        }),
        Role::Skipped => None,
    }
}

/// The statements that read each stored field of `fields` from `call`
/// into its local variable.
fn reads(core: &Core, fields: &[Field]) -> TokenStream {
    let codec = &core.codec;
    let reads = fields.iter().enumerate().filter_map(|(index, field)| {
        let stored = match &field.role {
            Role::Stored(stored) => stored,
            Role::Skipped => return None,
        };
        let ty = &field.ty;
        let name = &stored.name;
        let reader = match &stored.codec {
            Codec::Literal => quote!(<#ty as #codec::Literal>::from_field),
            Codec::With(module) => quote!(#module::from_field),
        };
        let local = local(index);
        Some(match stored.absent {
            Absent::Refused => quote!(let #local = #codec::read(call, #name, #reader)?;),
            Absent::Default => {
                quote!(let #local = #codec::read_or_default(call, #name, #reader)?;)
            }
        })
    });
    quote!(#(#reads)*)
}

/// A field that a read sets apart from `fields`: the field `member`, after
/// the first `position` of `fields`, holding the local variable `local`.
struct Inserted<'a> {
    position: usize,
    member: &'a Ident,
    local: Ident,
}

/// How a read sets a member of the value that it builds.
enum Member {
    /// From the local variable that holds the member's read.
    Read(Ident),
    /// To the member type's `Default`: the member is skipped.
    Default,
}

/// The expression that builds the value `path` from the local variables of
/// `fields` and of `inserted`, in declaration order.
fn build(
    fields: &[Field],
    inserted: &[Inserted<'_>],
    path: &TokenStream,
    build: &Build,
) -> TokenStream {
    let mut members: Vec<(&Ident, Member)> = Vec::new();
    for (index, field) in fields.iter().enumerate() {
        for insert in inserted.iter().filter(|insert| insert.position == index) {
            members.push((insert.member, Member::Read(insert.local.clone())));
        }
        members.push((
            &field.ident,
            match field.role {
                Role::Stored(_) => Member::Read(local(index)),
                Role::Skipped => Member::Default,
            },
        ));
    }
    for insert in inserted
        .iter()
        .filter(|insert| insert.position == fields.len())
    {
        members.push((insert.member, Member::Read(insert.local.clone())));
    }
    match build {
        Build::Fields => {
            let members = members.iter().map(|(member, value)| match value {
                Member::Read(local) => quote!(#member: #local),
                Member::Default => quote!(#member: ::std::default::Default::default()),
            });
            quote!(::std::result::Result::Ok(#path { #(#members),* }))
        }
        Build::New(function) => {
            let locals = members.iter().filter_map(|(_, value)| match value {
                Member::Read(local) => Some(local),
                Member::Default => None,
            });
            quote!(#function(#(#locals),*))
        }
    }
}
