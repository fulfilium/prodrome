//! The chain compiler (SPEC §7.1): it rewrites a term against a snapshot of
//! the environment, so that no `After` or `Recur` is left.
//!
//! Law 13: the compiled term, read against the empty environment, has the
//! fulfillment of the original term read against the real environment, at
//! every instant. The readers of a compiled term call the evaluator of `fpl`,
//! so this module is not a second evaluator (SPEC §10). For the cost that the
//! compiler saves, see SPEC §7.1, "The cost."

use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use thiserror::Error;

use crate::fpl::{
    self, piecewise, scalars, Closed, Delta, Env, Explanation, Instant, Linked, Note, Outcome,
    Scalar, Standing,
};
use prodrome_data::topo::Topo;
use prodrome_term::schedule::Schedule;
use prodrome_term::term::schema::{Fields, Slot};
use prodrome_term::term::KernelF;

/// A refusal from [`compile_chain`] or [`chain_order`].
///
/// A chain that depends on itself gets this refusal, never a partial answer
/// (SPEC §7.1, "Cycles are a value").
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ChainError {
    /// The links draw a dependency graph over the todos, and the graph has a
    /// cycle. The path holds the loop, with its first todo repeated at the end.
    #[error("the chain depends on itself: {}", .0.join(" → "))]
    Cycle(Vec<String>),
}

/// One `After` node, as the compiler resolved it against the snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Link {
    /// The snapshot holds no binding of the upstream, so the link reads its
    /// pending branch at every instant. A later snapshot can compile the link
    /// differently.
    Pending { event: String },
    /// The upstream completed at `at`, `slip` after the link's `anchor`, so
    /// the body slides by `slip` from `at` on.
    ///
    /// `ready` is `at + needs` where the link declares a lead time. Only the
    /// compiler reads `needs`, never the evaluator (SPEC §7.1, "`needs` is the
    /// COMPILER's field, not the evaluator's").
    Completed {
        event: String,
        at: Instant,
        slip: Delta,
        needs: Option<Delta>,
        ready: Option<Instant>,
    },
    /// The upstream was cancelled at `at`, and from `at` the link reads 1.0.
    ///
    /// A reader must report this link, because a 1.0 from a cancellation looks
    /// the same as a 1.0 from a demand met (SPEC §7.1, "Cancellation is
    /// reported, never silent").
    Moot { event: String, at: Instant },
}

impl Link {
    /// The upstream this link names.
    pub fn event(&self) -> &str {
        match self {
            Link::Pending { event } | Link::Completed { event, .. } | Link::Moot { event, .. } => {
                event
            }
        }
    }

    /// The link's graded offset δ ∈ [0, 1]: 1 where the upstream was
    /// cancelled, and 0 elsewhere (SPEC §7.1, "Per link.").
    pub fn grade(&self) -> f64 {
        match self {
            Link::Moot { .. } => 1.0,
            Link::Pending { .. } | Link::Completed { .. } => 0.0,
        }
    }

    /// The instant at which the link binds, or `None` where the snapshot does
    /// not bind it.
    pub fn at(&self) -> Option<Instant> {
        match self {
            Link::Pending { .. } => None,
            Link::Completed { at, .. } | Link::Moot { at, .. } => Some(*at),
        }
    }

    /// The word `explain` writes for this reading, the same three the
    /// interpreted `After`'s `bound` note uses.
    fn bound(&self) -> &'static str {
        match self {
            Link::Pending { .. } => "pending",
            Link::Completed { .. } => "completed",
            Link::Moot { .. } => "cancelled",
        }
    }

    /// The link's fields, which the chain notes and the wasm wire render.
    pub fn fields(&self) -> Fields<Infallible> {
        let (slip, needs, ready) = match self {
            Link::Completed {
                slip, needs, ready, ..
            } => (
                Slot::Span(*slip),
                needs.map_or(Slot::Nothing, Slot::Span),
                ready.map_or(Slot::Nothing, Slot::At),
            ),
            Link::Pending { .. } | Link::Moot { .. } => {
                (Slot::Nothing, Slot::Nothing, Slot::Nothing)
            }
        };
        vec![
            ("event", Slot::Text(self.event().to_owned())),
            ("bound", Slot::Text(self.bound().to_owned())),
            ("grade", Slot::Real(self.grade())),
            ("at", self.at().map_or(Slot::Nothing, Slot::At)),
            ("slip", slip),
            ("needs", needs),
            ("ready_at", ready),
        ]
    }
}

