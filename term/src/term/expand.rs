//! `expand`: each call of a term replaced by its body, with its arguments in
//! place of the body's parameters (`docs/design-kernel-definitions.md`,
//! section 3). The meaning of a term with calls is the link of its
//! expansion, and the substitution law (law 100) judges `expand`.

use std::collections::BTreeMap;
use std::convert::Infallible;

use prodrome_data::event::{Hash, TodoId};

use super::fields_map::FieldsMap;
use super::fix::infallible;
use super::gas::{fits, Gas};
use super::scalars::{At, Holed, Number, Param, Span};
use super::{
    Argument, Body, BodyF, Draft, Expanded, ExpandedF, Given, Sort, Stage, Term, TermF, Unexpanded,
    Unfit,
};
use crate::fpl::{admit_instant, admit_span, made, rebuilt, Delta, Instant};
use crate::schedule::Schedule;

/// The default limit of the gas of one call: 49,150 nodes
/// (`docs/design-kernel-definitions.md`, section 3, "Where the limit
/// lives").
pub const LIMIT: u128 = 49_150;

/// A set of bodies, each under its own hash, so that a hash names one body.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bodies(BTreeMap<Hash, Body>);

impl Bodies {
    /// The empty set: every call is `Undefined`.
    #[must_use]
    pub const fn new() -> Bodies {
        Bodies(BTreeMap::new())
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
/// A call does not expand where `bodies` does not hold its body
/// ([`Unexpanded::Undefined`]), where its arguments do not fit the body or
/// a field's bound ([`Unexpanded::Unfit`]), or where its gas is more than
/// `limit` ([`Unexpanded::TooLarge`]). A leaf with the finding takes its
/// place.
///
/// Law 100.
#[must_use]
pub fn expand(term: &Term, bodies: &Bodies, limit: u128) -> Expanded {
    let mut expansion = Expansion {
        bodies,
        limit,
        gas: Gas::new(bodies),
    };
    expansion.term(term).0
}

/// A call of the body `definition` with `args`, at a writer's edge: it
/// expands the call once under `bodies` and no limit, and refuses the call
/// where the expansion holds a finding.
///
/// # Errors
///
/// Returns the first finding of the expansion, in declaration order: a body
/// that `bodies` does not hold, or arguments of a wrong count, sort or
/// value, or a value that a field's smart constructor refuses.
pub fn mk_call(
    bodies: &Bodies,
    definition: Hash,
    args: Vec<Argument<Term>>,
) -> Result<Term, Unexpanded> {
    let call = Term::new(TermF::Call { definition, args });
    match expand(&call, bodies, u128::MAX).finding() {
        Some(finding) => Err(finding),
        None => Ok(call),
    }
}

/// One expansion: the bodies, the limit, and the gas fold, which prices each
/// body once.
struct Expansion<'b> {
    bodies: &'b Bodies,
    limit: u128,
    gas: Gas<'b>,
}

fn leaf(finding: Unexpanded) -> Expanded {
    Expanded::new(ExpandedF::Unexpanded(finding))
}

impl Expansion<'_> {
    /// The expansion of `term`, and whether a call stood beneath it.
    fn term(&mut self, term: &Term) -> (Expanded, bool) {
        match term.out() {
            TermF::Kernel(layer) => {
                let mut called = false;
                let layer = layer.map(|child| {
                    let (child, beneath) = self.term(child);
                    called |= beneath;
                    child
                });
                let layer = if called {
                    rebuilt(layer)
                } else {
                    Expanded::layer(layer)
                };
                (layer, called)
            }
            TermF::Ref { store, entity } => (
                Expanded::new(ExpandedF::Ref {
                    store: store.clone(),
                    entity: entity.clone(),
                }),
                false,
            ),
            TermF::Call { definition, args } => (self.call(definition, args), true),
        }
    }

    /// A call of the term: its gas is compared with the limit before any of
    /// it expands.
    fn call(&mut self, definition: &Hash, args: &[Argument<Term>]) -> Expanded {
        let bodies = self.bodies;
        let Some(body) = bodies.get(definition) else {
            return leaf(Unexpanded::Undefined(definition.clone()));
        };
        if fits(body.sorts(), args) {
            let cost = self.gas.call(definition, args);
            if cost > self.limit {
                return leaf(Unexpanded::TooLarge(definition.clone(), cost));
            }
        }
        let args = args
            .iter()
            .map(|arg| infallible(arg.traverse(|term| Ok::<_, Infallible>(self.term(term).0))))
            .collect();
        Filler { bodies }.call(body, args)
    }
}

/// The filling of bodies with arguments that are expanded already.
///
/// A call inside a body is not compared with the limit: its plain expansion
/// is a part of the plain expansion of the call of the term that reached
/// it, whose gas was compared, so its gas is at most that call's.
#[derive(Clone, Copy)]
struct Filler<'b> {
    bodies: &'b Bodies,
}

