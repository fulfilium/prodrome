//! Law 99 (SPEC §7.4): the hash of a term. Equal terms hash alike, terms
//! that differ in one field hash apart, and `conformance/hash.py` holds the
//! exact bytes and hashes of a few terms, written from the SPEC without this
//! crate. The hash of a stored term is cached by its object's name, and a
//! second process reads what the first computed.

use std::fs;

use chrono::{Duration, NaiveDate, NaiveDateTime};
use prodrome::event::Hash;
use prodrome::fpl::{mk_conj, mk_least, parse_term, print_term};
use prodrome::memo::{self, fold, Algebra, File, Holder, Memory, Outcome, Tree};
use prodrome::schedule::Schedule;
use prodrome::term::hash::{own, stored};
use prodrome::term::{Argument, Closed, CurvePoint, Hashed, KernelF, Member, Term, TermF};
use proptest::prelude::*;
use proptest::sample::Index;

use crate::common::terms::a_term;
use crate::common::vectors::{call, each, field, text, text_at, vectors};
use crate::memory::Scratch;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Each layer of `term` as `own` in hex and its hash, children before their
/// parent, in declaration order.
fn layers(node: &Hashed, into: &mut Vec<(String, String)>) {
    for child in node.layer().children() {
        layers(child, into);
    }
    into.push((hex(&own(node.layer())), node.hash().to_hex()));
}

/// The term of a case: a print that prints back byte for byte, or the normal
/// form of one.
fn term_of(value: &prodrome::literal::Value) -> Term {
    let parse = |print: &str| {
        let term = parse_term(print).unwrap_or_else(|e| panic!("cannot parse {print}: {e}"));
        assert_eq!(print_term(&term), print, "print ∘ parse");
        term
    };
    match value.as_call() {
        None => parse(text(value)),
        Some(_) => {
            call(value, "Normal");
            Closed::of(&parse(text_at(value, "of")))
                .expect("a normal form of the vectors holds no reference")
                .normalize()
                .term()
        }
    }
}

/// Law 99, the vectors: each layer of each term of `conformance/hash.py` has
/// the bytes and the hash that SPEC §7.4 gives, and the term has its hash.
#[test]
fn every_layer_has_the_bytes_and_the_hash_that_the_spec_gives() {
    let data = vectors("hash.py");
    let cases = each(&data, "cases");
    assert_eq!(cases.len(), 15, "the vector file lost cases");
    for case in cases {
        let why = text_at(case, "why");
        let term = term_of(field(case, "term"));
        let expected: Vec<(String, String)> = each(case, "layers")
            .iter()
            .map(|layer| {
                (
                    text_at(layer, "own").to_owned(),
                    text_at(layer, "hash").to_owned(),
                )
            })
            .collect();
        let mut computed = Vec::new();
        layers(&Hashed::of(&term), &mut computed);
        assert_eq!(computed, expected, "{why}");
        assert_eq!(term.hash().to_hex(), text_at(case, "hash"), "{why}");
    }
}

fn leaf(layer: TermF<Term>) -> Term {
    Term::new(layer)
}

fn flat(value: f64) -> Term {
    leaf(TermF::Kernel(KernelF::Flat { value }))
}

fn absent() -> Term {
    leaf(TermF::Kernel(KernelF::Absent))
}

fn instant(year: i32, nano: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(year, 12, 31)
        .and_then(|day| day.and_hms_nano_opt(23, 59, 59, nano))
        .expect("a real instant")
}

fn recur(anchor: NaiveDateTime) -> Term {
    leaf(TermF::Kernel(KernelF::Recur {
        todo: String::new(),
        anchor,
        term: absent(),
        pending: absent(),
    }))
}

fn shift(delta: Duration) -> Term {
    leaf(TermF::Kernel(KernelF::Shift {
        delta,
        term: absent(),
    }))
}

