//! A `Term()` field of a declared schema (SPEC §6, law 124), law-tested over
//! generated terms: the field round-trips byte for byte, through the parse
//! and through a store; the parse refuses what the smart constructors
//! refuse, in their words; the field nests as deep as a stored object can
//! hold; and its references name no object of the store, so a reader links
//! them.

use std::collections::BTreeMap;

use prodrome::declared::{Datum, Declaration, Declared, Law, TermDatum};
use prodrome::event::{
    canonical, canonical_envelope, parse_envelope, parse_event, seal_hash, Envelope, Hash,
};
use prodrome::fold::Order;
use prodrome::fpl::{
    self, link_term, mk_flat, mk_offset, parse_term, print_term, steps, First, Member, Prodrome,
    Stores,
};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Vocabulary;
use prodrome::policy::Everything;
use prodrome::reference::Todo;
use prodrome::schema::both::{Listed, Union};
use prodrome::schema::Schema;
use prodrome::store::{MemoryStore, Replica, Sender};
use prodrome::term::Term;
use prodrome::todo::TodoVocabulary;
use proptest::prelude::*;

use crate::common::calls::a_call;
use crate::common::terms::{an_open_term, moment, ok, TODOS};
use crate::common::vectors::{each, field, maybe_text, text_at, vectors};

/// Aims of an application: `Aimed` states the term of an aim, and `Weighed`
/// states a set of terms. Both registers read terms.
pub(crate) const AIMS: &str = "Schema(key='aim', events=(\
Event(name='Aimed', fields=(Field(name='aim', type=Text()), Field(name='at', type=Instant()), \
Field(name='actor', type=Text()), Field(name='term', type=Term()))), \
Event(name='Weighed', fields=(Field(name='aim', type=Text()), Field(name='at', type=Instant()), \
Field(name='actor', type=Text()), Field(name='terms', type=List(item=Term()))))), \
registers=(Register(name='term', order=Discrete(), inflationary=False, \
writes=(Write(event='Aimed', field='term'),)), \
Register(name='terms', order=Inclusion(), inflationary=True, \
writes=(Write(event='Weighed', field='terms'),))))";

fn aims() -> Declaration {
    Declaration::admit(AIMS).expect("the schema of aims is lawful")
}

/// The text of the event `Aimed` with the term `literal`.
fn aimed(literal: &str) -> String {
    format!("Aimed(aim='a', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', term={literal})")
}

/// The text of the event `Weighed` with the terms `literals`.
fn weighed(literals: &[String]) -> String {
    let terms = match literals {
        [one] => format!("{one},"),
        many => many.join(", "),
    };
    format!("Weighed(aim='a', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', terms=({terms}))")
}

/// The term of the field `term` of an `Aimed` event.
fn term_of(event: &Declared) -> &TermDatum {
    match event.data() {
        [_, _, _, Datum::Term(term)] => term,
        other => panic!("Aimed holds one term, got {other:?}"),
    }
}

/// `term` as the value of a `Term()` field, as the parse of an event gives
/// it.
pub(crate) fn term_datum(term: &Term) -> Datum {
    let event = parse_event::<Declared>(&aims(), &aimed(&print_term(term)))
        .unwrap_or_else(|e| panic!("{}: {e}", print_term(term)));
    Datum::Term(term_of(&event).clone())
}

/// A store in memory that holds one genesis.
fn begun(schema: &Declaration) -> MemoryStore<Declared> {
    let genesis: Envelope<Declared> =
        Envelope::Genesis(mk_genesis("aims", &"ef".repeat(16)).expect("a genesis"));
    let print = canonical_envelope(&genesis).into_bytes();
    let store = MemoryStore::at(schema.clone());
    store
        .receive(
            [seal_hash(&genesis)].into(),
            &|_| Some(print.clone()),
            Sender::Stranger,
        )
        .expect("begins");
    store
}

/// The event that `store` holds under `name`, parsed from the object that
/// the store holds.
fn stored(store: &MemoryStore<Declared>, name: &Hash) -> Declared {
    let print = store.print(name).expect("the store holds the object");
    let text = String::from_utf8(print).expect("an object is text");
    match parse_envelope::<Declared>(store.schema(), &text) {
        Ok(Envelope::Change(change)) => change.event,
        other => panic!("the object is a change, got {other:?}"),
    }
}

/// A term with references and calls: an open term, or a call over one.
fn a_stated_term() -> BoxedStrategy<Term> {
    prop_oneof![
        3 => an_open_term().boxed(),
        1 => a_call(an_open_term().boxed(), TODOS.to_vec()),
    ]
    .boxed()
}

