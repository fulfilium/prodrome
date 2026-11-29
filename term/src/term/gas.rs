//! The gas of a term (`docs/design-kernel-definitions.md`, section 3, "What
//! it costs, and gas"): the number of nodes of its PLAIN expansion, which
//! replaces each call that fits its body with the body, its arguments in
//! place of its parameters, and applies no smart constructor. A call whose
//! body is not held, or whose arguments do not fit the body's count and
//! sorts, is one node: the leaf that marks it.
//!
//! The fold computes the gas without the expansion. The plain expansion of
//! a body `b` with term arguments of `c₁ … cₙ` nodes has
//! `cost(b)(c₁ … cₙ) = k_b + Σ nᵢ·cᵢ` nodes, where `k_b` counts the body's
//! own nodes and `nᵢ` the occurrences of parameter `i` in its plain
//! expansion. The pair is computed once for each body hash in one reading.
//! The arithmetic saturates at `u128::MAX`, and only a comparison with the
//! limit reads it.

use std::collections::BTreeMap;

use prodrome_data::event::Hash;

use super::body::BodyF;
use super::expand::Bodies;
use super::fit::sorted;
use super::{Argument, Body, Term, TermF};

/// The gas of `term` under `bodies`. Law 101: it equals the number of nodes
/// of the plain expansion of `term`.
#[must_use]
pub fn gas(term: &Term, bodies: &Bodies) -> u128 {
    Gas::new(bodies).term(term)
}

/// The gas of a body as an affine function of the gas of its arguments:
/// `constant + Σ coefficients[i]·cᵢ`. A parameter of a sort other than
/// `term` has the coefficient 0.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Affine {
    constant: u128,
    coefficients: Vec<u128>,
}

impl Affine {
    fn constant(constant: u128) -> Affine {
        Affine {
            constant,
            coefficients: Vec::new(),
        }
    }

    /// `self + other`.
    fn plus(mut self, other: &Affine) -> Affine {
        self.constant = self.constant.saturating_add(other.constant);
        if self.coefficients.len() < other.coefficients.len() {
            self.coefficients.resize(other.coefficients.len(), 0);
        }
        for (mine, theirs) in self.coefficients.iter_mut().zip(&other.coefficients) {
            *mine = mine.saturating_add(*theirs);
        }
        self
    }

    /// `factor · self`.
    fn times(&self, factor: u128) -> Affine {
        Affine {
            constant: self.constant.saturating_mul(factor),
            coefficients: self
                .coefficients
                .iter()
                .map(|n| n.saturating_mul(factor))
                .collect(),
        }
    }

    /// The function at the gas of each argument, `0` for a missing one.
    fn at(&self, costs: &[u128]) -> u128 {
        self.coefficients
            .iter()
            .zip(costs)
            .fold(self.constant, |sum, (n, c)| {
                sum.saturating_add(n.saturating_mul(*c))
            })
    }
}

/// The gas fold of one reading: the bodies it holds, the affine function of
/// each body that it has priced, and the gas of each subterm of the term
/// that it has priced, by the subterm's address. The term outlives the fold
/// and is not changed, so an address names one subterm, and each subterm is
/// priced once.
pub(crate) struct Gas<'b> {
    bodies: &'b Bodies,
    priced: BTreeMap<Hash, Affine>,
    terms: BTreeMap<*const Term, u128>,
}

impl<'b> Gas<'b> {
    pub(crate) fn new(bodies: &'b Bodies) -> Gas<'b> {
        Gas {
            bodies,
            priced: BTreeMap::new(),
            terms: BTreeMap::new(),
        }
    }

    /// The gas of `term`.
    pub(crate) fn term(&mut self, term: &Term) -> u128 {
        let address: *const Term = term;
        if let Some(gas) = self.terms.get(&address) {
            return *gas;
        }
        let gas = match term.out() {
            TermF::Kernel(layer) => layer
                .children()
                .into_iter()
                .fold(1u128, |sum, child| sum.saturating_add(self.term(child))),
            TermF::Ref { .. } => 1,
            TermF::Call { definition, args } => self.call(definition, args),
        };
        self.terms.insert(address, gas);
        gas
    }

    /// The gas of the call of `definition` with `args`.
    pub(crate) fn call(&mut self, definition: &Hash, args: &[Argument<Term>]) -> u128 {
        let bodies = self.bodies;
        let Some(body) = bodies.get(definition) else {
            return 1;
        };
        if sorted(body.sorts(), args).is_err() {
            return 1;
        }
        let costs: Vec<u128> = args
            .iter()
            .map(|arg| match arg {
                Argument::Term(term) => self.term(term),
                Argument::Number(_) | Argument::At(_) | Argument::Span(_) | Argument::Entity(_) => {
                    0
                }
            })
            .collect();
        self.body(body).at(&costs)
    }

    /// The affine function of `body`, priced once.
    fn body(&mut self, body: &Body) -> Affine {
        if let Some(affine) = self.priced.get(body.hash()) {
            return affine.clone();
        }
        let affine = body.draft().cata(|layer| self.layer(layer));
        self.priced.insert(body.hash().clone(), affine.clone());
        affine
    }

    /// One layer of a body, whose children are priced.
    fn layer(&mut self, layer: BodyF<Affine>) -> Affine {
        match layer {
            BodyF::Kernel(layer) => {
                let children = layer.children();
                children
                    .into_iter()
                    .fold(Affine::constant(1), |sum, child| sum.plus(child))
            }
            BodyF::Ref { .. } => Affine::constant(1),
            BodyF::Arg(param) => {
                let mut coefficients = vec![0; usize::from(param.0) + 1];
                coefficients[usize::from(param.0)] = 1;
                Affine {
                    constant: 0,
                    coefficients,
                }
            }
            BodyF::Call { definition, args } => {
                let bodies = self.bodies;
                let Some(callee) = bodies.get(&definition) else {
                    return Affine::constant(1);
                };
                if sorted(callee.sorts(), &args).is_err() {
                    return Affine::constant(1);
                }
                let callee = self.body(callee);
                // The callee's constant, and each term argument times its
                // parameter's count.
                args.iter().zip(&callee.coefficients).fold(
                    Affine::constant(callee.constant),
                    |sum, (arg, count)| match arg {
                        Argument::Term(arg) => sum.plus(&arg.times(*count)),
                        Argument::Number(_)
                        | Argument::At(_)
                        | Argument::Span(_)
                        | Argument::Entity(_) => sum,
                    },
                )
            }
        }
    }
}