/// Law 99, totality and the edges: the hash holds each end of the instants
/// and the spans of its types, an instant inside a leap second apart from
/// the next second, and a `nan`.
#[test]
fn the_hash_holds_every_instant_and_span_of_its_types() {
    let ends = [
        recur(NaiveDateTime::MIN),
        recur(NaiveDateTime::MAX),
        shift(Duration::MIN),
        shift(Duration::MAX),
        shift(Duration::nanoseconds(-1)),
        shift(Duration::nanoseconds(1)),
    ];
    let hashes: std::collections::BTreeSet<Hash> = ends.iter().map(Term::hash).collect();
    assert_eq!(hashes.len(), ends.len());

    // 2016-12-31T23:59:60.5, inside a leap second, and the instant one
    // second later, 2017-01-01T00:00:00.5, are two values of `Instant`.
    let leap = instant(2016, 1_500_000_000);
    let next = NaiveDate::from_ymd_opt(2017, 1, 1)
        .and_then(|day| day.and_hms_nano_opt(0, 0, 0, 500_000_000))
        .expect("a real instant");
    assert_ne!(leap, next);
    assert_ne!(recur(leap).hash(), recur(next).hash());
    // The leap instant is written as 23:59:59.5 is, with the tag `J` for `I`.
    let leap_own = own(recur(leap).out());
    let before_own = own(recur(instant(2016, 500_000_000)).out());
    let differ: Vec<(u8, u8)> = leap_own
        .iter()
        .zip(&before_own)
        .filter(|(a, b)| a != b)
        .map(|(a, b)| (*a, *b))
        .collect();
    assert_eq!(leap_own.len(), before_own.len());
    assert_eq!(differ, [(b'J', b'I')]);

    // A term with a `nan` is not equal to itself, and it has a hash.
    assert_eq!(flat(f64::NAN).hash(), flat(f64::NAN).hash());
}

/// Every real field of the layer, mapped through `f`.
fn map_reals(layer: TermF<Term>, f: &impl Fn(f64) -> f64) -> TermF<Term> {
    match layer {
        TermF::Kernel(KernelF::Flat { value }) => TermF::Kernel(KernelF::Flat { value: f(value) }),
        TermF::Kernel(KernelF::Decay {
            start,
            end,
            end_date,
            lead_up,
            start_date,
        }) => TermF::Kernel(KernelF::Decay {
            start: f(start),
            end: f(end),
            end_date,
            lead_up,
            start_date,
        }),
        TermF::Kernel(KernelF::Curve { points }) => TermF::Kernel(KernelF::Curve {
            points: points
                .into_iter()
                .map(|point| CurvePoint {
                    value: f(point.value),
                    ..point
                })
                .collect(),
        }),
        TermF::Kernel(KernelF::Conj { terms, p }) => {
            TermF::Kernel(KernelF::Conj { terms, p: f(p) })
        }
        TermF::Kernel(KernelF::Mean { members, p }) => TermF::Kernel(KernelF::Mean {
            members: members
                .into_iter()
                .map(|member| Member {
                    weight: f(member.weight),
                    term: member.term,
                })
                .collect(),
            p: f(p),
        }),
        TermF::Kernel(KernelF::Offset { delta, term }) => TermF::Kernel(KernelF::Offset {
            delta: f(delta),
            term,
        }),
        TermF::Kernel(KernelF::Within { window, p, term }) => TermF::Kernel(KernelF::Within {
            window,
            p: f(p),
            term,
        }),
        TermF::Kernel(KernelF::Importance { w, term }) => {
            TermF::Kernel(KernelF::Importance { w: f(w), term })
        }
        layer @ (TermF::Kernel(KernelF::Least { .. })
        | TermF::Kernel(KernelF::Gate { .. })
        | TermF::Kernel(KernelF::Shift { .. })
        | TermF::Kernel(KernelF::After { .. })
        | TermF::Kernel(KernelF::Recur { .. })
        | TermF::Kernel(KernelF::Periodic { .. })
        | TermF::Kernel(KernelF::Piecewise(_))
        | TermF::Kernel(KernelF::OffsetBy { .. })
        | TermF::Ref { .. }
        | TermF::Call { .. }
        | TermF::Kernel(KernelF::Absent)) => layer,
    }
}

fn with_reals(term: &Term, f: impl Fn(f64) -> f64) -> Term {
    term.cata(|layer| Term::new(map_reals(layer, &f)))
}

fn later(t: NaiveDateTime) -> NaiveDateTime {
    t + Duration::nanoseconds(1)
}

/// The float next to `x`: its last bit flipped, which keeps a finite `x`
/// finite and changes it.
fn beside(x: f64) -> f64 {
    f64::from_bits(x.to_bits() ^ 1)
}

