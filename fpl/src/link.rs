//! The link (SPEC §7.2): every reference of a todo's function bound to the
//! function of the node that it names, as a schedule of standings over all
//! of time (`docs/design-loops-heal.md`, section 3).
//!
//! The standing of a node at one instant is defined in section 1.2 of the
//! note; the module `standing` (feature `oracle`) holds that definition. This
//! module builds a schedule with finitely many knots that reads, at every
//! instant, what the definition reads there (law 94).
//!
//! THE CONSTRUCTION.
//!
//! 1. A search finds the strongly connected components of the graph whose
//!    edges are all the references of all the functions that the link
//!    reaches, in every branch. A component is CLEAN where no component that
//!    it reaches has a cycle and no node that it reaches is unknown. A clean
//!    node links as one `Term` stretch: its function with each reference
//!    replaced by the term of its target, as release 0.10 links it (law 98).
//! 2. The components are built from the bottom up, each after the
//!    components that its members read ([`Links`]). The knots of a
//!    component that is not clean are the knots of each `Piecewise` at a
//!    same-instant position of its members' functions, and the knots at
//!    which the standing of a node below, that a member reads, changes its
//!    case. Between two knots, the walk of section 1.2 takes the same steps
//!    at every instant.
//! 3. On each stretch, a member is on a loop where it lies on a cycle of the
//!    same-instant reads among the members, or reaches by such reads a member
//!    whose piece holds a moved read of a member: the member that a moved
//!    read names reaches every member, because it reads every piece.
//! 4. A member on no loop reads its piece in force on the stretch, with each
//!    nested `Piecewise` at a same-instant position cut to its branch, and
//!    each reference replaced: by `Absent` for a member on a loop, by the
//!    term of the target on the stretch for any other same-instant read, and
//!    by the target's whole schedule as one term for a moved read. A target
//!    that is `Unknown` on the stretch, or a moved read that reaches an
//!    unknown node in any piece, makes the member `Unknown` with those nodes.
//!    The members on no loop read each other along an acyclic graph, so the
//!    recursion ends.
//! 5. A node that a qualified reference reaches, and every node that it
//!    reads, is compiled against its own member's environment (SPEC §7.1)
//!    before another term holds it, so that its `After` and `Recur` nodes
//!    read their own history. The nodes that the linked term reaches by
//!    unqualified references alone are not compiled.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

use prodrome_data::topo::components;
use prodrome_term::schedule::Schedule;
use prodrome_term::term::{expand, Expanded, ExpandedF, KernelF, Term, Unexpanded, DEPTH};

use crate::chain;
use crate::fpl::{piecewise, Closed, Env, Instant, FIRST};
use crate::node::{Node, Prodrome};
use crate::stores::Stores;
use crate::unknown::Unknown;
use crate::walk::{Modes, Read};

/// What a linked term reads at one instant. A node on a loop reads `OnLoop`,
/// before all else. Otherwise a node whose walk meets nodes that the set
/// does not hold, or calls that did not expand, is `Unknown` with those
/// nodes and the calls' findings, and it does not link there. Otherwise it
/// reads a closed term.
///
/// The type `T` is what a reader made of the closed term: a value, an
/// explanation, a compiled term.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing<T = Closed> {
    Term(T),
    OnLoop,
    Unknown(Unknown),
}

impl<T> Standing<T> {
    /// Whether two standings are of one case, with one set of unknown nodes
    /// and calls where both are `Unknown`. Two terms are of one case.
    #[must_use]
    pub fn same_case<U>(&self, other: &Standing<U>) -> bool {
        match (self, other) {
            (Standing::Term(_), Standing::Term(_)) | (Standing::OnLoop, Standing::OnLoop) => true,
            (Standing::Unknown(one), Standing::Unknown(other)) => one == other,
            (Standing::Term(_), Standing::OnLoop | Standing::Unknown(_))
            | (Standing::OnLoop, Standing::Term(_) | Standing::Unknown(_))
            | (Standing::Unknown(_), Standing::Term(_) | Standing::OnLoop) => false,
        }
    }

    /// The standing with `f` applied to its term, where it holds one.
    pub fn map<U>(&self, f: impl FnOnce(&T) -> U) -> Standing<U> {
        match self {
            Standing::Term(term) => Standing::Term(f(term)),
            Standing::OnLoop => Standing::OnLoop,
            Standing::Unknown(unknown) => Standing::Unknown(unknown.clone()),
        }
    }
}

impl Standing {
    /// The standing as a term that another term holds: a loop reads `∅`, and
    /// an unknown node blocks the term.
    fn as_term(&self) -> Resolved {
        match self {
            Standing::Term(closed) => Ok(closed.clone()),
            Standing::OnLoop => Ok(absent()),
            Standing::Unknown(unknown) => Err(Blocked::Unknown(unknown.clone())),
        }
    }
}