/// A literal that a smart constructor refuses, with the place where it
/// stands in a wider term: `Flat` out of `[0, 1]`, `Conj` with an exponent
/// above 0, `Least` of no member, `Decay` that starts above 0.98, and `Ref`
/// to a key that is not a todo's.
fn a_refused_literal() -> impl Strategy<Value = String> {
    let bad = prop_oneof![
        (1.001f64..1e6).prop_map(|v| format!("Flat(value={v:?})")),
        (-1e6f64..-0.001).prop_map(|v| format!("Flat(value={v:?})")),
        (0.001f64..32.0).prop_map(|p| format!("Conj(terms=(Flat(value=0.5),), p={p:?})")),
        Just("Least(terms=())".to_owned()),
        (0.981f64..1.0).prop_map(|start| format!(
            "Decay(start={start:?}, end=0.1, end_date=datetime(2026, 10, 1, 12, 0, 0), \
             lead_up=timedelta(days=1))"
        )),
        Just("Ref(todo='')".to_owned()),
    ];
    (bad, 0u8..3).prop_map(|(bad, place)| match place {
        0 => bad,
        1 => format!("Offset(delta=0.25, term={bad})"),
        _ => format!("Least(terms=(Flat(value=0.5), {bad}))"),
    })
}

/// `Offset(delta=0.0, …)` `levels` times around `Flat(value=0.5)`: a term
/// whose print nests `levels + 1` levels deep.
fn nested(levels: usize) -> Term {
    (0..levels).fold(ok(mk_flat(0.5)), |term, _| ok(mk_offset(0.0, term)))
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 124: a term field round-trips byte for byte. The parse of an
    /// event whose field is the canonical print of a term gives that term,
    /// with its hash, and the event prints back the same text; the store
    /// writes the event as an object whose parse gives the same event. The
    /// same holds for a list of terms.
    #[test]
    fn a_term_field_round_trips_byte_for_byte(
        term in a_stated_term(),
        terms in prop::collection::vec(a_stated_term(), 0..3),
    ) {
        let schema = aims();
        let store = begun(&schema);
        let text = aimed(&print_term(&term));
        let event = parse_event::<Declared>(&schema, &text).map_err(|e| TestCaseError::fail(format!("{text}: {e}")))?;
        prop_assert_eq!(term_of(&event).term(), &term);
        prop_assert_eq!(term_of(&event).hash(), &term.hash());
        prop_assert_eq!(canonical(&event), text.clone());
        let name = store.append(event.clone()).expect("an aim is written");
        let held = stored(&store, &name);
        prop_assert_eq!(canonical(&held), text);
        prop_assert_eq!(&held, &event);

        let literals: Vec<String> = terms.iter().map(print_term).collect();
        let text = weighed(&literals);
        let event = parse_event::<Declared>(&schema, &text).map_err(|e| TestCaseError::fail(format!("{text}: {e}")))?;
        let Datum::List(items) = &event.data()[3] else { panic!("Weighed holds a list") };
        let parsed: Vec<&Term> = items.iter().map(|item| match item {
            Datum::Term(term) => term.term(),
            other => panic!("a list of terms, got {other:?}"),
        }).collect();
        prop_assert_eq!(parsed, terms.iter().collect::<Vec<_>>());
        prop_assert_eq!(canonical(&event), text.clone());
    }

    /// Law 124: the parse of an event refuses a term that the smart
    /// constructors refuse, where the term stands in the field or deeper,
    /// with the words of the constructor after the name of the field.
    #[test]
    fn a_refused_term_is_refused_in_the_words_of_its_constructor(literal in a_refused_literal()) {
        let schema = aims();
        let why = parse_term(&literal).expect_err("the smart constructors refuse the term");
        let refused = parse_event::<Declared>(&schema, &aimed(&literal))
            .expect_err("the parse of the event refuses the term");
        prop_assert_eq!(refused.to_string(), format!("Aimed.term: {}", why.0));
        let refused = parse_event::<Declared>(&schema, &weighed(std::slice::from_ref(&literal)))
            .expect_err("the parse of the event refuses the term in a list");
        prop_assert_eq!(refused.to_string(), format!("Weighed.terms: {}", why.0));
    }

    /// Law 124, with laws 30 and 112: the orders of the registers of terms
    /// are partial orders. Under `Discrete()` two terms are one value
    /// exactly when they have one hash, and under `Inclusion()` a list of
    /// terms reads as the set of their hashes.
    #[test]
    fn the_orders_over_terms_are_partial_orders(
        terms in prop::collection::vec(a_stated_term(), 1..4),
    ) {
        let schema = aims();
        let (term, set) = (
            schema.register("term").expect("a register"),
            schema.register("terms").expect("a register"),
        );
        let data: Vec<Datum> = terms.iter().map(term_datum).collect();
        for (a, x) in data.iter().zip(&terms) {
            for (b, y) in data.iter().zip(&terms) {
                let le = schema.value(term, a).le(&schema.value(term, b));
                prop_assert_eq!(le, x.hash() == y.hash());
            }
        }
        let lists: Vec<Datum> = (0..=data.len())
            .map(|n| Datum::List(data[..n].iter().rev().cloned().collect()))
            .collect();
        for a in &lists {
            prop_assert!(schema.value(set, a).le(&schema.value(set, a)));
            for b in &lists {
                for c in &lists {
                    let le = |x: &Datum, y: &Datum| schema.value(set, x).le(&schema.value(set, y));
                    if le(a, b) && le(b, a) {
                        prop_assert_eq!(schema.value(set, a).value(), schema.value(set, b).value());
                    }
                    if le(a, b) && le(b, c) {
                        prop_assert!(le(a, c));
                    }
                }
            }
        }
    }
}

