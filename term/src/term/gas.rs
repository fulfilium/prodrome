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
//!
//! Beside the count, the fold finds the first callee in declaration order
//! that the plain expansion reaches and that the bodies do not hold. The
//! gas of a call that reaches one is not defined, because the body that
//! arrives later adds its nodes, so `expand` does not expand such a call.

use std::collections::BTreeMap;

use prodrome_data::event::Hash;

use prodrome_data::topo::components;

use super::body::BodyF;
use super::expand::Bodies;
use super::fit::sorted;
use super::{Argument, Body, Term, TermF};

/// The gas of `term` under `bodies`. Law 101: it equals the number of nodes
/// of the plain expansion of `term`.
#[must_use]
pub fn gas(term: &Term, bodies: &Bodies) -> u128 {
    Gas::new(bodies).term(term).gas
}

/// The gas of a body as an affine function of the gas of its arguments:
/// `constant + Σ coefficients[i]·cᵢ`. A parameter of a sort other than
/// `term` has the coefficient 0. `missing` is the first callee that the
/// body's own plain expansion reaches and that the bodies do not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Affine {
    constant: u128,
    coefficients: Vec<u128>,
    missing: Option<Hash>,
}

/// The gas of a term or of a call, and the first callee that its plain
/// expansion reaches and that the bodies do not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Priced {
    pub(crate) gas: u128,
    pub(crate) missing: Option<Hash>,
}

impl Affine {
    fn constant(constant: u128) -> Affine {
        Affine {
            constant,
            coefficients: Vec::new(),
            missing: None,
        }
    }

    /// `self + other`.
    fn plus(mut self, other: &Affine) -> Affine {
        if self.missing.is_none() {
            self.missing.clone_from(&other.missing);
        }
        self.constant = self.constant.saturating_add(other.constant);
        if self.coefficients.len() < other.coefficients.len() {
            self.coefficients.resize(other.coefficients.len(), 0);
        }
        for (mine, theirs) in self.coefficients.iter_mut().zip(&other.coefficients) {
            *mine = mine.saturating_add(*theirs);
        }
        self
    }

    /// `factor · self`. A part that the plain expansion holds no copy of
    /// reaches no callee.
    fn times(&self, factor: u128) -> Affine {
        Affine {
            constant: self.constant.saturating_mul(factor),
            coefficients: self
                .coefficients
                .iter()
                .map(|n| n.saturating_mul(factor))
                .collect(),
            missing: if factor == 0 {
                None
            } else {
                self.missing.clone()
            },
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
    terms: BTreeMap<*const Term, Priced>,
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
    fn term(&mut self, term: &Term) -> Priced {
        let address: *const Term = term;
        if let Some(priced) = self.terms.get(&address) {
            return priced.clone();
        }
        let priced = match term.out() {
            TermF::Kernel(layer) => layer.children().into_iter().fold(
                Priced {
                    gas: 1,
                    missing: None,
                },
                |sum, child| {
                    let child = self.term(child);
                    Priced {
                        gas: sum.gas.saturating_add(child.gas),
                        missing: sum.missing.or(child.missing),
                    }
                },
            ),
            TermF::Ref { .. } => Priced {
                gas: 1,
                missing: None,
            },
            TermF::Call { definition, args } => self.call(definition, args),
        };
        self.terms.insert(address, priced.clone());
        priced
    }

    /// The gas of the call of `definition` with `args`. A call whose body is
    /// not held reaches its own callee; a call that does not fit is one leaf
    /// and reaches nothing of what it holds.
    pub(crate) fn call(&mut self, definition: &Hash, args: &[Argument<Term>]) -> Priced {
        let bodies = self.bodies;
        let Some(body) = bodies.get(definition) else {
            return Priced {
                gas: 1,
                missing: Some(definition.clone()),
            };
        };
        if sorted(body.sorts(), args).is_err() {
            return Priced {
                gas: 1,
                missing: None,
            };
        }
        let priced: Vec<Priced> = args
            .iter()
            .map(|arg| match arg {
                Argument::Term(term) => self.term(term),
                Argument::Number(_) | Argument::At(_) | Argument::Span(_) | Argument::Entity(_) => {
                    Priced {
                        gas: 0,
                        missing: None,
                    }
                }
            })
            .collect();
        let affine = self.body(body);
        let costs: Vec<u128> = priced.iter().map(|arg| arg.gas).collect();
        // The first missing callee in declaration order: the body's own, then
        // each argument that the plain expansion holds a copy of.
        let missing = affine.missing.clone().or_else(|| {
            priced
                .iter()
                .zip(affine.coefficients.iter().chain(std::iter::repeat(&0)))
                .find_map(|(arg, count)| (*count > 0).then(|| arg.missing.clone()).flatten())
        });
        Priced {
            gas: affine.at(&costs),
            missing,
        }
    }

    /// The affine function of `body`, priced once. The bodies that it calls,
    /// body within body, are priced first, from the bottom up, in the order
    /// of [`components`]: so the price of a call in a body reads the price
    /// of its callee, which is priced already, and a chain of calls of any
    /// length costs no depth of the call stack. A body cannot hold its own
    /// hash, so the calls form no cycle, and each component is one body.
    fn body(&mut self, body: &Body) -> Affine {
        if let Some(affine) = self.priced.get(body.hash()) {
            return affine.clone();
        }
        let bodies = self.bodies;
        let below = components([body.hash().clone()], |hash| {
            if self.priced.contains_key(hash) {
                Vec::new()
            } else {
                bodies.get(hash).map(callees).unwrap_or_default()
            }
        });
        for hash in below.into_iter().flatten() {
            if let Some(callee) = bodies.get(&hash) {
                if callee.hash() != body.hash() {
                    self.price(callee);
                }
            }
        }
        self.price(body)
    }

    /// The affine function of `body`, whose callees are priced.
    fn price(&mut self, body: &Body) -> Affine {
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
                    missing: None,
                }
            }
            BodyF::Call { definition, args } => {
                let bodies = self.bodies;
                let Some(callee) = bodies.get(&definition) else {
                    return Affine {
                        missing: Some(definition),
                        ..Affine::constant(1)
                    };
                };
                if sorted(callee.sorts(), &args).is_err() {
                    return Affine::constant(1);
                }
                let callee = self.body(callee);
                // The callee's constant, and each term argument times its
                // parameter's count.
                args.iter().zip(&callee.coefficients).fold(
                    Affine {
                        missing: callee.missing.clone(),
                        ..Affine::constant(callee.constant)
                    },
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

/// The hash of each body that `body` calls, in declaration order.
fn callees(body: &Body) -> Vec<Hash> {
    let mut callees = Vec::new();
    body.draft().cata(|layer| {
        if let BodyF::Call { definition, .. } = layer {
            callees.push(definition);
        }
    });
    callees
}
