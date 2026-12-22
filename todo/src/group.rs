//! A group of todos, as the todo schema stores it.
//!
//! A group is an ordinary todo whose spec is a `Mean` (SPEC §7) over
//! references to its members. A member is a todo of the group's store, a
//! `Ref`, or a todo of another store, a `RefIn`. The member's weight is the
//! weight of its row in the `Mean`, and the member's offset is an `Offset`
//! around its reference. The exponent of the `Mean` is the group's rule.
//!
//! This module reads no history and evaluates no term. It builds the term of
//! a group, parses a term back into a group, and writes the group's rule as
//! words.
//!
//! A group is a pair: its own reading, a term, and its members, a list of
//! edges. The own reading is the part of the group that no member covers: a
//! level that a person judges, a `Flat`, or a term that computes the level
//! from a measurement. It has no gain, and no todo moves it. A group reads
//! the `Mean` of its own reading and one inner `Mean` of the members, both of
//! the group's exponent and each row with weight 1, so the own reading
//! keeps half the weight and the members share the other half.
//!
//! A group whose own reading is `Absent` is the `Mean` of the members alone,
//! because a `Mean` does not count a row that reads `∅`.

use std::fmt;

use prodrome_data::event::TodoId;
use prodrome_data::instant::FplError;
use prodrome_term::fpl::{mk_absent, mk_mean, mk_offset, mk_ref, mk_ref_in, print_term};
use prodrome_term::term::{KernelF, Member, Term, TermF};

/// The exponent of the rule "all of": the weakest member counts most. A
/// group has this rule when its writer states no other.
pub const ALL_OF: f64 = -4.0;

/// The exponent of the rule "most of": the geometric mean, in which a strong
/// member can make up for a weak one.
const MOST_OF: f64 = 0.0;

/// The todo that an edge names, as the term of the group writes its
/// reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Referent {
    /// `Ref(todo)`: a todo of the store of the group.
    Here(TodoId),
    /// `RefIn(store, todo)`: a todo of another store. The store is a
    /// genesis, or a name that the reader declares for one (SPEC §7.2).
    In { store: TodoId, todo: TodoId },
}

impl Referent {
    /// The key of the todo in its store.
    #[must_use]
    pub fn todo(&self) -> &TodoId {
        match self {
            Referent::Here(todo) | Referent::In { todo, .. } => todo,
        }
    }

    /// The store that the reference names: `None` for a todo of the store
    /// of the group.
    #[must_use]
    pub fn store(&self) -> Option<&TodoId> {
        match self {
            Referent::Here(_) => None,
            Referent::In { store, .. } => Some(store),
        }
    }

    /// The reference that stores the target.
    fn reference(&self) -> Result<Term, FplError> {
        match self {
            Referent::Here(todo) => mk_ref(todo.as_str().to_owned()),
            Referent::In { store, todo } => {
                mk_ref_in(store.as_str().to_owned(), todo.as_str().to_owned())
            }
        }
    }
}

/// The key of a todo of the group's store, and `store/key` for a todo of
/// another store.
impl fmt::Display for Referent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Referent::Here(todo) => write!(f, "{todo}"),
            Referent::In { store, todo } => write!(f, "{store}/{todo}"),
        }
    }
}

/// A member of a group, with the two numbers that sit on the edge from the
/// group to the member.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    /// The todo that the edge names.
    pub member: Referent,
    /// How much the member counts beside the other members. It is finite
    /// and greater than 0.
    pub weight: f64,
    /// The least that the member reads to the group, in `[0, 1]`: the group
    /// reads the member `d + (1 − d)·x` where the member reads `x`. With
    /// the offset 0.3, a member at 0 reads 0.3 to its group.
    pub offset: f64,
}

impl Edge {
    /// An edge with weight 1 and offset 0 to a todo of the group's store.
    #[must_use]
    pub fn to(member: TodoId) -> Edge {
        Edge {
            member: Referent::Here(member),
            weight: 1.0,
            offset: 0.0,
        }
    }
}

/// A group: its own reading, its members, its exponent, and the term that
/// stores the three.
///
/// The members are distinct, and a group holds a member or an own reading
/// other than `Absent`. Each constructor checks every field once, so that
/// [`Group::term`] cannot fail.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    exponent: f64,
    own: Term,
    edges: Vec<Edge>,
    term: Term,
}

impl Group {
    /// The group with the exponent `exponent` over `edges`, whose own
    /// reading is `Absent`.
    ///
    /// # Errors
    ///
    /// Refuses an exponent outside `[-32, 0]`, a weight that is not finite
    /// and greater than 0, an offset outside `[0, 1]`, a member named
    /// twice, and no member.
    pub fn new(exponent: f64, edges: Vec<Edge>) -> Result<Group, FplError> {
        Group::build(exponent, mk_absent(), edges)
    }

    /// The group with the exponent `exponent` that has the own reading `own`
    /// and no member.
    ///
    /// # Errors
    ///
    /// Refuses the own reading `Absent`, an exponent outside `[-32, 0]`, and
    /// a term that is too deep to stand in a group.
    pub fn of_own(exponent: f64, own: Term) -> Result<Group, FplError> {
        Group::build(exponent, own, Vec::new())
    }

