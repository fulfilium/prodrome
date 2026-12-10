use std::fmt;

use prodrome_data::event::Hash;

use super::depth;
use super::fix::{self, infallible, Fix};
use super::scalars::{Given, Scalars};
use crate::schedule::Schedule;

/// One layer of the kernel: the 17 constructs that a reader of a closed term
/// evaluates. Every child position is an `A`, and every other field takes
/// its type from `S` (`docs/design-kernel-definitions.md`, section 2).
#[derive(Debug, Clone, PartialEq)]
pub enum KernelF<A, S: Scalars = Given> {
    Flat {
        value: S::Number,
    },
    Decay {
        start: S::Number,
        end: S::Number,
        end_date: S::At,
        lead_up: S::Span,
        start_date: Option<S::At>,
    },
    Curve {
        points: Vec<CurvePoint<S>>,
    },
    Conj {
        terms: Vec<A>,
        p: S::Number,
    },
    /// The least of the members that have a value; `∅` when none does.
    Least {
        terms: Vec<A>,
    },
    /// The power mean, with exponent `p` and the weight of each member, of
    /// the members that have a value; `∅` when none does.
    Mean {
        members: Vec<Member<A, S>>,
        p: S::Number,
    },
    Offset {
        delta: S::Number,
        term: A,
    },
    Gate {
        gate: A,
        body: A,
    },
    Shift {
        delta: S::Span,
        term: A,
    },
    Within {
        window: S::Span,
        p: S::Number,
        term: A,
    },
    Importance {
        w: S::Number,
        term: A,
    },
    After {
        event: S::Entity,
        anchor: S::At,
        term: A,
        pending: A,
        needs: Option<S::Span>,
    },
    /// `term`, authored against `anchor`, re-anchored to the last tending of
    /// `todo` as `After` is to a completion; `pending` before the first.
    Recur {
        todo: S::Entity,
        anchor: S::At,
        term: A,
        pending: A,
    },
    /// `term` on `[anchor, anchor + period)`, repeated on the calendar.
    Periodic {
        period: S::Span,
        anchor: S::At,
        term: A,
    },
    /// A step function of terms: the term in force, read at `now`.
    Piecewise(Schedule<A, S>),
    OffsetBy {
        delta: A,
        term: A,
    },
    /// `∅` at every instant.
    Absent,
}

/// One layer of a term that a store holds: a layer of the kernel, or a
/// reference.
#[derive(Debug, Clone, PartialEq)]
pub enum TermF<A> {
    Kernel(KernelF<A>),
    /// The fulfillment of the entity `entity`, a free variable that
    /// `fpl::link` binds (SPEC §7.2).
    ///
    /// `store` is `None` for an entity of the term's own prodrome, which
    /// prints as `Ref(todo)`. Otherwise it names the prodrome in the set that
    /// the host passes, and the term prints as `RefIn(store, entity)`.
    Ref {
        store: Option<String>,
        entity: String,
    },
    /// The body whose hash is `definition`, with `args` in place of its
    /// parameters (`docs/design-kernel-definitions.md`, section 3). No
    /// reader reads a call: `expand` replaces it, and a reader reads the
    /// expanded term.
    Call {
        definition: Hash,
        args: Vec<Argument<A>>,
    },
}

/// One argument of a call, as its literal reads: a term, a number, an
/// instant, a span or the name of an entity. A number fits a parameter of
/// sort `unit` or `real`; each other kind fits the sort of its name. Over
/// [`Holed`](super::Holed), each field can be a parameter of the body that
/// holds the call.
#[derive(Debug, Clone, PartialEq)]
pub enum Argument<A, S: Scalars = Given> {
    Term(A),
    Number(S::Number),
    At(S::At),
    Span(S::Span),
    Entity(S::Entity),
}

impl<A, S: Scalars> Argument<A, S> {
    /// The argument with `f` applied to its term, where it is one.
    pub fn traverse<'a, B, E>(
        &'a self,
        f: impl FnOnce(&'a A) -> Result<B, E>,
    ) -> Result<Argument<B, S>, E> {
        Ok(match self {
            Argument::Term(term) => Argument::Term(f(term)?),
            Argument::Number(number) => Argument::Number(number.clone()),
            Argument::At(at) => Argument::At(at.clone()),
            Argument::Span(span) => Argument::Span(span.clone()),
            Argument::Entity(entity) => Argument::Entity(entity.clone()),
        })
    }
}

