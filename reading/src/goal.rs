//! A goal: a todo with its own reading, a term, and the work linked to it, a
//! set of edges (SPEC §7.6, GROUP).
//!
//! The spec of a goal states the two halves. A spec that is a [`Group`] holds
//! them as [`Group::own`] and [`Group::edges`]. Any other spec is the own
//! reading of a goal with no linked work. [`spec_of`] reads the spec as its
//! writer wrote it, and [`revised`] changes the own reading and keeps the
//! edges.
//!
//! The level of a goal is the own reading as a function of the instant
//! ([`levels`]). A caller that shows one level shows the level at the instant
//! that it shows.

use prodrome_data::instant::{instant_of, FplError, Instant};
use prodrome_data::literal::Datetime;
use prodrome_fpl::fpl::{Env, Links, Prodrome, Standing};
use prodrome_term::fpl::{least_of, mk_absent};
use prodrome_term::term::Term;
use prodrome_todo::event::{mk_spec_revised, TodoEvent};
use prodrome_todo::group::{Edge, Group};
use prodrome_todo::payload::Payload;

use crate::groups::in_force;
use crate::link::Refused;
use crate::view::Entry;

/// Each candidate spec of the todo at `now`, as its writer wrote it: one, or
/// the candidates of a conflict. Where the piece in force of a candidate is a
/// group, the candidate is that piece. A todo with no spec at `now` has the
/// one candidate that its function reads: the first spec, where every spec
/// takes effect after `now`, or `Absent`.
pub(crate) fn candidates<P: Payload>(entry: &Entry<TodoEvent<P>>, now: Instant) -> Vec<&Term> {
    if entry.reading.specs.is_empty() {
        return vec![in_force(entry.spec(), now)];
    }
    entry
        .reading
        .specs
        .iter()
        .map(|spec| {
            let piece = in_force(spec, now);
            match Group::of_term(piece) {
                Some(_) => piece,
                None => spec,
            }
        })
        .collect()
}

/// The spec of the todo at `now`, as its writer wrote it. It holds no
/// checklist and no outcome, which the function of the todo adds
/// ([`Entry::spec`]).
///
/// Where concurrent writers wrote several specs, the result states what all
/// of them state: the own reading is the `Least` of their own readings, and
/// the edges are the edges of each, the first writer's edge where two name
/// one member. The exponent is the exponent of the first group.
///
/// # Errors
///
/// A combined term that is too deep.
pub fn spec_of<P: Payload>(entry: &Entry<TodoEvent<P>>, now: Instant) -> Result<Term, FplError> {
    let specs = candidates(entry, now);
    let groups: Vec<Group> = specs
        .iter()
        .filter_map(|spec| Group::of_term(spec))
        .collect();
    let [first, rest @ ..] = &groups[..] else {
        return least_of(specs.into_iter().cloned().collect());
    };
    let mut edges: Vec<Edge> = first.edges().to_vec();
    for edge in rest.iter().flat_map(Group::edges) {
        if !edges.iter().any(|held| held.member == edge.member) {
            edges.push(edge.clone());
        }
    }
    let own = least_of(specs.into_iter().map(own_of).collect())?;
    Ok(first.with(edges)?.with_own(own)?.term().clone())
}

/// The own reading that the spec `spec` states: the own reading of the group
/// that it is, and `spec` itself where it is no group.
pub(crate) fn own_of(spec: &Term) -> Term {
    Group::of_term(spec).map_or_else(|| spec.clone(), |group| group.own().clone())
}

/// The event that gives the todo `entry` the own reading `own` at `at`. The
/// work linked to the todo stays linked, with its weights and offsets, and the
/// group keeps its exponent.
///
/// A term that is itself a [`Group`] states both halves of a goal, so it
/// becomes the whole spec. The own reading `Absent` of a goal with no linked
/// work leaves neither half, so the todo gets the spec `Absent`, and it is no
/// goal.
///
/// # Errors
///
/// A spec that is too deep, and an event that its constructor refuses.
pub fn revised<P: Payload>(
    entry: &Entry<TodoEvent<P>>,
    own: Term,
    at: Datetime,
    actor: &str,
    note: &str,
) -> Result<TodoEvent<P>, Refused> {
    let held = Group::of_term(&spec_of(entry, instant_of(at))?);
    let spec = match (Group::of_term(&own), held) {
        (None, Some(group)) if own != mk_absent() || !group.edges().is_empty() => {
            group.with_own(own)?.term().clone()
        }
        (None, Some(_) | None) | (Some(_), _) => own,
    };
    Ok(mk_spec_revised(entry.key.as_str(), at, actor, spec, note)?)
}

/// The level of the own reading `own` of a goal of `home`, as a function of
/// the instant. It is `None` where `own` reads `∅`, is on a loop or does not
/// link.
pub fn levels<'s>(
    links: &mut Links<'s>,
    own: &Term,
    home: &Prodrome,
) -> impl Fn(Instant) -> Option<f64> + use<'s> {
    let env = links
        .stores()
        .member(home)
        .map_or_else(Env::default, |member| member.env.clone());
    let linked = links.link_term(own, home);
    move |at| match linked.fulfillment(at, &env) {
        Standing::Term(level) => level,
        Standing::OnLoop | Standing::Unknown(_) => None,
    }
}
