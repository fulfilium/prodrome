//! Bodies, calls and `expand` (`docs/design-kernel-definitions.md`,
//! sections 2 and 3; SPEC §7.5), laws 100 to 103, and the vectors of
//! `conformance/bodies.py`.
//!
//! THE GENERATOR. A body is drawn from a term of `an_open_term()`: its
//! literal, with fields replaced by parameters. A number, an instant or a
//! span is a parameter one time in two, of sort `unit` where the number is
//! in `[0, 1]` and `real` otherwise. Each entity field is always a
//! parameter of sort `entity`, because a body names no todo, and each
//! `Ref` becomes a `Ref` of an entity parameter. A subterm is a parameter of
//! sort `term` one time in six, and each `RefIn` is one, because a body
//! holds no `RefIn`. A subterm is a call of an earlier body one time in
//! five, so the bodies form a DAG with nested calls. One body in four reads
//! a term argument beneath a `Shift`. A parameter reuses an index of its
//! sort one time in four. The call holds the values that the parameters
//! replaced, or fresh values of each sort, and a term argument is now and
//! then a call itself. The six sorts are all drawn.
//!
//! THE REFERENCE. A second, plain implementation substitutes at the level
//! of the literal: it writes each call's body with its arguments in place of
//! its parameters, and the parse of the result builds the term through the
//! smart constructors. It shares no code with `expand` but the parse.

use std::collections::BTreeMap;

use chrono::Duration;
use prodrome::event::Hash;
use prodrome::fpl::{
    self, link_term, parse_body, parse_term, print_body, print_term, Env, Instant, Member,
    Prodrome, Standing, Stores,
};
use prodrome::literal::{parse_literal, print_literal, Call, Finite, Value};
use prodrome::term::hash::body_own;
use prodrome::term::schema::signatures;
use prodrome::term::{
    expand, expand_counted, gas, mk_body, mk_call, Argument, Bodies, Body, BodyF, Draft, Expanded,
    ExpandedF, Inadmissible, Param, Sort, Term, Unexpanded, Unfit, LIMIT,
};
use proptest::prelude::*;

use crate::common::cases::cases;
use crate::common::terms::{a_term, acyclic_specs, an_env, an_open_term, moment, TODOS};
use crate::common::vectors::{each, field, maybe_text, number, text_at, vectors};

// --- the generator ------------------------------------------------------------

/// A small deterministic source of choices, seeded by the case.
struct Choices(u64);

impl Choices {
    fn next(&mut self) -> u64 {
        // splitmix64
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// True one time in `n`.
    fn one_in(&mut self, n: u64) -> bool {
        self.next() % n == 0
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % (n as u64)).expect("a small number")
    }
}

/// The parameters of one body as it is drawn: the sort of each index, and
/// the literal that each parameter replaced.
#[derive(Default)]
struct Params {
    sorts: Vec<Sort>,
    values: Vec<Value>,
}

impl Params {
    /// A parameter of `sort` for `value`: a new index, or one time in four an
    /// index of the same sort.
    fn hole(&mut self, sort: Sort, value: Value, choices: &mut Choices) -> Value {
        let same: Vec<usize> = (0..self.sorts.len())
            .filter(|index| self.sorts[*index] == sort)
            .collect();
        let index = if !same.is_empty() && choices.one_in(4) {
            same[choices.below(same.len())]
        } else {
            self.sorts.push(sort);
            self.values.push(value);
            self.sorts.len() - 1
        };
        arg(index, sort)
    }
}

fn arg(index: usize, sort: Sort) -> Value {
    Value::call(
        "Arg",
        vec![
            (
                "index".to_owned(),
                Value::int(i64::try_from(index).expect("few")),
            ),
            ("sort".to_owned(), Value::str(sort.name())),
        ],
    )
}

/// The fields of a term that hold an entity.
fn is_entity(constructor: &str, field: &str) -> bool {
    matches!(
        (constructor, field),
        ("After", "event") | ("Recur", "todo") | ("Ref", "todo")
    )
}

/// A body drawn so far: its literal and its sorts.
#[derive(Clone)]
struct Drawn {
    body: Body,
    literal: Value,
}

/// The literal of a term with fields replaced by parameters.
struct Holer<'c> {
    choices: &'c mut Choices,
    params: Params,
    earlier: &'c [Drawn],
}

impl Holer<'_> {
    /// `value`, the literal of a term, as a literal of a body.
    fn term(&mut self, value: &Value) -> Value {
        let Value::Call(call) = value else {
            return value.clone();
        };
        if call.name == "RefIn" || self.choices.one_in(6) {
            return self.params.hole(Sort::Term, value.clone(), self.choices);
        }
        if !self.earlier.is_empty() && self.choices.one_in(5) {
            let callee = &self.earlier[self.choices.below(self.earlier.len())];
            return self.call_of(callee, call);
        }
        Value::Call(self.fields(call))
    }

    /// A call of `callee`, whose term arguments are `call` with its fields
    /// replaced, and whose other arguments are literals or parameters. The
    /// fields of `call` are smaller than `call`, so the draw ends.
    fn call_of(&mut self, callee: &Drawn, call: &Call) -> Value {
        let args = callee
            .body
            .sorts()
            .iter()
            .map(|sort| match sort {
                Sort::Term => Value::Call(self.fields(call)),
                // A body passes an entity only through a parameter.
                Sort::Entity => {
                    let literal = fresh(Sort::Entity, self.choices);
                    self.params.hole(Sort::Entity, literal, self.choices)
                }
                sort => {
                    let literal = fresh(*sort, self.choices);
                    if self.choices.one_in(2) {
                        self.params.hole(*sort, literal, self.choices)
                    } else {
                        literal
                    }
                }
            })
            .collect();
        call_literal(callee.body.hash(), args)
    }

    /// The fields of a constructor of a term or of a row.
    fn fields(&mut self, call: &Call) -> Call {
        let fields = call
            .fields
            .iter()
            .map(|(name, value)| {
                let value = match value {
                    Value::Str(_) if is_entity(&call.name, name) => {
                        self.params.hole(Sort::Entity, value.clone(), self.choices)
                    }
                    Value::Float(number) if self.choices.one_in(2) => {
                        let sort = if (0.0..=1.0).contains(&number.get()) {
                            Sort::Unit
                        } else {
                            Sort::Real
                        };
                        self.params.hole(sort, value.clone(), self.choices)
                    }
                    Value::Datetime(_) if self.choices.one_in(2) => {
                        self.params.hole(Sort::Instant, value.clone(), self.choices)
                    }
                    Value::Timedelta(_) if self.choices.one_in(2) => {
                        self.params.hole(Sort::Span, value.clone(), self.choices)
                    }
                    Value::Call(_) => self.term(value),
                    Value::Tuple(items) => Value::Tuple(
                        items
                            .iter()
                            .map(|item| match item {
                                Value::Call(row)
                                    if row.name == "CurvePoint" || row.name == "Piece" =>
                                {
                                    Value::Call(self.fields(row))
                                }
                                term => self.term(term),
                            })
                            .collect(),
                    ),
                    other => other.clone(),
                };
                (name.clone(), value)
            })
            .collect();
        Call::new(call.name.clone(), fields)
    }
}

