//! `#[derive(Literal)]` on a generic type and on a variant that holds a
//! boxed sum, and the table of a hand-written schema with a head.

use prodrome::literal::codec::{
    assert_pinned, headed_constructors, json_field, Constructor, Literal, Sum,
};
use prodrome::literal::{print_literal, Datetime};
use serde::{Deserialize, Serialize};

use crate::derive::every_constructor_reads_back;

/// What an answer holds: its content is any literal.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
enum Reply<C> {
    Said { content: C },
    Declined { why: String },
}

/// A record with a parameter.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
struct Patch<A> {
    on: String,
    to: Option<A>,
}

/// What a question asks for.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
enum Ask {
    #[literal(rename = "AskedForget")]
    Forget { topic: String },
    #[literal(rename = "AskedRetract")]
    Retract { topic: String, why: Option<String> },
}

/// A sum that holds `Ask` in a box, and a sum that holds it as it is.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
enum Boxed {
    Asked(Box<Ask>),
    Thanked { who: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Literal)]
enum Unboxed {
    Asked(Ask),
    Thanked { who: String },
}

fn asked() -> Ask {
    Ask::Retract {
        topic: "tea".to_owned(),
        why: Some("stale".to_owned()),
    }
}

/// The stored form of a generic sum is the form of the same sum with the
/// parameter replaced by its type.
#[test]
fn a_generic_sum_prints_as_its_parameter_prints() {
    assert_pinned(
        Reply::<String>::CONSTRUCTORS,
        "
        Said(content)
        Declined(why)
        ",
    );
    let said = Reply::Said {
        content: Some(3_u32),
    };
    assert_eq!(print_literal(&said.to_value()), "Said(content=3)");
    let patch = Patch {
        on: "block".to_owned(),
        to: Some(Datetime::new(2026, 10, 1, 12, 0, 0, 0).expect("in range")),
    };
    assert_eq!(
        print_literal(&patch.to_value()),
        "Patch(on='block', to=datetime(2026, 10, 1, 12, 0, 0))"
    );
    assert_eq!(Patch::from_value(patch.to_value()), Ok(patch));
    every_constructor_reads_back(
        Reply::<String>::CONSTRUCTORS,
        &[
            Reply::Said {
                content: "tea".to_owned(),
            },
            Reply::Declined {
                why: "no".to_owned(),
            },
        ],
        Literal::to_value,
        Reply::from_value,
    );
}

/// A box prints and reads as its content, as a field and as a variant's held sum.
#[test]
fn a_box_prints_as_its_content() {
    let line = "AskedRetract(topic='tea', why='stale')";
    assert_eq!(
        print_literal(&Boxed::Asked(Box::new(asked())).to_value()),
        line
    );
    assert_eq!(print_literal(&Unboxed::Asked(asked()).to_value()), line);
    assert_eq!(print_literal(&Box::new(asked()).to_value()), line);
    assert_eq!(Boxed::CONSTRUCTORS, Unboxed::CONSTRUCTORS);
    let value = Unboxed::Asked(asked()).to_value();
    assert_eq!(
        Boxed::from_value(value.clone()),
        Ok(Boxed::Asked(Box::new(asked())))
    );
    assert_eq!(Box::<Ask>::from_value(value), Ok(Box::new(asked())));
    assert_eq!(
        Boxed::Asked(Box::new(asked())).position(),
        Unboxed::Asked(asked()).position()
    );
    every_constructor_reads_back(
        Boxed::CONSTRUCTORS,
        &[
            Boxed::Asked(Box::new(asked())),
            Boxed::Asked(Box::new(Ask::Forget {
                topic: "tea".to_owned(),
            })),
            Boxed::Thanked {
                who: "ada".to_owned(),
            },
        ],
        Literal::to_value,
        Boxed::from_value,
    );
}

/// What a hand-written schema lists: the derived sums' constructors, with
/// the head of its events in front.
const EVENTS: &[Constructor] = headed_constructors!(
    head: ["at", "actor"],
    sums: [Ask::CONSTRUCTORS, <Reply<String> as Literal>::CONSTRUCTORS],
);

#[test]
fn a_table_joins_derived_constructors_with_a_head() {
    assert_pinned(
        EVENTS,
        "
        AskedForget(at, actor, topic)
        AskedRetract(at, actor, topic, why)
        Said(at, actor, content)
        Declined(at, actor, why)
        ",
    );
}

/// What a hand-written schema lists with a tail: each constructor's own
/// fields, then the tail.
const TAILED: &[Constructor] = headed_constructors!(
    head: ["at"],
    sums: [Ask::CONSTRUCTORS],
    tail: ["words"],
);

/// What an entry of a log says: one variant has fields and one has none.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
enum Step {
    Opened { title: String },
    Paused,
}

/// An entry whose `words` print after the fields of its step.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
struct Entry {
    actor: String,
    #[literal(sum)]
    step: Step,
    #[literal(tail)]
    words: Vec<String>,
}

/// A constructor's fields are the head, the variant's fields, then the tail,
/// in the table of the macro, in the table of the derive and in the print.
#[test]
fn a_tail_prints_after_the_fields_of_the_variant() {
    assert_pinned(
        TAILED,
        "
        AskedForget(at, topic, words)
        AskedRetract(at, topic, why, words)
        ",
    );
    assert_pinned(
        Entry::CONSTRUCTORS,
        "
        Opened(actor, title, words)
        Paused(actor, words)
        ",
    );
    let words = vec!["one".to_owned(), "two".to_owned()];
    let opened = Entry {
        actor: "ada".to_owned(),
        step: Step::Opened {
            title: "draft".to_owned(),
        },
        words: words.clone(),
    };
    let paused = Entry {
        actor: "ada".to_owned(),
        step: Step::Paused,
        words,
    };
    assert_eq!(
        print_literal(&opened.to_value()),
        "Opened(actor='ada', title='draft', words=('one', 'two'))"
    );
    assert_eq!(
        print_literal(&paused.to_value()),
        "Paused(actor='ada', words=('one', 'two'))"
    );
    every_constructor_reads_back(
        Entry::CONSTRUCTORS,
        &[opened, paused],
        Literal::to_value,
        Entry::from_value,
    );
}

/// A part of an application that is stored as one JSON string.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Slot {
    name: String,
    weights: Vec<f64>,
}

/// A record whose one field is a `Slot` as JSON text.
#[derive(Debug, Clone, PartialEq, Literal)]
struct Part {
    id: String,
    #[literal(with = json_field)]
    slot: Slot,
}

/// A serde value is stored as its JSON text, and reads back as the same value.
#[test]
fn a_json_field_is_stored_as_its_json_text() {
    let part = Part {
        id: "p1".to_owned(),
        slot: Slot {
            name: "tea".to_owned(),
            weights: vec![0.5, 0.1],
        },
    };
    assert_eq!(
        print_literal(&part.to_value()),
        r#"Part(id='p1', slot='{"name":"tea","weights":[0.5,0.1]}')"#
    );
    assert_eq!(Part::from_value(part.to_value()), Ok(part));
}
