# The plan model and the literature

This page compares the planning model of the `fpl` crate with four fields
of the literature. Use it before you claim that the model is new.

The model, in short (`SPEC.md` section 7.6). A *situation* is a fact with a
level in [0, 1]. A tree of power means combines situations: a power mean
with exponent -4 reads "all of", and an exponent of 0 reads "most of". An
*action* has *moves*. A move says "if the action is done, it holds situation
`s` at level `x` or above, with likelihood `p`". The *link reading* gives
the level that the situation has with the action only partly done, from a
judged level `B` and the action's fulfillment at that judgment. In the link
reading, `D` is the level of the situation with the action fully done, `f` is
the action's fulfillment, and `phi` is the fulfillment at the judgment. The
value of a plan is the weighted power mean, with exponent 0.5 by default, of
seven readings of the root: now, and 1, 2, 4, 8, 16 and 32 days after now. The
reading `d` days after now weighs `0.1^(d/32)`. The
*price* of an action is the value of the plan divided by the expected value
with the action done now. A *gap* is a situation whose rise adds much value
and that no open action claims. The *pull* of a situation is the value of the
plan with the situation raised by a step, divided by the value of the plan.

How I read the sources. I opened each source below for this page. Where a
source is paywalled, I name what I could read. I did not read the book of
Keeney and Raiffa in full. I did not open Keeney's *Value-Focused Thinking*
(Harvard University Press, 1992), so this page says nothing about it.

## 1. Multi-attribute value and utility theory

- Keeney and Raiffa, *Decisions with Multiple Objectives* (Cambridge
  University Press, 1993 edition of the 1976 book),
  <https://doi.org/10.1017/CBO9781139174084>. I read only the publisher's
  description, which is paywalled.
- Lecture slides that follow the book (Purdue University, module 7),
  <https://engineering.purdue.edu/DELP/education/decision_making_slides/Module_07___Multi_attribute_Utility_Theory.pdf>.
  I read the parts on independence and on the additive form. They give the independence conditions and the
  additive form `u(y, z) = k_Y u_Y(y) + k_Z u_Z(z)` and the form with a
  product term.

The field builds one utility from several objectives. A decision maker states
preferences. Independence conditions on those preferences then justify a
form: a weighted sum, or a sum with product terms.

Same: a tree of objectives with weights; a single number at the root; an
action is ranked by the change that it makes at the root.
Different: the weighted sum lets a high value make up for a low one, and
"all of" does not. The additive form needs the independence conditions. The
model gives no such condition and no elicitation method. It sets the
exponent and the offsets by hand, so the form is a modelling choice and
not a result of the theory.

## 2. Goal models in software engineering

- van Lamsweerde, "Goal-oriented requirements engineering: a guided tour",
  RE 2001, <https://webperso.info.ucl.ac.be/~avl/files/RE01.pdf>. I read the
  passages on KAOS, AND and OR refinement, and soft goals.
- Giorgini, Mylopoulos, Nicchiarelli and Sebastiani, "Reasoning with goal
  models", ER 2002 (technical report DIT-02-0043),
  <https://iris.unitn.it/retrieve/3f7a1341-1641-451e-8bf5-d43b3645f368/43.pdf>.
- Letier and van Lamsweerde, "Reasoning about partial goal satisfaction for
  requirements and design engineering", FSE 2004,
  <https://webperso.info.ucl.ac.be/~avl/files/avl-FSE04.pdf>.
- Horkoff and Yu, "Analyzing goal models: different approaches and how to
  choose among them", SAC 2011, <https://www.cs.utoronto.ca/~jenhork/Papers/SAC11_RE.pdf>.
  A survey that covers i*. I read it for the survey, not for i* itself.

A goal model is a graph of goals. A goal is refined by AND or OR into
subgoals, and a contribution link ("+", "-", "++", "--") says that one goal
helps or harms another. The quantitative variants propagate a degree of
satisfaction up the graph. Giorgini et al. read a degree as a probability: AND
is the product, OR is `p1 + p2 - p1 p2`, and a link with weight `w` gives
`Sat(G1) >= x * w` when `Sat(G2) >= x`. Letier and van Lamsweerde replace the
subjective degree by a probabilistic quality variable and write each parent as
an equation over its subgoals.

