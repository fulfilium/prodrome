//! The derives' refusals: each type that has no literal form, or that is no
//! product of registers, is refused, and the message says what to write
//! instead. The compiler shows these messages; the `compile_fail` examples on
//! the derives' pages check that the compiler refuses such a type.

use syn::{parse_quote, DeriveInput};

use crate::product;
use crate::shape::Derived;

fn refusal(input: &DeriveInput) -> String {
    match Derived::parse(input) {
        Ok(_) => panic!("the derive accepts `{}`", input.ident),
        Err(error) => error.to_string(),
    }
}

#[test]
fn a_variant_with_other_than_one_unnamed_field_is_refused() {
    for input in [
        parse_quote! { enum Shape { Circle(u32, u32) } },
        parse_quote! { enum Shape { Circle() } },
    ] {
        assert_eq!(
            refusal(&input),
            "a variant with unnamed fields holds exactly one record or sum: write \
             `Circle(Held)`, or name the fields as `Circle { name: Type }`"
        );
    }
}

#[test]
fn a_variant_that_holds_a_type_takes_its_constructors() {
    assert_eq!(
        refusal(&parse_quote! {
            enum Proposal { #[literal(rename = "Mail")] Email(Draft) }
        }),
        "`Email` holds a type, and the type's constructors are the variant's: \
         remove `rename`, and rename the type's constructor instead"
    );
    assert_eq!(
        refusal(&parse_quote! { enum Proposal { Email(#[literal(default)] Draft) } }),
        "`default` does not apply to an unnamed field; it applies to a named field"
    );
}

#[test]
fn a_struct_with_two_unnamed_fields_is_refused() {
    assert_eq!(
        refusal(&parse_quote! { struct Pair(u32, u32); }),
        "a literal names each field of a constructor: give each field of `Pair` a \
         name, or keep one field to make `Pair` a newtype"
    );
}

#[test]
fn a_table_that_depends_on_a_parameter_is_refused() {
    assert_eq!(
        refusal(&parse_quote! { enum Reply<C> { Held(Wrapped<C>) } }),
        "the constructors of `Reply` are a table whose length cannot depend on the \
         parameter `C`: use a type that does not name `C` here"
    );
    assert_eq!(
        refusal(&parse_quote! {
            struct Line<A> { at: A, #[literal(sum)] kind: Kind<A> }
        }),
        "the constructors of `Line` are a table whose length cannot depend on the \
         parameter `A`: use a type that does not name `A` here"
    );
}

#[test]
fn a_body_with_a_parameter_is_refused() {
    assert_eq!(
        refusal(&parse_quote! {
            #[literal(key = "note")]
            enum Said<C> { Told { text: C } }
        }),
        "the body of an event has no parameters: make `Said` a type without parameters"
    );
}

#[test]
fn two_constructors_with_one_name_are_refused() {
    assert_eq!(
        refusal(&parse_quote! {
            enum Verdict { Accept, #[literal(rename = "Accept")] Approve }
        }),
        "two constructors of `Verdict` are named `Accept`: a read could not tell them \
         apart, so give one of them another name with #[literal(rename = \"...\")]"
    );
}

#[test]
fn two_fields_with_one_name_are_refused() {
    assert_eq!(
        refusal(&parse_quote! {
            struct Review { by: String, #[literal(rename = "by")] author: String }
        }),
        "two fields of `Review` are stored as `by`: give one of them another name with \
         #[literal(rename = \"...\")]"
    );
}

#[test]
fn an_enum_without_variants_is_refused() {
    assert_eq!(
        refusal(&parse_quote! { enum Never {} }),
        "`Never` has no variant, so no value of it prints: add a variant"
    );
}

#[test]
fn a_union_is_refused() {
    assert_eq!(
        refusal(&parse_quote! { union Bits { a: u32, b: f32 } }),
        "a union has no literal form: make `Bits` an enum"
    );
}

#[test]
fn a_name_the_grammar_cannot_read_is_refused() {
    for input in [
        parse_quote! { #[literal(rename = "two words")] struct Review { by: String } },
        parse_quote! { #[literal(rename = "datetime")] struct Review { by: String } },
        parse_quote! { struct Review { #[literal(rename = "None")] by: String } },
        parse_quote! { struct Review { #[literal(rename = "1st")] by: String } },
    ] {
        assert!(
            refusal(&input).contains("cannot be a stored name"),
            "{}",
            refusal(&input)
        );
    }
}

#[test]
fn an_option_out_of_its_place_is_refused() {
    assert_eq!(
        refusal(&parse_quote! { #[literal(new = make)] enum Verdict { Accept } }),
        "`new` does not apply to an enum; it applies to a struct"
    );
    assert_eq!(
        refusal(&parse_quote! { struct Review { #[literal(new = make)] by: String } }),
        "`new` does not apply to a named field; it applies to a struct"
    );
    assert_eq!(
        refusal(&parse_quote! { struct Review { #[literal(skip, default)] by: String } }),
        "a skipped field is not in the literal: remove `rename`, `default`, `with` and `tail`, \
         or remove `skip`"
    );
    assert_eq!(
        refusal(&parse_quote! { struct Review { #[literal(default, default)] by: String } }),
        "`default` is given twice"
    );
    assert!(
        refusal(&parse_quote! { struct Review { #[literal(flatten)] by: String } })
            .starts_with("unknown option of #[literal]")
    );
}

#[test]
fn every_form_with_a_literal_is_accepted() {
    for input in [
        parse_quote! { struct Review { by: String, #[literal(skip)] seen: bool } },
        parse_quote! { struct Marker; },
        parse_quote! { #[literal(new = Tag::new)] struct Tag(String); },
        parse_quote! { enum Verdict { Accept, Revise { reason: String } } },
        parse_quote! { enum Proposal { Email(Draft), Note { text: String }, Dropped } },
        parse_quote! { struct Raw { r#type: String } },
    ] {
        let input: DeriveInput = input;
        assert!(Derived::parse(&input).is_ok(), "{}", input.ident);
    }
}

#[test]
fn two_fields_marked_sum_are_refused() {
    assert_eq!(
        refusal(&parse_quote! {
            struct Line { #[literal(sum)] shape: Shape, #[literal(sum)] mood: Mood }
        }),
        "two fields of `Line` are marked `sum`, and only one variant can name a \
         constructor: mark one field `sum`, and make the other an ordinary field"
    );
}

#[test]
fn a_sum_field_takes_no_other_option() {
    assert_eq!(
        refusal(&parse_quote! { struct Line { #[literal(sum, default)] shape: Shape } }),
        "the field marked `sum` is read from the constructor's name: remove `rename`, \
         `default`, `skip`, `with` and `tail` from it"
    );
    assert_eq!(
        refusal(&parse_quote! {
            #[literal(rename = "Entry")] struct Line { #[literal(sum)] shape: Shape }
        }),
        "the variants of the field marked `sum` name the constructors of `Line`: remove \
         `rename`, and rename a variant instead"
    );
    assert_eq!(
        refusal(&parse_quote! { enum Log { Line { #[literal(sum)] shape: Shape } } }),
        "a field of a variant cannot be marked `sum`: mark a field of a struct"
    );
}

/// A type that gives `crate = path` names the core only by that path, in
/// each form.
#[test]
fn the_crate_option_names_the_core_by_its_path() {
    let inputs: [DeriveInput; 4] = [
        parse_quote! { #[literal(crate = core_lib)] struct Review { by: String } },
        parse_quote! { #[literal(crate = core_lib)] enum Verdict { Accept, Revise { why: String } } },
        parse_quote! { #[literal(crate = core_lib)] struct Tag(String); },
        parse_quote! {
            #[literal(crate = core_lib)] struct Line { by: String, #[literal(sum)] shape: Shape }
        },
    ];
    for input in inputs {
        let derived = Derived::parse(&input).expect("a form with a literal");
        let code = crate::expand::expand(&derived).to_string();
        assert!(!code.contains("prodrome"), "{code}");
        assert!(code.contains("core_lib :: literal :: codec"), "{code}");
    }
}

#[test]
fn the_crate_option_applies_to_a_type_only() {
    assert_eq!(
        refusal(&parse_quote! { struct Review { #[literal(crate = core_lib)] by: String } }),
        "`crate` does not apply to a named field; it applies to a struct or an enum"
    );
    assert_eq!(
        refusal(&parse_quote! {
            #[literal(crate = core_lib, crate = core_lib)] struct Review { by: String }
        }),
        "`crate` is given twice"
    );
}

#[test]
fn the_key_option_names_the_key_of_the_body_of_an_event() {
    assert_eq!(
        refusal(&parse_quote! { #[literal(key = "note")] struct Review { by: String } }),
        "`key` does not apply to a struct with named fields; it applies to an enum"
    );
    assert_eq!(
        refusal(&parse_quote! {
            #[literal(key = "note", key = "note")] enum Said { Gone }
        }),
        "`key` is given twice"
    );
    for name in ["at", "actor"] {
        assert_eq!(
            refusal(
                &syn::parse_str(&format!(
                    "#[literal(key = \"{name}\")] enum Said {{ Gone }}"
                ))
                .expect("an enum")
            ),
            format!(
                "`{name}` is a field of the head of every event, beside the key: give the key \
                 of `Said` another name"
            )
        );
    }
    assert_eq!(
        refusal(&parse_quote! { #[literal(key = "2nd")] enum Said { Gone } }),
        "`2nd` cannot be a stored name: a stored name is ASCII letters, digits and `_`, does \
         not start with a digit, and is not `None`, `True`, `False`, `datetime` or \
         `timedelta`. Give another name with #[literal(rename = \"...\")]"
    );
}

#[test]
fn a_tail_needs_a_field_marked_sum() {
    let why = |place: &str| {
        format!(
            "`tail` puts a field after the fields of the variant of the field marked `sum`, \
             and {place} has no such field: remove `tail`"
        )
    };
    assert_eq!(
        refusal(&parse_quote! { struct Review { #[literal(tail)] by: String } }),
        why("`Review`")
    );
    assert_eq!(
        refusal(&parse_quote! { enum Verdict { Revise { #[literal(tail)] by: String } } }),
        why("the variant `Revise`")
    );
    assert_eq!(
        refusal(&parse_quote! {
            struct Line { #[literal(skip, tail)] seen: bool, #[literal(sum)] shape: Shape }
        }),
        "a skipped field is not in the literal: remove `rename`, `default`, `with` and \
         `tail`, or remove `skip`"
    );
    assert!(Derived::parse(&parse_quote! {
        struct Line { by: String, #[literal(sum)] shape: Shape, #[literal(tail)] words: Vec<String> }
    })
    .is_ok());
}

/// A name that is missing or given twice is the compiler's refusal, through
/// the match that the derive writes.
#[test]
fn a_struct_that_is_not_a_product_of_registers_is_refused() {
    let each = "write `#[register(NAME = TYPE)]` on each field: the register's name and its type";
    let lifetime = "a product has one lifetime, the lifetime of the writes that it holds";
    let refused: [(DeriveInput, &str); 5] = [
        (
            parse_quote! { enum Bed<'a> { Crop(Frontier<'a, Work>) } },
            "a product is a struct with one field for each register",
        ),
        (parse_quote! { struct Bed; }, lifetime),
        (
            parse_quote! { struct Bed<'a, 'b>(&'a (), &'b ()); },
            lifetime,
        ),
        (
            parse_quote! { struct Bed<'a> {} },
            "a product has at least one register",
        ),
        (
            parse_quote! { struct Bed<'a> { crop: Frontier<'a, Work> } },
            each,
        ),
    ];
    for (input, message) in refused {
        let error = product::expand(&input).expect_err("the derive refuses it");
        assert_eq!(error.to_string(), message);
    }
}
