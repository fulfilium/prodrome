//! The standing of a todo at one instant, as `docs/design-loops-heal.md`
//! defines it in section 1.2: the walk of each node, the standing that the
//! walk decides, and the evaluation of SPEC §7 with one more rule for a
//! reference.
//!
//! The functions read one instant and hold no interval. The core's tests
//! use them as the definition that a schedule of standings must equal, so
//! the module is public only where the feature `oracle` is on.

use prodrome_term::term::{Expanded, ExpandedF, Unexpanded};

use crate::fpl::{eval_layer, Env, Instant};
use crate::node::{Node, Prodrome};
use crate::stores::Stores;
use crate::unknown::Unknown;
use crate::walk::{self, returns};

/// What a todo reads at one instant. A node on a loop reads `OnLoop`, before
/// all else. Otherwise a node whose walk meets a node that the set does not
/// hold, or a call that did not expand, is `Unknown`, with those nodes and
/// calls, and its row does not link. Otherwise the node reads its value, a
/// number or `∅`.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing {
    OnLoop,
    Unknown(Unknown),
    Value(Option<f64>),
}

/// A claim of the note's section 1 that an evaluation found false. Sections
/// 1.2 and 1.3 prove that neither occurs. [`standing`] returns one in place
/// of a value that the definition does not give, or of an evaluation that
/// does not end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Contradiction {
    /// The evaluation read a node that the set does not hold, although the
    /// walk met none ("The walk and the evaluation agree").
    Unknown(Node),
    /// The evaluation read a call that did not expand, although the walk met
    /// none.
    Unexpanded(Unexpanded),
    /// A chain of calls of the evaluation came back to a node on it (section
    /// 1.3). The chain starts at the node whose standing was asked, and its
    /// last node is the node that repeats.
    Repeat(Vec<Node>),
}

/// The standing of `node` at `at`, in the set `set`.
///
/// # Errors
///
/// Returns the [`Contradiction`] that the evaluation finds, where the proofs
/// of sections 1.2 and 1.3 fail.
pub fn standing(set: &Stores, node: &Node, at: Instant) -> Result<Standing, Contradiction> {
    let Some((function, env)) = set.expanded(node) else {
        return Ok(Standing::Unknown(Unknown::node(node.clone())));
    };
    if returns(set, node, at) {
        return Ok(Standing::OnLoop);
    }
    let unknown = walk::met(set, function, &node.prodrome, at);
    if !unknown.is_empty() {
        return Ok(Standing::Unknown(unknown));
    }
    let mut chain = vec![node.clone()];
    let mut reader = Reader {
        set,
        home: node.prodrome.clone(),
        chain: &mut chain,
    };
    reader.eval(function, at, env).map(Standing::Value)
}

/// The leaf rule of the evaluation, for a term of a function of `home`. A
/// reference to a node `y`, read at the instant `s` that SPEC §7 gives,
/// reads `∅` where `y` is on a loop at `s`, and otherwise the evaluation of
/// `y`'s function at `s` in the environment of `y`'s prodrome. A `RefIn` to a
/// store or a key that the set does not hold reads `∅`.
struct Reader<'r> {
    set: &'r Stores,
    home: Prodrome,
    /// The nodes whose evaluations are in progress, from the first.
    chain: &'r mut Vec<Node>,
}

impl Reader<'_> {
    /// The evaluation of SPEC §7 of `term`, a term of a function of
    /// `self.home`, at `now` against `env`, with each reference read by
    /// [`Reader::read`].
    fn eval(
        &mut self,
        term: &Expanded,
        now: Instant,
        env: &Env,
    ) -> Result<Option<f64>, Contradiction> {
        match term.out() {
            ExpandedF::Kernel(layer) => {
                eval_layer(layer, now, env, &mut |child, at| self.eval(child, at, env))
            }
            ExpandedF::Ref { store, entity } => self.read(store.as_deref(), entity, now),
            ExpandedF::Unexpanded(finding) => Err(Contradiction::Unexpanded(finding.clone())),
        }
    }

    /// The value at `now` of the entity `entity`, of the store `store`
    /// (`None` for the term's own prodrome).
    fn read(
        &mut self,
        store: Option<&str>,
        entity: &str,
        now: Instant,
    ) -> Result<Option<f64>, Contradiction> {
        let Some(node) = self.set.target(&self.home, store, entity) else {
            return Ok(None);
        };
        let Some((function, env)) = self.set.expanded(&node) else {
            return Err(Contradiction::Unknown(node));
        };
        if returns(self.set, &node, now) {
            return Ok(None);
        }
        let repeats = self.chain.contains(&node);
        self.chain.push(node.clone());
        if repeats {
            return Err(Contradiction::Repeat(self.chain.clone()));
        }
        let mut reader = Reader {
            set: self.set,
            home: node.prodrome,
            chain: &mut *self.chain,
        };
        let value = reader.eval(function, now, env);
        self.chain.pop();
        value
    }
}
