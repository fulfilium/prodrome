//! THE SET GENERATOR: two stores with different environments, whose todos
//! read each other, for the laws of `docs/design-loops-heal.md`. The
//! definition of a standing at one instant, `prodrome_fpl::standing`, is the
//! oracle of those laws, and `Drawn::set` is its input.
//!
//! The functions have the shape that `fold::flatten` gives: a schedule of
//! pieces, each piece a spec, a checklist on a spec, a conflict of two of
//! these, or the 1.0 of a completed todo. A spec can be a `Piecewise`, so a
//! piece can hold a nested schedule. A reference is drawn beneath each
//! constructor that moves time, and in the `pending` branch of `After` and
//! `Recur`. Knots and probes are on a grid of half hours, so a probe falls
//! on a knot, and between two knots, often.
#![allow(dead_code)]

use std::collections::BTreeMap;

use chrono::Duration;
use prodrome::event::Hash;
use prodrome::fpl::{self, Instant, Member, Stores};
use prodrome::schedule::Schedule;
use prodrome::term::Term;
use prodrome_fpl::standing::set::{Node, Prodrome, Set};
use proptest::prelude::*;

use super::terms::{a_closed_leaf, an_env, grown_to, moment, ok, refs_in, refs_onto};

/// The keys of each store. Both stores hold the same keys, so a node is told
/// from another by its prodrome.
pub const KEYS: [&str; 3] = ["alpha", "beta", "gamma"];

/// A key that no store holds: an unqualified `Ref` to it names an unknown
/// node.
pub const UNKNOWN: &str = "zeta";

/// The names that a `RefIn` uses: the first store, the second store, and a
/// store that the set does not hold.
pub const NAMES: [&str; 3] = ["one", "two", "elsewhere"];

/// The genesis of the store `n`.
pub fn genesis(n: u8) -> Hash {
    Hash::new(format!("{n:x}").repeat(64)).expect("64 hex digits")
}

/// Two stores, each with its own functions and its own environment, and the
/// instants at which a law reads them.
#[derive(Debug, Clone)]
pub struct Drawn {
    /// The stores with a genesis, under the names of [`NAMES`].
    pub stores: Stores,
    /// The first store where it is the legacy chain, which no `RefIn` names.
    pub legacy: Option<Member>,
    /// The prodrome of each store.
    pub prodromes: [Prodrome; 2],
    pub probes: Vec<Instant>,
}

impl Drawn {
    /// The input of the definition.
    pub fn set(&self) -> Set<'_> {
        Set::new(&self.stores, self.legacy.as_ref())
    }

    /// The member of the store `n`.
    pub fn member(&self, n: usize) -> &Member {
        match &self.prodromes[n] {
            Prodrome::Legacy => self
                .legacy
                .as_ref()
                .expect("a legacy prodrome has its member"),
            Prodrome::Genesis(genesis) => self.stores.member(genesis).expect("a member"),
        }
    }

    /// Every node of both stores, and an unknown node of each.
    pub fn nodes(&self) -> Vec<Node> {
        self.prodromes
            .iter()
            .flat_map(|prodrome| {
                KEYS.iter().chain([&UNKNOWN]).map(|key| Node {
                    prodrome: prodrome.clone(),
                    key: (*key).to_owned(),
                })
            })
            .collect()
    }

    /// The node `key` of the store `n`.
    pub fn node(&self, n: usize, key: &str) -> Node {
        Node {
            prodrome: self.prodromes[n].clone(),
            key: key.to_owned(),
        }
    }

    /// The value at `at` of the node `key` of the store `n` as today's
    /// `link_in` reads it: its function linked with the store's own functions
    /// as `specs` and the stores with a genesis as the set, then read in the
    /// store's environment. `None` where today's link refuses.
    pub fn today(&self, n: usize, key: &str, at: Instant) -> Option<Option<f64>> {
        let member = self.member(n);
        let linked = fpl::link_in(&member.specs[key], &member.specs, &self.stores).ok()?;
        Some(fpl::fulfillment(&linked, at, &member.env))
    }
}

/// An instant of the grid: `half` half hours after the origin.
pub fn half(half: i64) -> Instant {
    moment(0) + Duration::minutes(30 * half)
}

/// A spec of small size whose references are drawn by `refs`.
fn a_spec(refs: BoxedStrategy<Term>) -> BoxedStrategy<Term> {
    let spec = grown_to(
        prop_oneof![2 => a_closed_leaf(), 2 => refs].boxed(),
        3,
        10,
        false,
    );
    // A window samples 65 instants, so it is drawn at the top of a spec and
    // seldom: windows nested through several references multiply.
    prop_oneof![
        12 => spec.clone(),
        1 => (1i64..48, prop::sample::select(vec![-4.0, -1.0, 0.0]), spec)
            .prop_map(|(w, p, t)| ok(fpl::mk_within(Duration::hours(w), p, t))),
    ]
    .boxed()
}