/// Each layer that differs from `layer` in exactly one field that is not a
/// child, or in the length of one list of children.
fn nudges(layer: &TermF<Term>) -> Vec<TermF<Term>> {
    let one_more = |terms: &Vec<Term>| {
        let mut terms = terms.clone();
        terms.push(absent());
        terms
    };
    match layer {
        TermF::Kernel(KernelF::Flat { value }) => vec![TermF::Kernel(KernelF::Flat {
            value: beside(*value),
        })],
        TermF::Kernel(KernelF::Decay {
            start,
            end,
            end_date,
            lead_up,
            start_date,
        }) => {
            let decay = |start, end, end_date, lead_up, start_date| {
                TermF::Kernel(KernelF::Decay {
                    start,
                    end,
                    end_date,
                    lead_up,
                    start_date,
                })
            };
            vec![
                decay(beside(*start), *end, *end_date, *lead_up, *start_date),
                decay(*start, beside(*end), *end_date, *lead_up, *start_date),
                decay(*start, *end, later(*end_date), *lead_up, *start_date),
                decay(
                    *start,
                    *end,
                    *end_date,
                    *lead_up + Duration::nanoseconds(1),
                    *start_date,
                ),
                decay(
                    *start,
                    *end,
                    *end_date,
                    *lead_up,
                    match start_date {
                        Some(_) => None,
                        None => Some(*end_date),
                    },
                ),
            ]
        }
        TermF::Kernel(KernelF::Curve { points }) => (0..points.len())
            .flat_map(|at| {
                let with = |change: &dyn Fn(&mut CurvePoint)| {
                    let mut points = points.clone();
                    change(&mut points[at]);
                    TermF::Kernel(KernelF::Curve { points })
                };
                [
                    with(&|point| point.at = later(point.at)),
                    with(&|point| point.value = beside(point.value)),
                    with(&|point| point.label.push('x')),
                ]
            })
            .collect(),
        TermF::Kernel(KernelF::Conj { terms, p }) => vec![
            TermF::Kernel(KernelF::Conj {
                terms: terms.clone(),
                p: beside(*p),
            }),
            TermF::Kernel(KernelF::Conj {
                terms: one_more(terms),
                p: *p,
            }),
        ],
        TermF::Kernel(KernelF::Least { terms }) => vec![TermF::Kernel(KernelF::Least {
            terms: one_more(terms),
        })],
        TermF::Kernel(KernelF::Mean { members, p }) => {
            let mean =
                |members: Vec<Member<Term>>, p: f64| TermF::Kernel(KernelF::Mean { members, p });
            let mut longer = members.clone();
            longer.push(Member {
                weight: 1.0,
                term: absent(),
            });
            let mut nudges = vec![mean(members.clone(), beside(*p)), mean(longer, *p)];
            nudges.extend((0..members.len()).map(|at| {
                let mut members = members.clone();
                members[at].weight = beside(members[at].weight);
                mean(members, *p)
            }));
            nudges
        }
        TermF::Kernel(KernelF::Offset { delta, term }) => vec![TermF::Kernel(KernelF::Offset {
            delta: beside(*delta),
            term: term.clone(),
        })],
        TermF::Kernel(KernelF::Shift { delta, term }) => vec![TermF::Kernel(KernelF::Shift {
            delta: *delta + Duration::nanoseconds(1),
            term: term.clone(),
        })],
        TermF::Kernel(KernelF::Within { window, p, term }) => vec![
            TermF::Kernel(KernelF::Within {
                window: *window + Duration::nanoseconds(1),
                p: *p,
                term: term.clone(),
            }),
            TermF::Kernel(KernelF::Within {
                window: *window,
                p: beside(*p),
                term: term.clone(),
            }),
        ],
        TermF::Kernel(KernelF::Importance { w, term }) => {
            vec![TermF::Kernel(KernelF::Importance {
                w: beside(*w),
                term: term.clone(),
            })]
        }
        TermF::Kernel(KernelF::After {
            event,
            anchor,
            term,
            pending,
            needs,
        }) => {
            let after = |event: String, anchor, needs| {
                TermF::Kernel(KernelF::After {
                    event,
                    anchor,
                    term: term.clone(),
                    pending: pending.clone(),
                    needs,
                })
            };
            vec![
                after(format!("{event}x"), *anchor, *needs),
                after(event.clone(), later(*anchor), *needs),
                after(
                    event.clone(),
                    *anchor,
                    match needs {
                        Some(_) => None,
                        None => Some(Duration::zero()),
                    },
                ),
            ]
        }
        TermF::Kernel(KernelF::Recur {
            todo,
            anchor,
            term,
            pending,
        }) => {
            let recur = |todo: String, anchor| {
                TermF::Kernel(KernelF::Recur {
                    todo,
                    anchor,
                    term: term.clone(),
                    pending: pending.clone(),
                })
            };
            vec![
                recur(format!("{todo}x"), *anchor),
                recur(todo.clone(), later(*anchor)),
            ]
        }
        TermF::Kernel(KernelF::Periodic {
            period,
            anchor,
            term,
        }) => vec![
            TermF::Kernel(KernelF::Periodic {
                period: *period + Duration::nanoseconds(1),
                anchor: *anchor,
                term: term.clone(),
            }),
            TermF::Kernel(KernelF::Periodic {
                period: *period,
                anchor: later(*anchor),
                term: term.clone(),
            }),
        ],
        TermF::Kernel(KernelF::Piecewise(schedule)) => (0..schedule.knots().len())
            .map(|at| {
                let (head, mut knots) = schedule.clone().into_parts();
                knots[at].0 = later(knots[at].0);
                TermF::Kernel(KernelF::Piecewise(
                    Schedule::new(head, knots).expect("an hourly grid has room for a nanosecond"),
                ))
            })
            .collect(),
        TermF::Ref { store, entity } => {
            let mut nudges = vec![TermF::Ref {
                store: store.clone(),
                entity: format!("{entity}x"),
            }];
            if let Some(store) = store {
                nudges.push(TermF::Ref {
                    store: Some(format!("{store}x")),
                    entity: entity.clone(),
                });
            }
            nudges
        }
        // A call: its hash, or the value of one argument that is not a
        // term.
        TermF::Call { definition, args } => {
            let mut nudges = vec![TermF::Call {
                definition: absent().hash(),
                args: args.clone(),
            }];
            if *definition == absent().hash() {
                nudges.clear();
            }
            for (index, arg) in args.iter().enumerate() {
                if let Argument::Number(number) = arg {
                    let mut args = args.clone();
                    args[index] = Argument::Number(beside(*number));
                    nudges.push(TermF::Call {
                        definition: *definition,
                        args,
                    });
                }
            }
            nudges
        }
        TermF::Kernel(KernelF::Gate { .. })
        | TermF::Kernel(KernelF::OffsetBy { .. })
        | TermF::Kernel(KernelF::Absent) => Vec::new(),
    }
}