Same: a tree or graph of goals, a degree of satisfaction in [0, 1], and an
alternative that is compared by the degree at the root. A contribution link
with weight `w` is close to a move: both give a lower bound on the parent.
Different: (a) the model holds a deadline, a missed level and a horizon in
days. KAOS goals have temporal formulas, but the quantitative propagation
that I read (Giorgini et al., Letier and van Lamsweerde) is
time-independent. (b) A link here depends on a judged level `B` and on how far the
action is done. A contribution link has a fixed weight. (c) The model
ranks actions and reports gaps. I found no analysis question of the kind "which fact
needs an action that nobody wrote" in the survey.

## 3. Influence diagrams and Bayesian decision networks

- Howard and Matheson, "Influence diagrams", *Decision Analysis* 2(3), 2005,
  127-143, <https://doi.org/10.1287/deca.1050.0020>. I read the abstract and
  the passages on information states, decision nodes and the value of
  clairvoyance, in a copy of the journal article.
- Boutilier, Dean and Hanks, "Decision-theoretic planning: structural
  assumptions and computational leverage", JAIR 11, 1999, 1-94,
  <https://arxiv.org/abs/1105.5460>. I read the abstract and the passages on
  value functions, observations and partial satisfaction of goals.

An influence diagram has chance, decision and value nodes. Arcs into a
decision node give the information that the decision maker has when deciding.
The diagram gives the probabilities of the states, and a solver computes the
best policy.

Same: a value node at the root, and a probability that an action's effect
holds. The per-action draw of the model (one draw for all moves of an
action) is a chance node with one outcome per nested world, which an
influence diagram expresses directly.
Different: the model has no probability over the state of a situation. A
level is a degree of fulfillment and not an uncertain variable, and it has
no information arc, no observation and no policy. A plan is a fixed day for
each action. The reverse: the model holds a deadline, a partial fulfillment of an
action, and a per-situation "what if this rose". A diagram could model each
of them with more nodes. I did not check how.

## 4. Planning with value of information and expected gain

- Boutilier, Dean and Hanks (above), for decision-theoretic planning and
  for partial satisfaction of goals in planning (they cite the multi-attribute
  utility planners of Haddawy and Hanks).
- Howard and Matheson (above), section 15.1, "The value of clairvoyance".
  I saw the heading and the key words, and I did not follow the method.
- Krause and Guestrin, "Near-optimal nonmyopic value of information in
  graphical models", UAI 2005, arXiv:1207.1394 (posted 2012),
  <https://arxiv.org/abs/1207.1394>. I read the abstract, the introduction
  and the section on submodularity. It ranks observations by
  their marginal increase of a value, and it proves that the greedy choice is
  within `1 - 1/e` of the best set when the value is submodular.

Decision-theoretic planning chooses actions of high expected utility. The
value of information is the gain in expected value from a possible
observation. A greedy rule picks the item of greatest marginal gain.

Same: the price is a marginal gain in a ratio form. The expected value over
the worlds of one action is a plain expectation. Ranking by marginal gain is
the greedy rule of Krause and Guestrin.
Different: the model prices actions and never observations, so it has no value
of information. It does not claim that its value is submodular, and the
greedy guarantee does not carry over. I have not checked it.

## What may be new here, if anything

Most of the model is a known method under another name: a value tree with
power means is multi-attribute value theory with a different aggregator; the
price is a ratio of expected values; and the moves are lower bounds on a
parent, as in the goal models above. I found two candidate differences. Each
is a claim that a test on generated data can check or refute.

1. **The link reading generalizes the "OR" of the probabilistic goal model.**
   With `B = 0` and `phi = 0`, the level of `n` links is
   `1 - prod(1 - D_i f_i)`. This is the rule `p1 + p2 - p1 p2` that Giorgini et al. use for OR, applied to
   the terms `f_i * D_i`. The claim: the link reading with a judged level
   `B > 0` and `phi > 0` is not expressible by a fixed weight on the same
   links. A test can fit the best fixed weights to generated judgments, and
   show that the error is above 0.
2. **A gap ranks situations, and a price ranks actions, and the two orders
   differ.** The claim: on generated trees with a random set of actions,
   the order of the situations by pull is not the order given by the least
   price of the actions that move them. A test can compute both and report
   how often they differ. If they agree on all generated trees, the gap is
   a restatement of the price.

I found no difference in the weighted mean, the nested worlds or the ratio
price.