/// Law 124: a term field nests as deep as a stored object can hold the
/// event. A term whose print nests `TERM_NESTING` levels, the bound of a
/// todo's spec, is written and read back from the store; one level more is
/// refused by the parse, with the bound. In a list, the bound is one level
/// less.
#[test]
fn a_term_field_nests_as_deep_as_an_object_can_hold() {
    let schema = aims();
    let store = begun(&schema);
    let deepest = nested(fpl::TERM_NESTING - 1);
    assert_eq!(fpl::nesting(&deepest), fpl::TERM_NESTING);
    let text = aimed(&print_term(&deepest));
    let event = parse_event::<Declared>(&schema, &text).expect("the deepest term parses");
    let name = store
        .append(event.clone())
        .expect("the deepest term is written");
    assert_eq!(stored(&store, &name), event);

    let deeper = nested(fpl::TERM_NESTING);
    let refused = parse_event::<Declared>(&schema, &aimed(&print_term(&deeper)))
        .expect_err("a deeper term is refused");
    assert_eq!(
        refused.to_string(),
        format!(
            "Aimed.term nests {} levels deep, and an object that holds the event holds a term \
             in this field to {} levels",
            fpl::TERM_NESTING + 1,
            fpl::TERM_NESTING
        )
    );
    let in_list = parse_event::<Declared>(&schema, &weighed(&[print_term(&deepest)]))
        .expect_err("in a list, the deepest term of a field is one level too deep");
    assert!(
        in_list
            .to_string()
            .contains(&format!("to {} levels", fpl::TERM_NESTING - 1)),
        "{in_list}"
    );
    let shallower = nested(fpl::TERM_NESTING - 2);
    let event = parse_event::<Declared>(&schema, &weighed(&[print_term(&shallower)]))
        .expect("in a list, a term one level less deep parses");
    let name = store.append(event.clone()).expect("written");
    assert_eq!(stored(&store, &name), event);
}

/// Law 124: a reference in a term field names an entity of a reading, not
/// an object of the store. The event gives no reference to the append and
/// to `verify`, so a store reports nothing of it, whatever it names. A
/// reader links the term against the stores that it chooses: the walk of
/// the term steps to each node that the set holds, and names each store
/// that the set lacks.
#[test]
fn a_term_field_names_no_object_and_a_reader_links_it() {
    let schema = aims();
    let store = begun(&schema);
    let literal = "Least(terms=(Ref(todo='shared-data'), RefIn(store='elsewhere', \
                   entity='ring-625'), Ref(todo='nowhere')))";
    let event = parse_event::<Declared>(&schema, &aimed(literal)).expect("parses");
    assert!(event.references().is_empty());
    store.append(event.clone()).expect("written");
    assert!(store
        .held()
        .expect("holds")
        .dag
        .verify(&Everything)
        .is_empty());

    let home = Prodrome::Genesis(Hash::new("ab".repeat(32)).expect("a name"));
    let specs: BTreeMap<String, Term> = [
        ("shared-data".to_owned(), ok(mk_flat(0.25))),
        ("nowhere".to_owned(), ok(mk_flat(0.75))),
    ]
    .into();
    let stores = Stores::new().with(
        home.clone(),
        Member {
            specs,
            env: fpl::Env::new(),
        },
    );
    let term = term_of(&event).term();
    let firsts = steps(&stores, term, &home, moment(0));
    let stepped: Vec<&str> = firsts
        .iter()
        .filter_map(|first| match first {
            First::Step(step) => Some(step.to.key.as_str()),
            First::Lack(_) => None,
        })
        .collect();
    assert_eq!(stepped, ["shared-data", "nowhere"]);
    assert_eq!(
        firsts
            .iter()
            .filter(|first| matches!(first, First::Lack(_)))
            .count(),
        1
    );
    assert_eq!(
        link_term(term, &home, &stores),
        link_term(&parse_term(literal).expect("a term"), &home, &stores)
    );
}