/// The answer of a link: a schedule of [`Standing`]s over the time axis,
/// with finitely many knots and no two adjacent stretches alike.
///
/// The fields are private. A reader matches the standing at an instant
/// ([`Linked::at`]) or the standing of each stretch ([`Linked::schedule`]),
/// so it reaches a closed term only through the case that holds it.
///
/// [`link`] gives a `Linked` of closed terms. A reader that maps each term,
/// such as the chain compiler, gives a `Linked` of what it made.
#[derive(Debug, Clone, PartialEq)]
pub struct Linked<T = Closed>(Schedule<Standing<T>>);

impl<T: PartialEq> Linked<T> {
    /// The schedule `standings`, with each knot that repeats the standing
    /// before it removed.
    #[must_use]
    pub fn new(standings: Schedule<Standing<T>>) -> Linked<T> {
        Linked(standings.normal())
    }

    /// The schedule with `f` applied to the term of each `Term` stretch.
    #[must_use]
    pub fn map<U: PartialEq>(&self, mut f: impl FnMut(&T) -> U) -> Linked<U> {
        let head = self.0.head().map(&mut f);
        Linked::new(Schedule::of(
            head,
            self.0
                .knots()
                .iter()
                .map(|(at, standing)| (*at, standing.map(&mut f)))
                .collect(),
        ))
    }
}

impl<T> Linked<T> {
    /// The standing in force at `at`.
    #[must_use]
    pub fn at(&self, at: Instant) -> &Standing<T> {
        self.0.at(at)
    }

    /// Every stretch of the schedule: the standing before the first knot,
    /// and the standing from each knot on.
    #[must_use]
    pub fn schedule(&self) -> &Schedule<Standing<T>> {
        &self.0
    }

    /// The stretch in force at `at`: its standing, and the knot at which the
    /// next stretch starts, `None` where it lasts for ever.
    #[must_use]
    pub fn stretch(&self, at: Instant) -> (&Standing<T>, Option<Instant>) {
        let next = self.0.knots().partition_point(|(knot, _)| *knot <= at);
        (
            self.0.at(at),
            self.0.knots().get(next).map(|(knot, _)| *knot),
        )
    }
}

impl Linked {
    /// The link as one term, a function of the whole time axis: at each
    /// instant it reads what the standing there reads. A loop reads `∅`, and
    /// so does an instant at which the node does not link. A link of one
    /// `Term` stretch gives the term of that stretch.
    ///
    /// Law 265: `whole` read at any instant equals the standing there.
    #[must_use]
    pub fn whole(&self) -> Closed {
        piecewise(
            self.0
                .clone()
                .map(|standing| standing.as_term().unwrap_or_else(|_| absent())),
        )
    }

    /// The schedule from `from` until `until` (for ever where `None`) as one
    /// term: a loop reads `∅`, and an unknown node blocks the term.
    fn term_over(&self, from: Instant, until: Option<Instant>) -> Resolved {
        let (_, head) = self.0.since(from);
        let knots: Vec<&(Instant, Standing)> = self
            .0
            .knots()
            .iter()
            .filter(|(at, _)| *at > from && until.is_none_or(|until| *at < until))
            .collect();
        if knots.is_empty() {
            return head.as_term();
        }
        let mut blocked = Blocks::default();
        let head = blocked.take(head.as_term());
        let knots = knots
            .into_iter()
            .map(|(at, standing)| (*at, blocked.take(standing.as_term())))
            .collect();
        blocked.into_result(piecewise(Schedule::of(head, knots)))
    }
}

/// A closed term links to itself, as one `Term` stretch.
impl From<Closed> for Linked {
    fn from(closed: Closed) -> Linked {
        Linked(Schedule::constant(Standing::Term(closed)))
    }
}

/// The link of `node` in `stores` (SPEC §7.2): at each instant, the
/// standing of the note's section 1.2, read on the node's function expanded
/// with the bodies of its prodrome. A node whose prodrome or key `stores`
/// does not hold is `Unknown` with that node at every instant. A function
/// that holds no reference and no call links to itself.
///
/// The function is [`Links::link`] of a value made for this one node. A
/// reader that links many nodes of one set makes one [`Links`] and links
/// each node through it.
///
/// Law 94: the schedule read at any instant equals the definition there.
#[must_use]
pub fn link(node: &Node, stores: &Stores) -> Linked {
    Links::new(stores).link(node)
}

/// The link of `term`, a term that is no node's function, as if it were the
/// function of a node of `prodrome` that nothing refers to, expanded with the
/// bodies of `prodrome`. Such a term is on no loop: where it reads a node on
/// a loop, it reads `∅` there. A closed term links to itself.
///
/// The function is [`Links::link_term`] of a value made for this one term.
#[must_use]
pub fn link_term(term: &Term, prodrome: &Prodrome, stores: &Stores) -> Linked {
    Links::new(stores).link_term(term, prodrome)
}