fn preorder<'a>(term: &'a Term, into: &mut Vec<&'a Term>) {
    into.push(term);
    for child in term.out().children() {
        preorder(child, into);
    }
}

/// `term` with the node at `target`, counted in pre-order, replaced by
/// `with`.
fn replace(term: &Term, seen: &mut usize, target: usize, with: &TermF<Term>) -> Term {
    let here = *seen;
    *seen += 1;
    if here == target {
        return Term::new(with.clone());
    }
    Term::new(term.out().map(|child| replace(child, seen, target, with)))
}

/// `term` with one field of one node changed, if any node has a field.
fn nudged(term: &Term, pick: Index) -> Option<Term> {
    let mut nodes = Vec::new();
    preorder(term, &mut nodes);
    let all: Vec<(usize, TermF<Term>)> = nodes
        .iter()
        .enumerate()
        .flat_map(|(at, node)| nudges(node.out()).into_iter().map(move |n| (at, n)))
        .collect();
    if all.is_empty() {
        return None;
    }
    let (target, with) = &all[pick.index(all.len())];
    Some(replace(term, &mut 0, *target, with))
}

/// The number of nodes, the algebra that the memo test folds.
struct Count(Hash);

impl Algebra<Hashed> for Count {
    type Out = usize;
    fn name(&self) -> &Hash {
        &self.0
    }
    fn apply(&self, _: &Hashed, children: Vec<usize>) -> usize {
        1 + children.into_iter().sum::<usize>()
    }
}

fn names_cover(node: &Hashed) -> bool {
    let children: Vec<&Hash> = node.children().map(Hashed::hash).collect();
    node.hash() == &memo::name(&own(node.layer()), children) && node.children().all(names_cover)
}

