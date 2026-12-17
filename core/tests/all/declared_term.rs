//! A `Term()` field of a declared schema (SPEC §6, law 125), law-tested over
//! generated terms: the field round-trips byte for byte, through the parse
//! and through a store; the parse refuses what the smart constructors
//! refuse, in their words; two terms are one value exactly when they print
//! alike, so a reading's print does not depend on the order of the writes;
//! a store writes a term as deep as a reader can parse back (law 126); and
//! its references name no object of the store, so a reader links them.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::declared::{Datum, Declaration, Declared, Form, Law, TermDatum};
use prodrome::event::{
    canonical, canonical_envelope, parse_envelope, parse_event, seal_hash, Envelope, Hash,
};
use prodrome::fold::{read, Order, Product};
use prodrome::fpl::{
    self, fulfillment, link_term, mk_flat, mk_offset, parse_term, print_term, steps, First, Member,
    Prodrome, Standing, Stores,
};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Vocabulary;
use prodrome::policy::Everything;
use prodrome::reference::Todo;
use prodrome::schema::both::{Listed, Union};
use prodrome::schema::Schema;
use prodrome::store::{sync, MemoryStore, Replica, Sender};
use prodrome::term::schema::signatures;
use prodrome::term::Term;
use prodrome::todo::TodoVocabulary;
use proptest::prelude::*;

use crate::common::calls::{a_written_term, call, library};
use crate::common::terms::{moment, ok};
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

/// The 24 constructors of SPEC §7 that a field of a term may hold, and that
/// no event of a schema with a term field may take as its name.
const CONSTRUCTORS: [&str; 24] = [
    "Absent",
    "After",
    "Arg",
    "Call",
    "Conj",
    "Curve",
    "CurvePoint",
    "Decay",
    "Flat",
    "Gate",
    "Importance",
    "Least",
    "Mean",
    "Member",
    "Offset",
    "OffsetBy",
    "Periodic",
    "Piece",
    "Piecewise",
    "Recur",
    "Ref",
    "RefIn",
    "Shift",
    "Within",
];

fn aims() -> Declaration {
    Declaration::admit(AIMS).expect("the schema of aims is lawful")
}

/// The text of the event `Aimed` by `actor` with the term `literal`.
fn aimed_by(actor: &str, literal: &str) -> String {
    format!("Aimed(aim='a', at=datetime(2026, 10, 1, 12, 0, 0), actor='{actor}', term={literal})")
}

fn aimed(literal: &str) -> String {
    aimed_by("ada", literal)
}

/// The text of the event `Weighed` by `actor` with the terms `literals`.
fn weighed_by(actor: &str, literals: &[String]) -> String {
    let terms = match literals {
        [one] => format!("{one},"),
        many => many.join(", "),
    };
    format!(
        "Weighed(aim='a', at=datetime(2026, 10, 1, 12, 0, 0), actor='{actor}', terms=({terms}))"
    )
}

fn weighed(literals: &[String]) -> String {
    weighed_by("ada", literals)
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

/// The prints of the terms in `datum`, a term or a list of terms, in order.
fn prints(datum: &Datum) -> Vec<String> {
    match datum {
        Datum::Term(term) => vec![term.print().to_owned()],
        Datum::List(items) => items.iter().flat_map(prints).collect(),
        other => panic!("a term or a list of terms, got {other:?}"),
    }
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
        Ok(Envelope::Change(change)) => std::sync::Arc::unwrap_or_clone(change.event),
        other => panic!("the object is a change, got {other:?}"),
    }
}

