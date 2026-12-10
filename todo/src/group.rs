//! A group of todos, as the todo schema stores it.
//!
//! A group is an ordinary todo whose spec is a `Mean` (SPEC §7) over
//! references to its members. The member's weight is the weight of its row
//! in the `Mean`, and the member's offset is an `Offset` around its
//! reference. The exponent of the `Mean` is the group's rule.
//!
//! This module reads no history and evaluates no term. It builds the term of
//! a group, parses a term back into a group, and writes the group's rule as
//! words.

use std::fmt::Write as _;

use prodrome_data::event::TodoId;
use prodrome_data::instant::FplError;
use prodrome_term::fpl::{mk_mean, mk_offset, mk_ref};
use prodrome_term::term::{KernelF, Member, Term, TermF};

/// The exponent of the rule "all of": the weakest member counts most. A
/// group has this rule when its writer states no other.
pub const ALL_OF: f64 = -4.0;

/// The exponent of the rule "most of": the geometric mean, in which a strong
/// member can make up for a weak one.
const MOST_OF: f64 = 0.0;

/// A member of a group, with the two numbers that sit on the edge from the
/// group to the member.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    /// The todo that the edge names, a todo of the same store.
    pub member: TodoId,
    /// How much the member counts beside the other members. It is finite
    /// and greater than 0.
    pub weight: f64,
    /// The least that the member reads to the group, in `[0, 1]`: the group
    /// reads the member `d + (1 − d)·x` where the member reads `x`. With
    /// the offset 0.3, a member at 0 reads 0.3 to its group.
    pub offset: f64,
}

impl Edge {
    /// An edge with weight 1 and offset 0.
    #[must_use]
    pub fn to(member: TodoId) -> Edge {
        Edge {
            member,
            weight: 1.0,
            offset: 0.0,
        }
    }
}

/// A group: its members, its exponent, and the term that stores it.
///
/// The members are distinct. The constructor [`Group::new`] checks every
/// field once, so that [`Group::term`] cannot fail.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    exponent: f64,
    edges: Vec<Edge>,
    term: Term,
}

impl Group {
    /// The group with the exponent `exponent` over `edges`.
    ///
    /// # Errors
    ///
    /// Refuses an exponent outside `[-32, 0]`, a weight that is not finite
    /// and greater than 0, an offset outside `[0, 1]`, a member named
    /// twice, and no member.
    pub fn new(exponent: f64, edges: Vec<Edge>) -> Result<Group, FplError> {
        distinct(&edges)?;
        for edge in &edges {
            if !(0.0..=1.0).contains(&edge.offset) {
                return Err(FplError(format!(
                    "the offset of {} must be in [0, 1], got {}",
                    edge.member, edge.offset
                )));
            }
        }
        let children = edges
            .iter()
            .map(|edge| mk_ref(edge.member.as_str().to_owned()))
            .collect::<Result<Vec<_>, _>>()?;
        let term = Group::term_over(exponent, &edges, children)?;
        Ok(Group {
            exponent,
            edges,
            term,
        })
    }

    /// The group that this group becomes when each edge of `edges` is added
    /// to it, or, for a member that the group holds, replaces the edge of
    /// that member. The members keep their order, and the new members come
    /// last. The exponent does not change.
    ///
    /// # Errors
    ///
    /// The refusals of [`Group::new`], and a member that `edges` names twice.
    pub fn with(&self, edges: Vec<Edge>) -> Result<Group, FplError> {
        distinct(&edges)?;
        let mut all = self.edges.clone();
        for edge in edges {
            match all.iter_mut().find(|held| held.member == edge.member) {
                Some(held) => *held = edge,
                None => all.push(edge),
            }
        }
        Group::new(self.exponent, all)
    }

    /// The group that `term` is, where it has the form of [`Group::term`]:
    /// a `Mean` whose members are references to todos of this store, each
    /// one bare or under an `Offset` in `[0, 1]`, with no member named
    /// twice.
    #[must_use]
    pub fn of_term(term: &Term) -> Option<Group> {
        let TermF::Kernel(KernelF::Mean { members, p }) = term.out() else {
            return None;
        };
        let edges = members
            .iter()
            .map(|member| {
                let (offset, reference) = match member.term.out() {
                    TermF::Kernel(KernelF::Offset { delta, term }) => (*delta, term),
                    TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => {
                        (0.0, &member.term)
                    }
                };
                match reference.out() {
                    TermF::Ref {
                        store: None,
                        entity,
                    } => Some(Edge {
                        member: TodoId::new(entity.as_str()).ok()?,
                        weight: member.weight,
                        offset,
                    }),
                    TermF::Ref { store: Some(_), .. } | TermF::Kernel(_) | TermF::Call { .. } => {
                        None
                    }
                }
            })
            .collect::<Option<Vec<Edge>>>()?;
        Group::new(*p, edges).ok()
    }

    /// The term that stores the group.
    #[must_use]
    pub fn term(&self) -> &Term {
        &self.term
    }

    /// The same term with `children` in the place of the reference of each
    /// member, in the order of [`Group::edges`]. A program that holds the
    /// tree of a plan puts the term of each subgroup in place of the
    /// reference to it.
    ///
    /// # Errors
    ///
    /// Refuses a count of `children` that is not the count of the members,
    /// and a child that a smart constructor refuses.
    pub fn term_with(&self, children: Vec<Term>) -> Result<Term, FplError> {
        Group::term_over(self.exponent, &self.edges, children)
    }

