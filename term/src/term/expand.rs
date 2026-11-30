//! `expand`: each call of a term replaced by its body, with its arguments in
//! place of the body's parameters (`docs/design-kernel-definitions.md`,
//! section 3). The meaning of a term with calls is the link of its
//! expansion, and the substitution law (law 100) judges `expand`.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use prodrome_data::event::Hash;

use super::depth;
use super::fields_map::FieldsMap;
use super::fit::{fit, sorted};
use super::fix::infallible;
use super::gas::Gas;
use super::scalars::{At, Holed, Number, Param, Span};
use super::{
    Argument, Body, BodyF, Draft, Expanded, ExpandedF, Given, KernelF, Sort, Stage, Term, TermF,
    Unexpanded, Unfit, DEPTH,
};
use crate::fpl::{admit, rebuilt, Delta, Instant};
use crate::schedule::Schedule;

pub use prodrome_data::policy::LIMIT;

/// A set of bodies, each under its own hash, so that a hash names one body.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bodies(BTreeMap<Hash, Body>);

impl Bodies {
    /// The empty set: every call is `Undefined`.
    #[must_use]
    pub const fn new() -> Bodies {
        Bodies(BTreeMap::new())
    }

    /// The empty set, shared: the bodies of a reading that holds no
    /// `Defined`.
    #[must_use]
    pub fn none() -> &'static Bodies {
        static NONE: Bodies = Bodies::new();
        &NONE
    }

    /// The set with `body` under its hash.
    #[must_use]
    pub fn with(mut self, body: Body) -> Bodies {
        self.0.insert(body.hash().clone(), body);
        self
    }

    /// The body whose hash is `hash`, where the set holds it.
    #[must_use]
    pub fn get(&self, hash: &Hash) -> Option<&Body> {
        self.0.get(hash)
    }

    /// Every body, by hash.
    pub fn iter(&self) -> impl Iterator<Item = &Body> {
        self.0.values()
    }
}

impl FromIterator<Body> for Bodies {
    fn from_iter<I: IntoIterator<Item = Body>>(bodies: I) -> Bodies {
        bodies.into_iter().fold(Bodies::new(), Bodies::with)
    }
}

/// `term` with each call replaced by its body, the arguments in place of
/// the parameters, and the calls inside the body expanded in turn. Each
/// layer that a call fills is rebuilt by its smart constructor, so that a
/// `Piecewise` that a call brings into a piece is spliced. A layer with no
/// call beneath it is kept as it is.
///
/// A call does not expand where `bodies` does not hold its body, or a body
/// that its plain expansion reaches ([`Unexpanded::Undefined`], with the
/// first such body), where its arguments do not fit the body or
/// a field's bound ([`Unexpanded::Unfit`]), or where its gas is more than
/// `limit` ([`Unexpanded::TooLarge`]). A leaf with the finding takes its
/// place.
///
/// `expand` builds no layer that the gas does not count: it decides the
/// fit of a call before it builds any of it, it compares the gas of each
/// call of `term` with `limit` before it builds the call, and it builds
/// nothing beneath a leaf.
///
/// Law 100.
#[must_use]
pub fn expand(term: &Term, bodies: &Bodies, limit: u128) -> Expanded {
    expand_counted(term, bodies, limit).0
}

/// For this library's own code; no promise. [`expand`], and the number of
/// layers that it built, those that it dropped included (law 101).
#[doc(hidden)]
#[must_use]
pub fn expand_counted(term: &Term, bodies: &Bodies, limit: u128) -> (Expanded, u128) {
    let expander = Expander {
        bodies,
        limit,
        gas: RefCell::new(Gas::new(bodies)),
        work: Cell::new(0),
    };
    let expanded = expander.term(term, 0).0;
    (expanded, expander.work.get())
}

/// A call of the body `definition` with `args`, at a writer's edge: it
/// expands the call once under `bodies` and no limit, and refuses the call
/// where the expansion holds a finding, or where the call, as a term, is
/// deeper than [`DEPTH`].
///
/// # Errors
///
/// Returns the first finding of the expansion, in declaration order: a body
/// that `bodies` does not hold, or arguments of a wrong count, sort or
/// value, or a value that a field's smart constructor refuses, or a nesting
/// deeper than [`DEPTH`]. Returns [`Unexpanded::TooDeep`] for a call
/// deeper than [`DEPTH`] as a term.
pub fn mk_call(
    bodies: &Bodies,
    definition: Hash,
    args: Vec<Argument<Term>>,
) -> Result<Term, Unexpanded> {
    let call = Term::new(TermF::Call {
        definition: definition.clone(),
        args,
    })
    .bounded()
    .map_err(|_| Unexpanded::TooDeep(definition))?;
    match expand(&call, bodies, u128::MAX).finding() {
        Some(finding) => Err(finding),
        None => Ok(call),
    }
}