/// Why a term cannot be built on a stretch: a member that reads a moved read
/// of its own component is on a loop, and an unknown node blocks the term.
/// A loop comes first.
#[derive(Debug, Clone, PartialEq)]
enum Blocked {
    OnLoop,
    Unknown(Unknown),
}

/// A term with each reference replaced, or why it cannot be built.
type Resolved = Result<Closed, Blocked>;

/// The reasons that the children of one term found, joined: every unknown
/// node and call that any child met, and a loop before them.
#[derive(Default)]
struct Blocks(Option<Blocked>);

impl Blocks {
    /// The term of `resolved`, or `Absent` in its place where it is blocked;
    /// the reason is kept, so the place holder is never read.
    fn take(&mut self, resolved: Resolved) -> Closed {
        match resolved {
            Ok(term) => term,
            Err(reason) => {
                self.0 = Some(match (self.0.take(), reason) {
                    (Some(Blocked::OnLoop), _) | (_, Blocked::OnLoop) => Blocked::OnLoop,
                    (None, Blocked::Unknown(unknown)) => Blocked::Unknown(unknown),
                    (Some(Blocked::Unknown(mut held)), Blocked::Unknown(unknown)) => {
                        held.extend(unknown);
                        Blocked::Unknown(held)
                    }
                });
                absent()
            }
        }
    }

    fn into_result(self, term: Closed) -> Resolved {
        match self.0 {
            None => Ok(term),
            Some(reason) => Err(reason),
        }
    }
}

/// The standing of an anonymous term or of a node read where it is not
/// compiled.
fn standing_of(resolved: Resolved) -> Standing {
    match resolved {
        Ok(term) => Standing::Term(term),
        Err(Blocked::OnLoop) => Standing::OnLoop,
        Err(Blocked::Unknown(unknown)) => Standing::Unknown(unknown),
    }
}

/// Where a node's function is read: in the prodrome of the term that is
/// linked, through unqualified references alone, or in its own member,
/// compiled against that member's environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Place {
    Root,
    Member,
}

/// How a reference names its node: `Ref(key)` in the reader's own prodrome,
/// or `RefIn(store, key)` in the member that `store` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Via {
    Own,
    Qualified,
}

impl Via {
    /// How a reference with the qualifier `store` names its node.
    fn of(store: Option<&str>) -> Via {
        match store {
            Some(_) => Via::Qualified,
            None => Via::Own,
        }
    }

    /// The place in which a reference read in `place` reads its node: a
    /// qualified reference reads its node in the node's member, as release
    /// 0.10 reads it.
    fn place(self, place: Place) -> Place {
        match self {
            Via::Own => place,
            Via::Qualified => Place::Member,
        }
    }
}

/// A place in which to read the node `to` that a function of `home`, read in
/// `place`, names, for the knots at which its case changes, which are the
/// same in every place.
fn place_of(home: &Prodrome, to: &Node, place: Place) -> Place {
    if to.prodrome == *home {
        place
    } else {
        Place::Member
    }
}

/// The nodes in places that a function of `home`, read in `place`, reads
/// through `targets`: each target in the place in which `cut` reads it, and
/// in the place in which `case_knots` reads its knots.
fn read_by<'t>(
    home: &'t Prodrome,
    place: Place,
    targets: &'t [(Node, Via)],
) -> impl Iterator<Item = (Node, Place)> + 't {
    targets.iter().flat_map(move |(to, via)| {
        let read = via.place(place);
        let knots = place_of(home, to, place);
        let other = (knots != read).then(|| (to.clone(), knots));
        std::iter::once((to.clone(), read)).chain(other)
    })
}

/// How the search of [`Links::settle`] reaches a node in a place: from
/// outside the node's component, where a schedule reads the node's whole
/// schedule, or from a member of its own component, which reads the node's
/// standing on each stretch.
#[derive(Debug, Clone, Copy)]
enum Reached {
    Entry,
    Inside,
}

/// The instants at which `cut` reads a term, and the component member whose
/// stretch it is.
#[derive(Debug, Clone, Copy)]
struct Scope {
    /// The component and the index of the stretch, where the term is the
    /// function of a member of a component that is not clean.
    own: Option<(usize, usize)>,
    from: Instant,
    until: Option<Instant>,
}

impl Scope {
    /// All of time: a term read in mode every piece.
    fn whole() -> Scope {
        Scope {
            own: None,
            from: FIRST,
            until: None,
        }
    }

    /// The stretch `index` of the instants `reps`, of the component `own`.
    fn of(own: Option<usize>, reps: &[Instant], index: usize) -> Scope {
        Scope {
            own: own.map(|component| (component, index)),
            from: reps[index],
            until: reps.get(index + 1).copied(),
        }
    }
}