/// A term with every `After` and `Recur` resolved, and the [`Link`]s that the
/// compiler resolved the `After` nodes from.
///
/// Its readers take no environment, because the compiled term holds no
/// constructor that reads one. The links tell a reader a cancellation from a
/// demand met.
#[derive(Debug, Clone, PartialEq)]
pub struct Compiled {
    term: Closed,
    links: Vec<Link>,
}

impl Compiled {
    /// The compiled term, which holds no `After` or `Recur` and prints like
    /// any other term.
    pub fn term(&self) -> &Closed {
        &self.term
    }

    /// The compiled term, by value.
    pub fn into_term(self) -> Closed {
        self.term
    }

    /// Every link that the compiler resolved, in pre-order over the term.
    pub fn links(&self) -> &[Link] {
        &self.links
    }

    /// The links that read as moot, which a reader must report.
    pub fn moot(&self) -> impl Iterator<Item = &Link> {
        self.links
            .iter()
            .filter(|link| matches!(link, Link::Moot { .. }))
    }

    /// The fulfillment of the compiled term at `now`, from the one evaluator
    /// of SPEC §7, against the empty environment.
    pub fn fulfillment(&self, now: Instant) -> Option<f64> {
        fpl::fulfillment(&self.term, now, &Env::new())
    }

    /// The explanation of the compiled term (SPEC §7, "Explain"), with the
    /// chain notes of `notes` merged into the root.
    ///
    /// Only the `moot` note tells a piece that reads 1.0 because an upstream
    /// was cancelled from a piece that reads 1.0 because its demand was met.
    pub fn explain(&self, now: Instant) -> Explanation {
        let mut explanation = fpl::explained(&self.term, now, &Env::new());
        explanation.notes.extend(self.notes());
        explanation
    }

    /// The chain as notes: `links`, with one map for each link, and `moot`,
    /// with the names of the cancelled upstreams if there are any.
    ///
    /// The map is empty for a term that held no `After`.
    pub fn notes(&self) -> BTreeMap<String, Note> {
        let mut notes = BTreeMap::new();
        if self.links.is_empty() {
            return notes;
        }
        notes.insert(
            "links".to_owned(),
            Note::Maps(
                self.links
                    .iter()
                    .map(|link| scalars(&link.fields()))
                    .collect(),
            ),
        );
        let moot: Vec<Scalar> = self
            .moot()
            .map(|link| Scalar::Text(link.event().to_owned()))
            .collect();
        if !moot.is_empty() {
            notes.insert("moot".to_owned(), Note::Many(moot));
        }
        notes
    }
}

/// The term compiled against the environment as of one instant (SPEC §7.1),
/// and normalized, so that a chain of links is one schedule at the root.
pub fn compile(term: &Closed, env: &Env) -> Compiled {
    let mut links = Vec::new();
    let resolved = resolve(term, env, &mut links);
    Compiled {
        term: resolved.normalize(),
        links,
    }
}

/// The term of [`compile`] before its final normal form: every `After` and
/// `Recur` resolved against `env`, and each layer kept where it stands. It
/// reads as [`compile`]'s term at every instant (law 13 and law 5). The
/// normal form moves the knots of a `Piecewise` under a `Shift` by the
/// shift, so it can build an instant outside the years that the grammar
/// prints; this term holds only the instants of `term` and of `env`.
pub(crate) fn resolved(term: &Closed, env: &Env) -> Closed {
    resolve(term, env, &mut Vec::new())
}

/// A link compiled against the environment as of one instant: [`compile`]
/// of the closed term of each `Term` stretch. Each stretch keeps its own
/// [`Compiled::links`], so a reader still reports a moot link (SPEC §7.1).
#[must_use]
pub fn compile_linked(linked: &Linked, env: &Env) -> Linked<Compiled> {
    linked.map(|closed| compile(closed, env))
}

