//! The entry (SPEC §6.7): one entity as the folds see it at a moment, under a
//! schema with a [`Row`], a [`History`] and a [`Bind`].
//!
//! The confirmed reading, under the host's [`Policy`], gives the price and the
//! answer. The claimed reading, under [`Everything`], only shows what a writer
//! claimed and the policy did not bind ([`Entry::claim`]).

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use prodrome_dag::policy::Policy;
use prodrome_dag::registers::{self, Folded, Genesis, Node};
use prodrome_data::event::Hash;
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_data::policy::Everything;
use prodrome_fpl::fpl::{self, Candidates, Env, Instant, Linked, Outcome, Path, Stores};
use prodrome_term::term::{Bodies, Term};
use prodrome_todo::event::TodoEvent;
use prodrome_todo::payload::Payload;

use crate::fold::{self, Product};
use crate::names::Named;
use crate::schema::{Bind, History, Row};
use crate::words::Finding;

/// What an entity reads at the moment of its entry (SPEC §7.2): a value, a
/// loop with the path that `loop_path` gives, or the unknown nodes that its
/// walk meets.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing {
    /// A number in [0, 1], or `None` for `∅`.
    Value(Option<f64>),
    /// The entity is on a loop, and it reads `∅`. The path shows one loop
    /// through the entity, from the entity.
    OnLoop(Path),
    /// The walk meets nodes that the set of stores does not hold, or calls
    /// that did not expand, so the function does not link at this moment.
    Unknown(fpl::Unknown),
}

/// An entity's fulfillment function (SPEC §6.4), its link, and its
/// standing at the moment of the entry.
///
/// An entity with no function has the price `Absent` (SPEC §7), which reads
/// `∅`.
#[derive(Debug, Clone, PartialEq)]
pub struct Price {
    spec: Term,
    linked: Linked,
    standing: Standing,
}

impl Price {
    /// The price of the node `node`, whose function is `spec` and whose link
    /// in `stores` is `linked`, at `now` in the environment `env` of its
    /// prodrome.
    #[must_use]
    pub fn read(
        spec: Term,
        linked: Linked,
        node: &fpl::Node,
        stores: &Stores,
        now: Instant,
        env: &Env,
    ) -> Price {
        let standing = match linked.at(now) {
            fpl::Standing::Term(closed) => Standing::Value(fpl::fulfillment(closed, now, env)),
            fpl::Standing::Unknown(nodes) => Standing::Unknown(nodes.clone()),
            // The link reads `OnLoop` exactly where `loop_path` gives a path
            // (law 94). Without a path, the entity reads `∅`, as a loop does.
            fpl::Standing::OnLoop => match fpl::loop_path(stores, node, now) {
                Some(path) => Standing::OnLoop(path),
                None => Standing::Value(None),
            },
        };
        Price {
            spec,
            linked,
            standing,
        }
    }

    /// The todo's fulfillment function over all of time, which is not the
    /// authored spec of the moment ([`fold::specs`]). The term is open: its
    /// `Ref`s name other todos. It is `Absent` where the todo has no spec
    /// and no checklist.
    #[must_use]
    pub fn spec(&self) -> &Term {
        &self.spec
    }

    /// The function, linked against every todo's function of the set of
    /// stores. A consumer explains, samples or compiles this link, so that
    /// no reader links a second time with a different set.
    #[must_use]
    pub fn linked(&self) -> &Linked {
        &self.linked
    }

    /// The standing at the moment of the entry.
    #[must_use]
    pub fn standing(&self) -> &Standing {
        &self.standing
    }
}

/// The nodes that an entity's walk meets and that the set of stores does
/// not hold, as a reader prints them: one sentence for each node, a node of
/// the entity's own prodrome by its key, and a node of another prodrome as
/// `genesis/key`. One sentence follows for each call that did not expand,
/// in the library's words, with the name of `names` beside the hash where a
/// name of the entity's own prodrome reads the body
/// ([`crate::words::Finding`]), and one where the link would be deeper than
/// the bound on the depth of a term (SPEC §7.2, "Depth").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Unlinked<'e> {
    pub nodes: &'e fpl::Unknown,
    pub home: &'e Genesis,
    pub names: &'e Named,
}