/// A term argument of a call, which the expansion builds only where the
/// body reads its parameter: a term of the stored term, or a term of a body
/// with the arguments of the call that holds it. So an argument that the
/// plain expansion drops, beneath a call that does not expand, is never
/// built, and an argument that it copies is built once for each copy that
/// the gas counts.
#[derive(Clone, Copy)]
enum Pending<'a> {
    Stored(&'a Term),
    Drafted {
        draft: &'a Draft,
        args: &'a [Argument<Pending<'a>>],
    },
}

/// One expansion: the bodies, the limit, the gas fold, which prices each
/// body and each subterm once, and the count of the layers built.
struct Expander<'b> {
    bodies: &'b Bodies,
    limit: u128,
    gas: RefCell<Gas<'b>>,
    work: Cell<u128>,
}

impl Expander<'_> {
    fn built(&self, layers: u128) {
        self.work.set(self.work.get().saturating_add(layers));
    }

    fn leaf(&self, finding: Unexpanded) -> Expanded {
        self.built(1);
        Expanded::new(ExpandedF::Unexpanded(finding))
    }

    /// The expansion of `term`, a stored term outside every call whose root
    /// stands at the depth `depth` of the term, and whether a call stood
    /// beneath it. Each call of `term` is one level below its place, so the
    /// expansion is no deeper than [`DEPTH`] where each call nests within
    /// it.
    fn term(&self, term: &Term, depth: usize) -> (Expanded, bool) {
        match term.out() {
            TermF::Kernel(layer) => {
                let below = depth + depth::own(layer);
                infallible(self.layer(layer, |child| Ok(self.term(child, below))))
            }
            TermF::Ref { store, entity } => (self.reference(store, entity), false),
            TermF::Call { definition, args } => {
                let call = match self.called(definition, args, depth + 1) {
                    Ok(expanded) => expanded,
                    Err(finding) => self.leaf(finding),
                };
                (call, true)
            }
        }
    }

    /// The expansion of `term`, a stored term in an argument of a call, whose
    /// root stands at `level` of the nesting of that call, and whether a
    /// call stood beneath it. A call in it continues the nesting, and where
    /// its nesting passes the bound, the call of the term that holds the
    /// argument does not expand.
    fn argument(&self, term: &Term, level: usize) -> Result<(Expanded, bool), Deep> {
        if level > DEPTH {
            return Err(Deep);
        }
        match term.out() {
            TermF::Kernel(layer) => self.layer(layer, |child| self.argument(child, level + 1)),
            TermF::Ref { store, entity } => Ok((self.reference(store, entity), false)),
            TermF::Call { definition, args } => match self.called(definition, args, level) {
                Ok(expanded) => Ok((expanded, true)),
                Err(Unexpanded::TooDeep(_)) => Err(Deep),
                Err(
                    finding @ (Unexpanded::Undefined(_)
                    | Unexpanded::Unfit(..)
                    | Unexpanded::TooLarge(..)),
                ) => Ok((self.leaf(finding), true)),
            },
        }
    }

    /// A layer of a stored term, with each child expanded by `child`, and
    /// whether a call stood beneath it.
    fn layer<E>(
        &self,
        layer: &KernelF<Term>,
        mut child: impl FnMut(&Term) -> Result<(Expanded, bool), E>,
    ) -> Result<(Expanded, bool), E> {
        let mut called = false;
        let layer = layer.traverse(|term| {
            let (term, beneath) = child(term)?;
            called |= beneath;
            Ok(term)
        })?;
        self.built(1);
        let layer = if called {
            kept(layer)
        } else {
            Expanded::layer(layer)
        };
        Ok((layer, called))
    }

    fn reference(&self, store: &Option<String>, entity: &str) -> Expanded {
        self.built(1);
        Expanded::new(ExpandedF::Ref {
            store: store.clone(),
            entity: entity.to_owned(),
        })
    }

    /// A call of the term, which stands at `level` of the nesting, or the
    /// finding that takes its place. Its fit and its gas are decided before
    /// any of it is built.
    fn called(
        &self,
        definition: &Hash,
        args: &[Argument<Term>],
        level: usize,
    ) -> Result<Expanded, Unexpanded> {
        let Some(body) = self.bodies.get(definition) else {
            return Err(Unexpanded::Undefined(definition.clone()));
        };
        if let Err(unfit) = fit(body.sorts(), args) {
            return Err(Unexpanded::Unfit(definition.clone(), unfit));
        }
        let priced = self.gas.borrow_mut().call(definition, args);
        // A call whose plain expansion reaches a callee that the bodies do not
        // hold has no gas yet: a body that arrives adds its nodes. So the
        // call does not expand, and its leaf names the missing body.
        if let Some(missing) = priced.missing {
            return Err(Unexpanded::Undefined(missing));
        }
        if priced.gas > self.limit {
            return Err(Unexpanded::TooLarge(definition.clone(), priced.gas));
        }
        let pending: Vec<Argument<Pending>> = args
            .iter()
            .map(|arg| match arg {
                Argument::Term(term) => Argument::Term(Pending::Stored(term)),
                Argument::Number(number) => Argument::Number(*number),
                Argument::At(at) => Argument::At(*at),
                Argument::Span(span) => Argument::Span(*span),
                Argument::Entity(entity) => Argument::Entity(entity.clone()),
            })
            .collect();
        self.fitted(body, &pending, level + 1)
    }

    /// The body with `args`, which fit it, in place of its parameters, its
    /// root at `level` of the nesting, or the finding of a value that a
    /// field's smart constructor refuses or of a nesting deeper than
    /// [`DEPTH`].
    ///
    /// A call inside a body is not compared with the limit: its plain
    /// expansion is a part of the plain expansion of the call of the term
    /// that reached it, whose gas was compared, so its gas is at most that
    /// call's.
    fn fitted(
        &self,
        body: &Body,
        args: &[Argument<Pending>],
        level: usize,
    ) -> Result<Expanded, Unexpanded> {
        self.fill(body.draft(), args, level)
            .map_err(|refusal| match refusal {
                Refusal::Unfit(unfit) => Unexpanded::Unfit(body.hash().clone(), unfit),
                Refusal::Deep => Unexpanded::TooDeep(body.hash().clone()),
            })
    }

    /// `draft` with each parameter replaced by its argument, its root at
    /// `level` of the nesting. A parameter takes the level of its place, and
    /// a call is one level above its body.
    fn fill(
        &self,
        draft: &Draft,
        args: &[Argument<Pending>],
        level: usize,
    ) -> Result<Expanded, Refusal> {
        if level > DEPTH {
            return Err(Refusal::Deep);
        }
        match draft.out() {
            BodyF::Kernel(layer) => {
                let layer = layer.traverse(|child| self.fill(child, args, level + 1))?;
                let layer = layer.map_fields(&mut Fill(args))?;
                // A layer that its smart constructor refuses is not built:
                // the leaf of the call takes the place of the call.
                let layer = admit(layer).map_err(|refused| Unfit::Bound(refused.0))?;
                let layer = kept(layer);
                self.built(1);
                Ok(layer)
            }
            BodyF::Ref { todo } => {
                self.built(1);
                Ok(Expanded::new(ExpandedF::Ref {
                    store: None,
                    entity: Fill(args).entity(*todo)?,
                }))
            }
            BodyF::Arg(param) => Ok(match Fill(args).term(*param)? {
                Pending::Stored(term) => self.argument(term, level)?.0,
                Pending::Drafted { draft, args } => self.fill(draft, args, level)?,
            }),
            BodyF::Call {
                definition,
                args: inner,
            } => self.inner(definition, inner, args, level),
        }
    }

    /// A call inside a body. The callee is looked up, and the count and the
    /// sorts of its arguments checked, before any of its arguments is read;
    /// the values are checked before its body is filled, and its term
    /// arguments wait until the body reads them.
    ///
    /// A body that names no body, or that calls a body with a wrong count or
    /// sort, is a leaf: its text alone decides it. A value that a sort or a
    /// smart constructor refuses depends on the arguments of the call of the
    /// term, so it makes that call `Unfit`, as the plain substitution of
    /// that call is refused. So no normal form can drop such a refusal.
    fn inner(
        &self,
        definition: &Hash,
        inner: &[Argument<Draft, Holed>],
        args: &[Argument<Pending>],
        level: usize,
    ) -> Result<Expanded, Refusal> {
        let Some(callee) = self.bodies.get(definition) else {
            return Ok(self.leaf(Unexpanded::Undefined(definition.clone())));
        };
        if let Err(unfit) = sorted(callee.sorts(), inner) {
            return Ok(self.leaf(Unexpanded::Unfit(definition.clone(), unfit)));
        }
        let filled = inner
            .iter()
            .map(|arg| {
                let mut fill = Fill(args);
                Ok(match arg {
                    Argument::Term(draft) => Argument::Term(Pending::Drafted { draft, args }),
                    Argument::Number(number) => Argument::Number(fill.number(*number)?),
                    Argument::At(at) => Argument::At(fill.at(*at)?),
                    Argument::Span(span) => Argument::Span(fill.span(*span)?),
                    Argument::Entity(entity) => Argument::Entity(fill.entity(*entity)?),
                })
            })
            .collect::<Result<Vec<_>, Unfit>>()?;
        fit(callee.sorts(), &filled)?;
        self.fill(callee.draft(), &filled, level + 1)
    }
}