/// The schedule whose stretch from `reps[i]` holds `standing(i)`. The first
/// of `reps` is the first instant of the axis, so its standing is the head.
fn schedule_of(
    reps: &[Instant],
    mut standing: impl FnMut(usize) -> Standing,
) -> Schedule<Standing> {
    let head = standing(0);
    Schedule::of(
        head,
        (1..reps.len())
            .map(|index| (reps[index], standing(index)))
            .collect(),
    )
}

/// One node of the graph that a link reaches.
struct Info<'s> {
    function: &'s Expanded,
    env: &'s Env,
    /// The nodes that the set holds and that a reference of the function, in
    /// any piece, names, each with how the reference names it.
    targets: Vec<(Node, Via)>,
    component: usize,
}

/// One strongly connected component of the graph of references.
struct Component {
    members: Vec<Node>,
    /// The unknown nodes and the calls that did not expand that the members
    /// reach through references in any piece.
    unknown: Unknown,
    /// No component that the members reach has a cycle, and they reach no
    /// unknown node and no call that did not expand.
    clean: bool,
}

/// The stretches of a component that is not clean, and the members on a
/// loop on each.
struct Stretches {
    reps: Vec<Instant>,
    loops: Vec<BTreeSet<Node>>,
}

/// The links of the nodes of one set of stores, built as a reader asks for
/// them and kept for the next question (`docs/design-loops-heal.md`,
/// section 3).
///
/// The value holds the graph of the references of every node that a link
/// has reached, its strongly connected components, the schedule of each
/// node in each place in which a function reads it, the stretches of each
/// component that is not clean, and the standing of each member on each
/// stretch. Each of these is a function of the set of stores and of its own
/// key alone: the schedule of a node depends only on the schedules of the
/// nodes that it reads. So a link through the value equals [`link`] of the
/// node made alone, in any order of the questions (law 117).
///
/// A reading that links every row of a set makes one value, so it builds
/// each function, component and stretch once and not once for each row.
/// The value builds the nodes in the order of the components, from the
/// bottom up, so a long chain of references costs no depth of the call
/// stack.
pub struct Links<'s> {
    stores: &'s Stores,
    nodes: BTreeMap<Node, Info<'s>>,
    /// The components, each after every component that its members read.
    components: Vec<Component>,
    linked: BTreeMap<(Node, Place), Rc<Linked>>,
    /// The nodes in places whose reads [`Links::settle`] has followed, so
    /// that every schedule below them that is read from outside its
    /// component is built.
    explored: BTreeSet<(Node, Place)>,
    stretches: BTreeMap<usize, Rc<Stretches>>,
    standings: BTreeMap<(Node, Place, usize), Standing>,
}

impl<'s> Links<'s> {
    /// The links of the nodes of `stores`, none built yet.
    #[must_use]
    pub fn new(stores: &'s Stores) -> Links<'s> {
        Links {
            stores,
            nodes: BTreeMap::new(),
            components: Vec::new(),
            linked: BTreeMap::new(),
            explored: BTreeSet::new(),
            stretches: BTreeMap::new(),
            standings: BTreeMap::new(),
        }
    }

    /// The set of stores that every link of the value reads.
    #[must_use]
    pub fn stores(&self) -> &'s Stores {
        self.stores
    }

    /// The link of `node` in the set, as [`link`] defines it.
    pub fn link(&mut self, node: &Node) -> Linked {
        let Some((function, _)) = self.stores.expanded(node) else {
            return Linked(Schedule::constant(Standing::Unknown(Unknown::node(
                node.clone(),
            ))));
        };
        if let Some(closed) = function.closed() {
            return Linked(Schedule::constant(standing_of(bounded(closed))));
        }
        self.settle([(node.clone(), Place::Root)]);
        Rc::unwrap_or_clone(self.linked(node, Place::Root))
    }

    /// The link of `term` as a function of a node of `prodrome` that
    /// nothing refers to, as [`link_term`] defines it.
    pub fn link_term(&mut self, term: &Term, prodrome: &Prodrome) -> Linked {
        let stores = self.stores;
        let term = &expand(term, stores.bodies(prodrome), stores.limit());
        if let Some(closed) = term.closed() {
            return Linked(Schedule::constant(standing_of(bounded(closed))));
        }
        let mut found = Vec::new();
        steps(stores, term, prodrome, Read::Moved, FIRST, &mut found);
        let references = found.len();
        let targets: Vec<(Node, Via)> = found
            .into_iter()
            .filter(|(to, _, _)| stores.expanded(to).is_some())
            .map(|(to, _, via)| (to, via))
            .collect();
        let held = targets.len() == references;
        self.settle(read_by(prodrome, Place::Root, &targets));
        // A term that reaches no cycle, no unknown node and no call that did
        // not expand links as one term, as a clean node does: its function
        // with each reference replaced, as release 0.10 links it (law 98).
        if held && findings(term).is_empty() && targets.iter().all(|(to, _)| self.is_clean(to)) {
            let resolved = self.cut(term, prodrome, Place::Root, Read::Moved, Scope::whole());
            return Linked(Schedule::constant(standing_of(resolved)));
        }
        let mut knots = BTreeSet::from([FIRST]);
        same_instant_knots(term, &mut knots);
        for (to, _) in &targets {
            self.case_knots(to, place_of(prodrome, to, Place::Root), &mut knots);
        }
        let reps: Vec<Instant> = knots.into_iter().collect();
        Linked::new(schedule_of(&reps, |index| {
            let scope = Scope::of(None, &reps, index);
            standing_of(self.cut(term, prodrome, Place::Root, Read::SameInstant, scope))
        }))
    }