impl Filler<'_> {
    /// The body with `args` in place of its parameters, or the leaf of the
    /// call's finding.
    fn call(self, body: &Body, args: Vec<Argument<Expanded>>) -> Expanded {
        let parameters = body.sorts().len();
        if parameters != args.len() {
            return leaf(Unexpanded::Unfit(
                body.hash().clone(),
                Unfit::Count {
                    parameters,
                    arguments: args.len(),
                },
            ));
        }
        match self.fill(body.draft(), &args) {
            Ok(expanded) => expanded,
            Err(unfit) => leaf(Unexpanded::Unfit(body.hash().clone(), unfit)),
        }
    }

    /// `draft` with each parameter replaced by its argument.
    fn fill(self, draft: &Draft, args: &[Argument<Expanded>]) -> Result<Expanded, Unfit> {
        match draft.out() {
            BodyF::Kernel(layer) => {
                let layer = layer.traverse(|child| self.fill(child, args))?;
                let layer = layer.map_fields(&mut Fill(args))?;
                made(layer).map_err(|refused| Unfit::Bound(refused.0))
            }
            BodyF::Ref { todo } => Ok(Expanded::new(ExpandedF::Ref {
                store: None,
                entity: Fill(args).entity(*todo)?,
            })),
            BodyF::Arg(param) => Fill(args).term(*param),
            BodyF::Call {
                definition,
                args: inner,
            } => {
                let inner = inner
                    .iter()
                    .map(|arg| self.argument(arg, args))
                    .collect::<Result<_, _>>()?;
                Ok(match self.bodies.get(definition) {
                    Some(callee) => self.call(callee, inner),
                    None => leaf(Unexpanded::Undefined(definition.clone())),
                })
            }
        }
    }

    /// An argument of a call inside a body, with the body's parameters
    /// filled.
    fn argument(
        self,
        arg: &Argument<Draft, Holed>,
        args: &[Argument<Expanded>],
    ) -> Result<Argument<Expanded>, Unfit> {
        let mut fill = Fill(args);
        Ok(match arg {
            Argument::Term(term) => Argument::Term(self.fill(term, args)?),
            Argument::Number(number) => Argument::Number(fill.number(*number)?),
            Argument::At(at) => Argument::At(fill.at(*at)?),
            Argument::Span(span) => Argument::Span(fill.span(*span)?),
            Argument::Entity(entity) => Argument::Entity(fill.entity(*entity)?),
        })
    }
}

/// Each field of a body filled from the arguments of a call. An argument
/// of the wrong kind is [`Unfit::Sort`], and a value that its sort refuses
/// is [`Unfit::Value`].
struct Fill<'a>(&'a [Argument<Expanded>]);

impl<'a> Fill<'a> {
    fn get(&self, param: Param, sort: Sort) -> Result<&'a Argument<Expanded>, Unfit> {
        self.0.get(usize::from(param.0)).ok_or(Unfit::Sort {
            index: usize::from(param.0),
            sort,
        })
    }

    fn term(&self, param: Param) -> Result<Expanded, Unfit> {
        match self.get(param, Sort::Term)? {
            Argument::Term(term) => Ok(term.clone()),
            Argument::Number(_) | Argument::At(_) | Argument::Span(_) | Argument::Entity(_) => {
                Err(unsorted(param, Sort::Term))
            }
        }
    }

    /// The number of the parameter, where `admit` admits it.
    fn value(
        &self,
        param: Param,
        sort: Sort,
        admit: impl FnOnce(f64) -> Result<f64, String>,
    ) -> Result<f64, Unfit> {
        match self.get(param, sort)? {
            Argument::Number(number) => admit(*number).map_err(|why| Unfit::Value {
                index: usize::from(param.0),
                why,
            }),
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

fn refused(param: Param) -> impl FnOnce(crate::fpl::FplError) -> Unfit {
    move |refused| Unfit::Value {
        index: usize::from(param.0),
        why: refused.0,
    }
}

impl FieldsMap<Holed, Given> for Fill<'_> {
    type Error = Unfit;

    fn number(&mut self, number: Number) -> Result<f64, Unfit> {
        match number {
            Number::Lit(number) => Ok(number),
            Number::Unit(param) => self.value(param, Sort::Unit, |number| {
                if (0.0..=1.0).contains(&number) {
                    Ok(number)
                } else {
                    Err(format!("a unit must be in [0, 1], got {number}"))
                }
            }),
            Number::Real(param) => self.value(param, Sort::Real, |number| {
                if number.is_finite() {
                    Ok(number)
                } else {
                    Err(format!("a real must be finite, got {number}"))
                }
            }),
        }
    }

    fn at(&mut self, at: At) -> Result<Instant, Unfit> {
        match at {
            At::Lit(at) => Ok(at),
            At::Arg(param) => match self.get(param, Sort::Instant)? {
                Argument::At(at) => admit_instant("an instant", *at).map_err(refused(param)),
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
                Argument::Span(span) => admit_span("a span", *span).map_err(refused(param)),
                Argument::Term(_) | Argument::Number(_) | Argument::At(_) | Argument::Entity(_) => {
                    Err(unsorted(param, Sort::Span))
                }
            },
        }
    }

    fn entity(&mut self, param: Param) -> Result<String, Unfit> {
        match self.get(param, Sort::Entity)? {
            Argument::Entity(entity) => TodoId::new(entity.as_str())
                .map(|_| entity.clone())
                .map_err(|refused| Unfit::Value {
                    index: usize::from(param.0),
                    why: refused.to_string(),
                }),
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
