//! THE BODIES OF THE STORE GENERATOR: a fixed library of bodies
//! (`docs/design-kernel-definitions.md`, section 2), and calls of them that
//! fit, that do not fit by count, by sort or by value, that name no body,
//! and that cost more gas than the default limit. The set generator of
//! `standing.rs` gives the second store every body of the library and the
//! first store every body but `shift`, so a call of `shift` in the first
//! store names no body there, and the second store's calls of it expand
//! where a `RefIn` reads them.
#![allow(dead_code)]

use std::sync::OnceLock;

use prodrome::event::Hash;
use prodrome::fpl::{parse_body, parse_term, print_term};
use prodrome::term::{Bodies, Body, Term};
use proptest::prelude::*;

/// The library.
pub struct Library {
    /// `Arg(0)`: a call that reads its term argument where it stands.
    pub identity: Body,
    /// The complement, which reads its argument twice.
    pub not: Body,
    /// `Shift(Arg(0, span), Arg(1, term))`: a moved read through a call.
    pub shift: Body,
    /// `Ref(todo=Arg(0, entity))`: a reference whose entity is an argument.
    pub refer: Body,
    /// `Flat(value=Arg(0, unit))`.
    pub unit: Body,
    /// `d0 = not` to `d4`; `d4` of one node costs 196,606 nodes.
    pub family: Vec<Body>,
    /// `n0 = Offset(0, Arg(0))` to `n8`: `n(k+1)` calls `n(k)` twice, so
    /// that the expansion of `n8` nests 256 offsets, deeper than
    /// [`DEPTH`](prodrome::term::DEPTH), and costs only 256 nodes more than
    /// its argument.
    pub nest: Vec<Body>,
    /// The hash of a body that no set holds.
    pub unheld: Hash,
}

/// The library, built once.
pub fn library() -> &'static Library {
    static LIBRARY: OnceLock<Library> = OnceLock::new();
    LIBRARY.get_or_init(|| {
        let body = |text: &str| parse_body(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        let not = body(
            "Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))",
        );
        let mut family = vec![not.clone()];
        for _ in 0..4 {
            let h = family.last().expect("a body").hash().clone();
            family.push(body(&format!(
                "Call(definition='{h}', args=(Call(definition='{h}', args=(Arg(index=0, sort='term'),)),))"
            )));
        }
        let mut nest = vec![body("Offset(delta=0.0, term=Arg(index=0, sort='term'))")];
        for _ in 0..8 {
            let h = nest.last().expect("a body").hash().clone();
            nest.push(body(&format!(
                "Call(definition='{h}', args=(Call(definition='{h}', args=(Arg(index=0, sort='term'),)),))"
            )));
        }
        Library {
            identity: body("Arg(index=0, sort='term')"),
            not,
            shift: body("Shift(delta=Arg(index=0, sort='span'), term=Arg(index=1, sort='term'))"),
            refer: body("Ref(todo=Arg(index=0, sort='entity'))"),
            unit: body("Flat(value=Arg(index=0, sort='unit'))"),
            family,
            nest,
            unheld: body("Least(terms=(Arg(index=0, sort='term'), Absent()))")
                .hash()
                .clone(),
        }
    })
}

impl Library {
    /// Every body of the library.
    pub fn all(&self) -> Bodies {
        self.without_shift().with(self.shift.clone())
    }

    /// Every body but `shift`.
    pub fn without_shift(&self) -> Bodies {
        [&self.identity, &self.not, &self.refer, &self.unit]
            .into_iter()
            .chain(&self.family)
            .chain(&self.nest)
            .cloned()
            .collect()
    }
}

/// The call of the body whose hash is `definition`, with the arguments
/// whose literals are `args`.
pub fn call_of(definition: &Hash, args: &[String]) -> Term {
    let args = match args {
        [one] => format!("{one},"),
        many => many.join(", "),
    };
    let text = format!("Call(definition='{definition}', args=({args}))");
    parse_term(&text).unwrap_or_else(|e| panic!("{text}: {e}"))
}

/// The call of `body` with `args`.
pub fn call(body: &Body, args: &[String]) -> Term {
    call_of(body.hash(), args)
}

/// The literal of a term argument.
pub fn term(term: &Term) -> String {
    print_term(term)
}

/// A call over a term of `inner`, of each shape: one that fits (`identity`,
/// `not`, `shift` and `refer`), one that does not fit by count, by sort or
/// by value, one of a body that no set holds, one of `d4`, which costs
/// more gas than the default limit, and one of `n8`, which nests deeper
/// than the bound. `keys` are the entities that `refer` names.
pub fn a_call(inner: BoxedStrategy<Term>, keys: Vec<&'static str>) -> BoxedStrategy<Term> {
    let lib = library;
    prop_oneof![
        3 => inner.clone().prop_map(move |t| call(&lib().identity, &[term(&t)])),
        2 => inner.clone().prop_map(move |t| call(&lib().not, &[term(&t)])),
        3 => (1i64..48, inner.clone()).prop_map(move |(hours, t)| call(
            &lib().shift,
            &[format!("timedelta(seconds={})", hours * 1800), term(&t)]
        )),
        2 => prop::sample::select(keys).prop_map(move |key| call(&lib().refer, &[format!("'{key}'")])),
        1 => Just(()).prop_map(move |()| call(&lib().identity, &[])),
        1 => Just(()).prop_map(move |()| call(&lib().identity, &["0.5".to_owned()])),
        1 => Just(()).prop_map(move |()| call(&lib().unit, &["1.5".to_owned()])),
        1 => inner.clone().prop_map(move |t| call_of(&lib().unheld, &[term(&t)])),
        1 => inner.clone().prop_map(move |t| call(&lib().family[4], &[term(&t)])),
        1 => inner.prop_map(move |t| call(&lib().nest[8], &[term(&t)])),
    ]
    .boxed()
}

/// A term as a program writes it into a field (SPEC law 125): an open term
/// with references, a call over one, or a term that holds `0.0` or `-0.0`,
/// two numbers with one hash (SPEC §7.4) and two prints.
pub fn a_written_term() -> BoxedStrategy<Term> {
    use crate::common::terms::{an_open_term, TODOS};
    let zero = prop::sample::select(vec!["0.0", "-0.0"]);
    let signed = prop_oneof![
        zero.clone().prop_map(|z| format!("Flat(value={z})")),
        zero.clone()
            .prop_map(|z| format!("Offset(delta={z}, term=Ref(todo='alpha'))")),
        zero.clone()
            .prop_map(|z| format!("Conj(terms=(Flat(value=0.5), Ref(todo='beta')), p={z})")),
        (zero.clone(), zero)
            .prop_map(|(a, b)| format!("Least(terms=(Flat(value={a}), Flat(value={b})))")),
    ]
    .prop_map(|text| parse_term(&text).unwrap_or_else(|e| panic!("{text}: {e}")));
    prop_oneof![
        3 => an_open_term().boxed(),
        1 => a_call(an_open_term().boxed(), TODOS.to_vec()),
        2 => signed,
    ]
    .boxed()
}
