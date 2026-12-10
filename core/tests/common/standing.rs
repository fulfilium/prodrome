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
use prodrome::fpl::{self, Closed, Env, Instant, Linked, Member, Node, Prodrome, Stores};
use prodrome::schedule::Schedule;
use prodrome::term::{Stage, Term, TermF};
use prodrome_fpl::standing::{standing, Standing};
use proptest::prelude::*;

use super::terms::{a_closed_leaf, an_env, grown_to, moment, ok, refs_in, refs_onto, Kinds};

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
    /// Both stores: the first is the legacy chain, which no `RefIn` names, or
    /// has a genesis, and the stores with a genesis have the names of
    /// [`NAMES`]. The first store holds every body of the library of
    /// `calls.rs` but `shift`, and the second store holds every body.
    pub stores: Stores,
    /// The prodrome of each store.
    pub prodromes: [Prodrome; 2],
    pub probes: Vec<Instant>,
}

impl Drawn {
    /// The input of the definition and of the link.
    pub fn set(&self) -> &Stores {
        &self.stores
    }

    /// The member of the store `n`.
    pub fn member(&self, n: usize) -> &Member {
        self.stores
            .member(&self.prodromes[n])
            .expect("each drawn store is a member")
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

    /// The same stores, with each function `f(key, function)` in place of
    /// its function.
    pub fn mapped(&self, f: impl Fn(&str, &Term) -> Term) -> Drawn {
        let mut stores = Stores::new().named(NAMES[1], genesis(2));
        if self.prodromes[0] != Prodrome::Legacy {
            stores = stores.named(NAMES[0], genesis(1));
        }
        stores = defined(stores, &self.prodromes);
        for prodrome in &self.prodromes {
            let member = self
                .stores
                .member(prodrome)
                .expect("each drawn store is a member");
            let specs = member
                .specs
                .iter()
                .map(|(key, function)| (key.clone(), f(key, function)))
                .collect();
            stores = stores.with(
                prodrome.clone(),
                Member {
                    specs,
                    env: member.env.clone(),
                },
            );
        }
        Drawn {
            stores,
            prodromes: self.prodromes.clone(),
            probes: self.probes.clone(),
        }
    }

    /// The same stores, with the second store, or one key of it, left out
    /// of the set. Its name stays declared, so a `RefIn` to it names a
    /// store or an entity that the set does not hold.
    pub fn lacking(&self, left: Left) -> Drawn {
        let mut stores = Stores::new().named(NAMES[1], genesis(2));
        if self.prodromes[0] != Prodrome::Legacy {
            stores = stores.named(NAMES[0], genesis(1));
        }
        stores = defined(stores, &self.prodromes);
        stores = stores.with(self.prodromes[0].clone(), self.member(0).clone());
        let mut second = self.member(1).clone();
        match left {
            Left::Nothing => stores = stores.with(self.prodromes[1].clone(), second),
            Left::Store => {}
            Left::Key(n) => {
                second.specs.remove(KEYS[n % KEYS.len()]);
                stores = stores.with(self.prodromes[1].clone(), second);
            }
        }
        Drawn {
            stores,
            prodromes: self.prodromes.clone(),
            probes: self.probes.clone(),
        }
    }

    /// The node `key` of the store `n`.
    pub fn node(&self, n: usize, key: &str) -> Node {
        Node {
            prodrome: self.prodromes[n].clone(),
            key: key.to_owned(),
        }
    }

    /// The value at `at` of the node `key` of the store `n` as the `link_in`
    /// of release 0.10 reads it ([`link_010`]): its function linked with the
    /// store's own functions as `specs` and the stores as the set, then read
    /// in the store's environment. `None` where that link refuses.
    pub fn today(&self, n: usize, key: &str, at: Instant) -> Option<Option<f64>> {
        let member = self.member(n);
        let linked = link_010(&member.specs[key], &member.specs, &self.stores)?;
        Some(fpl::fulfillment(&linked, at, &member.env))
    }
}

/// What [`Drawn::lacking`] leaves out of the set.
#[derive(Debug, Clone, Copy)]
pub enum Left {
    Nothing,
    /// The second store.
    Store,
    /// One key of the second store.
    Key(usize),
}

/// A set of [`a_set_with_loops`], with nothing, the second store or one key
/// of it left out.
pub fn a_set_that_lacks() -> impl Strategy<Value = Drawn> {
    let left = prop_oneof![
        Just(Left::Nothing),
        Just(Left::Store),
        (0..KEYS.len()).prop_map(Left::Key),
    ];
    (a_set_with_loops(), left).prop_map(|(drawn, left)| drawn.lacking(left))
}

/// LAW 94 at one node and one instant: the standing that the definition
/// gives, where the link of the node reads the same there. An error names
/// the node, the instant and both answers.
pub fn law_94(stores: &Stores, node: &Node, at: Instant) -> Result<Standing, String> {
    let oracle = standing(stores, node, at).map_err(|e| format!("{node} at {at}: {e:?}"))?;
    let linked = fpl::link(node, stores);
    let env = stores
        .function(node)
        .map_or_else(Env::new, |(_, env)| env.clone());
    agrees(&linked, &env, at, &oracle).map_err(|e| format!("{node}: {e}"))?;
    Ok(oracle)
}

/// Law 18 (c): the value of a row of the node `node` at `at`, as the
/// definition gives it and the link reads it (law 94): a number or `∅` for a
/// value, `∅` for a node on a loop, and the unknown nodes where it does not
/// link.
pub fn row_value(
    stores: &Stores,
    node: &Node,
    at: Instant,
) -> Result<Result<Option<f64>, fpl::Unknown>, String> {
    Ok(match law_94(stores, node, at)? {
        Standing::Value(value) => Ok(value),
        Standing::OnLoop => Ok(None),
        Standing::Unknown(nodes) => Err(nodes),
    })
}

/// The set of one legacy store with the functions `specs` and the
/// environment `env`.
pub fn legacy_store(specs: BTreeMap<String, Term>, env: Env) -> Stores {
    Stores::new().with(Prodrome::Legacy, Member { specs, env })
}

/// Whether `linked`, read at `at` in `env`, reads the standing `oracle`:
/// `OnLoop` with `OnLoop`, `Unknown` with the same nodes, and a term whose
/// fulfillment equals the value to 1e-9, or is `∅` with it.
pub fn agrees(linked: &Linked, env: &Env, at: Instant, oracle: &Standing) -> Result<(), String> {
    let same = match (linked.at(at), oracle) {
        (fpl::Standing::OnLoop, Standing::OnLoop) => true,
        (fpl::Standing::Unknown(mine), Standing::Unknown(theirs)) => mine == theirs,
        (fpl::Standing::Term(closed), Standing::Value(value)) => {
            match (fpl::fulfillment(closed, at, env), value) {
                (Some(a), Some(b)) => (a - b).abs() <= 1e-9,
                (a, b) => a == *b,
            }
        }
        (fpl::Standing::OnLoop | fpl::Standing::Unknown(_) | fpl::Standing::Term(_), _) => false,
    };
    if same {
        Ok(())
    } else {
        let mine = linked.fulfillment(at, env);
        Err(format!(
            "at {at}: the link reads {mine:?}, the definition {oracle:?}"
        ))
    }
}

/// `term` linked as an anonymous term of a legacy home whose functions are
/// `specs`, with the members of `stores` beside it: the closed term where the
/// link is one `Term` stretch, which it is where the term reaches no loop
/// and no unknown todo, else `None`.
pub fn link_in(term: &Term, specs: &BTreeMap<String, Term>, stores: &Stores) -> Option<Closed> {
    let set = stores.clone().with(
        Prodrome::Legacy,
        Member {
            specs: specs.clone(),
            env: Env::new(),
        },
    );
    once(&fpl::link_term(term, &Prodrome::Legacy, &set))
}

/// The closed term of a link of one `Term` stretch.
pub fn once(linked: &Linked) -> Option<Closed> {
    match (linked.schedule().head(), linked.schedule().knots()) {
        (fpl::Standing::Term(closed), []) => Some(closed.clone()),
        (fpl::Standing::Term(_) | fpl::Standing::OnLoop | fpl::Standing::Unknown(_), _) => None,
    }
}

/// A variable of the link of release 0.10: the member it lives in, `None`
/// for the term's own prodrome, and its key.
type Variable = (Option<Prodrome>, String);

/// THE LINK OF RELEASE 0.10, kept as the oracle of law 98: `term` with each
/// reference replaced by the function of the variable that it names, linked
/// in turn, and a variable of another member compiled against its member's
/// environment. `None` where 0.10 refuses: a reference to a key that `specs`
/// does not hold, or a loop of variables. A closed term is its own link.
pub fn link_010(term: &Term, specs: &BTreeMap<String, Term>, stores: &Stores) -> Option<Closed> {
    if let Some(closed) = Closed::of(term) {
        return Some(closed);
    }
    let mut state = (Vec::new(), BTreeMap::new());
    linked_010(term, None, specs, stores, &mut state).and_then(|term| Closed::of(&term))
}

fn linked_010(
    term: &Term,
    home: Option<&Prodrome>,
    specs: &BTreeMap<String, Term>,
    stores: &Stores,
    state: &mut (Vec<Variable>, BTreeMap<Variable, Term>),
) -> Option<Term> {
    term.try_cata(|layer| match layer {
        TermF::Ref {
            store: None,
            entity,
        } => resolved_010((home.cloned(), entity), specs, stores, state).ok_or(()),
        TermF::Ref {
            store: Some(store),
            entity,
        } => match stores.target(&Prodrome::Legacy, Some(&store), &entity) {
            Some(node) => {
                resolved_010((Some(node.prodrome), entity), specs, stores, state).ok_or(())
            }
            None => Ok(fpl::mk_absent()),
        },
        // Release 0.10 had no call, so the law of 0.10 reads no term that
        // holds one.
        TermF::Call { .. } => Err(()),
        // A layer of the kernel, with a `Piecewise` in its normal form.
        TermF::Kernel(layer) => Ok(match Term::layer(layer).into_schedule() {
            Ok(schedule) => fpl::piecewise(schedule),
            Err(term) => term,
        }),
    })
    .ok()
}

fn resolved_010(
    variable: Variable,
    specs: &BTreeMap<String, Term>,
    stores: &Stores,
    state: &mut (Vec<Variable>, BTreeMap<Variable, Term>),
) -> Option<Term> {
    if let Some(term) = state.1.get(&variable) {
        return Some(term.clone());
    }
    if state.0.contains(&variable) {
        return None;
    }
    let (spec, env) = match &variable.0 {
        None => (specs.get(&variable.1)?, None),
        Some(prodrome) => {
            let (spec, env) = stores.function(&Node::new(prodrome.clone(), variable.1.clone()))?;
            (spec, Some(env))
        }
    };
    state.0.push(variable.clone());
    let term = linked_010(spec, variable.0.as_ref(), specs, stores, state);
    state.0.pop();
    let term = term?;
    let term = match env {
        Some(env) => prodrome::chain::compile(&Closed::of(&term)?, env)
            .into_term()
            .term(),
        None => term,
    };
    state.1.insert(variable, term.clone());
    Some(term)
}

/// An instant of the grid: `half` half hours after the origin.
pub fn half(half: i64) -> Instant {
    moment(0) + Duration::minutes(30 * half)
}

/// A reference drawn by `refs`, read by a constructor that moves time by a
/// span on the scale of the grid: a shift or a window of a few half hours, a
/// period of a few hours anchored on the grid, or the `term` branch of an
/// `After` or a `Recur` anchored on the grid. Spans of 15 and 45 minutes land
/// between two knots of the target, and spans of whole half hours on one.
fn on_the_grid(refs: BoxedStrategy<Term>) -> BoxedStrategy<Term> {
    let span = prop::sample::select(vec![-135i64, -90, -45, -30, -15, 15, 30, 45, 90, 135, 240]);
    let leaf = a_closed_leaf();
    prop_oneof![
        3 => (span.clone(), refs.clone())
            .prop_map(|(m, t)| ok(fpl::mk_shift(Duration::minutes(m), t))),
        1 => (15i64..180, refs.clone())
            .prop_map(|(m, t)| ok(fpl::mk_within(Duration::minutes(m), -1.0, t))),
        1 => (2i64..12, 0i64..32, refs.clone())
            .prop_map(|(h, a, t)| ok(fpl::mk_periodic(Duration::hours(h), half(a), t))),
        1 => (prop::sample::select(super::terms::EVENTS.to_vec()), 0i64..32, refs.clone(), leaf.clone())
            .prop_map(|(e, a, t, p)| ok(fpl::mk_after(e.to_string(), half(a), t, p, None))),
        1 => (prop::sample::select(super::terms::EVENTS.to_vec()), 0i64..32, refs, leaf)
            .prop_map(|(e, a, t, p)| ok(fpl::mk_recur(e.to_string(), half(a), t, p))),
    ]
    .boxed()
}

/// A spec of small size whose references are drawn by `refs`, some of them
/// beneath a constructor that moves time on the scale of the grid.
fn a_spec(refs: BoxedStrategy<Term>) -> BoxedStrategy<Term> {
    let spec = grown_to(
        prop_oneof![2 => a_closed_leaf(), 2 => refs.clone(), 1 => on_the_grid(refs)].boxed(),
        3,
        10,
        Kinds::LinkShapes,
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
                .with(Prodrome::Genesis(genesis(2)), second)
                .named(NAMES[1], genesis(2));
            let prodrome = if legacy {
                Prodrome::Legacy
            } else {
                stores = stores.named(NAMES[0], genesis(1));
                Prodrome::Genesis(genesis(1))
            };
            stores = stores.with(prodrome.clone(), first);
            let prodromes = [prodrome, Prodrome::Genesis(genesis(2))];
            let stores = defined(stores, &prodromes);
            Drawn {
                stores,
                prodromes,
                probes: probes.into_iter().map(half).collect(),
            }
        })
}

/// `stores` with the bodies of the library: every body but `shift` in the
/// first of `prodromes`, and every body in the second.
fn defined(stores: Stores, prodromes: &[Prodrome; 2]) -> Stores {
    let library = super::calls::library();
    stores
        .defining(prodromes[0].clone(), library.without_shift())
        .defining(prodromes[1].clone(), library.all())
}

/// Two stores whose todos read each other, with loops of every kind, and
/// references to unknown todos and to a store that the set does not hold.
/// A reference also stands in a call of each shape of `calls::a_call`, so
/// that a loop runs through a call, a finding spreads through a reference,
/// and a `RefIn` reads the calls of the other store with its bodies.
pub fn a_set_with_loops() -> impl Strategy<Value = Drawn> {
    let plain = || {
        prop_oneof![
            4 => refs_onto(KEYS.to_vec()),
            1 => refs_onto(vec![UNKNOWN]),
            3 => refs_in(NAMES.to_vec(), KEYS.to_vec()),
        ]
        .boxed()
    };
    let refs = move || {
        prop_oneof![
            4 => plain(),
            2 => super::calls::a_call(plain(), vec![KEYS[0], KEYS[1], KEYS[2], UNKNOWN]),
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
