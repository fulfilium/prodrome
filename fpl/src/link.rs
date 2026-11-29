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
//! 2. The other components are built from the bottom up. The knots of a
//!    component are the knots of each `Piecewise` at a same-instant position
//!    of its members' functions, and the knots at which the standing of a
//!    node below, that a member reads, changes its case. Between two knots,
//!    the walk of section 1.2 takes the same steps at every instant.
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
use prodrome_term::term::{Term, TermF};

use crate::chain;
use crate::fpl::{mk_absent, piecewise, Closed, Env, Instant, FIRST};
use crate::node::{Node, Prodrome};
use crate::stores::Stores;
use crate::walk::Read;

/// What a linked term reads at one instant. A node on a loop reads `OnLoop`,
/// before all else. Otherwise a node whose walk meets nodes that the set
/// does not hold is `Unknown` with those nodes, and it does not link there.
/// Otherwise it reads a closed term.
///
/// The type `T` is what a reader made of the closed term: a value, an
/// explanation, a compiled term.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing<T = Closed> {
    Term(T),
    OnLoop,
    Unknown(BTreeSet<Node>),
}

impl<T> Standing<T> {
    /// Whether two standings are of one case, with one set of unknown nodes
    /// where both are `Unknown`. Two terms are of one case.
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
            Standing::Unknown(nodes) => Standing::Unknown(nodes.clone()),
        }
    }
}

