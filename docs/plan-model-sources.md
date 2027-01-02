# The plan model and the literature

This page compares the planning model of the `fpl` crate with four fields
of the literature. Use it before you claim that the model is new.

The model, in short (`SPEC.md` section 7.6). A *goal* has a level in [0, 1]. A
tree of power means combines goals: a power mean with exponent -4 reads "all
of", and an exponent of 0 reads "most of". An open todo has a *cost* `c` for a
goal: what it leaves of the goal while nobody did it, between 0 and 1. The
*fulfillment* `f` of a todo is 0 while it is open and 1 once it is done, or it
falls towards a deadline. The level of a goal is the product of `R`, which is
its level with its open work done, and of `c + (1 - c) f` for each of its todos. The
value of a plan is the weighted power mean, with exponent 0.5 by default, of
seven readings of the root: now, and 1, 2, 4, 8, 16 and 32 days after now. The
reading `d` days after now weighs `0.1^(d/32)`. The
*price* of a todo is the value of the plan divided by the value
with the todo done now. A *gap* is a goal whose rise adds much value
and that no open todo holds down. The *pull* of a goal is the value of the
plan with the goal raised by a step, divided by the value of the plan.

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

Same: a tree of objectives with weights; a single number at the root; a
todo is ranked by the change that it makes at the root.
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
alternative that is compared by the degree at the root. The product of the
costs is the AND of Giorgini et al. with weights: with `R = 1`, the level is
the product of `1 - (1 - c_i)(1 - f_i)`, where `1 - c_i` is the weight of the
todo `i`. A cost has a fixed weight, as a contribution link has.
Different: (a) the model holds a deadline, a missed level and a horizon in
days. KAOS goals have temporal formulas, but the quantitative propagation
that I read (Giorgini et al., Letier and van Lamsweerde) is
time-independent. (b) A goal has a level `R` with its open work done, and a new
reading of the goal corrects it. The propagation that I read gives a goal no
such part. (c) The model ranks todos and reports gaps. I found no analysis
question of the kind "which goal needs a todo that nobody wrote" in the survey.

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

Same: a value node at the root, and a choice of what to do. An influence
diagram expresses a product of costs directly, with no chance node.
Different: the model has no probability at all. A
level is a degree of fulfillment and not an uncertain variable, and it has
no information arc, no observation and no policy. A plan is a fixed day for
each todo. The reverse: the model holds a deadline, a partial fulfillment of a
todo, and for each goal a "what if this rose". A diagram could model each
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

Same: the price is a marginal gain in a ratio form. Ranking by marginal gain is
the greedy rule of Krause and Guestrin.
Different: the model has no expectation. It prices todos and never observations, so it has no value
of information. It does not claim that its value is submodular, and the
greedy guarantee does not carry over. I have not checked it.

## What may be new here, if anything

Most of the model is a known method under another name: a value tree with
power means is multi-attribute value theory with a different aggregator; the
price is a ratio of values; and the costs are an AND with weights, as in the
goal models above. I found one candidate difference. It is a claim that a test
on generated data can check or refute.

**A gap ranks goals, and a price ranks todos, and the two orders differ.**
The claim: on generated trees with a random set of todos, the order of the
goals by pull is not the order given by the least price of the todos that hold
them down. A test can compute both and report how often they differ. If they
agree on all generated trees, the gap is a restatement of the price.

I found no difference in the weighted mean, the product of costs or the ratio
price.