/// The print of the reading of the register `register` of the aim at
/// `store`: for each value of the reading, as the register's order gives
/// it, the prints of its terms.
fn reading(
    schema: &Declaration,
    store: &MemoryStore<Declared>,
    register: &str,
) -> Vec<Vec<String>> {
    let slot = schema.register(register).expect("a register");
    let held = store.held().expect("holds");
    let Some((_, stream)) = held.folded.entities().next() else {
        return Vec::new();
    };
    read(stream, None, &Everything)
        .reading(slot)
        .into_iter()
        .filter_map(|stamp| stamp.event.written(slot))
        .map(|datum| prints(&schema.value(slot, datum).value()))
        .collect()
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

    /// Law 125: a term field round-trips byte for byte. The parse of an
    /// event whose field is the canonical print of a term gives that term
    /// and that print, and the event prints back the same text; the store
    /// writes the event as an object whose parse gives the same event. The
    /// same holds for a list of terms.
    #[test]
    fn a_term_field_round_trips_byte_for_byte(
        term in a_written_term(),
        terms in prop::collection::vec(a_written_term(), 0..3),
    ) {
        let schema = aims();
        let store = begun(&schema);
        let text = aimed(&print_term(&term));
        let event = parse_event::<Declared>(&schema, &text).map_err(|e| TestCaseError::fail(format!("{text}: {e}")))?;
        prop_assert_eq!(term_of(&event).term(), &term);
        prop_assert_eq!(term_of(&event).print(), print_term(&term));
        prop_assert_eq!(canonical(&event), text.clone());
        let name = store.append(event.clone()).expect("an aim is written");
        let held = stored(&store, &name);
        prop_assert_eq!(canonical(&held), text);
        prop_assert_eq!(&held, &event);

        let literals: Vec<String> = terms.iter().map(print_term).collect();
        let text = weighed(&literals);
        let event = parse_event::<Declared>(&schema, &text).map_err(|e| TestCaseError::fail(format!("{text}: {e}")))?;
        prop_assert_eq!(prints(&event.data()[3]), literals);
        prop_assert_eq!(canonical(&event), text.clone());
        let name = store.append(event.clone()).expect("a weighing is written");
        prop_assert_eq!(canonical(&stored(&store, &name)), text);
    }

    /// Law 125: the parse of an event refuses a term that the smart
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

    /// Law 125, with laws 30 and 112: the orders of the registers of terms
    /// are partial orders over terms that hold `0.0` and `-0.0`. Under
    /// `Discrete()` two terms are one value exactly when their prints are
    /// equal, also where their hashes are equal; under `Inclusion()` two
    /// lists are one value exactly when they hold the same prints, and that
    /// value prints alike whatever the order of the list.
    #[test]
    fn the_orders_over_terms_compare_prints(
        terms in prop::collection::vec(a_written_term(), 1..5),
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
                prop_assert_eq!(le, print_term(x) == print_term(y));
            }
        }
        let lists: Vec<Datum> = (0..=data.len())
            .flat_map(|n| {
                let forward: Vec<Datum> = data[..n].to_vec();
                let mut backward = forward.clone();
                backward.reverse();
                [Datum::List(forward), Datum::List(backward)]
            })
            .collect();
        let held = |list: &Datum| prints(list).into_iter().collect::<BTreeSet<_>>();
        for a in &lists {
            for b in &lists {
                let le = |x: &Datum, y: &Datum| schema.value(set, x).le(&schema.value(set, y));
                prop_assert_eq!(le(a, b), held(a).is_subset(&held(b)));
                if le(a, b) && le(b, a) {
                    prop_assert_eq!(
                        prints(&schema.value(set, a).value()),
                        prints(&schema.value(set, b).value())
                    );
                }
                for c in &lists {
                    if le(a, b) && le(b, c) {
                        prop_assert!(le(a, c));
                    }
                }
            }
        }
    }

    /// Law 125: two writers who state two terms of one aim at once, each at
    /// its replica, read after a sync one value where the terms print alike
    /// and a conflict of two values where they do not, also where the two
    /// terms have one hash. Two writers who state one set of terms in two
    /// orders read one set. Each replica reads the same prints, whichever
    /// write it took first.
    #[test]
    fn concurrent_terms_read_by_their_prints(
        a in a_written_term(),
        b in a_written_term(),
        set in prop::collection::vec(a_written_term(), 1..4),
    ) {
        let schema = aims();
        let replicas = [begun(&schema), begun(&schema)];
        let parsed = |text: String| parse_event::<Declared>(&schema, &text).expect("parses");
        replicas[0].append(parsed(aimed_by("ada", &print_term(&a)))).expect("written");
        replicas[1].append(parsed(aimed_by("bo", &print_term(&b)))).expect("written");
        let literals: Vec<String> = set.iter().map(print_term).collect();
        let mut reversed = literals.clone();
        reversed.reverse();
        replicas[0].append(parsed(weighed_by("ada", &literals))).expect("written");
        replicas[1].append(parsed(weighed_by("bo", &reversed))).expect("written");
        sync(&replicas[0], &replicas[1], Sender::Stranger).expect("syncs");
        sync(&replicas[1], &replicas[0], Sender::Stranger).expect("syncs");

        let terms = reading(&schema, &replicas[0], "term");
        prop_assert_eq!(&terms, &reading(&schema, &replicas[1], "term"));
        let distinct: BTreeSet<&Vec<String>> = terms.iter().collect();
        let expected: BTreeSet<Vec<String>> =
            [vec![print_term(&a)], vec![print_term(&b)]].into();
        prop_assert_eq!(distinct.into_iter().cloned().collect::<BTreeSet<_>>(), expected);

        let sets = reading(&schema, &replicas[0], "terms");
        prop_assert_eq!(&sets, &reading(&schema, &replicas[1], "terms"));
        let distinct: BTreeSet<&Vec<String>> = sets.iter().collect();
        prop_assert_eq!(distinct.len(), 1, "{:?}", sets);
    }
}