    fn build(exponent: f64, own: Term, edges: Vec<Edge>) -> Result<Group, FplError> {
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
            .map(|edge| edge.member.reference())
            .collect::<Result<Vec<_>, _>>()?;
        let term = term_over(exponent, own.clone(), &edges, children)?;
        Ok(Group {
            exponent,
            own,
            edges,
            term,
        })
    }

    /// The group with the own reading `own` in place of the own reading of
    /// this group. The members and the exponent do not change.
    ///
    /// # Errors
    ///
    /// The refusals of [`Group::of_own`], where `Absent` is refused only for
    /// a group with no member.
    pub fn with_own(&self, own: Term) -> Result<Group, FplError> {
        Group::build(self.exponent, own, self.edges.clone())
    }

    /// The group with the exponent `exponent`, and the own reading and the
    /// members of this group.
    ///
    /// # Errors
    ///
    /// Refuses an exponent outside `[-32, 0]`.
    pub fn with_exponent(&self, exponent: f64) -> Result<Group, FplError> {
        Group::build(exponent, self.own.clone(), self.edges.clone())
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
        Group::build(self.exponent, self.own.clone(), all)
    }

    /// The group that this group becomes when the members `members` leave
    /// it. The members that stay keep their weights, offsets and order, and
    /// the exponent does not change.
    ///
    /// # Errors
    ///
    /// Refuses a member that `members` names twice, a member that the group
    /// does not hold, and a removal that leaves neither a member nor an
    /// own reading.
    pub fn without(&self, members: &[Referent]) -> Result<Group, FplError> {
        for (index, member) in members.iter().enumerate() {
            if members[..index].contains(member) {
                return Err(FplError(format!("the member {member} is named twice")));
            }
            if !self.edges.iter().any(|edge| &edge.member == member) {
                return Err(FplError(format!(
                    "the group does not hold the member {member}"
                )));
            }
        }
        let kept = self
            .edges
            .iter()
            .filter(|edge| !members.contains(&edge.member))
            .cloned()
            .collect();
        Group::build(self.exponent, self.own.clone(), kept)
    }

    /// The group that `term` is, where it is the [`Group::term`] of a group.
    #[must_use]
    pub fn of_term(term: &Term) -> Option<Group> {
        let TermF::Kernel(KernelF::Mean { members, p }) = term.out() else {
            return None;
        };
        let (own, edges) = match (edges_of(members), members.as_slice()) {
            (Some(edges), _) => (mk_absent(), edges),
            (None, [own]) => (own.term.clone(), Vec::new()),
            (None, [own, linked]) => match linked.term.out() {
                TermF::Kernel(KernelF::Mean { members, .. }) => {
                    (own.term.clone(), edges_of(members)?)
                }
                TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => {
                    (own.term.clone(), Vec::new())
                }
            },
            (None, [] | [_, _, _, ..]) => return None,
        };
        // The parts above drop the weights of the two rows, the inner
        // exponent and the padding. A group is read only from the term that
        // it stores, so a term that differs in one of them is no group.
        Group::build(*p, own, edges)
            .ok()
            .filter(|group| group.term == *term)
    }

    /// The term that stores the group.
    #[must_use]
    pub fn term(&self) -> &Term {
        &self.term
    }

    /// The same term with `own` in the place of the own reading, and with
    /// `children` in the place of the reference of each member, in the order
    /// of [`Group::edges`]. A program that holds the tree of a plan puts the
    /// term of each subgroup in place of the reference to it.
    ///
    /// # Errors
    ///
    /// Refuses a count of `children` that is not the count of the members,
    /// and a child that a smart constructor refuses.
    pub fn term_with(&self, own: Term, children: Vec<Term>) -> Result<Term, FplError> {
        term_over(self.exponent, own, &self.edges, children)
    }

    /// The exponent of the `Mean`.
    #[must_use]
    pub fn exponent(&self) -> f64 {
        self.exponent
    }

    /// The own reading of the group: what it reads apart from its members.
    /// It is `Absent` where the group is only its members.
    #[must_use]
    pub fn own(&self) -> &Term {
        &self.own
    }

    /// The members, in the order of the `Mean`.
    #[must_use]
    pub fn edges(&self) -> &[Edge] {
        &self.edges
    }

    /// The rule of the group in plain words, from its term: the exponent as
    /// "all of" (−4), "most of" (0), or "the mean of exponent p of", then
    /// the own reading where it is not `Absent`, and the members, each with
    /// its weight where that is not 1 and its offset where that is not 0. An
    /// own reading that is a `Flat` is written as the level that a person
    /// judges, and any other as its literal.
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
        let own = match self.own.out() {
            TermF::Kernel(KernelF::Absent) => None,
            TermF::Kernel(KernelF::Flat { value }) => Some(format!("judged {value}")),
            TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => {
                Some(format!("its own {}", print_term(&self.own)))
            }
        };
        let members = self.edges.iter().map(|edge| {
            let mut words = edge.member.to_string();
            let mut notes = Vec::new();
            if edge.weight != 1.0 {
                notes.push(format!("weight {}", edge.weight));
            }
            if edge.offset != 0.0 {
                notes.push(format!("offset {}", edge.offset));
            }
            if !notes.is_empty() {
                words.push_str(&format!(" ({})", notes.join(", ")));
            }
            words
        });
        let rows: Vec<String> = own.into_iter().chain(members).collect();
        words.push_str(&rows.join(", "));
        words
    }
}