/// Law 124 with law 112: a schema with a term field is refused under the
/// unique law where an event takes the name of a constructor of a term, and
/// a schema with no term field keeps every name it had. A term field may
/// not write a register under an order that reads numbers, states or sets.
#[test]
fn a_term_field_keeps_the_laws_of_admission() {
    for constructor in ["Flat", "Least", "Ref", "Call", "Arg"] {
        let text = AIMS.replace("'Weighed'", &format!("'{constructor}'"));
        let refused = Declaration::admit(&text).map(|_| ()).map_err(|r| r.law);
        assert_eq!(refused, Err(Law::Unique), "{constructor}");
        let plain = text.replace("Term()", "Text()");
        assert!(Declaration::admit(&plain).is_ok(), "{plain}");
    }
    let total = AIMS.replace(
        "name='term', order=Discrete()",
        "name='term', order=Total()",
    );
    assert_eq!(
        Declaration::admit(&total).map(|_| ()).map_err(|r| r.law),
        Err(Law::Typed)
    );
    let climbing = AIMS.replace(
        "order=Discrete(), inflationary=False",
        "order=Discrete(), inflationary=True",
    );
    assert_eq!(
        Declaration::admit(&climbing).map(|_| ()).map_err(|r| r.law),
        Err(Law::Bottom)
    );
}

/// The vectors of `conformance/declared_term.py` (law 124): each event that
/// the parse takes prints as its canonical print, and a fresh store at the
/// schema of the file writes it as the object of the file, under the name of
/// the file. Each event that the parse refuses is refused, in the words of
/// the file where it gives them.
#[test]
fn the_term_vectors_read_as_frozen() {
    let data = vectors("declared_term.py");
    let schema = Declaration::admit(text_at(&data, "schema")).expect("the schema is lawful");
    let genesis_print = text_at(&data, "genesis");
    let genesis: Envelope<Declared> =
        parse_envelope(&schema, genesis_print).expect("the genesis parses");
    for case in each(&data, "cases") {
        let why = text_at(case, "why");
        let parsed = parse_event::<Declared>(&schema, text_at(case, "event"));
        match maybe_text(field(case, "canonical")) {
            Some(expected) => {
                let event = parsed.unwrap_or_else(|e| panic!("{why}: {e}"));
                assert_eq!(canonical(&event), expected, "{why}");
                let store = MemoryStore::at(schema.clone());
                let print = genesis_print.as_bytes().to_vec();
                store
                    .receive(
                        [seal_hash(&genesis)].into(),
                        &|_| Some(print.clone()),
                        Sender::Stranger,
                    )
                    .expect("begins");
                let name = store.append(event).expect("written");
                assert_eq!(name.as_str(), text_at(case, "name"), "{why}");
                let object = store.print(&name).expect("held");
                assert_eq!(
                    String::from_utf8(object).expect("text"),
                    text_at(case, "object"),
                    "{why}"
                );
            }
            None => {
                let refused = parsed.map(|_| ()).expect_err(why);
                if let Some(says) = maybe_text(field(case, "says")) {
                    assert_eq!(refused.to_string(), says, "{why}");
                }
            }
        }
    }
}

/// Law 124 with law 109: a declared schema with a term field nests the
/// constructors of the terms of SPEC §7 with the fields that the todo
/// schema nests them with, so the two schemas compose, and a print of a
/// term reads alike at each. A declared schema with no term field nests no
/// constructor.
#[test]
fn a_term_field_composes_with_the_todo_schema() {
    let schema = aims();
    assert!(schema.nested().contains(&"Least"));
    assert!(Union::new(schema, TodoVocabulary::<Todo>::default()).is_ok());
    let plain = Declaration::admit(&AIMS.replace("Term()", "Text()")).expect("lawful");
    assert!(plain.nested().is_empty());
    assert!(plain.signature("Least").is_none());
}