/// A fresh literal of `sort`.
fn fresh(sort: Sort, choices: &mut Choices) -> Value {
    #[allow(clippy::cast_precision_loss)]
    let unit = (choices.next() % 101) as f64 / 100.0;
    let hours = i64::try_from(choices.next() % 800).expect("small") - 400;
    let literal = |text: &str| parse_literal(text, signatures()).expect("a literal");
    match sort {
        Sort::Term => literal(&print_term(&fpl::mk_flat(unit).expect("a unit"))),
        Sort::Unit => Value::Float(Finite::new(unit).expect("finite")),
        Sort::Real => Value::Float(Finite::new(unit * 4.0 - 2.0).expect("finite")),
        Sort::Instant => datetime(moment(hours)),
        Sort::Span => timedelta(Duration::hours(hours)),
        Sort::Entity => Value::str(TODOS[choices.below(TODOS.len())]),
    }
}

/// The literal of an instant, through a term that holds it.
fn datetime(at: Instant) -> Value {
    let term = fpl::mk_shift(Duration::zero(), fpl::mk_absent()).expect("a shift");
    let anchor = fpl::mk_periodic(Duration::hours(1), at, term).expect("a period");
    let Value::Call(call) = anchor.to_value() else {
        unreachable!("a term is a call");
    };
    call.field("anchor").cloned().expect("an anchor")
}

/// The literal of a span, through a term that holds it.
fn timedelta(span: Duration) -> Value {
    let term = fpl::mk_shift(span, fpl::mk_absent()).expect("a shift");
    let Value::Call(call) = term.to_value() else {
        unreachable!("a term is a call");
    };
    call.field("delta").cloned().expect("a delta")
}

fn call_literal(definition: &Hash, args: Vec<Value>) -> Value {
    Value::call(
        "Call",
        vec![
            ("definition".to_owned(), Value::str(definition.as_str())),
            ("args".to_owned(), Value::Tuple(args)),
        ],
    )
}

/// One case of the laws: the bodies, in the order in which they were drawn,
/// and a call of the last one.
#[derive(Clone)]
struct Case {
    drawn: Vec<Drawn>,
    call: Value,
}

impl std::fmt::Debug for Case {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for drawn in &self.drawn {
            writeln!(f, "{} = {}", drawn.body.hash(), print_body(&drawn.body))?;
        }
        write!(f, "call: {}", print_literal(&self.call))
    }
}

impl Case {
    fn bodies(&self) -> Bodies {
        self.drawn.iter().map(|drawn| drawn.body.clone()).collect()
    }

    fn term(&self) -> Term {
        parse_term(&print_literal(&self.call)).expect("the call parses in its literal form")
    }
}

/// The bodies of `templates`, each over the bodies before it, and a call of
/// the last one.
fn drawn(templates: &[Term], seed: u64) -> Case {
    let mut choices = Choices(seed);
    let mut drawn: Vec<Drawn> = Vec::new();
    let mut values = Vec::new();
    for template in templates {
        let mut holer = Holer {
            choices: &mut choices,
            params: Params::default(),
            earlier: &drawn,
        };
        let mut literal = holer.term(&template.to_value());
        if holer.choices.one_in(4) {
            let shifted =
                holer
                    .params
                    .hole(Sort::Term, fresh(Sort::Term, holer.choices), holer.choices);
            let shift = Value::call(
                "Shift",
                vec![
                    ("delta".to_owned(), timedelta(Duration::hours(5))),
                    ("term".to_owned(), shifted),
                ],
            );
            literal = Value::call(
                "Conj",
                vec![
                    ("terms".to_owned(), Value::Tuple(vec![literal, shift])),
                    (
                        "p".to_owned(),
                        Value::Float(Finite::new(-1.0).expect("finite")),
                    ),
                ],
            );
        }
        let params = std::mem::take(&mut holer.params);
        let body = parse_body(&print_literal(&literal))
            .unwrap_or_else(|refused| panic!("{refused}: {}", print_literal(&literal)));
        assert_eq!(body.sorts(), &params.sorts[..], "the sorts as drawn");
        values = params.values;
        drawn.push(Drawn { body, literal });
    }
    let last = drawn.last().expect("one template at least").clone();
    let args = last
        .body
        .sorts()
        .iter()
        .zip(values)
        .map(|(sort, value)| {
            if !choices.one_in(3) {
                return value;
            }
            match sort {
                Sort::Term if drawn.len() > 1 && choices.one_in(2) => {
                    let callee = drawn[choices.below(drawn.len() - 1)].clone();
                    let args = callee
                        .body
                        .sorts()
                        .iter()
                        .map(|sort| fresh(*sort, &mut choices))
                        .collect();
                    call_literal(callee.body.hash(), args)
                }
                sort => fresh(*sort, &mut choices),
            }
        })
        .collect();
    Case {
        call: call_literal(last.body.hash(), args),
        drawn,
    }
}