/// Law 126, at a term field: a store writes a term as deep as a reader
/// parses the object back, and refuses one level more, with the nesting of
/// the object. A term whose print nests `TERM_NESTING` levels is written
/// and read back; one level more parses as an event, and the append refuses
/// it. In a list, the bound is one level less. A term in its positional
/// form parses, and the store writes its canonical print.
#[test]
fn a_term_field_is_written_as_deep_as_a_reader_parses() {
    let schema = aims();
    let store = begun(&schema);
    let deepest = nested(fpl::TERM_NESTING - 1);
    assert_eq!(fpl::nesting(&deepest), fpl::TERM_NESTING);
    let event = parse_event::<Declared>(&schema, &aimed(&print_term(&deepest)))
        .expect("the deepest term parses");
    let name = store
        .append(event.clone())
        .expect("the deepest term is written");
    assert_eq!(stored(&store, &name), event);

    let refusal = |levels: usize| {
        format!(
            "the print of the object nests {levels} levels deep, and a reader parses an object \
             to 128 levels: write a value that nests less deep"
        )
    };
    let deeper = parse_event::<Declared>(&schema, &aimed(&print_term(&nested(fpl::TERM_NESTING))))
        .expect("a deeper term parses as an event");
    let refused = store.append(deeper).expect_err("the store refuses it");
    assert_eq!(refused.to_string(), refusal(129));

    let in_list = parse_event::<Declared>(&schema, &weighed(&[print_term(&deepest)]))
        .expect("a list of the deepest term parses as an event");
    let refused = store
        .append(in_list)
        .expect_err("in a list, it is one level too deep");
    assert_eq!(refused.to_string(), refusal(129));
    let shallower = nested(fpl::TERM_NESTING - 2);
    let event =
        parse_event::<Declared>(&schema, &weighed(&[print_term(&shallower)])).expect("parses");
    let name = store.append(event.clone()).expect("written");
    assert_eq!(stored(&store, &name), event);

    let positional = aimed("Least((Ref('shared-data'), Ref('ring-625')))");
    let event = parse_event::<Declared>(&schema, &positional).expect("a positional term parses");
    assert_eq!(
        canonical(&event),
        aimed("Least(terms=(Ref(todo='shared-data'), Ref(todo='ring-625')))")
    );
}