/// The term of a group: the own reading `own`, and `children` in the place
/// of the reference of each edge of `edges`.
///
/// A group with an own reading and no member has the one row `own`. Where
/// `own` is itself a row that [`edge_of`] reads as a member, a second row
/// `Absent` tells the own reading from a member. A `Mean` does not count that
/// row.
fn term_over(
    exponent: f64,
    own: Term,
    edges: &[Edge],
    children: Vec<Term>,
) -> Result<Term, FplError> {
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
    if matches!(own.out(), TermF::Kernel(KernelF::Absent)) {
        return mk_mean(members, exponent);
    }
    let row = |term| Member { weight: 1.0, term };
    let own = row(own);
    let rows = if !members.is_empty() {
        vec![own, row(mk_mean(members, exponent)?)]
    } else if edge_of(&own).is_some() {
        vec![own, row(mk_absent())]
    } else {
        vec![own]
    };
    mk_mean(rows, exponent)
}

/// The edges that the rows of a `Mean` are, where each row is an edge.
fn edges_of(rows: &[Member<Term>]) -> Option<Vec<Edge>> {
    rows.iter().map(edge_of).collect()
}

/// The edge that a row of a `Mean` is: a reference to a todo, of this store
/// or of another, bare or under an `Offset`.
fn edge_of(member: &Member<Term>) -> Option<Edge> {
    let (offset, reference) = match member.term.out() {
        TermF::Kernel(KernelF::Offset { delta, term }) => (*delta, term),
        TermF::Kernel(_) | TermF::Ref { .. } | TermF::Call { .. } => (0.0, &member.term),
    };
    let target = match reference.out() {
        TermF::Ref { store, entity } => {
            let todo = TodoId::new(entity.as_str()).ok()?;
            match store {
                None => Referent::Here(todo),
                Some(store) => Referent::In {
                    store: TodoId::new(store.as_str()).ok()?,
                    todo,
                },
            }
        }
        TermF::Kernel(_) | TermF::Call { .. } => return None,
    };
    Some(Edge {
        member: target,
        weight: member.weight,
        offset,
    })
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

    fn id(text: &str) -> TodoId {
        TodoId::new(text).expect("a valid id")
    }

    fn edge(member: &str, weight: f64, offset: f64) -> Edge {
        Edge {
            member: Referent::Here(id(member)),
            weight,
            offset,
        }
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
    fn a_member_of_another_store_is_read_back_and_named_with_its_store() {
        let there = Referent::In {
            store: id("theirs"),
            todo: id("b"),
        };
        let group = Group::new(
            ALL_OF,
            vec![
                Edge::to(id("a")),
                Edge {
                    member: there.clone(),
                    weight: 2.0,
                    offset: 0.3,
                },
            ],
        )
        .expect("valid");
        assert_eq!(Group::of_term(group.term()), Some(group.clone()));
        assert_eq!(group.rule(), "all of a, theirs/b (weight 2, offset 0.3)");
        assert!(group.without(&[there]).is_ok());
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

    #[test]
    fn a_group_refuses_a_removal_that_the_group_cannot_make() {
        let group = Group::new(ALL_OF, vec![Edge::to(id("a")), Edge::to(id("b"))]).expect("valid");
        let here = |text: &str| Referent::Here(id(text));
        assert!(group.without(&[here("a"), here("a")]).is_err());
        assert!(group.without(&[here("c")]).is_err());
        assert!(group.without(&[here("a"), here("b")]).is_err());
        let fewer = group.without(&[here("a")]).expect("valid");
        assert_eq!(fewer.rule(), "all of b");
    }

    #[test]
    fn a_member_that_leaves_and_comes_back_leaves_the_group_as_it_was() {
        let group = Group::new(
            -2.0,
            vec![
                edge("a", 2.0, 0.0),
                edge("b", 1.0, 0.3),
                edge("c", 3.0, 0.5),
            ],
        )
        .expect("valid");
        // The last member comes back in its place. A member from the middle
        // comes back last, as `with` puts a new member.
        let last = group.edges()[2].clone();
        let again = group
            .without(&[Referent::Here(id("c"))])
            .expect("valid")
            .with(vec![last])
            .expect("valid");
        assert_eq!(again, group);
        let first = group.edges()[0].clone();
        let moved = group
            .without(&[Referent::Here(id("a"))])
            .expect("valid")
            .with(vec![first])
            .expect("valid");
        assert_eq!(
            moved.rule(),
            "the mean of exponent -2 of b (offset 0.3), c (weight 3, offset 0.5), a (weight 2)"
        );
    }
}