proptest! {
    #![proptest_config(crate::common::cases::cases(512))]

    /// Law 99: equal terms hash alike. A clone, the parse of the print, and
    /// the term with each `0.0` written as `-0.0` are equal to the term, and
    /// each has its hash. The hash at each node of `Hashed` is the term's
    /// hash of that subterm, and covers the node's own bytes and its
    /// children's hashes in the order that `memo::fold` reads them.
    #[test]
    fn equal_terms_hash_alike(term in a_term()) {
        let hash = term.hash();
        prop_assert_eq!(term.clone().hash(), hash);
        let parsed = parse_term(&print_term(&term)).expect("a generated term prints");
        prop_assert_eq!(&parsed, &term);
        prop_assert_eq!(parsed.hash(), hash);
        let zeros = with_reals(&term, |x| if x < 0.3 { 0.0 } else { x });
        let minus = with_reals(&zeros, |x| if x == 0.0 { -0.0 } else { x });
        prop_assert_eq!(&minus, &zeros);
        prop_assert_eq!(minus.hash(), zeros.hash());
        let hashed = Hashed::of(&term);
        prop_assert_eq!(hashed.hash(), &hash);
        prop_assert!(names_cover(&hashed));
    }

    /// Law 99: two terms that differ in one field of one node, and hold no
    /// `nan`, hash apart. The field is a number, an instant or a span moved
    /// by the least step of its type, a text one character longer, an
    /// optional field set or unset, or a list one member longer.
    #[test]
    fn terms_that_differ_in_one_field_hash_apart(term in a_term(), pick in any::<Index>()) {
        let Some(other) = nudged(&term, pick) else {
            return Ok(());
        };
        prop_assert_ne!(&other, &term);
        prop_assert_ne!(other.hash(), term.hash());
    }

    /// Law 99: the order of the members is the term's own. Two orders of one
    /// member list hash apart, in a `Least` and in a `Conj`.
    #[test]
    fn two_orders_of_one_member_list_hash_apart(
        members in prop::collection::vec(a_term(), 2..4),
        p in prop::sample::select(vec![-4.0, 0.0]),
    ) {
        let reversed: Vec<Term> = members.iter().rev().cloned().collect();
        prop_assume!(reversed != members);
        let least = |terms| mk_least(terms).expect("a least");
        let conj = |terms| mk_conj(terms, p).expect("a conjunction");
        prop_assert_ne!(least(members.clone()).hash(), least(reversed.clone()).hash());
        prop_assert_ne!(conj(members).hash(), conj(reversed).hash());
    }

    /// Law 99, through the memo: `memo::fold` over a `Hashed` term equals the
    /// plain fold, and a second fold of the same term is one hit at its root.
    #[test]
    fn a_fold_over_a_hashed_term_is_memoised_by_its_hash(term in a_term()) {
        let count = Count(memo::name(b"term_hash count", []));
        let hashed = Hashed::of(&term);
        let plain = term.cata(|layer: TermF<usize>| 1 + layer.children().into_iter().sum::<usize>());
        let mut cache = Memory::default();
        let (first, _) = fold(&count, &hashed, &mut cache);
        let (again, report) = fold(&count, &hashed, &mut cache);
        prop_assert_eq!(first, plain);
        prop_assert_eq!(again, plain);
        prop_assert_eq!(report.visits().len(), 1);
        prop_assert_eq!(report.visits()[0].outcome, Outcome::Hit);
    }
}

/// `-0.0` and `0.0` hash alike, in every field that holds a number.
#[test]
fn minus_zero_and_zero_hash_alike() {
    let both = |make: fn(f64) -> Term| {
        assert_eq!(make(-0.0), make(0.0));
        assert_eq!(make(-0.0).hash(), make(0.0).hash());
    };
    both(flat);
    both(|delta| {
        leaf(TermF::Kernel(KernelF::Offset {
            delta,
            term: absent(),
        }))
    });
    both(|p| {
        leaf(TermF::Kernel(KernelF::Conj {
            terms: vec![absent()],
            p,
        }))
    });
}

/// The cache of a stored term's hash by its object's name: a second process
/// reads from the file the hash that the first computed. A second handle on
/// one file stands for a second process, as in `memo_file.rs`.
#[test]
fn a_second_process_reads_the_hash_that_the_first_computed() {
    let scratch = Scratch::new("term-hash");
    fs::create_dir_all(&scratch.0).expect("a scratch directory");
    let path = scratch.0.join("hashes");
    let term =
        parse_term("Conj(terms=(Flat(value=0.5), Ref(todo='alpha')), p=-1.0)").expect("a term");
    let object = Hash::of_bytes(b"the object that holds the term");

    let mut first: File<Hash> = File::open(&path).expect("a cache file");
    assert_eq!(
        stored(&term, &object, &mut first),
        (term.hash(), Outcome::Computed)
    );
    assert_eq!(
        stored(&term, &object, &mut first),
        (term.hash(), Outcome::Hit)
    );
    first.settle().expect("written");
    drop(first);

    let mut second: File<Hash> = File::open(&path).expect("the same file");
    assert_eq!(
        stored(&term, &object, &mut second),
        (term.hash(), Outcome::Hit)
    );

    // In memory, the same.
    let mut memory = Memory::default();
    assert_eq!(
        stored(&term, &object, &mut memory),
        (term.hash(), Outcome::Computed)
    );
    assert_eq!(
        stored(&term, &object, &mut memory),
        (term.hash(), Outcome::Hit)
    );
}