/// Why a call of the term does not fill its body: an argument or a value
/// that does not fit, or a nesting deeper than [`DEPTH`].
enum Refusal {
    Unfit(Unfit),
    Deep,
}

impl From<Unfit> for Refusal {
    fn from(unfit: Unfit) -> Refusal {
        Refusal::Unfit(unfit)
    }
}

/// A nesting deeper than [`DEPTH`].
struct Deep;

impl From<Deep> for Refusal {
    fn from(Deep: Deep) -> Refusal {
        Refusal::Deep
    }
}

/// A layer whose children are expanded, in the normal form that
/// `mk_piecewise` keeps, except a `Piecewise` with a finding in a piece: it
/// is kept as it was built, so that the normal form, which drops the pieces
/// of a nested schedule that are never in force, drops no finding. The link
/// reads a nested schedule as any schedule.
fn kept(layer: KernelF<Expanded>) -> Expanded {
    if let KernelF::Piecewise(schedule) = &layer {
        if schedule.pieces().any(|piece| piece.finding().is_some()) {
            return Expanded::layer(layer);
        }
    }
    rebuilt(layer)
}

/// Each field of a body filled from the arguments of a call, which fit the
/// body: the fit was decided before the fill. An argument of another kind
/// than its parameter's is [`Unfit::Sort`].
struct Fill<'s, 'a>(&'s [Argument<Pending<'a>>]);