impl<'e> Unlinked<'e> {
    /// These nodes, with each call's hash beside the name that `names`
    /// gives its body.
    #[must_use]
    pub fn named(self, names: &'e Named) -> Unlinked<'e> {
        Unlinked { names, ..self }
    }
}

impl fmt::Display for Unlinked<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let home = fold::prodrome_of(self.home.as_ref());
        for (index, node) in self.nodes.nodes.iter().enumerate() {
            if index > 0 {
                f.write_str("; ")?;
            }
            write!(f, "Ref({:?}) names no known todo", node.shown_from(&home))?;
        }
        for (index, call) in self.nodes.calls.iter().enumerate() {
            if index > 0 || !self.nodes.nodes.is_empty() {
                f.write_str("; ")?;
            }
            write!(
                f,
                "{}",
                Finding {
                    finding: call,
                    named: self.names
                }
            )?;
        }
        match self.nodes.nesting {
            fpl::Nesting::Within => {}
            fpl::Nesting::TooDeep => {
                if !self.nodes.nodes.is_empty() || !self.nodes.calls.is_empty() {
                    f.write_str("; ")?;
                }
                write!(f, "{}", self.nodes.nesting)?;
            }
        }
        Ok(())
    }
}

/// The path of the loop through an entity, as a reader prints it: an arrow
/// for each step to the node that a reference names, the last arrow back to
/// the entity, and the revise that ends the loop. For a loop of two
/// same-instant steps:
///
/// ```text
/// on a loop: a → b → a; to end the loop, revise a or b to remove its reference
/// ```
///
/// A node of the entity's own prodrome is named by its key, and a node of
/// another prodrome as `genesis/key`. A same-instant step is the arrow
/// alone. A moved step adds `(read at another time)`: its reference reads
/// the next node at another instant, so every spec that the next node has
/// had counts.
///
/// The nodes to revise are the node at the start of each step, up to and
/// including the first moved step. A revise of one of them that removes the
/// reference of its step from its current spec ends the loop. After the
/// first moved step, every step is moved, and its reference can be in an
/// earlier spec of its node, which a revise does not remove.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loop<'e> {
    pub path: &'e Path,
    pub home: &'e Genesis,
}

impl fmt::Display for Loop<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let home = fold::prodrome_of(self.home.as_ref());
        let from = self.path.from.shown_from(&home);
        write!(f, "on a loop: {from}")?;
        for step in &self.path.steps {
            let to = step.to.shown_from(&home);
            match step.read {
                fpl::Read::SameInstant => write!(f, " → {to}")?,
                fpl::Read::Moved => write!(f, " → {to} (read at another time)")?,
            }
        }
        // The steps before the first moved step, and that step. Their
        // starts after `from` are the nodes that those steps reach, less the
        // last one.
        let reach = self
            .path
            .steps
            .iter()
            .position(|step| matches!(step.read, fpl::Read::Moved))
            .map_or(self.path.steps.len(), |first| first + 1);
        let rest: Vec<String> = self
            .path
            .steps
            .iter()
            .take(reach.saturating_sub(1))
            .map(|step| step.to.shown_from(&home))
            .collect();
        write!(
            f,
            "; to end the loop, revise {} to remove its reference",
            one_of(&from, &rest)
        )
    }
}

/// Names as a choice: `a`, `a or b`, `a, b or c`.
fn one_of(first: &str, rest: &[String]) -> String {
    match rest {
        [] => first.to_owned(),
        [init @ .., last] => {
            let mut names = vec![first];
            names.extend(init.iter().map(String::as_str));
            format!("{} or {last}", names.join(", "))
        }
    }
}

/// The reason that a reader sees something that the confirmed reading does
/// not have.
///
/// The case with no reason is [`Confidence::Confirmed`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provisional {
    /// An event that claims gives a reading that the confirmed one refuses
    /// ([`Row::disputes`]). [`Entry::claim`] holds that reading.
    Claimed,
    /// The policy binds a winning write but does not confirm it
    /// ([`Policy::confirms`], [`Row::unconfirmed`]). Under the todo schema,
    /// the write is a content record, which a reader shows as source and
    /// never renders.
    Content,
    /// Both at once.
    ClaimedAndContent,
}