    /// Every node that the function of `node` reaches by references, in
    /// every piece and at any depth, `node` included, where the set holds
    /// it, with the expanded function of each.
    pub(crate) fn reached(&mut self, node: &Node) -> BTreeMap<Node, &'s Expanded> {
        self.reach([node.clone()]);
        let mut reached = BTreeMap::new();
        let mut queue = VecDeque::from([node.clone()]);
        while let Some(next) = queue.pop_front() {
            if reached.contains_key(&next) {
                continue;
            }
            let Some(info) = self.nodes.get(&next) else {
                continue;
            };
            queue.extend(info.targets.iter().map(|(to, _)| to.clone()));
            reached.insert(next, info.function);
        }
        reached
    }

    /// Whether `node` is on a loop at `at`: whether its link reads `OnLoop`
    /// there, which is where the walk of its function comes back to it
    /// (law 94).
    pub(crate) fn on_loop(&mut self, node: &Node, at: Instant) -> bool {
        match self.stores.expanded(node) {
            Some((function, _)) if function.closed().is_none() => {
                self.settle([(node.clone(), Place::Root)]);
                matches!(self.linked(node, Place::Root).at(at), Standing::OnLoop)
            }
            Some(_) | None => false,
        }
    }

    /// Adds to the graph each node that `roots` reach and that it does not
    /// hold, and the components of those nodes. A node of the graph reaches
    /// no node outside it, so the components of the new nodes are
    /// components of the whole graph, and each comes after the components
    /// that it reads.
    fn reach(&mut self, roots: impl IntoIterator<Item = Node>) {
        let stores = self.stores;
        let mut added: BTreeSet<Node> = BTreeSet::new();
        let mut direct: BTreeMap<Node, Unknown> = BTreeMap::new();
        let mut queue: VecDeque<Node> = roots.into_iter().collect();
        while let Some(node) = queue.pop_front() {
            if self.nodes.contains_key(&node) {
                continue;
            }
            let Some((function, env)) = stores.expanded(&node) else {
                continue;
            };
            let mut found = Vec::new();
            steps(
                stores,
                function,
                &node.prodrome,
                Read::Moved,
                FIRST,
                &mut found,
            );
            let mut targets = Vec::new();
            let mut unknown = Unknown {
                calls: findings(function),
                ..Unknown::default()
            };
            for (to, _, via) in found {
                if stores.expanded(&to).is_some() {
                    queue.push_back(to.clone());
                    targets.push((to, via));
                } else {
                    unknown.nodes.insert(to);
                }
            }
            direct.insert(node.clone(), unknown);
            added.insert(node.clone());
            self.nodes.insert(
                node,
                Info {
                    function,
                    env,
                    targets,
                    component: 0,
                },
            );
        }
        // The search walks borrowed nodes, and each component clones its
        // members once.
        let found: Vec<Vec<Node>> = components(added.iter(), |node| {
            self.nodes
                .get(*node)
                .map(|info| info.targets.iter())
                .into_iter()
                .flatten()
                .map(|(to, _)| to)
                .filter(|to| added.contains(*to))
        })
        .into_iter()
        .map(|members| members.into_iter().cloned().collect())
        .collect();
        for members in found {
            let index = self.components.len();
            for member in &members {
                if let Some(info) = self.nodes.get_mut(member) {
                    info.component = index;
                }
            }
            let mut unknown = Unknown::default();
            let mut cycle = members.len() > 1;
            let mut below_clean = true;
            for member in &members {
                unknown.extend(direct.remove(member).unwrap_or_default());
                for (to, _) in self
                    .nodes
                    .get(member)
                    .map(|info| &info.targets)
                    .into_iter()
                    .flatten()
                {
                    match self.nodes.get(to).map(|info| info.component) {
                        Some(below) if below < index => {
                            unknown.extend(self.components[below].unknown.clone());
                            below_clean &= self.components[below].clean;
                        }
                        Some(_) => cycle = true,
                        None => {}
                    }
                }
            }
            let clean = !cycle && below_clean && unknown.is_empty();
            self.components.push(Component {
                members,
                unknown,
                clean,
            });
        }
    }

    /// Builds the schedule of each node in each place that a link of
    /// `roots`, nodes in places, reads from outside the node's component, in
    /// the order of the components, so that a schedule is built after the
    /// schedules of the components below that it reads. A member of a
    /// component that is not clean reads another member of its component
    /// through its standing on a stretch, which [`Links::standing_on`] builds
    /// when a schedule asks for it. So the call stack holds at most one
    /// component at a time, whatever the length of a chain of references.
    fn settle(&mut self, roots: impl IntoIterator<Item = (Node, Place)>) {
        let roots: Vec<(Node, Place)> = roots.into_iter().collect();
        self.reach(roots.iter().map(|(node, _)| node.clone()));
        let mut entered: BTreeSet<(Node, Place)> = BTreeSet::new();
        let mut order: Vec<(usize, Node, Place)> = Vec::new();
        let mut queue: VecDeque<((Node, Place), Reached)> =
            roots.into_iter().map(|key| (key, Reached::Entry)).collect();
        while let Some((key, reached)) = queue.pop_front() {
            if self.linked.contains_key(&key) {
                continue;
            }
            let Some(component) = self.nodes.get(&key.0).map(|info| info.component) else {
                continue;
            };
            match reached {
                Reached::Entry if entered.insert(key.clone()) => {
                    order.push((component, key.0.clone(), key.1));
                }
                Reached::Entry | Reached::Inside => {}
            }
            if !self.explored.insert(key.clone()) {
                continue;
            }
            let (node, place) = key;
            // A member reads the targets of its own function, and the
            // stretches of a component that is not clean read the case of
            // each node below that any member reads.
            let readers: Vec<&Node> = if self.components[component].clean {
                vec![&node]
            } else {
                self.components[component].members.iter().collect()
            };
            for reader in readers {
                let Some(info) = self.nodes.get(reader) else {
                    continue;
                };
                for (to, at) in read_by(&reader.prodrome, place, &info.targets) {
                    let inside = self.nodes.get(&to).map(|info| info.component) == Some(component);
                    match (inside, reader == &node) {
                        (false, _) => queue.push_back(((to, at), Reached::Entry)),
                        (true, true) => queue.push_back(((to, at), Reached::Inside)),
                        (true, false) => {}
                    }
                }
            }
        }
        order.sort_by_key(|(component, _, _)| *component);
        for (_, node, place) in order {
            self.linked(&node, place);
        }
    }

    /// Whether `node` is a node of the graph whose component is clean. A node
    /// that the set does not hold is not.
    fn is_clean(&self, node: &Node) -> bool {
        self.nodes
            .get(node)
            .is_some_and(|info| self.components[info.component].clean)
    }

    /// The schedule of `node`, a node of the graph, read in `place`.
    fn linked(&mut self, node: &Node, place: Place) -> Rc<Linked> {
        let key = (node.clone(), place);
        if let Some(linked) = self.linked.get(&key) {
            return Rc::clone(linked);
        }
        let Some((function, env, component)) = self
            .nodes
            .get(node)
            .map(|info| (info.function, info.env, info.component))
        else {
            return Rc::new(Linked(Schedule::constant(Standing::Unknown(
                Unknown::node(node.clone()),
            ))));
        };
        let linked = if self.components[component].clean {
            let resolved = self.cut(function, &node.prodrome, place, Read::Moved, Scope::whole());
            Linked(Schedule::constant(close(resolved, place, env)))
        } else {
            let stretches = self.stretches(component, place);
            Linked::new(schedule_of(&stretches.reps, |index| {
                self.standing_on(node, place, component, index)
            }))
        };
        let linked = Rc::new(linked);
        self.linked.insert(key, Rc::clone(&linked));
        linked
    }

    /// The standing of `node`, a member of `component`, on its stretch
    /// `index`, read in `place`.
    fn standing_on(
        &mut self,
        node: &Node,
        place: Place,
        component: usize,
        index: usize,
    ) -> Standing {
        let key = (node.clone(), place, index);
        if let Some(standing) = self.standings.get(&key) {
            return standing.clone();
        }
        let stretches = self.stretches(component, place);
        let standing = if stretches.loops[index].contains(node) {
            Standing::OnLoop
        } else {
            match self.nodes.get(node).map(|info| (info.function, info.env)) {
                Some((function, env)) => {
                    let scope = Scope::of(Some(component), &stretches.reps, index);
                    let resolved =
                        self.cut(function, &node.prodrome, place, Read::SameInstant, scope);
                    close(resolved, place, env)
                }
                None => Standing::Unknown(Unknown::node(node.clone())),
            }
        };
        self.standings.insert(key, standing.clone());
        standing
    }

    /// The stretches of `component`, and its members on a loop on each. The
    /// nodes below that its members read are read in the places that
    /// `place` gives them; the knots at which their case changes are the
    /// same in every place.
    fn stretches(&mut self, component: usize, place: Place) -> Rc<Stretches> {
        if let Some(stretches) = self.stretches.get(&component) {
            return Rc::clone(stretches);
        }
        let members = self.components[component].members.clone();
        let mut knots = BTreeSet::from([FIRST]);
        for member in &members {
            let Some((function, targets)) = self
                .nodes
                .get(member)
                .map(|info| (info.function, info.targets.clone()))
            else {
                continue;
            };
            same_instant_knots(function, &mut knots);
            for (to, _) in targets {
                if self.nodes.get(&to).map(|info| info.component) != Some(component) {
                    self.case_knots(&to, place_of(&member.prodrome, &to, place), &mut knots);
                }
            }
        }
        let reps: Vec<Instant> = knots.into_iter().collect();
        let loops = reps.iter().map(|at| self.loops(component, *at)).collect();
        let stretches = Rc::new(Stretches { reps, loops });
        self.stretches.insert(component, Rc::clone(&stretches));
        stretches
    }

    /// Adds to `knots` each knot at which the case of the standing of `node`,
    /// read in `place`, changes.
    fn case_knots(&mut self, node: &Node, place: Place, knots: &mut BTreeSet<Instant>) {
        if self.is_clean(node) || !self.nodes.contains_key(node) {
            return;
        }
        let linked = self.linked(node, place);
        let mut before = linked.0.head();
        for (at, standing) in linked.0.knots() {
            if !standing.same_case(before) {
                knots.insert(*at);
            }
            before = standing;
        }
    }

    /// The members of `component` on a loop at `at`: each member on a cycle
    /// of the same-instant reads among the members, and each member that
    /// reaches by such reads a member whose piece holds a moved read of a
    /// member.
    fn loops(&self, component: usize, at: Instant) -> BTreeSet<Node> {
        let members = &self.components[component].members;
        let inside = |node: &Node| {
            self.nodes
                .get(node)
                .is_some_and(|info| info.component == component)
        };
        let mut reads: BTreeMap<&Node, Vec<Node>> = BTreeMap::new();
        let mut escapes: Vec<&Node> = Vec::new();
        for member in members {
            let Some(info) = self.nodes.get(member) else {
                continue;
            };
            let mut found = Vec::new();
            steps(
                self.stores,
                info.function,
                &member.prodrome,
                Read::SameInstant,
                at,
                &mut found,
            );
            let mut same = Vec::new();
            let mut escape = false;
            for (to, read, _) in found {
                if inside(&to) {
                    match read {
                        Read::SameInstant => same.push(to),
                        Read::Moved => escape = true,
                    }
                }
            }
            if escape {
                escapes.push(member);
            }
            reads.insert(member, same);
        }
        let mut loops = BTreeSet::new();
        for cycle in components(members.iter().cloned(), |node| {
            reads.get(node).cloned().unwrap_or_default()
        }) {
            let on_cycle = match cycle.as_slice() {
                [one] => reads.get(one).is_some_and(|to| to.contains(one)),
                _ => true,
            };
            if on_cycle {
                loops.extend(cycle);
            }
        }
        let mut readers: BTreeMap<&Node, Vec<&Node>> = BTreeMap::new();
        for (from, tos) in &reads {
            for to in tos {
                readers.entry(to).or_default().push(from);
            }
        }
        let mut queue: VecDeque<&Node> = escapes.into_iter().collect();
        let mut reached: BTreeSet<&Node> = BTreeSet::new();
        while let Some(node) = queue.pop_front() {
            if reached.insert(node) {
                queue.extend(readers.get(node).into_iter().flatten().copied());
            }
        }
        loops.extend(reached.into_iter().cloned());
        loops
    }

    /// `term`, a term of a function of `home`, read in `read` and in
    /// `place`, with each nested `Piecewise` at a same-instant position cut
    /// to its branch at `scope.from`, and each reference replaced (step 4 of
    /// the construction). A moved read cuts nothing.
    fn cut(
        &mut self,
        term: &Expanded,
        home: &Prodrome,
        place: Place,
        read: Read,
        scope: Scope,
    ) -> Resolved {
        match term.out() {
            ExpandedF::Unexpanded(finding) => Err(Blocked::Unknown(Unknown::call(finding.clone()))),
            ExpandedF::Ref { store, entity } => {
                match self.stores.target(home, store.as_deref(), entity) {
                    None => Ok(absent()),
                    Some(to) => self.read(&to, Via::of(store.as_deref()).place(place), read, scope),
                }
            }
            ExpandedF::Kernel(layer) => match read.modes(layer) {
                Modes::Pieces(schedule) => match read {
                    Read::SameInstant => {
                        self.cut(schedule.at(scope.from), home, place, read, scope)
                    }
                    Read::Moved => {
                        let mut blocked = Blocks::default();
                        let head = self.cut(schedule.head(), home, place, read, scope);
                        let head = blocked.take(head);
                        let mut knots = BTreeMap::new();
                        for (at, piece) in schedule.knots() {
                            let piece = self.cut(piece, home, place, read, scope);
                            knots.insert(*at, blocked.take(piece));
                        }
                        blocked.into_result(piecewise(Schedule::of(head, knots)))
                    }
                },
                Modes::Children(layer) => {
                    let mut blocked = Blocks::default();
                    let rebuilt = layer.map(|(child, read)| {
                        let resolved = self.cut(child, home, place, *read, scope);
                        blocked.take(resolved)
                    });
                    blocked.into_result(Closed::new(rebuilt)).and_then(bounded)
                }
            },
        }
    }

    /// The term that a reference to `to`, read in `place`, reads in `read`
    /// on `scope`.
    fn read(&mut self, to: &Node, place: Place, read: Read, scope: Scope) -> Resolved {
        let Some(component) = self.nodes.get(to).map(|info| info.component) else {
            return Err(Blocked::Unknown(Unknown::node(to.clone())));
        };
        match (read, scope.own) {
            (Read::SameInstant, Some((own, index))) if own == component => {
                let loops = self.stretches(own, place);
                if loops.loops[index].contains(to) {
                    Ok(absent())
                } else {
                    self.standing_on(to, place, own, index).as_term()
                }
            }
            // A moved read of a member of the reader's own component reaches
            // the reader again, because the member reads every piece.
            (Read::Moved, Some((own, _))) if own == component => Err(Blocked::OnLoop),
            (Read::SameInstant, _) => self.linked(to, place).term_over(scope.from, scope.until),
            (Read::Moved, _) => {
                let unknown = &self.components[component].unknown;
                if unknown.is_empty() {
                    self.linked(to, place).term_over(FIRST, None)
                } else {
                    Err(Blocked::Unknown(unknown.clone()))
                }
            }
        }
    }
}

