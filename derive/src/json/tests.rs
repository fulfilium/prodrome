//! The refusals of `#[derive(FromJson)]`: an option of `#[serde]` that the
//! derive does not read, and a type that it cannot read. The message says
//! what to write instead.

use syn::{parse_quote, DeriveInput};

use super::Derived;

fn refusal(input: &DeriveInput) -> String {
    match Derived::parse(input) {
        Ok(_) => panic!("the derive accepts `{}`", input.ident),
        Err(error) => error.to_string(),
    }
}

#[test]
fn an_option_that_the_derive_does_not_read_is_refused() {
    for input in [
        parse_quote! { struct Row { #[serde(alias = "name")] who: String } },
        parse_quote! { struct Row { #[serde(skip_serializing)] who: String } },
        parse_quote! { #[serde(rename_all_fields = "camelCase")] enum Row { A { b: u8 } } },
        parse_quote! { #[serde(bound = "")] struct Row { who: String } },
    ] {
        assert!(refusal(&input).starts_with(
            "#[derive(FromJson)] does not read this option of #[serde], so it could change \
             what serde prints"
        ));
    }
}

#[test]
fn with_is_refused() {
    assert_eq!(
        refusal(&parse_quote! { struct Row { #[serde(with = "a_module")] at: u64 } }),
        "`with` gives the field a print and a read of its own, which #[derive(FromJson)] \
         cannot see: give the field a type with a hand-written `FromJson`, and serde's \
         `Serialize` and `Deserialize`"
    );
}

#[test]
fn an_option_out_of_its_place_is_refused() {
    assert_eq!(
        refusal(&parse_quote! { #[serde(tag = "t")] struct Row { a: u8 } }),
        "`tag` does not apply to a struct with named fields; it applies to an enum"
    );
    assert_eq!(
        refusal(&parse_quote! { struct Row { #[serde(default)] #[serde(default)] a: u8 } }),
        "`default` is given twice"
    );
}

#[test]
fn a_type_that_serde_does_not_read_alike_is_refused() {
    assert_eq!(
        refusal(&parse_quote! {
            #[serde(deny_unknown_fields)] struct Row { #[serde(flatten)] who: Who }
        }),
        "serde does not support `deny_unknown_fields` with a flattened field: remove one of \
         them"
    );
    assert_eq!(
        refusal(&parse_quote! { #[serde(into = "String")] struct Row { a: u8 } }),
        "`into` makes serde print another type, so #[derive(FromJson)] reads it only with \
         `from` or `try_from` of the same type"
    );
    assert_eq!(
        refusal(&parse_quote! { #[serde(tag = "t")] enum Row { Pair(u8, u8) } }),
        "serde cannot tag a tuple variant inside its content: give the variant named \
         fields, or one field"
    );
    assert_eq!(
        refusal(&parse_quote! { #[serde(transparent)] struct Row { a: u8, b: u8 } }),
        "`transparent` reads `Row` as its one field: give `Row` exactly one field that is \
         not marked `skip`"
    );
    assert_eq!(
        refusal(&parse_quote! { struct Row<T> { a: T } }),
        "#[derive(FromJson)] does not support a generic type: implement `FromJson` for `Row` \
         by hand, or derive it for a type without parameters"
    );
    assert_eq!(
        refusal(&parse_quote! { #[serde(rename_all = "Title Case")] struct Row { a: u8 } }),
        "unknown rule \"Title Case\" of `rename_all`: write one of \"lowercase\", \
         \"UPPERCASE\", \"PascalCase\", \"camelCase\", \"snake_case\", \
         \"SCREAMING_SNAKE_CASE\", \"kebab-case\", \"SCREAMING-KEBAB-CASE\""
    );
}