fn a_case() -> impl Strategy<Value = Case> {
    (prop::collection::vec(an_open_term(), 1..4), any::<u64>())
        .prop_map(|(templates, seed)| drawn(&templates, seed))
}

// --- the reference: substitution in the literal ------------------------------

/// `value` with each `Arg(index=i, …)` replaced by `args[i]`.
fn substituted(value: &Value, args: &[Value]) -> Value {
    match value {
        Value::Call(call) if call.name == "Arg" => {
            let Some(Value::Int(index)) = call.field("index") else {
                unreachable!("a drawn parameter has an index");
            };
            let index = usize::try_from(index.as_i64().expect("small")).expect("small");
            args[index].clone()
        }
        Value::Call(call) => Value::Call(Call::new(
            call.name.clone(),
            call.fields
                .iter()
                .map(|(name, value)| (name.clone(), substituted(value, args)))
                .collect(),
        )),
        Value::Tuple(items) => {
            Value::Tuple(items.iter().map(|item| substituted(item, args)).collect())
        }
        other => other.clone(),
    }
}

/// `value` with each call whose body `bodies` holds replaced by the body,
/// its arguments in place of its parameters, in turn. A call of a body that
/// `bodies` does not hold stays.
fn inlined(value: &Value, bodies: &BTreeMap<String, Value>) -> Value {
    match value {
        Value::Call(call) if call.name == "Call" => {
            let Some(Value::Str(definition)) = call.field("definition") else {
                unreachable!("a call holds its definition");
            };
            let Some(Value::Tuple(args)) = call.field("args") else {
                unreachable!("a call holds its arguments");
            };
            let args: Vec<Value> = args.iter().map(|arg| inlined(arg, bodies)).collect();
            match bodies.get(definition) {
                Some(body) => inlined(&substituted(body, &args), bodies),
                None => call_literal(&Hash::new(definition).expect("a hash"), args),
            }
        }
        Value::Call(call) => Value::Call(Call::new(
            call.name.clone(),
            call.fields
                .iter()
                .map(|(name, value)| (name.clone(), inlined(value, bodies)))
                .collect(),
        )),
        Value::Tuple(items) => {
            Value::Tuple(items.iter().map(|item| inlined(item, bodies)).collect())
        }
        other => other.clone(),
    }
}

/// The literal of each body, by its hash.
fn literals(drawn: &[Drawn]) -> BTreeMap<String, Value> {
    drawn
        .iter()
        .map(|drawn| (drawn.body.hash().as_str().to_owned(), drawn.literal.clone()))
        .collect()
}

/// The number of term nodes of a literal: each constructor of a term, and
/// one for a call that stays.
fn nodes(value: &Value) -> u128 {
    match value {
        Value::Call(call) if call.name == "Call" => 1,
        Value::Call(call) => {
            let own = u128::from(call.name != "CurvePoint" && call.name != "Piece");
            own + call
                .fields
                .iter()
                .map(|(_, value)| nodes(value))
                .sum::<u128>()
        }
        Value::Tuple(items) => items.iter().map(nodes).sum(),
        _ => 0,
    }
}

/// The nodes of an expanded term.
fn expanded_nodes(term: &Expanded) -> u128 {
    term.cata(|layer| match layer {
        ExpandedF::Kernel(layer) => 1 + layer.children().into_iter().sum::<u128>(),
        ExpandedF::Ref { .. } | ExpandedF::Unexpanded(_) => 1,
    })
}

/// The set of one legacy store with `specs`, `env` and `bodies`.
fn store(specs: BTreeMap<String, Term>, env: Env, bodies: Bodies) -> Stores {
    Stores::new()
        .with(Prodrome::Legacy, Member { specs, env })
        .defining(Prodrome::Legacy, bodies)
}

fn probes() -> impl Strategy<Value = Vec<Instant>> {
    prop::collection::vec((-400i64..400).prop_map(moment), 1..5)
}