impl<'s, 'a> Fill<'s, 'a> {
    fn get(&self, param: Param, sort: Sort) -> Result<&'s Argument<Pending<'a>>, Unfit> {
        self.0
            .get(usize::from(param.0))
            .ok_or(unsorted(param, sort))
    }

    fn term(&self, param: Param) -> Result<Pending<'a>, Unfit> {
        match self.get(param, Sort::Term)? {
            Argument::Term(term) => Ok(*term),
            Argument::Number(_) | Argument::At(_) | Argument::Span(_) | Argument::Entity(_) => {
                Err(unsorted(param, Sort::Term))
            }
        }
    }

    fn value(&self, param: Param, sort: Sort) -> Result<f64, Unfit> {
        match self.get(param, sort)? {
            Argument::Number(number) => Ok(*number),
            Argument::Term(_) | Argument::At(_) | Argument::Span(_) | Argument::Entity(_) => {
                Err(unsorted(param, sort))
            }
        }
    }
}

fn unsorted(param: Param, sort: Sort) -> Unfit {
    Unfit::Sort {
        index: usize::from(param.0),
        sort,
    }
}

impl FieldsMap<Holed, Given> for Fill<'_, '_> {
    type Error = Unfit;

    fn number(&mut self, number: Number) -> Result<f64, Unfit> {
        match number {
            Number::Lit(number) => Ok(number),
            Number::Unit(param) => self.value(param, Sort::Unit),
            Number::Real(param) => self.value(param, Sort::Real),
        }
    }

    fn at(&mut self, at: At) -> Result<Instant, Unfit> {
        match at {
            At::Lit(at) => Ok(at),
            At::Arg(param) => match self.get(param, Sort::Instant)? {
                Argument::At(at) => Ok(*at),
                Argument::Term(_)
                | Argument::Number(_)
                | Argument::Span(_)
                | Argument::Entity(_) => Err(unsorted(param, Sort::Instant)),
            },
        }
    }

    fn span(&mut self, span: Span) -> Result<Delta, Unfit> {
        match span {
            Span::Lit(span) => Ok(span),
            Span::Arg(param) => match self.get(param, Sort::Span)? {
                Argument::Span(span) => Ok(*span),
                Argument::Term(_) | Argument::Number(_) | Argument::At(_) | Argument::Entity(_) => {
                    Err(unsorted(param, Sort::Span))
                }
            },
        }
    }

    fn entity(&mut self, param: Param) -> Result<String, Unfit> {
        match self.get(param, Sort::Entity)? {
            Argument::Entity(entity) => Ok(entity.clone()),
            Argument::Term(_) | Argument::Number(_) | Argument::At(_) | Argument::Span(_) => {
                Err(unsorted(param, Sort::Entity))
            }
        }
    }

    /// The knots of a filled `Piecewise`, whose order the smart constructor
    /// of the layer checks next.
    fn schedule<A>(&mut self, head: A, knots: Vec<(Instant, A)>) -> Result<Schedule<A>, Unfit> {
        Ok(Schedule::unchecked(head, knots))
    }
}