/// The arguments with `f` applied to each term among them, in order.
pub(crate) fn traverse_args<'a, A, B, E, S: Scalars>(
    args: &'a [Argument<A, S>],
    f: &mut impl FnMut(&'a A) -> Result<B, E>,
) -> Result<Vec<Argument<B, S>>, E> {
    args.iter().map(|arg| arg.traverse(&mut *f)).collect()
}

/// A member of a `Mean`: a weight and a term. Only `mk_mean` checks the
/// weight.
#[derive(Debug, Clone, PartialEq)]
pub struct Member<A, S: Scalars = Given> {
    pub weight: S::Number,
    pub term: A,
}

/// A named landmark on a `Curve`. Only `mk_curve` checks it.
#[derive(Debug, Clone, PartialEq)]
pub struct CurvePoint<S: Scalars = Given> {
    pub at: S::At,
    pub value: S::Number,
    pub label: String,
}

impl<A, S: Scalars> KernelF<A, S> {
    /// The layer with `f` applied to every child in declaration order; it
    /// stops at the first error. It takes the children by reference, so that
    /// `map`, `as_ref` and `children` derive from it, and it clones the
    /// layer's own fields.
    pub fn traverse<'a, B, E>(
        &'a self,
        mut f: impl FnMut(&'a A) -> Result<B, E>,
    ) -> Result<KernelF<B, S>, E> {
        Ok(match self {
            KernelF::Flat { value } => KernelF::Flat {
                value: value.clone(),
            },
            KernelF::Decay {
                start,
                end,
                end_date,
                lead_up,
                start_date,
            } => KernelF::Decay {
                start: start.clone(),
                end: end.clone(),
                end_date: end_date.clone(),
                lead_up: lead_up.clone(),
                start_date: start_date.clone(),
            },
            KernelF::Curve { points } => KernelF::Curve {
                points: points.clone(),
            },
            KernelF::Conj { terms, p } => KernelF::Conj {
                terms: terms.iter().map(f).collect::<Result<_, _>>()?,
                p: p.clone(),
            },
            KernelF::Least { terms } => KernelF::Least {
                terms: terms.iter().map(f).collect::<Result<_, _>>()?,
            },
            KernelF::Mean { members, p } => KernelF::Mean {
                members: members
                    .iter()
                    .map(|member| {
                        Ok(Member {
                            weight: member.weight.clone(),
                            term: f(&member.term)?,
                        })
                    })
                    .collect::<Result<_, _>>()?,
                p: p.clone(),
            },
            KernelF::Offset { delta, term } => KernelF::Offset {
                delta: delta.clone(),
                term: f(term)?,
            },
            KernelF::Gate { gate, body } => KernelF::Gate {
                gate: f(gate)?,
                body: f(body)?,
            },
            KernelF::Shift { delta, term } => KernelF::Shift {
                delta: delta.clone(),
                term: f(term)?,
            },
            KernelF::Within { window, p, term } => KernelF::Within {
                window: window.clone(),
                p: p.clone(),
                term: f(term)?,
            },
            KernelF::Importance { w, term } => KernelF::Importance {
                w: w.clone(),
                term: f(term)?,
            },
            KernelF::After {
                event,
                anchor,
                term,
                pending,
                needs,
            } => KernelF::After {
                event: event.clone(),
                anchor: anchor.clone(),
                term: f(term)?,
                pending: f(pending)?,
                needs: needs.clone(),
            },
            KernelF::Recur {
                todo,
                anchor,
                term,
                pending,
            } => KernelF::Recur {
                todo: todo.clone(),
                anchor: anchor.clone(),
                term: f(term)?,
                pending: f(pending)?,
            },
            KernelF::Periodic {
                period,
                anchor,
                term,
            } => KernelF::Periodic {
                period: period.clone(),
                anchor: anchor.clone(),
                term: f(term)?,
            },
            KernelF::Piecewise(schedule) => KernelF::Piecewise(schedule.traverse(&mut f)?),
            KernelF::OffsetBy { delta, term } => KernelF::OffsetBy {
                delta: f(delta)?,
                term: f(term)?,
            },
            KernelF::Absent => KernelF::Absent,
        })
    }