/// Whether the answer for this entity is the whole confirmed reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confidence {
    /// The two readings agree and the policy confirms the winning content
    /// record.
    Confirmed,
    Provisional(Provisional),
}

impl Confidence {
    /// The confidence for a refused claim (`claimed`) and an unconfirmed
    /// content record (`content`).
    pub fn of(claimed: bool, content: bool) -> Confidence {
        match (claimed, content) {
            (false, false) => Confidence::Confirmed,
            (true, false) => Confidence::Provisional(Provisional::Claimed),
            (false, true) => Confidence::Provisional(Provisional::Content),
            (true, true) => Confidence::Provisional(Provisional::ClaimedAndContent),
        }
    }

    /// The flag that the wire carries as `view.Entry.unconfirmed`.
    pub fn is_provisional(self) -> bool {
        matches!(self, Confidence::Provisional(_))
    }
}

/// One entity, as the folds see it at a moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry<E: Row> {
    pub genesis: Genesis,
    pub key: E::Key,
    /// The confirmed reading. For a todo, it is the candidate bindings, with
    /// `None` for open, the names of the candidate content records, the
    /// effects in force and the authored specs: one candidate, or the
    /// candidates of a conflict.
    pub reading: E::Reading,
    /// The claimed reading, where it disputes the confirmed one. A reader
    /// shows it and never applies it.
    pub claim: Option<E::Reading>,
    pub confidence: Confidence,
    /// The entity's function and its value at the moment of the entry.
    pub price: Price,
    /// The registers of this entity with more than one write in the frontier,
    /// with the names of those writes.
    pub conflicts: BTreeMap<E::Register, Vec<Hash>>,
    /// Every object whose event names this entity, in causal order.
    pub stream: Vec<Hash>,
    /// The least instant that an event of `stream` carries, of any kind:
    /// the instant from which the entity exists.
    pub begun: Datetime,
}

impl<E: Row> Entry<E> {
    pub fn spec(&self) -> &Term {
        self.price.spec()
    }

    /// A number, `∅` (`Ok(None)`), or the unknown nodes where the function
    /// does not link at the moment. An entity on a loop reads `∅`. The
    /// unknown nodes print each call's finding in the library's words, with
    /// no name ([`Unlinked::named`] adds the names).
    pub fn value(&self) -> Result<Option<f64>, Unlinked<'_>> {
        match self.price.standing() {
            Standing::Value(value) => Ok(*value),
            Standing::OnLoop(_) => Ok(None),
            Standing::Unknown(nodes) => Err(Unlinked {
                nodes,
                home: &self.genesis,
                names: Named::none(),
            }),
        }
    }

    /// The function, linked against every todo's function: what to explain,
    /// sample or compile, stretch by stretch.
    pub fn linked(&self) -> &Linked {
        self.price.linked()
    }

    /// Why the function has no value, where it does not link at the moment.
    pub fn unlinked(&self) -> Option<Unlinked<'_>> {
        self.value().err()
    }

    /// The path of the loop through the entity, where it is on a loop at the
    /// moment.
    pub fn loop_path(&self) -> Option<&Path> {
        match self.price.standing() {
            Standing::OnLoop(path) => Some(path),
            Standing::Value(_) | Standing::Unknown(_) => None,
        }
    }

    /// The loop through the entity as a reader prints it, where it is on a
    /// loop at the moment.
    pub fn looped(&self) -> Option<Loop<'_>> {
        self.loop_path().map(|path| Loop {
            path,
            home: &self.genesis,
        })
    }

    /// Whether the entity exists at `t`: an event of its stream, of any
    /// kind, is dated at or before `t`. This is the one test of existence.
    /// A list of what exists at `t` keeps exactly the rows that pass it,
    /// open and closed (SPEC §6.7, law 87).
    pub fn exists_at(&self, t: Datetime) -> bool {
        self.begun <= t
    }
}

impl<P: Payload> Entry<TodoEvent<P>> {
    /// The confirmed candidate bindings.
    #[must_use]
    pub fn outcome(&self) -> &Candidates {
        &self.reading.outcome
    }