/// The standing of a resolved term read in `place`: compiled against `env`
/// in a member. The compiled term of a conflict can be deeper than the term
/// it compiles, so it keeps the bound too.
fn close(resolved: Resolved, place: Place, env: &Env) -> Standing {
    match (resolved, place) {
        (Ok(closed), Place::Member) => {
            standing_of(bounded(chain::compile(&closed, env).into_term()))
        }
        (resolved, Place::Root | Place::Member) => standing_of(resolved),
    }
}

/// `term`, where it is no deeper than [`DEPTH`]: the link gives no closed
/// term deeper (SPEC §7.2, "Depth"). A term too deep blocks the term that
/// holds it, as an unknown node does.
fn bounded(term: Closed) -> Resolved {
    if term.depth() > DEPTH {
        Err(Blocked::Unknown(Unknown::too_deep()))
    } else {
        Ok(term)
    }
}

/// Every reference of `term`, a term of a function of `home`, that names a
/// node, with the mode of the walk at it, in mode at `at` for `read`
/// `SameInstant` and every piece for `Moved`, and with how it names the
/// node.
fn steps(
    stores: &Stores,
    term: &Expanded,
    home: &Prodrome,
    read: Read,
    at: Instant,
    out: &mut Vec<(Node, Read, Via)>,
) {
    match term.out() {
        ExpandedF::Ref { store, entity } => {
            if let Some(to) = stores.target(home, store.as_deref(), entity) {
                out.push((to, read, Via::of(store.as_deref())));
            }
        }
        ExpandedF::Unexpanded(_) => {}
        ExpandedF::Kernel(layer) => match read.modes(layer) {
            Modes::Pieces(schedule) => {
                for piece in read.branches(schedule, at) {
                    steps(stores, piece, home, read, at, out);
                }
            }
            Modes::Children(layer) => {
                for (child, read) in layer.children() {
                    steps(stores, child, home, *read, at, out);
                }
            }
        },
    }
}