/// A piece of a function, as a world of `todo::worlds` prices it: a spec, a
/// checklist on a spec, the 1.0 of a completed todo, or a conflict of two of
/// these.
fn a_piece(refs: BoxedStrategy<Term>) -> BoxedStrategy<Term> {
    let world = prop_oneof![
        3 => a_spec(refs.clone()),
        2 => (a_spec(refs.clone()), 1usize..3).prop_map(|(spec, items)| {
            fpl::checklist(Some(spec), items)
                .expect("a checklist admits a spec")
                .expect("a checklist with items is a term")
        }),
        1 => Just(ok(fpl::mk_flat(1.0))),
    ]
    .boxed();
    prop_oneof![
        3 => world.clone(),
        1 => prop::collection::vec(world, 2)
            .prop_map(|worlds| fpl::least_of(worlds).expect("a conflict has two worlds")),
    ]
    .boxed()
}

/// A function: a head and up to three pieces on the grid, or now and then
/// `Absent`, the function of a known todo with no spec.
fn a_function(refs: BoxedStrategy<Term>) -> BoxedStrategy<Term> {
    prop_oneof![
        8 => (
            a_piece(refs.clone()),
            prop::collection::btree_map(0i64..16, a_piece(refs), 0..4),
        )
            .prop_map(|(head, pieces)| {
                fpl::piecewise(Schedule::of(
                    head,
                    pieces.into_iter().map(|(h, piece)| (half(2 * h), piece)).collect(),
                ))
            }),
        1 => Just(fpl::mk_absent()),
    ]
    .boxed()
}

/// A store's functions, one for each of [`KEYS`], the references of the
/// function of `KEYS[i]` drawn by `refs(i)`.
fn functions(refs: impl Fn(usize) -> BoxedStrategy<Term>) -> BoxedStrategy<BTreeMap<String, Term>> {
    KEYS.iter()
        .enumerate()
        .map(|(i, _)| a_function(refs(i)))
        .collect::<Vec<_>>()
        .prop_map(|terms| {
            KEYS.iter()
                .map(|key| (*key).to_owned())
                .zip(terms)
                .collect()
        })
        .boxed()
}

/// Two stores from two drawn sets of functions: the first is the legacy
/// chain or has a genesis, and the second has a genesis.
fn two_stores(
    first: BoxedStrategy<BTreeMap<String, Term>>,
    second: BoxedStrategy<BTreeMap<String, Term>>,
) -> impl Strategy<Value = Drawn> {
    (
        first,
        second,
        an_env(),
        an_env(),
        any::<bool>(),
        prop::collection::vec(0i64..36, 1..8),
    )
        .prop_map(|(first, second, env_first, env_second, legacy, probes)| {
            let first = Member {
                specs: first,
                env: env_first,
            };
            let second = Member {
                specs: second,
                env: env_second,
            };
            let mut stores = Stores::new()
                .with(genesis(2), second)
                .named(NAMES[1], genesis(2));
            let (legacy, prodrome) = if legacy {
                (Some(first), Prodrome::Legacy)
            } else {
                stores = stores.with(genesis(1), first).named(NAMES[0], genesis(1));
                (None, Prodrome::Genesis(genesis(1)))
            };
            Drawn {
                stores,
                legacy,
                prodromes: [prodrome, Prodrome::Genesis(genesis(2))],
                probes: probes.into_iter().map(half).collect(),
            }
        })
}

/// Two stores whose todos read each other, with loops of every kind, and
/// references to unknown todos and to a store that the set does not hold.
pub fn a_set_with_loops() -> impl Strategy<Value = Drawn> {
    let refs = || {
        prop_oneof![
            4 => refs_onto(KEYS.to_vec()),
            1 => refs_onto(vec![UNKNOWN]),
            3 => refs_in(NAMES.to_vec(), KEYS.to_vec()),
        ]
        .boxed()
    };
    two_stores(functions(|_| refs()), functions(|_| refs()))
}

/// Two stores whose references draw no loop and name no unknown todo: the
/// function of the key `i` of the first store reads the keys after `i` and
/// every key of the second store, and the function of the key `i` of the
/// second store reads its keys after `i`. Today's `link` links every one.
pub fn an_acyclic_set() -> impl Strategy<Value = Drawn> {
    let later = |i: usize| KEYS[i + 1..].to_vec();
    let first = functions(move |i| {
        let mut arms = vec![refs_in(vec![NAMES[1]], KEYS.to_vec())];
        if i + 1 < KEYS.len() {
            arms.push(refs_onto(later(i)));
        }
        prop::strategy::Union::new(arms).boxed()
    });
    let second = functions(move |i| {
        if i + 1 < KEYS.len() {
            refs_onto(later(i))
        } else {
            a_closed_leaf()
        }
    });
    two_stores(first, second)
}