/// Law 125: a reference in a term field names an entity of a reading, not
/// an object of the store. The event gives no reference to the append and
/// to `verify`, so a store reports nothing of it, whatever it names. The
/// store does not expand a call of the term: it writes and reads a call
/// that no store's bodies hold, and one whose expansion nests deeper than
/// the bound of a term. A reader links the term against the stores that it
/// chooses: the walk of the term steps to each node that the set holds and
/// names each store that the set lacks, and where the term reads a node on
/// a loop, it reads `∅` there.
#[test]
fn a_term_field_names_no_object_and_a_reader_links_it() {
    let schema = aims();
    let store = begun(&schema);
    let literal = "Least(terms=(Ref(todo='shared-data'), RefIn(store='elsewhere', \
                   entity='ring-625'), Ref(todo='nowhere')))";
    let event = parse_event::<Declared>(&schema, &aimed(literal)).expect("parses");
    assert!(event.references().is_empty());
    store.append(event.clone()).expect("written");
    let lib = library();
    for unexpanded in [
        call(&lib.nest[8], &[print_term(&ok(mk_flat(0.5)))]),
        crate::common::calls::call_of(&lib.unheld, &[print_term(&ok(mk_flat(0.5)))]),
    ] {
        let event = parse_event::<Declared>(&schema, &aimed_by("bo", &print_term(&unexpanded)))
            .expect("a call parses in its literal form");
        let name = store.append(event.clone()).expect("written");
        assert_eq!(stored(&store, &name), event);
    }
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
        (
            "loop-a".to_owned(),
            parse_term("Ref(todo='loop-b')").expect("a term"),
        ),
        (
            "loop-b".to_owned(),
            parse_term("Ref(todo='loop-a')").expect("a term"),
        ),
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

    let on_loop = parse_event::<Declared>(
        &schema,
        &aimed("Least(terms=(Ref(todo='loop-a'), Flat(value=0.5)))"),
    )
    .expect("parses");
    let linked = link_term(term_of(&on_loop).term(), &home, &stores);
    let Standing::Term(closed) = linked.at(moment(0)) else {
        panic!("a term that reads a node on a loop links, got {linked:?}");
    };
    assert_eq!(
        fulfillment(closed, moment(0), &fpl::Env::new()),
        Some(0.5),
        "the node on the loop reads ∅, which Least passes over"
    );
}

/// Law 125 with law 112: a schema with a term field is refused under the
/// unique law where an event takes the name of any of the 24 constructors of
/// a term, and the same schema with no term field keeps every name it had.
/// A term field may not write a register under an order that reads numbers,
/// states or sets, nor an inflationary one under `Discrete()`.
#[test]
fn a_term_field_keeps_the_laws_of_admission() {
    let names: BTreeSet<&str> = signatures().names().collect();
    assert_eq!(names, CONSTRUCTORS.into_iter().collect::<BTreeSet<_>>());
    for constructor in CONSTRUCTORS {
        let canonical = |text: String| Form::parse(&text).expect("parses").print();
        let text = canonical(AIMS.replace("'Weighed'", &format!("'{constructor}'")));
        let refused = Declaration::admit(&text).map(|_| ()).map_err(|r| r.law);
        assert_eq!(refused, Err(Law::Unique), "{constructor}");
        let plain = canonical(text.replace("Term()", "Text()"));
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

/// The vectors of `conformance/declared_term.py` (laws 125 and 126): each
/// event that a store takes parses to its canonical print, and a fresh store
/// at the schema of the file writes it as the object of the file, under the
/// name of the file. Each event that a store does not take is refused by
/// the parse, or else by the append, in the words of the file where it
/// gives them.
#[test]
fn the_term_vectors_read_as_frozen() {
    let data = vectors("declared_term.py");
    let schema = Declaration::admit(text_at(&data, "schema")).expect("the schema is lawful");
    let genesis_print = text_at(&data, "genesis");
    let genesis: Envelope<Declared> =
        parse_envelope(&schema, genesis_print).expect("the genesis parses");
    let fresh = || {
        let store = MemoryStore::at(schema.clone());
        let print = genesis_print.as_bytes().to_vec();
        store
            .receive(
                [seal_hash(&genesis)].into(),
                &|_| Some(print.clone()),
                Sender::Stranger,
            )
            .expect("begins");
        store
    };
    for case in each(&data, "cases") {
        let why = text_at(case, "why");
        let written = parse_event::<Declared>(&schema, text_at(case, "event")).and_then(|event| {
            let printed = canonical(&event);
            let store = fresh();
            let name = store.append(event)?;
            let object = store.print(&name).expect("held");
            Ok((printed, name, String::from_utf8(object).expect("text")))
        });
        match maybe_text(field(case, "canonical")) {
            Some(expected) => {
                let (printed, name, object) = written.unwrap_or_else(|e| panic!("{why}: {e}"));
                assert_eq!(printed, expected, "{why}");
                assert_eq!(name.to_hex(), text_at(case, "name"), "{why}");
                assert_eq!(object, text_at(case, "object"), "{why}");
            }
            None => {
                let refused = written.map(|_| ()).expect_err(why);
                if let Some(says) = maybe_text(field(case, "says")) {
                    assert_eq!(refused.to_string(), says, "{why}");
                }
            }
        }
    }
}

/// Law 125 with law 109: a declared schema with a term field nests the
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