/// Adds to `knots` the knots of each `Piecewise` at a same-instant position
/// of `term`: the instants at which the branch that the walk takes changes.
fn same_instant_knots(term: &Expanded, knots: &mut BTreeSet<Instant>) {
    let layer = match term.out() {
        ExpandedF::Kernel(layer) => layer,
        ExpandedF::Ref { .. } | ExpandedF::Unexpanded(_) => return,
    };
    match Read::SameInstant.modes(layer) {
        Modes::Pieces(schedule) => {
            knots.extend(schedule.knots().iter().map(|(at, _)| *at));
            for piece in schedule.pieces() {
                same_instant_knots(piece, knots);
            }
        }
        Modes::Children(layer) => {
            for (child, read) in layer.children() {
                match read {
                    Read::SameInstant => same_instant_knots(child, knots),
                    Read::Moved => {}
                }
            }
        }
    }
}

/// The closed term `Absent`, which reads `∅` at every instant.
fn absent() -> Closed {
    Closed::new(KernelF::Absent)
}

/// The finding of every call of `term` that did not expand, in every piece.
fn findings(term: &Expanded) -> BTreeSet<Unexpanded> {
    let mut findings = BTreeSet::new();
    term.cata(|layer| {
        if let ExpandedF::Unexpanded(finding) = layer {
            findings.insert(finding);
        }
    });
    findings
}