    pub fn map<'a, B>(&'a self, mut f: impl FnMut(&'a A) -> B) -> KernelF<B, S> {
        infallible(self.traverse(|child| Ok(f(child))))
    }

    /// The child positions, in declaration order.
    pub fn children(&self) -> Vec<&A> {
        let mut children = Vec::new();
        self.each_child(|child| children.push(child));
        children
    }

    /// `f` of each child, in the declaration order of [`KernelF::traverse`],
    /// without a copy of the layer's own fields.
    pub fn each_child<'a>(&'a self, mut f: impl FnMut(&'a A)) {
        match self {
            KernelF::Flat { .. }
            | KernelF::Decay { .. }
            | KernelF::Curve { .. }
            | KernelF::Absent => {}
            KernelF::Conj { terms, .. } | KernelF::Least { terms } => terms.iter().for_each(f),
            KernelF::Mean { members, .. } => members.iter().for_each(|member| f(&member.term)),
            KernelF::Offset { term, .. }
            | KernelF::Shift { term, .. }
            | KernelF::Within { term, .. }
            | KernelF::Importance { term, .. }
            | KernelF::Periodic { term, .. } => f(term),
            KernelF::Gate { gate, body } => {
                f(gate);
                f(body);
            }
            KernelF::After { term, pending, .. } | KernelF::Recur { term, pending, .. } => {
                f(term);
                f(pending);
            }
            KernelF::Piecewise(schedule) => schedule.pieces().for_each(f),
            KernelF::OffsetBy { delta, term } => {
                f(delta);
                f(term);
            }
        }
    }

    /// The kind tag the wasm JSON puts on this layer.
    pub fn kind(&self) -> &'static str {
        match self {
            KernelF::Flat { .. } => "flat",
            KernelF::Decay { .. } => "decay",
            KernelF::Curve { .. } => "curve",
            KernelF::Conj { .. } => "conj",
            KernelF::Least { .. } => "least",
            KernelF::Mean { .. } => "mean",
            KernelF::Offset { .. } => "offset",
            KernelF::Gate { .. } => "gate",
            KernelF::Shift { .. } => "shift",
            KernelF::Within { .. } => "within",
            KernelF::Importance { .. } => "importance",
            KernelF::After { .. } => "after",
            KernelF::Recur { .. } => "recur",
            KernelF::Periodic { .. } => "periodic",
            KernelF::Piecewise(_) => "piecewise",
            KernelF::OffsetBy { .. } => "offsetBy",
            KernelF::Absent => "absent",
        }
    }
}

impl<A> TermF<A> {
    /// The layer with `f` applied to every child in declaration order; it
    /// stops at the first error. A reference has no child, and the children
    /// of a call are its term arguments.
    pub fn traverse<'a, B, E>(
        &'a self,
        mut f: impl FnMut(&'a A) -> Result<B, E>,
    ) -> Result<TermF<B>, E> {
        Ok(match self {
            TermF::Kernel(layer) => TermF::Kernel(layer.traverse(f)?),
            TermF::Ref { store, entity } => TermF::Ref {
                store: store.clone(),
                entity: entity.clone(),
            },
            TermF::Call { definition, args } => TermF::Call {
                definition: *definition,
                args: traverse_args(args, &mut f)?,
            },
        })
    }

    pub fn map<'a, B>(&'a self, mut f: impl FnMut(&'a A) -> B) -> TermF<B> {
        infallible(self.traverse(|child| Ok(f(child))))
    }

    /// The child positions, in declaration order.
    pub fn children(&self) -> Vec<&A> {
        let mut children = Vec::new();
        self.each_child(|child| children.push(child));
        children
    }