/// Every `After` and `Recur` read as the schedule the snapshot makes of it,
/// which is sound because a binding and a piece both take hold at `now >= τ`.
fn resolve(term: &Closed, env: &Env, links: &mut Vec<Link>) -> Closed {
    match term.out() {
        KernelF::After {
            event,
            anchor,
            term: body,
            pending,
            needs,
        } => after(event, *anchor, body, pending, *needs, env, links),
        KernelF::Recur {
            todo,
            anchor,
            term: body,
            pending,
        } => recurrence(todo, *anchor, body, pending, env, links),
        layer @ (KernelF::Flat { .. }
        | KernelF::Decay { .. }
        | KernelF::Curve { .. }
        | KernelF::Conj { .. }
        | KernelF::Least { .. }
        | KernelF::Mean { .. }
        | KernelF::Offset { .. }
        | KernelF::Gate { .. }
        | KernelF::Shift { .. }
        | KernelF::Within { .. }
        | KernelF::Importance { .. }
        | KernelF::Periodic { .. }
        | KernelF::Piecewise(_)
        | KernelF::OffsetBy { .. }
        | KernelF::Absent) => Closed::new(layer.map(|child| resolve(child, env, links))),
    }
}

/// An `After` as the schedule that its candidates make. A conflict compiles
/// to its most urgent candidate: `Least` of each.
fn after(
    event: &str,
    anchor: Instant,
    body: &Closed,
    pending: &Closed,
    needs: Option<Delta>,
    env: &Env,
    links: &mut Vec<Link>,
) -> Closed {
    let candidates: Vec<Option<Outcome>> = env
        .outcomes
        .get(event)
        .map_or_else(|| vec![None], |held| held.iter().copied().collect());
    let terms = candidates
        .into_iter()
        .map(|binding| {
            let link = match binding {
                None => Link::Pending {
                    event: event.to_owned(),
                },
                Some(Outcome::Completed(at)) => Link::Completed {
                    event: event.to_owned(),
                    at,
                    slip: at - anchor,
                    needs,
                    // §7.1: `needs` is CONSUMED HERE and nowhere else. The
                    // compiler is the first reader holding the declared lead
                    // time beside the upstream's actual instant; the evaluator
                    // still never reads it.
                    ready: needs.map(|needs| at + needs),
                },
                Some(Outcome::Cancelled(at)) => Link::Moot {
                    event: event.to_owned(),
                    at,
                },
            };
            links.push(link.clone());
            let pending = resolve(pending, env, links);
            match link {
                Link::Pending { .. } => pending,
                Link::Completed { at, slip, .. } => piecewise(Schedule::of(
                    pending,
                    BTreeMap::from([(at, slid(slip, resolve(body, env, links)))]),
                )),
                Link::Moot { at, .. } => {
                    let body = resolve(body, env, links);
                    piecewise(Schedule::of(pending, BTreeMap::from([(at, mk_moot(body))])))
                }
            }
        })
        .collect();
    fpl::least_of(terms).expect("an event has a candidate")
}

/// A `Recur` as the schedule its tendings make: pending before the first, and
/// from each tending `s` the body slid by `s − anchor` — `After`'s completed
/// case once per pass, which is exact because `last_tended` picks the latest
/// tending at or before `now` and a piece at `s` is in force from `s` until
/// the next.
fn recurrence(
    todo: &str,
    anchor: Instant,
    body: &Closed,
    pending: &Closed,
    env: &Env,
    links: &mut Vec<Link>,
) -> Closed {
    let pending = resolve(pending, env, links);
    let body = resolve(body, env, links);
    piecewise(Schedule::of(
        pending,
        env.tended
            .get(todo)
            .into_iter()
            .flatten()
            .map(|tended| (*tended, slid(*tended - anchor, body.clone())))
            .collect(),
    ))
}

/// The body read `slip` later than authored. `Shift(0, x)` is `x`: the
/// identity, so it is not written.
///
/// `-slip` is the difference of an instant of the environment, which is on
/// the time axis, and the anchor of a term, which is in the years 1..=9999.
/// That is under 273,000 years, inside the 292,000 years of 64 bits of
/// microseconds that `mk_shift` admits.
fn slid(slip: Delta, body: Closed) -> Closed {
    if slip.is_zero() {
        body
    } else {
        Closed::new(KernelF::Shift {
            delta: -slip,
            term: body,
        })
    }
}

/// The MOOT CONSTANT as the graded offset it is: `offset(x, 1) = x·0 + 1 = 1`
/// for every `x` in [0, 1], so the value is exactly 1.0 and the demand that
/// was dropped is still in the tree for a reader to see. An offset of 1.0 is
/// inside the `[-1, 1]` that `mk_offset` admits.
///
/// An offset of `∅` is `∅`, and a cancelled upstream is moot whatever the
/// body reads, so a body holding an `Absent` is gated instead: `max(1 − x, 1)
/// = 1`, and an absent gate is no gate — exactly 1.0 either way, the demand
/// still in the tree. `mk_gate` admits every pair, and `mk_flat` admits 1.0.
fn mk_moot(term: Closed) -> Closed {
    if fpl::holds_absent(&term) {
        Closed::new(KernelF::Gate {
            gate: term,
            body: Closed::new(KernelF::Flat { value: 1.0 }),
        })
    } else {
        Closed::new(KernelF::Offset { delta: 1.0, term })
    }
}