    /// The names of the candidate content records, sorted.
    ///
    /// The entry holds names and not records, because the host decides what a
    /// record means.
    #[must_use]
    pub fn content(&self) -> &[Hash] {
        &self.reading.content
    }

    pub fn is_open(&self) -> bool {
        self.reading.outcome == Candidates::from([None])
    }

    /// The lifecycle in the wire format: each candidate's constructor name in
    /// lower case, `"open"` for none, joined by `|` under a conflict. The
    /// string is a rendering, and [`Entry::outcome`] is the value.
    pub fn state(&self) -> String {
        lowered(&self.reading.outcome)
    }

    /// The instants of the bound candidates in the format of CPython's
    /// `isoformat(" ")`, joined by `|`, or `""` for an open todo.
    pub fn at(&self) -> String {
        let instants: Vec<String> = self
            .reading
            .outcome
            .iter()
            .flatten()
            .map(|binding| fpl::iso(binding.at()).replace('T', " "))
            .collect();
        instants.join("|")
    }

    /// The claimed state in the format of [`Entry::state`]. It is `""` where
    /// the two readings agree, and also where the claim is only that the todo
    /// is open, because the wire format requires it.
    pub fn claimed(&self) -> String {
        match &self.claim {
            Some(claim) if claim.outcome != Candidates::from([None]) => lowered(&claim.outcome),
            _ => String::new(),
        }
    }
}

/// The list order of SPEC §6.7: ascending in value, ties by (genesis, id),
/// then every row with no number, by (genesis, id).
pub fn list_order<E: Row>(a: &Entry<E>, b: &Entry<E>) -> Ordering {
    list_order_by(|entry| entry.value().ok().flatten(), |_| (), a, b)
}

