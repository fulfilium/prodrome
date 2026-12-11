//! `#[derive(Literal)]` on a generic type and on a variant that holds a
//! boxed sum, and the table of a hand-written schema with a head.

use prodrome::literal::codec::{assert_pinned, headed_constructors, Constructor, Literal, Sum};
use prodrome::literal::{print_literal, Datetime, ProdromeError, Value};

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
    assert_eq!(Reply::from_value(&said.to_value()), Ok(said));
    let patch = Patch {
        on: "block".to_owned(),
        to: Some(Datetime::new(2026, 10, 1, 12, 0, 0, 0).expect("in range")),
    };
    assert_eq!(
        print_literal(&patch.to_value()),
        "Patch(on='block', to=datetime(2026, 10, 1, 12, 0, 0))"
    );
    assert_eq!(Patch::from_value(&patch.to_value()), Ok(patch));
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
        Boxed::from_value(&value),
        Ok(Boxed::Asked(Box::new(asked())))
    );
    assert_eq!(Box::<Ask>::from_value(&value), Ok(Box::new(asked())));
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

/// The table of a record with a sum is this macro's table of its sum.
#[test]
fn a_record_with_a_sum_lists_the_table_of_the_macro() {
    #[derive(Debug, Clone, PartialEq, Eq, Literal)]
    struct Line {
        at: Datetime,
        actor: String,
        #[literal(sum)]
        ask: Ask,
    }
    assert_eq!(
        Line::CONSTRUCTORS,
        headed_constructors!(head: ["at", "actor"], sums: [Ask::CONSTRUCTORS])
    );
}

#[test]
fn a_generic_read_refuses_in_the_words_of_its_parameter() {
    assert_eq!(
        Reply::<u32>::from_value(&Value::call("Said", vec![])),
        Err(ProdromeError::invalid("Said(...) is missing content"))
    );
}