/// One [`Compiled`] for each todo of the chain, or the cycle (SPEC §7.1).
///
/// `functions` maps each todo, by the name that the links use, to a closed
/// term: the closed term of its link at an instant, or a term with no
/// reference. The function checks the whole graph of the links first,
/// because one link alone cannot show a loop.
pub fn compile_chain(
    functions: &BTreeMap<String, Closed>,
    env: &Env,
) -> Result<BTreeMap<String, Compiled>, ChainError> {
    let order = chain_order(functions)?;
    Ok(order
        .into_iter()
        .map(|todo| {
            let compiled = compile(&functions[&todo], env);
            (todo, compiled)
        })
        .collect())
}

/// [`compile_chain`] over links: each link compiled by [`compile_linked`],
/// in the order of the links that the closed terms of all its `Term`
/// stretches name, or the cycle of those links.
pub fn compile_linked_chain(
    functions: &BTreeMap<String, Linked>,
    env: &Env,
) -> Result<BTreeMap<String, Linked<Compiled>>, ChainError> {
    let order = order(&upstreams(functions.iter().map(|(todo, linked)| {
        let terms = std::iter::once(linked.schedule().head())
            .chain(
                linked
                    .schedule()
                    .knots()
                    .iter()
                    .map(|(_, standing)| standing),
            )
            .filter_map(|standing| match standing {
                Standing::Term(closed) => Some(closed),
                Standing::OnLoop | Standing::Unknown(_) => None,
            })
            .collect();
        (todo, terms)
    })))?;
    Ok(order
        .into_iter()
        .map(|todo| {
            let compiled = compile_linked(&functions[&todo], env);
            (todo, compiled)
        })
        .collect())
}

/// The todos of the chain in dependency order, with ties broken by name, or
/// the cycle.
pub fn chain_order(functions: &BTreeMap<String, Closed>) -> Result<Vec<String>, ChainError> {
    order(&upstreams(
        functions.iter().map(|(todo, term)| (todo, vec![term])),
    ))
}

/// The todos of `edges` in dependency order, with ties broken by name, or
/// the cycle.
fn order(edges: &BTreeMap<String, BTreeSet<String>>) -> Result<Vec<String>, ChainError> {
    let mut topo = Topo::default();
    for todo in edges.keys() {
        visit(todo, edges, &mut topo)?;
    }
    Ok(topo.into_order())
}

/// Per todo, the todos of this chain that the links of its terms name; a
/// link onto anything else is the snapshot's to answer and constrains no
/// order.
fn upstreams<'t>(
    functions: impl Iterator<Item = (&'t String, Vec<&'t Closed>)>,
) -> BTreeMap<String, BTreeSet<String>> {
    let events: BTreeMap<String, BTreeSet<String>> = functions
        .map(|(todo, terms)| {
            (
                todo.clone(),
                terms.into_iter().flat_map(events_of).collect(),
            )
        })
        .collect();
    events
        .iter()
        .map(|(todo, named)| {
            (
                todo.clone(),
                named
                    .iter()
                    .filter(|event| events.contains_key(*event))
                    .cloned()
                    .collect(),
            )
        })
        .collect()
}

/// Every event name an `After` in this term binds.
fn events_of(term: &Closed) -> BTreeSet<String> {
    term.cata(|layer: KernelF<BTreeSet<String>>| {
        let own = if let KernelF::After { event, .. } = &layer {
            Some(event.clone())
        } else {
            None
        };
        layer
            .children()
            .into_iter()
            .flatten()
            .cloned()
            .chain(own)
            .collect()
    })
}

fn visit(
    todo: &String,
    edges: &BTreeMap<String, BTreeSet<String>>,
    topo: &mut Topo<String, ()>,
) -> Result<(), ChainError> {
    topo.settle(todo, ChainError::Cycle, |topo| {
        edges
            .get(todo)
            .into_iter()
            .flatten()
            .try_for_each(|upstream| visit(upstream, edges, topo))
    })
}
