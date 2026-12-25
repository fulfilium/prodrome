//! `#[derive(Product)]`: the product of a struct whose fields are its
//! registers. Each field holds one register through the trait `Hold`, and the
//! derive writes the componentwise product of the fields.

use proc_macro2::TokenStream;
use quote::quote;
use syn::parse::{Parse, ParseStream};
use syn::{parse_quote, Data, DeriveInput, Error, Member, Path, Result, Token, Type};

use crate::attribute::set;

/// What `#[register(NAME = TYPE)]` says of a field.
struct Named {
    name: Path,
    register: Type,
}

impl Parse for Named {
    fn parse(input: ParseStream) -> Result<Self> {
        let name = input.parse()?;
        input.parse::<Token![=]>()?;
        let register = input.parse()?;
        Ok(Named { name, register })
    }
}

/// The impl of `Product` for `input`.
///
/// # Errors
///
/// A type that is not a struct with one lifetime and at least one field, and
/// a field without exactly one `#[register(NAME = TYPE)]`.
pub fn expand(input: &DeriveInput) -> Result<TokenStream> {
    let ident = &input.ident;
    let Data::Struct(data) = &input.data else {
        return Err(Error::new_spanned(
            ident,
            "a product is a struct with one field for each register",
        ));
    };
    let mut lifetimes = input.generics.lifetimes();
    let (Some(life), None) = (lifetimes.next(), lifetimes.next()) else {
        return Err(Error::new_spanned(
            ident,
            "a product has one lifetime, the lifetime of the writes that it holds",
        ));
    };
    let life = &life.lifetime;
    let root = root(input)?;
    let fold = quote!(#root::fold);

    let mut registers = Vec::new();
    let mut holds = Vec::new();
    let mut members: Vec<Member> = Vec::new();
    for (member, field) in data.fields.members().zip(&data.fields) {
        let mut named = None;
        for attr in field.attrs.iter().filter(|a| a.path().is_ident("register")) {
            set(
                &mut named,
                attr.parse_args::<Named>()?,
                "register",
                attr.pound_token.span,
            )?;
        }
        let Some(Named { name, register }) = named else {
            return Err(Error::new_spanned(
                field,
                "write `#[register(NAME = TYPE)]` on each field: the register's name and its type",
            ));
        };
        let ty = &field.ty;
        registers.push(name);
        holds.push(quote!(<#ty as #fold::Hold<#life, #register>>));
        members.push(member);
    }
    let Some(first) = holds.first() else {
        return Err(Error::new_spanned(
            ident,
            "a product has at least one register",
        ));
    };

    let event = quote!(<Self as #fold::Product<#life>>::Schema);
    let register = quote!(<#event as #root::schema::Schema>::Register);
    let stamp = quote!(&#life #fold::Stamp<#event>);
    let refusal = quote!(::std::result::Result<(), #root::literal::ProdromeError>);
    let (impl_generics, type_generics, bounds) = input.generics.split_for_impl();
    Ok(quote! {
        #[automatically_derived]
        #[deny(unreachable_patterns)]
        impl #impl_generics #fold::Product<#life> for #ident #type_generics #bounds {
            type Schema = #first::Schema;

            fn registers(&self) -> ::std::vec::Vec<#register> {
                ::std::vec![#(#registers),*]
            }

            fn frontier(&self, register: #register) -> &#fold::Frontier<#life, #event> {
                match register { #(#registers => #holds::frontier(&self.#members),)* }
            }

            fn join_to(&mut self, register: #register, stamp: #stamp) {
                match register { #(#registers => #holds::join(&mut self.#members, stamp),)* }
            }

            fn reading(&self, register: #register) -> ::std::vec::Vec<#stamp> {
                match register { #(#registers => #holds::reading(&self.#members),)* }
            }

            fn grows(&self, event: &#event) -> #refusal {
                #root::schema::Schema::writes(event).try_for_each(|register| match register {
                    #(#registers => #holds::grows(&self.#members, event),)*
                })
            }

            fn climbed(&self, earlier: &Self) -> #refusal {
                #(#holds::climbed(&self.#members, &earlier.#members)?;)*
                ::std::result::Result::Ok(())
            }

            fn climbing(&self) -> ::std::vec::Vec<#register> {
                [#(#holds::climbing(&self.#members, #registers)),*].concat()
            }
        }
    })
}

/// The crate that holds `fold`: `prodrome`, or the path that
/// `#[product(crate = path)]` gives.
fn root(input: &DeriveInput) -> Result<Path> {
    let mut root = None;
    for attr in input.attrs.iter().filter(|a| a.path().is_ident("product")) {
        attr.parse_nested_meta(|meta| {
            if !meta.path.is_ident("crate") {
                return Err(meta.error("unknown option of #[product]: write `crate = path`"));
            }
            set(
                &mut root,
                meta.value()?.parse()?,
                "crate",
                meta.input.span(),
            )
        })?;
    }
    Ok(root.unwrap_or_else(|| parse_quote!(::prodrome)))
}