    /// `f` of each child, in the declaration order of [`TermF::traverse`].
    pub fn each_child<'a>(&'a self, mut f: impl FnMut(&'a A)) {
        match self {
            TermF::Kernel(layer) => layer.each_child(f),
            TermF::Ref { .. } => {}
            TermF::Call { args, .. } => {
                for arg in args {
                    match arg {
                        Argument::Term(term) => f(term),
                        Argument::Number(_)
                        | Argument::At(_)
                        | Argument::Span(_)
                        | Argument::Entity(_) => {}
                    }
                }
            }
        }
    }

    /// The depth of the term whose root is this layer (SPEC §7, "Depth"),
    /// from the depth of each child that `depth` reads. A reference has
    /// none, and a call is one level above its term arguments.
    pub(crate) fn depth(&self, depth: impl Fn(&A) -> usize) -> usize {
        match self {
            TermF::Kernel(layer) => depth::of_kernel(layer, depth),
            TermF::Ref { .. } | TermF::Call { .. } => {
                let mut deepest = None;
                self.each_child(|child| deepest = deepest.max(Some(depth(child))));
                depth::above(1, deepest)
            }
        }
    }

    /// The kind tag the wasm JSON puts on this layer.
    pub fn kind(&self) -> &'static str {
        match self {
            TermF::Kernel(layer) => layer.kind(),
            TermF::Ref { store: None, .. } => "ref",
            TermF::Ref { store: Some(_), .. } => "refIn",
            TermF::Call { .. } => "call",
        }
    }
}

/// The fixed point `Term ≅ TermF Term`, a deep embedding and never a closure.
/// Each node holds the depth of its term (SPEC §7, "Depth").
#[derive(Clone, PartialEq)]
pub struct Term {
    layer: Box<TermF<Term>>,
    depth: usize,
}

impl Term {
    /// A term of one layer, built without checks; use the `mk_*`
    /// constructors of `fpl` to build a checked term. It is not inlined, so
    /// that the depth that it computes adds nothing to the frame of a fold
    /// that builds a term (`core/examples/term_depth.rs`).
    #[inline(never)]
    pub fn new(layer: TermF<Term>) -> Self {
        let depth = layer.depth(Term::depth);
        Term {
            layer: Box::new(layer),
            depth,
        }
    }

    #[inline]
    pub fn out(&self) -> &TermF<Term> {
        &self.layer
    }

    #[inline]
    pub fn into_out(self) -> TermF<Term> {
        *self.layer
    }

    /// The depth of the term (SPEC §7, "Depth"): the smart constructors
    /// refuse a term deeper than [`DEPTH`](super::DEPTH).
    #[inline]
    #[must_use]
    pub fn depth(&self) -> usize {
        self.depth
    }

    /// The fold of `alg` over each layer, children first.
    pub fn cata<R>(&self, mut alg: impl FnMut(TermF<R>) -> R) -> R {
        infallible(self.try_cata(|layer| Ok(alg(layer))))
    }

    /// The fold in `Result`, stopping at the first error in declaration order.
    pub fn try_cata<R, E>(&self, mut alg: impl FnMut(TermF<R>) -> Result<R, E>) -> Result<R, E> {
        fix::try_cata(self, &mut alg)
    }

    /// The fold that also sees each subterm it folded.
    pub fn para<R>(&self, mut alg: impl FnMut(TermF<(&Term, R)>) -> R) -> R {
        fix::para(self, &mut alg)
    }

    /// Whether `node` holds of this term or of any term beneath it.
    pub fn any(&self, node: impl Fn(&TermF<bool>) -> bool) -> bool {
        fix::any(self, &node)
    }
}

/// The term as its layers, as a derived `Debug` of `Term(Box<TermF<Term>>)`
/// prints it.
impl fmt::Debug for Term {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Term").field(self.out()).finish()
    }
}

impl Fix for Term {
    type Layer<B> = TermF<B>;

    fn traverse<'a, B, E>(
        &'a self,
        f: impl FnMut(&'a Term) -> Result<B, E>,
    ) -> Result<TermF<B>, E> {
        self.out().traverse(f)
    }

    fn children<B>(layer: &TermF<B>) -> Vec<&B> {
        layer.children()
    }
}