impl Standing {
    /// The standing as a term that another term holds: a loop reads `∅`, and
    /// an unknown node blocks the term.
    fn as_term(&self) -> Resolved {
        match self {
            Standing::Term(closed) => Ok(closed.term().clone()),
            Standing::OnLoop => Ok(mk_absent()),
            Standing::Unknown(nodes) => Err(Blocked::Unknown(nodes.clone())),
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
/// standing of the note's section 1.2. A node whose prodrome or key `stores`
/// does not hold is `Unknown` with that node at every instant. A function
/// that holds no reference links to itself.
///
/// Law 94: the schedule read at any instant equals the definition there.
#[must_use]
pub fn link(node: &Node, stores: &Stores) -> Linked {
    let Some((function, _)) = stores.function(node) else {
        return Linked(Schedule::constant(Standing::Unknown(BTreeSet::from([
            node.clone(),
        ]))));
    };
    if let Some(closed) = Closed::of(function.clone()) {
        return Linked::from(closed);
    }
    let mut whole = Whole::new(stores);
    if let Some(term) = whole.root(node, function) {
        return Linked(Schedule::constant(Standing::Term(Closed::linked(term))));
    }
    let mut link = Link::new(stores, [node.clone()], whole.done);
    Rc::unwrap_or_clone(link.linked(node, Place::Root))
}

/// The link of `term`, a term that is no node's function, as if it were the
/// function of a node of `prodrome` that nothing refers to. Such a term is on
/// no loop: where it reads a node on a loop, it reads `∅` there. A closed term
/// links to itself.
#[must_use]
pub fn link_term(term: &Term, prodrome: &Prodrome, stores: &Stores) -> Linked {
    if let Some(closed) = Closed::of(term.clone()) {
        return Linked::from(closed);
    }
    let mut whole = Whole::new(stores);
    if let Some(term) = whole.term(term, prodrome, Place::Root) {
        return Linked(Schedule::constant(Standing::Term(Closed::linked(term))));
    }
    let mut targets = Vec::new();
    steps(stores, term, prodrome, Read::Moved, FIRST, &mut targets);
    let mut link = Link::new(
        stores,
        targets
            .iter()
            .filter(|(to, _)| stores.function(to).is_some())
            .map(|(to, _)| to.clone()),
        whole.done,
    );
    let mut knots = BTreeSet::from([FIRST]);
    same_instant_knots(term, &mut knots);
    for (to, _) in &targets {
        link.case_knots(to, place_of(prodrome, to, Place::Root), &mut knots);
    }
    let reps: Vec<Instant> = knots.into_iter().collect();
    Linked::new(schedule_of(&reps, |index| {
        let scope = Scope::of(None, &reps, index);
        standing_of(link.cut(term, prodrome, Place::Root, Read::SameInstant, scope))
    }))
}

/// THE FIRST ATTEMPT of a link, which is the link of release 0.10: a term
/// with each reference replaced by the whole function of the node that it
/// names, linked in turn, and compiled where it is read in a member. The
/// attempt gives up at the first reference to a node that the set does not
/// hold, and at the first reference to a node whose own substitution is in
/// progress, which closes a cycle of references in some piece. Where it does
/// not give up, no function that the term reaches, in any piece, is on a
/// cycle or names an unknown node, so the link is this one term at every
/// instant (law 98), and the attempt costs what the link of 0.10 cost.
struct Whole<'s> {
    stores: &'s Stores,
    /// The nodes whose substitution has ended, with their terms.
    done: BTreeMap<(Node, Place), Term>,
    /// The nodes whose substitution is in progress.
    path: Vec<(Node, Place)>,
}

impl<'s> Whole<'s> {
    fn new(stores: &'s Stores) -> Whole<'s> {
        Whole {
            stores,
            done: BTreeMap::new(),
            path: Vec::new(),
        }
    }

    /// `term`, a term of a function of `home` read in `place`, with each
    /// reference replaced, or `None` where the attempt gives up.
    fn term(&mut self, term: &Term, home: &Prodrome, place: Place) -> Option<Term> {
        term.try_cata(|layer| match layer {
            TermF::Ref { store, entity } => {
                match self.stores.target(home, store.as_deref(), &entity) {
                    None => Ok(mk_absent()),
                    Some(to) => {
                        let place = match store {
                            Some(_) => Place::Member,
                            None => place,
                        };
                        self.node(&to, place).ok_or(())
                    }
                }
            }
            TermF::Piecewise(schedule) => Ok(piecewise(schedule)),
            layer @ (TermF::Flat { .. }
            | TermF::Decay { .. }
            | TermF::Curve { .. }
            | TermF::Absent
            | TermF::Conj { .. }
            | TermF::Least { .. }
            | TermF::Offset { .. }
            | TermF::Importance { .. }
            | TermF::Gate { .. }
            | TermF::OffsetBy { .. }
            | TermF::Shift { .. }
            | TermF::Within { .. }
            | TermF::Periodic { .. }
            | TermF::After { .. }
            | TermF::Recur { .. }) => Ok(Term::new(layer)),
        })
        .ok()
    }

    /// `function`, the function of `node`, read where it is linked, with
    /// each reference replaced. The term is not kept, because no other node
    /// reads it unless it is on a cycle.
    fn root(&mut self, node: &Node, function: &Term) -> Option<Term> {
        self.path.push((node.clone(), Place::Root));
        let term = self.term(function, &node.prodrome, Place::Root);
        self.path.pop();
        term
    }

    /// The function of `node` read in `place`, with each reference replaced,
    /// and compiled against its member's environment in a member; `None`
    /// where the attempt gives up.
    fn node(&mut self, node: &Node, place: Place) -> Option<Term> {
        let key = (node.clone(), place);
        if let Some(term) = self.done.get(&key) {
            return Some(term.clone());
        }
        if self.path.contains(&key) {
            return None;
        }
        let (function, env) = self.stores.function(node)?;
        self.path.push(key.clone());
        let term = self.term(function, &node.prodrome, place);
        self.path.pop();
        let term = match (term?, place) {
            (term, Place::Root) => term,
            (term, Place::Member) => chain::compile(&Closed::linked(term), env)
                .into_term()
                .into_term(),
        };
        self.done.insert(key, term.clone());
        Some(term)
    }
}

/// Why a term cannot be built on a stretch: a member that reads a moved read
/// of its own component is on a loop, and an unknown node blocks the term.
/// A loop comes first.
#[derive(Debug, Clone, PartialEq)]
enum Blocked {
    OnLoop,
    Unknown(BTreeSet<Node>),
}

/// A term with each reference replaced, or why it cannot be built.
type Resolved = Result<Term, Blocked>;

/// The reasons that the children of one term found, joined: every unknown
/// node that any child met, and a loop before them.
#[derive(Default)]
struct Blocks(Option<Blocked>);

impl Blocks {
    /// The term of `resolved`, or `Absent` in its place where it is blocked;
    /// the reason is kept, so the place holder is never read.
    fn take(&mut self, resolved: Resolved) -> Term {
        match resolved {
            Ok(term) => term,
            Err(reason) => {
                self.0 = Some(match (self.0.take(), reason) {
                    (Some(Blocked::OnLoop), _) | (_, Blocked::OnLoop) => Blocked::OnLoop,
                    (None, Blocked::Unknown(nodes)) => Blocked::Unknown(nodes),
                    (Some(Blocked::Unknown(mut held)), Blocked::Unknown(nodes)) => {
                        held.extend(nodes);
                        Blocked::Unknown(held)
                    }
                });
                mk_absent()
            }
        }
    }

    fn into_result(self, term: Term) -> Resolved {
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
        Ok(term) => Standing::Term(Closed::linked(term)),
        Err(Blocked::OnLoop) => Standing::OnLoop,
        Err(Blocked::Unknown(nodes)) => Standing::Unknown(nodes),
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
    function: &'s Term,
    env: &'s Env,
    /// The nodes that the set holds and that a reference of the function, in
    /// any piece, names.
    targets: Vec<Node>,
    component: usize,
}

/// One strongly connected component of the graph of references.
struct Component {
    members: Vec<Node>,
    /// The unknown nodes that the members reach through references in any
    /// piece.
    unknown: BTreeSet<Node>,
    /// No component that the members reach has a cycle, and they reach no
    /// unknown node.
    clean: bool,
}

/// The stretches of a component that is not clean, and the members on a
/// loop on each.
struct Stretches {
    reps: Vec<Instant>,
    loops: Vec<BTreeSet<Node>>,
}

/// The state of one link: the graph, and the schedules built so far.
struct Link<'s> {
    stores: &'s Stores,
    nodes: BTreeMap<Node, Info<'s>>,
    components: Vec<Component>,
    linked: BTreeMap<(Node, Place), Rc<Linked>>,
    stretches: BTreeMap<usize, Rc<Stretches>>,
    standings: BTreeMap<(Node, Place, usize), Standing>,
}

impl<'s> Link<'s> {
    /// The graph that `roots`, nodes that `stores` holds, reach, with the
    /// terms of the nodes that the first attempt linked whole.
    fn new(
        stores: &'s Stores,
        roots: impl IntoIterator<Item = Node>,
        whole: BTreeMap<(Node, Place), Term>,
    ) -> Link<'s> {
        let mut nodes: BTreeMap<Node, Info<'s>> = BTreeMap::new();
        let mut direct: BTreeMap<Node, BTreeSet<Node>> = BTreeMap::new();
        let mut queue: VecDeque<Node> = roots.into_iter().collect();
        while let Some(node) = queue.pop_front() {
            if nodes.contains_key(&node) {
                continue;
            }
            let Some((function, env)) = stores.function(&node) else {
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
            let mut unknown = BTreeSet::new();
            for (to, _) in found {
                if stores.function(&to).is_some() {
                    queue.push_back(to.clone());
                    targets.push(to);
                } else {
                    unknown.insert(to);
                }
            }
            direct.insert(node.clone(), unknown);
            nodes.insert(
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
        let found: Vec<Vec<Node>> = components(nodes.keys(), |node| {
            nodes
                .get(*node)
                .map(|info| info.targets.iter())
                .into_iter()
                .flatten()
        })
        .into_iter()
        .map(|members| members.into_iter().cloned().collect())
        .collect();
        let mut built: Vec<Component> = Vec::with_capacity(found.len());
        for (index, members) in found.into_iter().enumerate() {
            for member in &members {
                if let Some(info) = nodes.get_mut(member) {
                    info.component = index;
                }
            }
            let mut unknown = BTreeSet::new();
            let mut cycle = members.len() > 1;
            let mut below_clean = true;
            for member in &members {
                unknown.extend(direct.remove(member).unwrap_or_default());
                for to in nodes
                    .get(member)
                    .map(|info| &info.targets)
                    .into_iter()
                    .flatten()
                {
                    match nodes.get(to).map(|info| info.component) {
                        Some(below) if below < index => {
                            unknown.extend(built[below].unknown.iter().cloned());
                            below_clean &= built[below].clean;
                        }
                        Some(_) => cycle = true,
                        None => {}
                    }
                }
            }
            let clean = !cycle && below_clean && unknown.is_empty();
            built.push(Component {
                members,
                unknown,
                clean,
            });
        }
        Link {
            stores,
            nodes,
            components: built,
            linked: whole
                .into_iter()
                .map(|(key, term)| {
                    let linked = Linked(Schedule::constant(Standing::Term(Closed::linked(term))));
                    (key, Rc::new(linked))
                })
                .collect(),
            stretches: BTreeMap::new(),
            standings: BTreeMap::new(),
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
                BTreeSet::from([node.clone()]),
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
                None => Standing::Unknown(BTreeSet::from([node.clone()])),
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
            for to in targets {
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
            for (to, read) in found {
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
        term: &Term,
        home: &Prodrome,
        place: Place,
        read: Read,
        scope: Scope,
    ) -> Resolved {
        match term.out() {
            TermF::Piecewise(schedule) => match read {
                Read::SameInstant => self.cut(schedule.at(scope.from), home, place, read, scope),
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
            TermF::Ref { store, entity } => {
                match self.stores.target(home, store.as_deref(), entity) {
                    None => Ok(mk_absent()),
                    // A qualified reference reads its node in the node's
                    // member, as release 0.10 reads it.
                    Some(to) => {
                        let place = match store {
                            Some(_) => Place::Member,
                            None => place,
                        };
                        self.read(&to, place, read, scope)
                    }
                }
            }
            layer @ (TermF::Flat { .. }
            | TermF::Decay { .. }
            | TermF::Curve { .. }
            | TermF::Absent
            | TermF::Conj { .. }
            | TermF::Least { .. }
            | TermF::Offset { .. }
            | TermF::Importance { .. }
            | TermF::Gate { .. }
            | TermF::OffsetBy { .. }
            | TermF::Shift { .. }
            | TermF::Within { .. }
            | TermF::Periodic { .. }
            | TermF::After { .. }
            | TermF::Recur { .. }) => {
                let mut reads = read.children(layer).into_iter().map(|(_, read)| read);
                let mut blocked = Blocks::default();
                let rebuilt = layer.map(|child| {
                    let read = reads.next().unwrap_or(read);
                    let resolved = self.cut(child, home, place, read, scope);
                    blocked.take(resolved)
                });
                blocked.into_result(Term::new(rebuilt))
            }
        }
    }

    /// The term that a reference to `to`, read in `place`, reads in `read`
    /// on `scope`.
    fn read(&mut self, to: &Node, place: Place, read: Read, scope: Scope) -> Resolved {
        let Some(component) = self.nodes.get(to).map(|info| info.component) else {
            return Err(Blocked::Unknown(BTreeSet::from([to.clone()])));
        };
        match (read, scope.own) {
            (Read::SameInstant, Some((own, index))) if own == component => {
                let loops = self.stretches(own, place);
                if loops.loops[index].contains(to) {
                    Ok(mk_absent())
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
/// in a member.
fn close(resolved: Resolved, place: Place, env: &Env) -> Standing {
    match (standing_of(resolved), place) {
        (Standing::Term(closed), Place::Member) => {
            Standing::Term(chain::compile(&closed, env).into_term())
        }
        (standing, Place::Root | Place::Member) => standing,
    }
}

/// Every reference of `term`, a term of a function of `home`, that names a
/// node, with the mode of the walk at it: in mode at `at` for `read`
/// `SameInstant`, and every piece for `Moved`.
fn steps(
    stores: &Stores,
    term: &Term,
    home: &Prodrome,
    read: Read,
    at: Instant,
    out: &mut Vec<(Node, Read)>,
) {
    match term.out() {
        TermF::Piecewise(schedule) => match read {
            Read::SameInstant => steps(stores, schedule.at(at), home, read, at, out),
            Read::Moved => {
                for piece in std::iter::once(schedule.head())
                    .chain(schedule.knots().iter().map(|(_, piece)| piece))
                {
                    steps(stores, piece, home, read, at, out);
                }
            }
        },
        TermF::Ref { store, entity } => {
            if let Some(to) = stores.target(home, store.as_deref(), entity) {
                out.push((to, read));
            }
        }
        layer @ (TermF::Flat { .. }
        | TermF::Decay { .. }
        | TermF::Curve { .. }
        | TermF::Absent
        | TermF::Conj { .. }
        | TermF::Least { .. }
        | TermF::Offset { .. }
        | TermF::Importance { .. }
        | TermF::Gate { .. }
        | TermF::OffsetBy { .. }
        | TermF::Shift { .. }
        | TermF::Within { .. }
        | TermF::Periodic { .. }
        | TermF::After { .. }
        | TermF::Recur { .. }) => {
            for (child, read) in read.children(layer) {
                steps(stores, child, home, read, at, out);
            }
        }
    }
}

/// Adds to `knots` the knots of each `Piecewise` at a same-instant position
/// of `term`: the instants at which the branch that the walk takes changes.
fn same_instant_knots(term: &Term, knots: &mut BTreeSet<Instant>) {
    match term.out() {
        TermF::Piecewise(schedule) => {
            knots.extend(schedule.knots().iter().map(|(at, _)| *at));
            for piece in std::iter::once(schedule.head())
                .chain(schedule.knots().iter().map(|(_, piece)| piece))
            {
                same_instant_knots(piece, knots);
            }
        }
        TermF::Ref { .. } => {}
        layer @ (TermF::Flat { .. }
        | TermF::Decay { .. }
        | TermF::Curve { .. }
        | TermF::Absent
        | TermF::Conj { .. }
        | TermF::Least { .. }
        | TermF::Offset { .. }
        | TermF::Importance { .. }
        | TermF::Gate { .. }
        | TermF::OffsetBy { .. }
        | TermF::Shift { .. }
        | TermF::Within { .. }
        | TermF::Periodic { .. }
        | TermF::After { .. }
        | TermF::Recur { .. }) => {
            for (child, read) in Read::SameInstant.children(layer) {
                match read {
                    Read::SameInstant => same_instant_knots(child, knots),
                    Read::Moved => {}
                }
            }
        }
    }
}