/// Whether two readings agree, a number within 1e-12.
fn same(a: &Standing<Option<f64>>, b: &Standing<Option<f64>>) -> bool {
    match (a, b) {
        (Standing::Term(Some(a)), Standing::Term(Some(b))) => (a - b).abs() <= 1e-12,
        (a, b) => a == b,
    }
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 100: the substitution law. The expansion of a call is the
    /// expansion of its body with the arguments in place of the parameters,
    /// each layer rebuilt by its smart constructor; where a smart
    /// constructor refuses a layer, the call does not fit. The readings of
    /// the call and of the substituted term are equal at every instant in
    /// every environment.
    #[test]
    fn a_call_reads_as_its_body_with_its_arguments(
        case in a_case(),
        specs in acyclic_specs(),
        env in an_env(),
        probes in probes(),
    ) {
        let bodies = case.bodies();
        let call = case.term();
        let expanded = expand(&call, &bodies, u128::MAX);
        let reference = print_literal(&inlined(&case.call, &literals(&case.drawn)));
        match parse_term(&reference) {
            Ok(reference) => {
                prop_assert_eq!(&expanded, &expand(&reference, &Bodies::new(), 0), "{:?}", case);
                let stores = store(specs, env.clone(), bodies).limited(u128::MAX);
                let linked = link_term(&call, &Prodrome::Legacy, &stores);
                let substituted = link_term(&reference, &Prodrome::Legacy, &stores);
                for at in probes {
                    let (a, b) = (linked.fulfillment(at, &env), substituted.fulfillment(at, &env));
                    prop_assert!(same(&a, &b), "{:?} at {}: {:?} and {:?}", case, at, a, b);
                }
            }
            Err(_) => prop_assert!(
                matches!(
                    expanded.finding(),
                    Some(Unexpanded::Unfit(_, Unfit::Bound(_) | Unfit::Value { .. }))
                ),
                "{:?}: {:?}",
                case,
                expanded.finding()
            ),
        }
    }

    /// Law 100: a term with no call expands to itself, under any bodies and
    /// any limit.
    #[test]
    fn a_term_with_no_call_expands_to_itself(term in a_term(), case in a_case(), limit in 0u128..100) {
        let expanded = expand(&term, &case.bodies(), limit);
        prop_assert_eq!(expanded.closed(), prodrome::term::Closed::of(&term));
    }

    /// Law 101: the gas of a term, computed over its calls, is the number
    /// of nodes of its plain expansion, also where a body is not held.
    #[test]
    fn the_gas_is_the_size_of_the_plain_expansion(case in a_case(), dropped in any::<prop::sample::Index>()) {
        let mut drawn = case.drawn.clone();
        prop_assert_eq!(
            gas(&case.term(), &case.bodies()),
            nodes(&inlined(&case.call, &literals(&drawn)))
        );
        drawn.remove(dropped.index(drawn.len()));
        let bodies: Bodies = drawn.iter().map(|drawn| drawn.body.clone()).collect();
        prop_assert_eq!(
            gas(&case.term(), &bodies),
            nodes(&inlined(&case.call, &literals(&drawn)))
        );
    }

    /// Law 101: a limit never changes a number. Under every limit, the
    /// call reads at each instant what it reads under no limit, or it does
    /// not link with a call whose gas is more than the limit. The limits are
    /// the gas of each call that the plain expansion meets, inner calls
    /// included, and one less.
    #[test]
    fn a_limit_never_changes_a_number(
        case in a_case(),
        specs in acyclic_specs(),
        env in an_env(),
        probes in probes(),
    ) {
        let call = case.term();
        let mut gases = Vec::new();
        call_gases(&case.call, &literals(&case.drawn), &mut gases);
        gases.sort_unstable();
        gases.dedup();
        let stores = store(specs, env.clone(), case.bodies());
        let unlimited = link_term(&call, &Prodrome::Legacy, &stores.clone().limited(u128::MAX));
        for limit in gases.iter().flat_map(|gas| [gas - 1, *gas]) {
            let limited = link_term(&call, &Prodrome::Legacy, &stores.clone().limited(limit));
            for at in &probes {
                let (free, bound) = (unlimited.fulfillment(*at, &env), limited.fulfillment(*at, &env));
                let too_large = match &bound {
                    Standing::Unknown(unknown) => unknown
                        .calls
                        .iter()
                        .any(|call| matches!(call, Unexpanded::TooLarge(_, cost) if *cost > limit)),
                    Standing::Term(_) | Standing::OnLoop => false,
                };
                prop_assert!(same(&free, &bound) || too_large, "{:?} under {}: {:?} and {:?}", case, limit, free, bound);
            }
        }
    }

    /// Law 101: `expand` builds no layer that the gas does not count. The
    /// layers that it builds, those that it drops included, are at most the
    /// gas of the term with each call whose gas is more than the limit
    /// counted as one node. The draws wrap the call of the case in a call
    /// that does not fit its body by sort, in a body that passes it to a
    /// call of no body, in a body that passes it to a held body that drops
    /// it, and in a call of `d5`, whose gas is 12,884,901,886 nodes.
    #[test]
    fn the_work_of_expand_is_at_most_the_gas_that_it_compared(
        case in a_case(),
        wrap in 0usize..6,
        small in any::<bool>(),
    ) {
        let heavy = Heavy::new();
        let bodies = case.drawn.iter().map(|drawn| drawn.body.clone()).chain(heavy.bodies()).collect();
        let inner = print_literal(&case.call);
        let term = parse_term(&heavy.wrapped(wrap, &inner)).expect("a term");
        let limit = if small { gas(&case.term(), &bodies) / 2 } else { LIMIT };
        let (_, work) = expand_counted(&term, &bodies, limit);
        prop_assert!(work <= bound(&term, &bodies, limit), "{}: built {}", print_term(&term), work);
    }
    /// Law 102: the expansion does not depend on the order in which a
    /// program gives the bodies, and the link does not either.
    #[test]
    fn the_expansion_is_independent_of_the_order_of_the_bodies(
        case in a_case(),
        order in Just(()).prop_perturb(|(), mut rng| rng.next_u64()),
    ) {
        let mut shuffled = case.drawn.clone();
        let mut choices = Choices(order);
        for index in (1..shuffled.len()).rev() {
            shuffled.swap(index, choices.below(index + 1));
        }
        let given = case.bodies();
        let reordered: Bodies = shuffled.iter().rev().map(|drawn| drawn.body.clone()).collect();
        let call = case.term();
        prop_assert_eq!(expand(&call, &given, LIMIT), expand(&call, &reordered, LIMIT));
        let stores = |bodies| store(BTreeMap::new(), Env::new(), bodies);
        prop_assert_eq!(
            link_term(&call, &Prodrome::Legacy, &stores(given)),
            link_term(&call, &Prodrome::Legacy, &stores(reordered))
        );
    }

    /// Law 103: a hash names one body. The print of a body parses to the
    /// body, with its hash; two drawn bodies have one hash exactly when they
    /// are equal; and a body that differs from another only in the sort of
    /// one parameter has another hash.
    #[test]
    fn a_hash_names_one_body(case in a_case()) {
        for drawn in &case.drawn {
            let again = parse_body(&print_body(&drawn.body)).expect("a body's print parses");
            prop_assert_eq!(&again, &drawn.body);
            prop_assert_eq!(again.hash(), &again.draft().hash());
        }
        for one in &case.drawn {
            for other in &case.drawn {
                prop_assert_eq!(one.body.hash() == other.body.hash(), one.body == other.body);
            }
        }
    }

    /// Law 103: `mk_body` admits exactly the bodies that keep its three
    /// rules, and refuses with the first that fails. A mutation changes one
    /// parameter of a drawn body: the sort of a number between `unit` and
    /// `real`, a sort that its field does not take, or an entity parameter
    /// into a name. An independent count of the parameters gives the
    /// refusal of rule 1, which comes first.
    #[test]
    fn mk_body_admits_exactly_the_bodies_of_its_rules(case in a_case(), pick in any::<prop::sample::Index>(), how in 0u8..3) {
        let drawn = case.drawn.last().expect("a body");
        let mut holes = Vec::new();
        holes_of(&drawn.literal, false, &mut holes);
        let at = pick.index(holes.len().max(1));
        let Some((index, sort, argument)) = holes.get(at).copied() else {
            return Ok(());
        };
        let (mutation, expected_rule): (Option<Mutation>, Rule) = match (how, sort) {
            // An argument of a call takes a parameter of any sort, and the
            // expansion checks that it fits.
            (1 | 2, _) if argument => (Some(Mutation::Sort(Sort::Instant)), Rule::Admitted),
            (0, Sort::Unit) => (Some(Mutation::Sort(Sort::Real)), Rule::Admitted),
            (0, Sort::Real) => (Some(Mutation::Sort(Sort::Unit)), Rule::Admitted),
            (1, Sort::Entity) => (Some(Mutation::Name), Rule::Named),
            (1 | 2, Sort::Term) => (Some(Mutation::Sort(Sort::Span)), Rule::Misplaced),
            (1 | 2, Sort::Unit | Sort::Real | Sort::Instant | Sort::Span | Sort::Entity) => {
                let wrong = if sort == Sort::Instant { Sort::Span } else { Sort::Instant };
                (Some(Mutation::Sort(wrong)), Rule::Misplaced)
            }
            _ => (None, Rule::Admitted),
        };
        let Some(mutation) = mutation else {
            return Ok(());
        };
        let mut seen = 0;
        let mutated = mutate(&drawn.literal, at, mutation, &mut seen);
        let mut after = Vec::new();
        holes_of(&mutated, false, &mut after);
        let refused = parse_body(&print_literal(&mutated));
        match (rule_1(&after), expected_rule, refused) {
            (Some(first), _, Err(fpl::BodyError::Inadmissible(found))) => prop_assert_eq!(found, first),
            (None, Rule::Admitted, Ok(body)) => {
                prop_assert_eq!(body.hash() == drawn.body.hash(), body == drawn.body, "{:?}", index);
            }
            (None, Rule::Misplaced, Err(fpl::BodyError::Inadmissible(Inadmissible::Misplaced { .. }))) => {}
            (None, Rule::Named, Err(fpl::BodyError::Inadmissible(Inadmissible::Named { .. }))) => {}
            (first, rule, found) => prop_assert!(false, "{:?}: rule 1 {:?}, {:?}, found {:?}", case, first, rule, found),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Mutation {
    Sort(Sort),
    Name,
}

#[derive(Debug, Clone, Copy)]
enum Rule {
    Admitted,
    Misplaced,
    Named,
}

/// Every parameter of `value`, in the order of the text, and whether it is
/// an argument of a call, where `argument` says that `value` is one.
fn holes_of(value: &Value, argument: bool, holes: &mut Vec<(usize, Sort, bool)>) {
    match value {
        Value::Call(call) if call.name == "Arg" => {
            let (Some(Value::Int(index)), Some(Value::Str(sort))) =
                (call.field("index"), call.field("sort"))
            else {
                unreachable!("a drawn parameter has an index and a sort");
            };
            holes.push((
                usize::try_from(index.as_i64().expect("small")).expect("small"),
                Sort::named(sort).expect("a sort"),
                argument,
            ));
        }
        Value::Call(call) if call.name == "Call" => {
            if let Some(Value::Tuple(args)) = call.field("args") {
                args.iter().for_each(|arg| holes_of(arg, true, holes));
            }
        }
        Value::Call(call) => call
            .fields
            .iter()
            .for_each(|(_, value)| holes_of(value, false, holes)),
        Value::Tuple(items) => items.iter().for_each(|item| holes_of(item, false, holes)),
        _ => {}
    }
}

/// `value` with its parameter number `at`, in the order of the text,
/// changed by `mutation`.
fn mutate(value: &Value, at: usize, mutation: Mutation, seen: &mut usize) -> Value {
    match value {
        Value::Call(call) if call.name == "Arg" => {
            *seen += 1;
            if *seen - 1 != at {
                return value.clone();
            }
            match mutation {
                Mutation::Name => Value::str("alpha"),
                Mutation::Sort(sort) => Value::Call(Call::new(
                    "Arg",
                    vec![
                        (
                            "index".to_owned(),
                            call.field("index").cloned().expect("an index"),
                        ),
                        ("sort".to_owned(), Value::str(sort.name())),
                    ],
                )),
            }
        }
        Value::Call(call) => Value::Call(Call::new(
            call.name.clone(),
            call.fields
                .iter()
                .map(|(name, value)| (name.clone(), mutate(value, at, mutation, seen)))
                .collect(),
        )),
        Value::Tuple(items) => Value::Tuple(
            items
                .iter()
                .map(|item| mutate(item, at, mutation, seen))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// Rule 1 of `mk_body`, counted apart from the crate: the first index with
/// two sorts in the order of the text, else the first index that no
/// parameter holds below the highest.
fn rule_1(holes: &[(usize, Sort, bool)]) -> Option<Inadmissible> {
    let mut sorts: BTreeMap<usize, Sort> = BTreeMap::new();
    for (index, sort, _) in holes {
        match sorts.get(index) {
            Some(first) if first != sort => {
                return Some(Inadmissible::TwoSorts {
                    index: Param(u16::try_from(*index).expect("few")),
                    first: *first,
                    second: *sort,
                })
            }
            _ => {
                sorts.insert(*index, *sort);
            }
        }
    }
    (0..sorts.len())
        .find(|index| !sorts.contains_key(index))
        .map(|index| Inadmissible::Unused(Param(u16::try_from(index).expect("few"))))
}

/// The bodies far above the limit, and the shapes that hold them.
struct Heavy {
    family: Vec<Body>,
    /// `Gate(gate=d5(Arg(0)), body=Flat(value=Arg(1, unit)))`.
    gate: Body,
    /// A call of no body that holds `d5(Arg(0))`.
    unheld: Body,
    /// A held body that passes its argument to a call of no body.
    drops: Body,
    /// A call of `drops` with `d5(Arg(0))`.
    dropped: Body,
}

impl Heavy {
    fn new() -> Heavy {
        let family = family(5);
        let d5 = family[5].hash().clone();
        let no_body = parse_body("Flat(value=Arg(index=0, sort='unit'))").expect("a body");
        let gate = parse_body(&format!(
            "Gate(gate=Call(definition='{d5}', args=(Arg(index=0, sort='term'),)), \
             body=Flat(value=Arg(index=1, sort='unit')))"
        ))
        .expect("a body");
        // A body that no set below holds: its hash names no body.
        let absent = no_body.hash();
        let unheld = parse_body(&format!(
            "Call(definition='{absent}', args=(Call(definition='{d5}', args=(Arg(index=0, sort='term'),)),))"
        ))
        .expect("a body");
        let drops = parse_body(&format!(
            "Call(definition='{absent}', args=(Arg(index=0, sort='term'),))"
        ))
        .expect("a body");
        let dropped = parse_body(&format!(
            "Call(definition='{}', args=(Call(definition='{d5}', args=(Arg(index=0, sort='term'),)),))",
            drops.hash()
        ))
        .expect("a body");
        Heavy {
            family,
            gate,
            unheld,
            drops,
            dropped,
        }
    }

    fn bodies(&self) -> Vec<Body> {
        let mut bodies = self.family.clone();
        bodies.extend([
            self.gate.clone(),
            self.unheld.clone(),
            self.drops.clone(),
            self.dropped.clone(),
        ]);
        bodies
    }

    /// The term `inner` wrapped in the shape `wrap`.
    fn wrapped(&self, wrap: usize, inner: &str) -> String {
        let call =
            |body: &Body, args: &str| format!("Call(definition='{}', args=({args}))", body.hash());
        match wrap {
            0 => inner.to_owned(),
            1 => call(&self.gate, &format!("{inner}, 'alpha'")),
            2 => call(&self.unheld, &format!("{inner},")),
            3 => call(&self.dropped, &format!("{inner},")),
            4 => call(&self.family[5], &format!("{inner},")),
            _ => format!(
                "Least(terms=({inner}, {}))",
                call(&self.gate, &format!("{inner}, 0.5"))
            ),
        }
    }
}

/// The family `d0 = not`, `d_{k+1}(x) = d_k(d_k(x))`, up to `d_n`.
fn family(n: usize) -> Vec<Body> {
    let not = parse_body(
        "Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))",
    )
    .expect("not");
    let mut family = vec![not];
    for _ in 0..n {
        let h = family.last().expect("a body").hash().clone();
        family.push(
            parse_body(&format!(
                "Call(definition='{h}', args=(Call(definition='{h}', args=(Arg(index=0, sort='term'),)),))"
            ))
            .expect("a body"),
        );
    }
    family
}

/// The gas of `term` with each call whose gas is more than `limit` counted
/// as one node: the layers that `expand` may build.
fn bound(term: &Term, bodies: &Bodies, limit: u128) -> u128 {
    match term.out() {
        prodrome::term::TermF::Kernel(layer) => {
            layer.children().into_iter().fold(1u128, |sum, child| {
                sum.saturating_add(bound(child, bodies, limit))
            })
        }
        prodrome::term::TermF::Ref { .. } => 1,
        prodrome::term::TermF::Call { .. } => match gas(term, bodies) {
            cost if cost > limit => 1,
            cost => cost,
        },
    }
}

/// The gas of each call that the plain expansion of `value` meets, inner
/// calls included: the nodes of the call's own plain expansion.
fn call_gases(value: &Value, bodies: &BTreeMap<String, Value>, gases: &mut Vec<u128>) {
    match value {
        Value::Call(call) if call.name == "Call" => {
            let Some(Value::Str(definition)) = call.field("definition") else {
                unreachable!("a call holds its definition");
            };
            let Some(Value::Tuple(args)) = call.field("args") else {
                unreachable!("a call holds its arguments");
            };
            let args: Vec<Value> = args.iter().map(|arg| inlined(arg, bodies)).collect();
            if let Some(body) = bodies.get(definition) {
                let body = substituted(body, &args);
                gases.push(nodes(&inlined(&body, bodies)));
                call_gases(&body, bodies, gases);
            }
            for arg in call.fields.iter().map(|(_, value)| value) {
                call_gases(arg, bodies, gases);
            }
        }
        Value::Call(call) => call
            .fields
            .iter()
            .for_each(|(_, value)| call_gases(value, bodies, gases)),
        Value::Tuple(items) => items
            .iter()
            .for_each(|item| call_gases(item, bodies, gases)),
        _ => {}
    }
}

// --- unit tests ----------------------------------------------------------------

/// Law 101, the two inputs of the review: a call that does not fit its body
/// by sort builds none of its body, and a body that passes its argument to
/// a call of no body builds none of the argument. Each body holds a call of
/// `d5`, whose plain expansion has 12,884,901,886 nodes; neither expansion
/// builds more than its one leaf and the call's own arguments.
#[test]
fn a_call_that_does_not_expand_builds_none_of_what_it_holds() {
    let heavy = Heavy::new();
    let bodies: Bodies = heavy.bodies().into_iter().collect();
    for (wrap, expected) in [(1, "does not fit"), (2, "not held"), (3, "not held")] {
        let term = parse_term(&heavy.wrapped(wrap, "Flat(value=0.5)")).expect("a term");
        let (expanded, work) = expand_counted(&term, &bodies, LIMIT);
        let finding = expanded.finding().expect("a finding").to_string();
        assert!(finding.contains(expected), "{wrap}: {finding}");
        assert!(work <= 1, "{wrap}: built {work}");
        assert!(work <= bound(&term, &bodies, LIMIT));
    }
}

/// Law 101, the input of the CI (seed `a45270dd…` in the regressions
/// file): the filled instants of a `Piecewise` do not increase, a bound
/// across two fields that only the smart constructor of the layer sees. The
/// call is `Unfit`, and the layers built before the refusal and the leaf
/// that takes the call's place are at most the call's gas.
#[test]
fn a_schedule_whose_filled_instants_do_not_increase_is_unfit() {
    let body = parse_body(
        "Piecewise(head=Arg(index=0, sort='term'), pieces=(Piece(at=Arg(index=1, sort='instant'), \
         term=Arg(index=2, sort='term')), Piece(at=datetime(2026, 9, 1, 0, 0, 0), term=Flat(value=0.5))))",
    )
    .expect("a body");
    let bodies = Bodies::new().with(body.clone());
    let term = parse_term(&format!(
        "Call(definition='{}', args=(Flat(value=0.2), datetime(2026, 9, 4, 20, 0, 0), Flat(value=0.3)))",
        body.hash()
    ))
    .expect("a call");
    let (expanded, work) = expand_counted(&term, &bodies, LIMIT);
    assert!(matches!(
        expanded.finding(),
        Some(Unexpanded::Unfit(_, Unfit::Bound(_)))
    ));
    assert!(work <= gas(&term, &bodies), "built {work}");
}

/// Law 100: a finding is never dropped by a normal form. The call `w` that
/// does not fit (a negative window) stands in the piece of a schedule from
/// 13 September, and that schedule is the head of a call of `o`, which
/// holds a piece from 29 August. The normal form of `o`'s schedule cuts the
/// head's knots after 29 August, but the expansion keeps the finding, so
/// the call does not link: its plain substitution is refused.
#[test]
fn a_normal_form_drops_no_finding() {
    let outer = parse_body(
        "Piecewise(head=Arg(index=0, sort='term'), pieces=(Piece(at=datetime(2026, 8, 29, 0, 0, 0), term=Flat(value=0.1)),))",
    )
    .expect("a body");
    let window =
        parse_body("Within(window=Arg(index=0, sort='span'), p=-4.0, term=Flat(value=0.5))")
            .expect("a body");
    let bodies = Bodies::new().with(outer.clone()).with(window.clone());
    let term = parse_term(&format!(
        "Call(definition='{}', args=(Piecewise(head=Flat(value=0.2), pieces=(Piece(at=datetime(2026, 9, 13, 0, 0, 0), \
         term=Call(definition='{}', args=(timedelta(days=-11),))),)),))",
        outer.hash(),
        window.hash()
    ))
    .expect("a call");
    let expanded = expand(&term, &bodies, LIMIT);
    assert!(
        matches!(
            expanded.finding(),
            Some(Unexpanded::Unfit(_, Unfit::Bound(_)))
        ),
        "{expanded:?}"
    );
}

// --- unit tests (the rules) --------------------------------------------------

/// Recursion cannot be written, and no program checks for it. A call holds
/// the hash of a body, and the hash of a body covers the encoding of every
/// call in it, so a body that called itself would hold its own hash in its
/// own encoding: a fixed point of SHA-256. A cycle of two bodies would need
/// each to hold the hash of the other, which is computed from it. So a
/// program can build a body that calls only a body that exists before it.
/// The test shows the nearest attempt: a body that calls the hash of another
/// body of the same shape has another hash, and the body that it calls does
/// not call it back.
#[test]
fn a_body_cannot_call_itself() {
    let once = parse_body("Gate(gate=Arg(index=0, sort='term'), body=Arg(index=0, sort='term'))")
        .expect("a body");
    let twice = parse_body(&format!(
        "Call(definition='{}', args=(Arg(index=0, sort='term'),))",
        once.hash()
    ))
    .expect("a body");
    assert_ne!(once.hash(), twice.hash());
    let BodyF::Call { definition, .. } = twice.draft().out() else {
        panic!("a call");
    };
    assert_eq!(definition, once.hash());
}

/// Each rule's refusal, in the order of the rules.
#[test]
fn the_parse_of_a_body_reports_the_first_rule_that_fails() {
    let refusal = |text: &str| match parse_body(text) {
        Err(fpl::BodyError::Inadmissible(found)) => found,
        other => panic!("{text}: {other:?}"),
    };
    // Rule 1 before rule 3: index 0 is not used, and the event is a name.
    assert_eq!(
        refusal("After(event='alpha', anchor=datetime(2026, 9, 1, 0, 0, 0), term=Arg(index=1, sort='term'), pending=Absent())"),
        Inadmissible::Unused(Param(0))
    );
    assert_eq!(
        refusal("Gate(gate=Arg(index=0, sort='term'), body=Flat(value=Arg(index=0, sort='unit')))"),
        Inadmissible::TwoSorts {
            index: Param(0),
            first: Sort::Term,
            second: Sort::Unit
        }
    );
    // Rule 2 before rule 3, although the name comes first in the text.
    assert!(matches!(
        refusal("After(event='alpha', anchor=Arg(index=0, sort='span'), term=Absent(), pending=Absent())"),
        Inadmissible::Misplaced { field: "anchor", .. }
    ));
    assert_eq!(
        refusal("After(event='alpha', anchor=datetime(2026, 9, 1, 0, 0, 0), term=Arg(index=0, sort='term'), pending=Absent())"),
        Inadmissible::Named {
            constructor: "After".to_owned(),
            field: "event"
        }
    );
    assert_eq!(
        refusal("Least(terms=(RefIn(store='todos', entity='alpha'), Arg(index=0, sort='term')))"),
        Inadmissible::RefIn
    );
    assert!(matches!(
        refusal("Curve(points=(CurvePoint(at=datetime(2026, 9, 1, 0, 0, 0), value=0.5, label=Arg(index=0, sort='entity')),))"),
        Inadmissible::Misplaced { field: "label", .. }
    ));
    // A draft keeps rules 2 and 3 by its type; `mk_body` checks rule 1.
    let gap = Draft::new(BodyF::Arg(Param(1)));
    assert_eq!(mk_body(gap), Err(Inadmissible::Unused(Param(0))));
}

/// `mk_call`, at a writer's edge, refuses a wrong count, sort or value, and
/// a value that a field's bound refuses; the parse of a call, at a reader's
/// edge, admits each of them in their literal form.
#[test]
fn mk_call_refuses_what_the_parse_of_a_call_admits() {
    let offset =
        parse_body("Offset(delta=Arg(index=0, sort='real'), term=Arg(index=1, sort='term'))")
            .expect("a body");
    let unit =
        parse_body("Offset(delta=Arg(index=0, sort='unit'), term=Arg(index=1, sort='term'))")
            .expect("a body");
    assert_ne!(offset.hash(), unit.hash(), "two sorts, two hashes");
    let bodies = Bodies::new().with(offset.clone()).with(unit.clone());
    let flat = || Argument::Term(fpl::mk_flat(0.5).expect("a unit"));
    let call = |body: &Body, args| mk_call(&bodies, body.hash().clone(), args);
    assert!(call(&offset, vec![Argument::Number(-0.5), flat()]).is_ok());
    assert!(matches!(
        call(&unit, vec![Argument::Number(-0.5), flat()]),
        Err(Unexpanded::Unfit(_, Unfit::Value { index: 0, .. }))
    ));
    assert!(matches!(
        call(&offset, vec![Argument::Number(-1.5), flat()]),
        Err(Unexpanded::Unfit(_, Unfit::Bound(_)))
    ));
    assert!(matches!(
        call(&offset, vec![flat(), flat()]),
        Err(Unexpanded::Unfit(
            _,
            Unfit::Sort {
                index: 0,
                sort: Sort::Real
            }
        ))
    ));
    assert!(matches!(
        call(&offset, vec![flat()]),
        Err(Unexpanded::Unfit(
            _,
            Unfit::Count {
                parameters: 2,
                arguments: 1
            }
        ))
    ));
    let absent = Bodies::new();
    assert_eq!(
        mk_call(&absent, offset.hash().clone(), vec![]),
        Err(Unexpanded::Undefined(offset.hash().clone()))
    );
    let written = format!("Call(definition='{}', args=(-1.5, 0.25))", offset.hash());
    let read = parse_term(&written).expect("the reader's edge checks only the literal form");
    assert_eq!(print_term(&read), written);
}

/// The vectors of `conformance/bodies.py`: each body's print, its hash and
/// the bytes of each layer; each call's hash, its expansion under the
/// default limit, its node count and its value, or the finding of the row
/// that does not link; and the gas of the family `d_k`.
#[test]
fn the_bodies_and_calls_have_the_vectors_bytes_and_readings() {
    let data = vectors("bodies.py");
    let mut bodies = Bodies::new();
    for case in each(&data, "bodies") {
        let text = text_at(case, "body");
        let body = parse_body(text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert_eq!(print_body(&body), text);
        assert_eq!(body.hash().as_str(), text_at(case, "hash"), "{text}");
        let mut computed = Vec::new();
        body_layers(body.draft(), &mut computed);
        let expected: Vec<(String, String)> = each(case, "layers")
            .iter()
            .map(|layer| {
                (
                    text_at(layer, "own").to_owned(),
                    text_at(layer, "hash").to_owned(),
                )
            })
            .collect();
        assert_eq!(computed, expected, "{text}");
        bodies = bodies.with(body);
    }
    let at = moment(0);
    let stores = store(BTreeMap::new(), Env::new(), bodies.clone());
    let calls = each(&data, "calls");
    assert_eq!(calls.len(), 11, "the vector file lost cases");
    for case in calls {
        let why = text_at(case, "why");
        let text = text_at(case, "term");
        let term = parse_term(text).unwrap_or_else(|e| panic!("{why}: {e}"));
        assert_eq!(print_term(&term), text, "{why}");
        assert_eq!(term.hash().as_str(), text_at(case, "hash"), "{why}");
        let expanded = expand(&term, &bodies, LIMIT);
        let linked = link_term(&term, &Prodrome::Legacy, &stores);
        match maybe_text(field(case, "finding")) {
            Some(finding) => {
                let Standing::Unknown(unknown) = linked.at(at) else {
                    panic!("{why}: {:?}", linked.at(at));
                };
                let shown: Vec<String> = unknown.calls.iter().map(ToString::to_string).collect();
                assert_eq!(shown, [finding], "{why}");
                assert!(unknown.nodes.is_empty(), "{why}");
            }
            None => {
                let closed = expanded
                    .closed()
                    .unwrap_or_else(|| panic!("{why}: no call stays"));
                if let Some(print) = maybe_text(field(case, "expanded")) {
                    assert_eq!(print_term(&closed.term()), print, "{why}");
                }
                assert_eq!(
                    expanded_nodes(&expanded) as f64,
                    number(field(case, "nodes")),
                    "{why}"
                );
                let Standing::Term(value) = linked.fulfillment(at, &Env::new()) else {
                    panic!("{why}: it links");
                };
                let value = value.expect("a value");
                assert!(
                    (value - number(field(case, "value"))).abs() <= 1e-12,
                    "{why}: {value}"
                );
            }
        }
    }
    // The family `d_k`, k = 0 to 6: `d0` is `not`, and `d_{k+1}(x) =
    // d_k(d_k(x))`. The gas fold prices it in k steps.
    let not = parse_body(text_at(&each(&data, "bodies")[0], "body")).expect("not");
    let mut family = vec![not];
    for _ in 0..6 {
        let h = family.last().expect("a body").hash().clone();
        family.push(
            parse_body(&format!(
                "Call(definition='{h}', args=(Call(definition='{h}', args=(Arg(index=0, sort='term'),)),))"
            ))
            .expect("a body"),
        );
    }
    let bodies: Bodies = family.iter().cloned().collect();
    let gases: Vec<String> = family
        .iter()
        .map(|body| {
            let call = parse_term(&format!(
                "Call(definition='{}', args=(Flat(value=0.5),))",
                body.hash()
            ))
            .expect("a call");
            gas(&call, &bodies).to_string()
        })
        .collect();
    let expected: Vec<String> = each(&data, "gas")
        .iter()
        .map(|gas| match gas {
            Value::Int(_) => print_literal(gas),
            other => panic!("a count, not {other:?}"),
        })
        .collect();
    assert_eq!(gases, expected);
}

/// Each layer of `draft`, as `own` in hex and its hash, children before
/// their parent.
fn body_layers(draft: &Draft, into: &mut Vec<(String, String)>) {
    for child in draft.out().children() {
        body_layers(child, into);
    }
    let own: String = body_own(draft.out())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    into.push((own, draft.hash().as_str().to_owned()));
}