/// The list order of [`list_order`], with the number of each row given by
/// `number` and a tie key given by `tie`. A program that lists rows by
/// another number than the row's own value, such as a price in a plan, gives
/// it as `number`. A program that lists the rows of several stores gives the
/// place of the row's store as `tie`. The order compares the number first,
/// then `tie`, then `(genesis, key)`.
pub fn list_order_by<E: Row, K: Ord>(
    number: impl Fn(&Entry<E>) -> Option<f64>,
    tie: impl Fn(&Entry<E>) -> K,
    a: &Entry<E>,
    b: &Entry<E>,
) -> Ordering {
    match (number(a), number(b)) {
        (Some(x), Some(y)) => x.total_cmp(&y),
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
    .then_with(|| tie(a).cmp(&tie(b)))
    .then_with(|| (&a.genesis, &a.key).cmp(&(&b.genesis, &b.key)))
}

/// `state`'s and `claimed`'s shared spelling.
fn lowered(candidates: &Candidates) -> String {
    let names: Vec<&str> = candidates
        .iter()
        .map(|binding| match binding {
            None => "open",
            Some(Outcome::Completed(_)) => "completed",
            Some(Outcome::Cancelled(_)) => "cancelled",
        })
        .collect();
    names.join("|")
}

/// Every entity that the DAG mentions, as the folds see it at `t`, per
/// genesis and by key (SPEC §6.7).
///
/// An entity whose events are all dated after `t` is still a row. Each row
/// is the link of its node in the set of the DAG's prodromes, the legacy
/// prodrome included, under the confirmed environment (law 18 (c)). Where the
/// row is on a loop at `t`, its standing holds the path of `loop_path`.
///
/// Each function is expanded with the bodies that `bodies` holds for its
/// prodrome ([`fold::stores`]), and a row whose walk reaches a call that
/// does not expand does not link, with the call's finding. A reader of a
/// store that holds no `Defined` gives the empty [`fpl::Library`].
///
/// `entries(nodes, bodies, t, policy)` is [`entries_with`] with no other
/// store.
///
/// # Errors
///
/// Returns an error where [`fold::flatten`] cannot build a function.
pub fn entries<E: Row + History + Bind>(
    nodes: &[Node<E>],
    bodies: &fpl::Library,
    t: Datetime,
    policy: &impl Policy<E>,
) -> Result<Vec<Entry<E>>, ProdromeError> {
    entries_with(nodes, bodies, t, policy, &Stores::new())
}

/// The set of stores that the rows of `nodes` read at `t` under `policy`
/// (SPEC §7.2, law 114): each prodrome of `nodes`, as [`fold::stores`] reads
/// it, and each member of `others` whose prodrome `nodes` does not hold.
///
/// A member of `others` whose prodrome `nodes` holds is not used: the
/// reading of that prodrome is the reading of `nodes`. This holds for a
/// prodrome of `nodes` that holds only its `Genesis`, which
/// [`fold::stores`] gives no member, too: in its place, the set holds an
/// empty member. The names that `others` declares stay declared. Each
/// prodrome of `nodes` calls the bodies that `bodies` holds for it, and the
/// limit of the gas of one call is the policy's.
///
/// `others` is a set of stores of other DAGs, as [`fold::stores`] builds
/// one. For two directories of one store, a host builds `others` from the
/// union of their objects, so that the two copies are one member. Where the
/// prodromes of `nodes` and of the objects of `others` have distinct
/// geneses, the set is [`fold::stores`] over the union of those objects
/// (law 114). With no other store, it is `fold::stores` over `nodes`.
///
/// # Errors
///
/// Returns an error where [`fold::flatten`] cannot build a function.
pub fn stores_with<E: History + Bind>(
    nodes: &[Node<E>],
    bodies: &fpl::Library,
    t: Datetime,
    policy: &impl Policy<E>,
    others: &Stores,
) -> Result<Stores, ProdromeError> {
    set_of(
        nodes,
        bodies,
        &registers::fold(nodes),
        fpl::instant_of(t),
        policy,
        others,
    )
}

/// [`stores_with`], over the fold `state` of `nodes`.
fn set_of<E: History + Bind>(
    nodes: &[Node<E>],
    bodies: &fpl::Library,
    state: &Folded<E>,
    now: Instant,
    policy: &impl Policy<E>,
    others: &Stores,
) -> Result<Stores, ProdromeError> {
    let own = fold::stores(state, bodies, now, policy)?;
    let held: BTreeSet<fpl::Prodrome> = nodes
        .iter()
        .map(|node| fold::prodrome_of(node.genesis().as_ref()))
        .collect();
    let mut set = others.clone().limited(policy.limit());
    for prodrome in held {
        let member = match own.member(&prodrome) {
            Some(member) => member.clone(),
            None if others.member(&prodrome).is_some() => fpl::Member::default(),
            None => continue,
        };
        // The prodrome reads its own bodies, also where `others` holds
        // another copy of it.
        match (bodies.get(&prodrome), others.member(&prodrome)) {
            (Some(own), _) => set = set.defining(prodrome.clone(), own.clone()),
            (None, Some(_)) => set = set.defining(prodrome.clone(), Bodies::new()),
            (None, None) => {}
        }
        set = set.with(prodrome, member);
    }
    Ok(set)
}

/// The rows of `nodes`, as [`entries`] gives them, with prices that read the
/// set of [`stores_with`]: the prodromes of `nodes`, and the members of
/// `others` whose prodromes `nodes` does not hold.
///
/// Only the rows of `nodes` are listed. A row whose function holds no
/// qualified reference reads as in [`entries`]. A qualified reference to a
/// member of `others` reads that member. Where the geneses are distinct,
/// each row reads as the row of its node in [`entries`] over the union of
/// `nodes` and the objects of `others` (law 114).
///
/// # Errors
///
/// Returns an error where [`fold::flatten`] cannot build a function.
pub fn entries_with<E: Row + History + Bind>(
    nodes: &[Node<E>],
    bodies: &fpl::Library,
    t: Datetime,
    policy: &impl Policy<E>,
    others: &Stores,
) -> Result<Vec<Entry<E>>, ProdromeError> {
    Ok(read_with(nodes, bodies, t, policy, others)?.entries)
}

/// The rows of [`entries_with`], and the set of [`stores_with`] that their
/// prices read, built once.
#[derive(Debug, Clone, PartialEq)]
pub struct Read<E: Row> {
    /// The set of stores that every price of `entries` reads.
    pub set: Stores,
    pub entries: Vec<Entry<E>>,
}

/// The rows of `nodes` and the set that their prices read: [`entries_with`]
/// and [`stores_with`], with the set built once.
///
/// # Errors
///
/// Returns an error where [`fold::flatten`] cannot build a function.
pub fn read_with<E: Row + History + Bind>(
    nodes: &[Node<E>],
    bodies: &fpl::Library,
    t: Datetime,
    policy: &impl Policy<E>,
    others: &Stores,
) -> Result<Read<E>, ProdromeError> {
    let state = registers::fold(nodes);
    let now = fpl::instant_of(t);
    let set = set_of(nodes, bodies, &state, now, policy, others)?;
    // One value links every row, so a function that many rows read is
    // built once.
    let mut links = fpl::Links::new(&set);
    let mut out = Vec::new();
    for (genesis, prodrome) in state.prodromes() {
        let home = fold::prodrome_of(genesis.as_ref());
        let fpl::Member { specs, env } = set.member(&home).cloned().unwrap_or_default();
        for (key, stream) in prodrome {
            // A key with no write is no entity, and has no row.
            let Some(begun) = stream.iter().map(|stamp| stamp.event.at()).min() else {
                continue;
            };
            let registers = fold::read(stream, Some(now), policy);
            let reading = E::reading(&registers);
            // The readings differ only where the policy refuses a write.
            let claim = (!stream
                .iter()
                .all(|s| policy.standing(&s.name, &s.event).binds()))
            .then(|| E::reading(&fold::read(stream, Some(now), &Everything)))
            .filter(|claimed| E::disputes(&reading, claimed));
            let spec = specs
                .get(key.as_ref())
                .cloned()
                .unwrap_or_else(fpl::mk_absent);
            let node = fpl::Node::new(home.clone(), key.as_ref());
            let linked = links.link(&node);
            out.push(Entry {
                genesis: *genesis,
                key: key.clone(),
                confidence: Confidence::of(claim.is_some(), E::unconfirmed(&registers, policy)),
                claim,
                reading,
                price: Price::read(spec, linked, &node, &set, now, &env),
                conflicts: registers.conflicts(),
                stream: stream.iter().map(|stamp| stamp.name).collect(),
                begun,
            });
        }
    }
    Ok(Read { set, entries: out })
}

#[cfg(test)]
mod tests {
    use super::*;
    use prodrome_dag::dag::Dag;
    use prodrome_data::policy::Untrusted;
    use prodrome_fpl::fpl::mk_flat;
    use prodrome_todo::event::{mk_completed, mk_sealed, seal_hash, Actor};
    use prodrome_todo::reference::{mk_authored, Todo};

    type Event = TodoEvent<Todo>;

    fn at(day: u32) -> Datetime {
        Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
    }

    fn chain(events: Vec<Event>) -> Vec<Node<Event>> {
        let mut prev = None;
        let mut objects = Vec::new();
        for event in events {
            let envelope = mk_sealed(prev, event);
            let name = seal_hash(&envelope);
            prev = Some(name);
            objects.push((name, envelope));
        }
        objects
            .into_iter()
            .collect::<Dag<Event>>()
            .nodes()
            .expect("a chain")
    }

    fn authored(todo: &str, day: u32, actor: &str, spec: Option<Term>) -> Event {
        mk_authored(
            todo,
            at(day),
            actor,
            "todo",
            at(day),
            "body",
            spec,
            vec![],
            "",
            "",
            "",
            None,
            vec![],
            vec![],
            "",
        )
        .expect("valid")
    }

    fn roster() -> Untrusted {
        Untrusted::of([Actor::new("triage").expect("valid")])
    }

    #[test]
    fn a_claiming_completion_is_a_claim_and_the_entry_is_provisional() {
        let nodes = chain(vec![
            authored("alpha", 1, "ada", Some(mk_flat(0.25).expect("valid"))),
            mk_completed("alpha", at(3), "triage", "").expect("valid"),
        ]);
        let entries = entries(&nodes, &fpl::Library::new(), at(9), &roster()).expect("folds");
        let [entry] = &entries[..] else {
            panic!("one todo")
        };
        assert_eq!(
            *entry.outcome(),
            Candidates::from([None]),
            "the confirmed reading refuses the claim"
        );
        assert_eq!(entry.claimed(), "completed");
        assert_eq!(
            entry.confidence,
            Confidence::Provisional(Provisional::Claimed),
            "the claim alone, since ada wrote the content"
        );
        assert_eq!(
            entry.value(),
            Ok(Some(0.25)),
            "an open todo prices by its spec"
        );
        assert_eq!(entry.stream.len(), 2);
    }

    #[test]
    fn an_unconfirmed_record_makes_the_entry_provisional_without_a_claim() {
        let nodes = chain(vec![authored("alpha", 1, "triage", None)]);
        let entries = entries(&nodes, &fpl::Library::new(), at(9), &roster()).expect("folds");
        let [entry] = &entries[..] else {
            panic!("one todo")
        };
        assert_eq!(entry.claim, None);
        assert_eq!(
            entry.confidence,
            Confidence::Provisional(Provisional::Content)
        );
        assert_eq!(
            entry.content(),
            [*nodes[0].name()].as_slice(),
            "the name of the winning record, not the record"
        );
        assert_eq!(
            fpl::print_term(entry.spec()),
            "Absent()",
            "no spec and no checklist is no function: Absent"
        );
        assert_eq!(entry.value(), Ok(None), "and Absent reads ∅, not a number");
    }

    #[test]
    fn a_todo_whose_only_event_is_dated_after_the_moment_is_still_a_row() {
        let nodes = chain(vec![authored(
            "alpha",
            9,
            "ada",
            Some(mk_flat(0.5).expect("valid")),
        )]);
        let entries = entries(&nodes, &fpl::Library::new(), at(1), &roster()).expect("folds");
        let [entry] = &entries[..] else {
            panic!("one todo")
        };
        assert_eq!(entry.confidence, Confidence::Confirmed);
        assert!(entry.is_open());
        assert_eq!(entry.value(), Ok(None), "the chain knows no price yet");
        assert!(entry.content().is_empty(), "and no record yet");
        assert_eq!(entry.stream.len(), 1, "the object is still its stream");
    }

    #[test]
    fn a_resolved_todo_reads_one_and_carries_its_instant() {
        let nodes = chain(vec![
            authored("alpha", 1, "ada", Some(mk_flat(0.2).expect("valid"))),
            mk_completed("alpha", at(3), "ada", "").expect("valid"),
        ]);
        let entries = entries(&nodes, &fpl::Library::new(), at(9), &roster()).expect("folds");
        let [entry] = &entries[..] else {
            panic!("one todo")
        };
        assert_eq!(
            *entry.outcome(),
            Candidates::from([Some(Outcome::Completed(fpl::instant_of(at(3))))])
        );
        assert_eq!(entry.claim, None, "the two folds agree");
        assert_eq!(entry.confidence, Confidence::Confirmed);
        assert_eq!(entry.value(), Ok(Some(1.0)));
    }

    #[test]
    fn a_reference_prices_by_the_todo_it_names_and_its_lifecycle() {
        let group = fpl::mk_conj(
            vec![
                fpl::mk_ref("alpha".to_owned()).expect("valid"),
                fpl::mk_ref("beta".to_owned()).expect("valid"),
            ],
            -1.0,
        )
        .expect("valid");
        let nodes = chain(vec![
            authored("alpha", 1, "ada", Some(mk_flat(0.25).expect("valid"))),
            authored("beta", 1, "ada", Some(mk_flat(0.5).expect("valid"))),
            authored("group", 1, "ada", Some(group)),
            mk_completed("beta", at(3), "ada", "").expect("valid"),
        ]);
        let rows = entries(&nodes, &fpl::Library::new(), at(2), &roster()).expect("folds");
        // The harmonic mean of 0.25 and 0.5 while both are open ...
        assert_eq!(rows[2].key.as_str(), "group");
        let value = |row: &Entry<Event>| row.value().expect("linked").expect("a value");
        assert!((value(&rows[2]) - 1.0 / 3.0).abs() < 1e-12);
        // ... and of 0.25 and 1.0 once beta is done.
        let rows = entries(&nodes, &fpl::Library::new(), at(9), &roster()).expect("folds");
        assert!((value(&rows[2]) - 0.4).abs() < 1e-12);
        assert_eq!(rows[2].unlinked(), None);
    }

    #[test]
    fn a_reference_that_does_not_link_has_a_function_and_no_value() {
        let nodes = chain(vec![authored(
            "alpha",
            1,
            "ada",
            Some(fpl::mk_ref("ghost".to_owned()).expect("valid")),
        )]);
        let rows = entries(&nodes, &fpl::Library::new(), at(9), &roster()).expect("folds");
        assert_eq!(fpl::print_term(rows[0].spec()), "Ref(todo='ghost')");
        let ghost = fpl::Node::new(fpl::Prodrome::Legacy, "ghost");
        assert_eq!(
            rows[0].value().map_err(|unlinked| unlinked.nodes.clone()),
            Err(fpl::Unknown::node(ghost))
        );
        assert_eq!(
            rows[0].unlinked().map(|unlinked| unlinked.to_string()),
            Some("Ref(\"ghost\") names no known todo".to_owned())
        );
    }

    #[test]
    fn a_reference_to_a_known_todo_with_no_spec_links_to_absent() {
        let group = fpl::mk_conj(
            vec![
                fpl::mk_ref("alpha".to_owned()).expect("valid"),
                fpl::mk_ref("beta".to_owned()).expect("valid"),
                fpl::mk_ref("gamma".to_owned()).expect("valid"),
            ],
            -1.0,
        )
        .expect("valid");
        let nodes = chain(vec![
            authored("alpha", 1, "ada", Some(mk_flat(0.25).expect("valid"))),
            // A record with no spec, and a todo only ever created.
            authored("beta", 1, "ada", None),
            prodrome_todo::event::mk_created("gamma", at(1), "ada", "a note", "").expect("valid"),
            authored("group", 1, "ada", Some(group)),
        ]);
        let rows = entries(&nodes, &fpl::Library::new(), at(9), &roster()).expect("folds");
        let [alpha, beta, gamma, group] = &rows[..] else {
            panic!("four todos")
        };
        assert_eq!(alpha.value(), Ok(Some(0.25)));
        assert_eq!((beta.value(), gamma.value()), (Ok(None), Ok(None)));
        // The two absent members neither raise nor lower the mean.
        assert_eq!(group.value(), Ok(Some(0.25)));
        let fpl::Standing::Term(closed) = group.linked().at(fpl::instant_of(at(9))) else {
            panic!("the group links")
        };
        assert_eq!(
            fpl::print_term(&closed.term()),
            "Conj(terms=(Flat(value=0.25), Absent(), Absent()), p=-1.0)"
        );
    }

    #[test]
    fn a_list_puts_every_row_with_no_number_after_the_priced_ones_by_id() {
        let nodes = chain(vec![
            authored("delta", 1, "ada", Some(mk_flat(0.75).expect("valid"))),
            authored("gamma", 1, "ada", None),
            authored("beta", 1, "ada", Some(mk_flat(0.25).expect("valid"))),
            authored(
                "alpha",
                1,
                "ada",
                Some(fpl::mk_ref("ghost".to_owned()).expect("valid")),
            ),
            authored("epsilon", 1, "ada", Some(mk_flat(0.25).expect("valid"))),
        ]);
        let mut rows = entries(&nodes, &fpl::Library::new(), at(9), &roster()).expect("folds");
        rows.sort_by(list_order);
        let order: Vec<&str> = rows.iter().map(|row| row.key.as_str()).collect();
        // Ascending in value, ties by id; then `absent` and the unlinked, by id.
        assert_eq!(order, ["beta", "epsilon", "delta", "alpha", "gamma"]);
    }

    #[test]
    fn the_confidence_of_no_asymmetry_is_confirmed() {
        assert_eq!(Confidence::of(false, false), Confidence::Confirmed);
        assert!(!Confidence::of(false, false).is_provisional());
        assert!(Confidence::of(true, true).is_provisional());
        assert_eq!(
            Confidence::of(true, true),
            Confidence::Provisional(Provisional::ClaimedAndContent)
        );
    }
}