    fn term_over(exponent: f64, edges: &[Edge], children: Vec<Term>) -> Result<Term, FplError> {
        if children.len() != edges.len() {
            return Err(FplError(format!(
                "a group of {} members got {} terms",
                edges.len(),
                children.len()
            )));
        }
        let members = edges
            .iter()
            .zip(children)
            .map(|(edge, child)| {
                let term = if edge.offset == 0.0 {
                    child
                } else {
                    mk_offset(edge.offset, child)?
                };
                Ok(Member {
                    weight: edge.weight,
                    term,
                })
            })
            .collect::<Result<Vec<_>, FplError>>()?;
        mk_mean(members, exponent)
    }

    /// The exponent of the `Mean`.
    #[must_use]
    pub fn exponent(&self) -> f64 {
        self.exponent
    }

    /// The members, in the order of the `Mean`.
    #[must_use]
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// The rule of the group in plain words, from its term: the exponent as
    /// "all of" (−4), "most of" (0), or "the mean of exponent p of", then
    /// the members, each with its weight where that is not 1 and its offset
    /// where that is not 0.
    ///
    /// ```text
    /// all of flights, hotel (weight 2), visa (offset 0.3)
    /// ```
    #[must_use]
    pub fn rule(&self) -> String {
        let mut words = if self.exponent == ALL_OF {
            "all of ".to_owned()
        } else if self.exponent == MOST_OF {
            "most of ".to_owned()
        } else {
            format!("the mean of exponent {} of ", self.exponent)
        };
        for (index, edge) in self.edges.iter().enumerate() {
            if index > 0 {
                words.push_str(", ");
            }
            words.push_str(edge.member.as_str());
            let mut notes = Vec::new();
            if edge.weight != 1.0 {
                notes.push(format!("weight {}", edge.weight));
            }
            if edge.offset != 0.0 {
                notes.push(format!("offset {}", edge.offset));
            }
            if !notes.is_empty() {
                // Writing to a `String` does not fail.
                let _ = write!(words, " ({})", notes.join(", "));
            }
        }
        words
    }
}

/// Refuses a member that `edges` names twice.
fn distinct(edges: &[Edge]) -> Result<(), FplError> {
    for (index, edge) in edges.iter().enumerate() {
        if edges[..index].iter().any(|seen| seen.member == edge.member) {
            return Err(FplError(format!(
                "the member {} is named twice",
                edge.member
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use prodrome_term::fpl::{mk_flat, print_term};

    fn id(text: &str) -> TodoId {
        TodoId::new(text).expect("a valid id")
    }

    fn edge(member: &str, weight: f64, offset: f64) -> Edge {
        Edge {
            member: id(member),
            weight,
            offset,
        }
    }

    #[test]
    fn the_rule_of_a_default_group_is_all_of_its_members() {
        let group = Group::new(ALL_OF, vec![Edge::to(id("a")), Edge::to(id("b"))]).expect("valid");
        assert_eq!(group.rule(), "all of a, b");
        assert_eq!(
            print_term(group.term()),
            "Mean(members=(Member(weight=1.0, term=Ref(todo='a')), Member(weight=1.0, term=Ref(todo='b'))), p=-4.0)"
        );
    }

    #[test]
    fn the_rule_names_the_exponent_the_weights_and_the_offsets() {
        let most = Group::new(0.0, vec![Edge::to(id("a")), Edge::to(id("b"))]).expect("valid");
        assert_eq!(most.rule(), "most of a, b");
        let other =
            Group::new(-1.5, vec![edge("a", 2.0, 0.0), edge("b", 1.0, 0.3)]).expect("valid");
        assert_eq!(
            other.rule(),
            "the mean of exponent -1.5 of a (weight 2), b (offset 0.3)"
        );
        let both = Group::new(ALL_OF, vec![edge("a", 3.0, 0.25)]).expect("valid");
        assert_eq!(both.rule(), "all of a (weight 3, offset 0.25)");
    }

    #[test]
    fn a_group_is_read_back_from_its_term() {
        let group =
            Group::new(-2.0, vec![edge("a", 2.0, 0.0), edge("b", 1.0, 0.3)]).expect("valid");
        assert_eq!(Group::of_term(group.term()), Some(group));
        let flat = mk_flat(0.5).expect("valid");
        assert_eq!(Group::of_term(&flat), None);
    }

    #[test]
    fn a_member_that_is_attached_again_keeps_its_place_and_takes_the_new_edge() {
        let group = Group::new(ALL_OF, vec![Edge::to(id("a")), Edge::to(id("b"))]).expect("valid");
        let more = group
            .with(vec![edge("a", 2.0, 0.0), Edge::to(id("c"))])
            .expect("valid");
        assert_eq!(more.rule(), "all of a (weight 2), b, c");
    }

    #[test]
    fn a_group_refuses_what_the_term_cannot_hold() {
        assert!(Group::new(ALL_OF, vec![]).is_err());
        assert!(Group::new(ALL_OF, vec![edge("a", 0.0, 0.0)]).is_err());
        assert!(Group::new(ALL_OF, vec![edge("a", 1.0, 1.5)]).is_err());
        assert!(Group::new(1.0, vec![Edge::to(id("a"))]).is_err());
        assert!(Group::new(ALL_OF, vec![Edge::to(id("a")), Edge::to(id("a"))]).is_err());
        let group = Group::new(ALL_OF, vec![Edge::to(id("a"))]).expect("valid");
        assert!(group
            .with(vec![Edge::to(id("a")), Edge::to(id("a"))])
            .is_err());
    }
}
