//! The groups of a store and the price of each todo against the root
//! (SPEC §7.6, `docs/design-plan-value.md`), on one small tree.
//!
//! The tree has a root `all of trip, home (offset 0.5)`, and a group
//! `trip`, `all of flights, hotel`. The root is strict, so the weakest member
//! decides. The situations are `flights`, `hotel` and `home`, and one action
//! costs each of them. The test builds the same tree again as one term, with
//! the kernel's constructors, and reads it with the kernel's objective. The
//! prices of the store must be the prices of that objective.

use std::collections::BTreeMap;

use crate::common::{self, chain_of};
use prodrome::event::{mk_cancelled, mk_completed, mk_cost_revised, Left, TodoEvent};
use prodrome::fpl::{
    self, mk_decay, mk_flat, mk_mean, mk_offset, mk_piecewise, mk_ref, Env, Instant, Prodrome,
    Stores,
};
use prodrome::group::{Edge, Group, Referent, ALL_OF};
use prodrome::groups::{in_force, Accounted, Groups, Located, Plan, Root, Step};
use prodrome::plan::{self, Course, Fulfillment, Goal, Objective, Situation, PLAN_EXPONENT};
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo as Payload};
use prodrome::term::{expand, Bodies, Closed, Member, Term, LIMIT};
use prodrome::view::{entries, stores_with, Entry};
use proptest::prelude::*;

type Event = TodoEvent<Payload>;

fn id(text: &str) -> prodrome::event::TodoId {
    prodrome::event::TodoId::new(text).expect("a valid id")
}

/// The todo `text` of the legacy chain, which a log of `chain_of` is.
fn at(text: &str) -> Located {
    (Prodrome::Legacy, id(text))
}

fn written(todo: &str, spec: Term) -> Event {
    mk_authored(
        todo,
        common::at(1, 12, 0),
        "ada",
        "todo",
        common::at(1, 12, 0),
        "body",
        Some(spec),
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

fn group(edges: Vec<Edge>) -> Term {
    Group::new(ALL_OF, edges).expect("valid").term().clone()
}

fn edge(member: &str, offset: f64) -> Edge {
    Edge {
        member: Referent::Here(id(member)),
        weight: 1.0,
        offset,
    }
}

/// The three situations of the small tree, each with its level while the
/// action that costs it is open. With the action done, each reads 1.
const SITUATIONS: [(&str, f64); 3] = [("flights", 0.2), ("hotel", 0.8), ("home", 0.8)];

/// The actions of the small tree, each with the situation that it costs.
const RAISES: [(&str, &str); 3] = [("fly", "flights"), ("stay", "hotel"), ("water", "home")];

/// What an action leaves of each situation that it costs while it is not done,
/// and the day of its deadline.
#[derive(Debug, Clone)]
struct Action {
    leaves: BTreeMap<&'static str, f64>,
    due: Option<u32>,
}

impl Action {
    /// The action that leaves `left` of `situation`, with no deadline.
    fn on(situation: &'static str, left: f64) -> Action {
        Action {
            leaves: [(situation, left)].into(),
            due: None,
        }
    }

    fn spec(&self) -> Term {
        match self.due {
            None => mk_flat(0.5),
            Some(day) => {
                let end = fpl::instant_of(common::at(day, 12, 0));
                mk_decay(0.98, 0.0, end, chrono::Duration::days(5), None)
            }
        }
        .expect("valid")
    }
}

/// The actions of the small tree.
fn raising() -> [(String, Action); 3] {
    std::array::from_fn(|place| {
        let (action, situation) = RAISES[place];
        let (_, left) = SITUATIONS[place];
        (action.to_owned(), Action::on(situation, left))
    })
}

/// The todo `todo` with the function `spec`, and the writes of what it costs.
fn costing(todo: &str, spec: Term, action: &Action) -> Vec<Event> {
    let costs = action.leaves.iter().map(|(situation, left)| {
        let left = Left::new(*left).expect("in (0, 1]");
        mk_cost_revised(todo, common::at(2, 12, 0), "ada", id(situation), left, "").expect("valid")
    });
    std::iter::once(written(todo, spec)).chain(costs).collect()
}

/// The action `action` as the todo `todo`.
fn acting(todo: &str, action: &Action) -> Vec<Event> {
    costing(todo, action.spec(), action)
}

/// The log of the small tree and its three actions, and the log after each
/// todo of `done` is completed.
fn log(done: &[&str], home_offset: f64) -> Vec<Event> {
    let mut log = vec![
        written("flights", mk_flat(1.0).expect("valid")),
        written("hotel", mk_flat(1.0).expect("valid")),
        written("home", mk_flat(1.0).expect("valid")),
        written(
            "trip",
            group(vec![edge("flights", 0.0), edge("hotel", 0.0)]),
        ),
        written(
            "root",
            group(vec![edge("trip", 0.0), edge("home", home_offset)]),
        ),
    ];
    for (todo, action) in raising() {
        log.extend(acting(&todo, &action));
    }
    log.extend(
        done.iter()
            .map(|todo| mk_completed(todo, common::at(2, 12, 0), "ada", "").expect("valid")),
    );
    log
}

/// What a reader of the legacy chain `log` holds: its rows, the instant of
/// the reading, and the stores.
fn rows_of(log: &[Event]) -> (Vec<Entry<Event>>, Instant, Stores) {
    let nodes = chain_of(log);
    let (when, policy) = (common::at(9, 12, 0), Untrusted::none());
    let rows = entries(&nodes, &fpl::Library::new(), when, &policy).expect("folds");
    let stores =
        stores_with(&nodes, &fpl::Library::new(), when, &policy, &Stores::new()).expect("reads");
    (rows, fpl::instant_of(when), stores)
}

/// The plan of the legacy chain `log`, priced under its root where it has one.
fn plan_of(log: &[Event]) -> Plan {
    let (rows, now, stores) = rows_of(log);
    match Groups::read(&rows, now, &stores).root(&Prodrome::Legacy) {
        Root::One(root) => Plan::read_with(&rows, &(Prodrome::Legacy, root), now, &stores),
        Root::Several(_) | Root::Missing => Plan::read_unpriced(&rows, now, &stores),
    }
    .expect("builds")
}

/// The kernel's input for some stores.
#[derive(Default)]
struct World {
    situations: plan::Situations,
    todos: plan::Todos,
}

impl World {
    /// The world of one store.
    fn of(
        store: &Prodrome,
        levels: &[(&'static str, f64)],
        done: &[&str],
        actions: &[(String, Action)],
    ) -> World {
        let mut world = World::default();
        world.add(store, levels, done, actions);
        world
    }

    /// Add the store `store`. Each situation of `levels` reads its level where
    /// no open action costs it, and 1 where it is in `done`.
    fn add(
        &mut self,
        store: &Prodrome,
        levels: &[(&'static str, f64)],
        done: &[&str],
        actions: &[(String, Action)],
    ) {
        let key = |name: &str| plan::Key::new(store.clone(), name);
        let closed = |term: &Term| Closed::of(term).expect("no Ref and no Call");
        for (name, level) in levels {
            let costs: BTreeMap<_, _> = actions
                .iter()
                .filter_map(|(todo, action)| Some((key(todo), *action.leaves.get(name)?)))
                .filter(|(_, left)| *left < 1.0)
                .collect();
            let seen = closed(&mk_flat(*level).expect("valid"));
            let situation = if done.contains(name) {
                Situation::Settled
            } else if costs.is_empty() {
                Situation::Todo(seen)
            } else {
                Situation::Goal(Goal::new(vec![(seen, BTreeMap::new())], costs))
            };
            self.situations.insert(key(name), situation);
        }
        for (todo, action) in actions {
            let course = action.due.map(|_| Course::Once(closed(&action.spec())));
            let courses = course.into_iter().collect();
            self.todos.insert(key(todo), Fulfillment::Open(courses));
        }
    }

    /// What `read` finds in the kernel's objective over `tree` in this world.
    fn read<T>(&self, tree: &Term, read: impl FnOnce(&Objective<'_>) -> T) -> T {
        read(&Objective {
            tree: &expand(tree, &Bodies::default(), LIMIT),
            situations: &self.situations,
            todos: &self.todos,
            env: &Env::default(),
            envs: &[],
            now: fpl::instant_of(common::at(9, 12, 0)),
            exponent: PLAN_EXPONENT,
        })
    }

    /// The value of the objective over `tree`, and its price of each action of
    /// `actions`, in order.
    fn prices<'a>(
        &self,
        tree: &Term,
        actions: impl IntoIterator<Item = &'a plan::Key>,
    ) -> (Option<f64>, Vec<f64>) {
        self.read(tree, |objective| {
            let price = |key| objective.price(&plan::Plan::new(), key);
            (
                objective.value(&plan::Plan::new()),
                actions.into_iter().map(price).collect(),
            )
        })
    }
}

/// The kernel's price of the todo `name` of the legacy chain over `tree`, with
/// the situations of the small tree and the actions `actions`.
fn kernel_price(tree: &Term, done: &[&str], actions: &[(String, Action)], name: &str) -> f64 {
    let ones = SITUATIONS.map(|(name, _)| (name, 1.0));
    let world = World::of(&Prodrome::Legacy, &ones, done, actions);
    let (_, prices) = world.prices(tree, [&plan::Key::new(Prodrome::Legacy, name)]);
    prices[0]
}

/// The root `all of trip, home (offset home_offset)` of the small tree as one
/// term, where `trip` is `all of flights, hotel`.
fn small_tree(home_offset: f64) -> Term {
    let reference = |todo: &str| mk_ref(todo.to_owned()).expect("valid");
    let member = |term: Term| Member { weight: 1.0, term };
    let trip = mk_mean(
        vec![member(reference("flights")), member(reference("hotel"))],
        ALL_OF,
    )
    .expect("valid");
    let home = mk_offset(home_offset, reference("home")).expect("valid");
    mk_mean(vec![member(trip), member(home)], ALL_OF).expect("valid")
}

/// The kernel's price of each action of the small tree, where each todo of
/// `done` has the level 1.
fn small_price(done: &[&str], home_offset: f64, name: &str) -> f64 {
    kernel_price(&small_tree(home_offset), done, &raising(), name)
}

/// The gaps of `Plan::gaps_with` are the gaps of the kernel's objective over
/// the tree of the objective, by the todo of each situation. The store has
/// the situations `flights` and `hotel` under `trip`. The action `fly` costs
/// `flights`, and no action costs `hotel`, so the two ways to raise a
/// situation are both in it.
#[test]
fn the_gaps_of_a_plan_are_the_gaps_of_the_kernel_by_todo() {
    let levels = [("flights", 1.0), ("hotel", 0.8)];
    let actions = [("fly".to_owned(), Action::on("flights", 0.2))];
    let mut store: Vec<Event> = levels
        .iter()
        .map(|(name, level)| written(name, mk_flat(*level).expect("valid")))
        .collect();
    let members = levels.map(|(name, _)| edge(name, 0.0)).to_vec();
    store.push(written("trip", group(members)));
    store.extend(acting("fly", &actions[0].1));
    let (rows, now, stores) = rows_of(&store);
    let read = Plan::gaps_with(&rows, &at("trip"), now, &stores, Step::DEFAULT).expect("builds");

    let members = levels.map(|(todo, _)| Member {
        weight: 1.0,
        term: mk_ref(todo.to_owned()).expect("valid"),
    });
    let tree = mk_mean(members.to_vec(), ALL_OF).expect("valid");
    // The action has a level of its own, which no todo explains.
    let situated = [&levels[..], &[("fly", 0.5)]].concat();
    let world = World::of(&Prodrome::Legacy, &situated, &[], &actions);
    let expected: BTreeMap<Located, plan::Gap> = world
        .read(&tree, |objective| {
            objective.gaps(&plan::Plan::new(), Step::DEFAULT)
        })
        .into_iter()
        .map(|gap| (at(&gap.situation.key), gap))
        .collect();

    assert_eq!(read, expected);
    assert!(read[&at("flights")].cover > 0.0);
    assert!(read[&at("hotel")].cover > 0.0);
}

#[test]
fn a_price_is_the_price_of_the_kernel_over_the_tree_of_the_root() {
    let plan = plan_of(&log(&[], 0.5));
    for (action, _) in RAISES {
        let price = plan.price(&at(action)).expect("priced");
        let want = small_price(&[], 0.5, action);
        assert!(
            (price - want).abs() < 1e-12,
            "{action}: {price} against {want}"
        );
    }
    // The strict group makes its weakest member the urgent one.
    let price = |todo: &str| plan.price(&at(todo)).expect("priced");
    assert!(price("fly") < price("stay"));
    // The offset on the edge of `home` makes `home` count for less: without
    // the offset the price of the action that raises it is lower.
    let without = plan_of(&log(&[], 0.0));
    assert!(price("water") > without.price(&at("water")).expect("priced"));
    // A group, and a situation that an action costs, have no price.
    for todo in ["flights", "hotel", "home", "trip", "root"] {
        assert_eq!(plan.price(&at(todo)), None, "{todo}");
    }
}

/// A resolved group is no group: a completed subgroup is a todo that reads 1,
/// and a cancelled group that no group names is not a second root.
#[test]
fn a_resolved_group_is_a_todo_that_is_done() {
    let mut done = log(&["trip"], 0.5);
    let plan = plan_of(&done);
    assert!(plan.group(&at("trip")).is_none());
    let price = plan.price(&at("water")).expect("priced");
    let reference = |todo: &str| mk_ref(todo.to_owned()).expect("valid");
    let member = |term: Term| Member { weight: 1.0, term };
    let home = mk_offset(0.5, reference("home")).expect("valid");
    let tree = mk_mean(vec![member(reference("trip")), member(home)], ALL_OF).expect("valid");
    let key = plan::Key::new(Prodrome::Legacy, "water");
    let world = World::of(
        &Prodrome::Legacy,
        &[("trip", 1.0), ("home", 1.0)],
        &["trip"],
        &[("water".to_owned(), Action::on("home", 0.8))],
    );
    let (_, prices) = world.prices(&tree, [&key]);
    let want = prices[0];
    assert!((price - want).abs() < 1e-12, "{price} against {want}");

    done = log(&[], 0.5);
    done.push(written("old", mk_flat(0.4).expect("valid")));
    done.push(written("lastweek", group(vec![edge("old", 0.0)])));
    done.push(mk_cancelled("lastweek", common::at(2, 12, 0), "ada", "").expect("valid"));
    let plan = plan_of(&done);
    assert_eq!(plan.root(&Prodrome::Legacy), Root::One(id("root")));
    let price = plan.price(&at("fly")).expect("priced");
    let want = small_price(&[], 0.5, "fly");
    assert!((price - want).abs() < 1e-12, "{price} against {want}");
}

/// A todo that two groups name has both groups, in id order. A group
/// has the groups that name it, and a todo that no group names has none.
#[test]
fn a_todo_has_every_group_that_names_it_in_id_order() {
    let mut shared = log(&[], 0.5);
    shared.push(written("alpha", group(vec![edge("flights", 0.0)])));
    let plan = plan_of(&shared);
    let above = |todo: &str| -> Vec<String> {
        plan.groups_of(&at(todo))
            .map(|(_, group)| group.as_str().to_owned())
            .collect()
    };
    assert_eq!(above("flights"), ["alpha", "trip"]);
    assert_eq!(above("hotel"), ["trip"]);
    assert_eq!(above("trip"), ["root"]);
    assert!(above("root").is_empty());
    assert!(above("unknown").is_empty());
}

#[test]
fn a_todo_that_is_done_changes_the_prices_of_the_rest() {
    let plan = plan_of(&log(&["flights"], 0.5));
    let price = plan.price(&at("stay")).expect("priced");
    let want = small_price(&["flights"], 0.5, "stay");
    assert!((price - want).abs() < 1e-12);
    assert_ne!(
        price,
        plan_of(&log(&[], 0.5)).price(&at("stay")).expect("priced")
    );
}

/// A store of the four todos of `common::terms::TODOS`. Each todo is a flat
/// todo or a group of some of the others (a group may name itself or form a
/// loop), and some todos are completed.
fn a_store() -> impl Strategy<Value = Vec<Event>> {
    let todo = (
        prop::option::of(prop::sample::subsequence(
            common::terms::TODOS.to_vec(),
            1..=4,
        )),
        any::<bool>(),
    );
    prop::collection::vec(todo, common::terms::TODOS.len()).prop_map(|todos| {
        let mut log = Vec::new();
        for (name, (members, done)) in common::terms::TODOS.iter().zip(&todos) {
            let spec = match members {
                None => mk_flat(0.5).expect("valid"),
                Some(members) => group(members.iter().map(|member| edge(member, 0.0)).collect()),
            };
            log.push(written(name, spec));
            if *done {
                log.push(mk_completed(name, common::at(2, 12, 0), "ada", "").expect("valid"));
            }
        }
        log
    })
}

proptest! {
    #![proptest_config(common::cases::cases(256))]

    /// Law 159: the groups of the terms in force alone are the groups of the
    /// plan of the fold. For every todo, `Groups::of` the terms in force of
    /// the open todos gives the same root, group and groups above as
    /// `Plan::read_unpriced`.
    #[test]
    fn law_159_the_groups_of_the_terms_in_force_are_the_groups_of_the_plan(log in a_store()) {
        let (when, policy) = (common::at(9, 12, 0), Untrusted::none());
        let nodes = chain_of(&log);
        let rows = entries(&nodes, &fpl::Library::new(), when, &policy).expect("folds");
        let stores = stores_with(&nodes, &fpl::Library::new(), when, &policy, &Stores::new())
            .expect("reads");
        let now = fpl::instant_of(when);
        let plan = Plan::read_unpriced(&rows, now, &stores).expect("builds");
        let groups = Groups::of(
            &stores,
            rows.iter()
                .filter(|entry| entry.is_open())
                .map(|entry| ((Prodrome::Legacy, entry.key.clone()), in_force(entry.spec(), now))),
        );
        prop_assert_eq!(groups.root(&Prodrome::Legacy), plan.root(&Prodrome::Legacy));
        for name in common::terms::TODOS.iter().chain(&["unknown"]) {
            let todo = at(name);
            prop_assert_eq!(groups.group(&todo), plan.group(&todo));
            prop_assert!(groups.groups_of(&todo).eq(plan.groups_of(&todo)));
        }
    }

    /// Law 158: a group is read back from its term, also from the print of
    /// its term, and attaching the members that it holds changes nothing.
    /// Its rule names each member in the order of its term.
    #[test]
    fn law_158_a_group_is_read_back_from_its_term(
        exponent in prop::sample::select(vec![-32.0, -8.0, ALL_OF, -1.0, -0.5, 0.0]),
        members in prop::sample::subsequence(common::terms::TODOS.to_vec(), 1..=4),
        numbers in prop::collection::vec(
            (0.25f64..4.0, prop::sample::select(vec![0.0, 0.1, 0.5, 1.0])),
            4,
        ),
    ) {
        let edges: Vec<Edge> = members
            .iter()
            .zip(numbers)
            .map(|(member, (weight, offset))| Edge { member: Referent::Here(id(member)), weight, offset })
            .collect();
        let group = Group::new(exponent, edges).expect("valid");
        prop_assert_eq!(Group::of_term(group.term()), Some(group.clone()));
        let printed = fpl::parse_term(&fpl::print_term(group.term())).expect("prints a term");
        prop_assert_eq!(Group::of_term(&printed), Some(group.clone()));
        prop_assert_eq!(group.with(group.edges().to_vec()).expect("valid"), group.clone());
        let rule = group.rule();
        let mut from = 0;
        for member in &members {
            let at = rule[from..].find(member).expect("the rule names each member in order");
            from += at + member.len();
        }
    }
}

/// An action that costs some situations, with a deadline now and then.
fn an_action() -> impl Strategy<Value = Action> {
    let situation = prop::sample::select(SITUATIONS.to_vec()).prop_map(|(name, _)| name);
    let left = (1u32..=10).prop_map(|tenths| f64::from(tenths) / 10.0);
    (
        prop::option::of(3u32..20),
        prop::collection::btree_map(situation, left, 0..=3),
    )
        .prop_map(|(due, leaves)| Action { leaves, due })
}

proptest! {
    #![proptest_config(common::cases::cases(256))]

    /// Law 173: the price of each open todo that is not a situation is the
    /// price of the kernel over the tree of the root, the situations of the
    /// store, and what the open todos leave of them. A group and a situation
    /// that a todo costs have no price.
    #[test]
    fn law_173_each_open_action_has_the_price_of_the_kernel(
        book in an_action(),
        pay in an_action(),
        done in prop::sample::subsequence(vec!["flights", "hotel"], 0..=2),
    ) {
        let mut store = log(&done, 0.5);
        let mut actions = raising().to_vec();
        for (todo, action) in [("book", book), ("pay", pay)] {
            store.extend(acting(todo, &action));
            actions.push((todo.to_owned(), action));
        }
        let plan = plan_of(&store);
        for (name, _) in &actions {
            let want = kernel_price(&small_tree(0.5), &done, &actions, name);
            let price = plan.price(&at(name)).expect("an open action has a price");
            prop_assert!((price - want).abs() <= 1e-12, "{name}: {price} against {want}");
        }
        for name in ["flights", "hotel", "home", "trip", "root"] {
            prop_assert_eq!(plan.price(&at(name)), None);
        }
    }
}

// --- A set of stores that refer to each other ------------------------------------

/// The names of the groups of a generated store.
const GROUPS: [&str; 2] = ["g0", "g1"];

/// The name of a todo of a generated store: one of its situations, which are
/// the todos of `SITUATIONS`, or one of its groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Name {
    Situation(usize),
    Group(usize),
}

/// A todo of a generated set: the index of its store, and its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Of {
    store: usize,
    name: Name,
}

impl Of {
    fn todo(self) -> prodrome::event::TodoId {
        id(match self.name {
            Name::Situation(i) => SITUATIONS[i].0,
            Name::Group(j) => GROUPS[j],
        })
    }
}

/// The edge of a group to a todo of any store of the set.
#[derive(Debug, Clone)]
struct Link {
    of: Of,
    weight: f64,
    offset: f64,
}

#[derive(Debug, Clone)]
struct Grouped {
    exponent: f64,
    links: Vec<Link>,
}

/// One generated store: the level of each of its situations and whether it
/// is done, its groups, and its actions. An action costs situations of its
/// own store.
#[derive(Debug, Clone)]
struct Local {
    levels: [f64; 3],
    done: [bool; 3],
    groups: Vec<Grouped>,
    actions: Vec<Action>,
}

#[derive(Debug, Clone)]
struct Universe {
    stores: Vec<Local>,
}

/// The links of `links` with the later link to a todo that an earlier link
/// names left out, because a group names a member once.
fn distinct(links: Vec<Link>) -> Vec<Link> {
    let mut kept: Vec<Link> = Vec::new();
    for link in links {
        if !kept.iter().any(|seen| seen.of == link.of) {
            kept.push(link);
        }
    }
    kept
}

fn a_link(named: usize) -> impl Strategy<Value = Link> {
    let name = prop_oneof![
        (0..SITUATIONS.len()).prop_map(Name::Situation),
        (0..GROUPS.len()).prop_map(Name::Group),
    ];
    (
        0..named,
        name,
        prop::sample::select(vec![1.0, 2.0]),
        prop::sample::select(vec![0.0, 0.3, 0.5]),
    )
        .prop_map(|(store, name, weight, offset)| Link {
            of: Of { store, name },
            weight,
            offset,
        })
}

fn a_grouped(named: usize) -> impl Strategy<Value = Grouped> {
    (
        prop::sample::select(vec![-32.0, ALL_OF, -1.0, 0.0]),
        prop::collection::vec(a_link(named), 1..=3),
    )
        .prop_map(|(exponent, links)| Grouped {
            exponent,
            links: distinct(links),
        })
}

fn a_local(named: usize) -> impl Strategy<Value = Local> {
    (
        prop::array::uniform3(prop::sample::select(vec![0.0, 0.2, 0.5, 0.8, 1.0])),
        prop::array::uniform3(prop::sample::select(vec![false, false, false, true])),
        prop::collection::vec(a_grouped(named), 1..=GROUPS.len()),
        prop::collection::vec(an_action(), 1..=2),
    )
        .prop_map(|(levels, done, groups, actions)| Local {
            levels,
            done,
            groups,
            actions,
        })
}

/// `stores` stores that name each other. The first `closed` stores name only
/// the first `closed` stores.
fn a_universe(stores: usize, closed: usize) -> impl Strategy<Value = Universe> {
    (0..stores)
        .map(|n| a_local(if n < closed { closed } else { stores }))
        .collect::<Vec<_>>()
        .prop_map(|stores| Universe { stores })
}

/// How a store of a generated set is named.
#[derive(Clone, Copy)]
enum Naming {
    /// By its genesis.
    Genesis,
    /// As the legacy chain, which names each todo by its key alone, as the
    /// plan of one store named a todo.
    Legacy,
}

/// How a reading names the todos of a generated set.
struct Frame {
    hexes: Vec<String>,
    naming: Naming,
}

impl Frame {
    /// The frame of `stores` stores, each with a genesis of its own.
    fn of(stores: usize) -> Frame {
        Frame {
            hexes: (0..stores)
                .map(|n| crate::sets::genesis(&crate::sets::member(n, &[])))
                .collect(),
            naming: Naming::Genesis,
        }
    }

    /// The frame of one store that is the legacy chain.
    fn legacy() -> Frame {
        Frame {
            hexes: Vec::new(),
            naming: Naming::Legacy,
        }
    }

    fn prodrome(&self, store: usize) -> Prodrome {
        match self.naming {
            Naming::Legacy => Prodrome::Legacy,
            Naming::Genesis => Prodrome::Genesis(
                prodrome::event::Hash::new(self.hexes[store].as_str()).expect("a genesis"),
            ),
        }
    }

    fn located(&self, store: usize, todo: prodrome::event::TodoId) -> Located {
        (self.prodrome(store), todo)
    }

    /// The leaf of a tree that names `of`.
    fn leaf(&self, of: Of) -> Term {
        let todo = of.todo().as_str().to_owned();
        match self.naming {
            Naming::Legacy => mk_ref(todo).expect("valid"),
            Naming::Genesis => fpl::mk_ref_in(self.hexes[of.store].clone(), todo).expect("valid"),
        }
    }
}

/// The reference of the member `of` in a group of the store `own`.
fn referent(frame: &Frame, own: usize, of: Of) -> Referent {
    if of.store == own {
        Referent::Here(of.todo())
    } else {
        Referent::In {
            store: id(&frame.hexes[of.store]),
            todo: of.todo(),
        }
    }
}

/// The log of the store `n` of `universe`: its situations, some done, its
/// groups, and its actions.
fn log_of(universe: &Universe, frame: &Frame, n: usize) -> Vec<Event> {
    let local = &universe.stores[n];
    let mut log = Vec::new();
    for (i, (name, _)) in SITUATIONS.iter().enumerate() {
        log.push(written(name, mk_flat(local.levels[i]).expect("valid")));
        if local.done[i] {
            log.push(mk_completed(name, common::at(2, 12, 0), "ada", "").expect("valid"));
        }
    }
    for (j, group) in local.groups.iter().enumerate() {
        let edges = group
            .links
            .iter()
            .map(|link| Edge {
                member: referent(frame, n, link.of),
                weight: link.weight,
                offset: link.offset,
            })
            .collect();
        let term = Group::new(group.exponent, edges)
            .expect("valid")
            .term()
            .clone();
        log.push(written(GROUPS[j], term));
    }
    for (todo, action) in named_actions(local) {
        log.extend(acting(&todo, &action));
    }
    log
}

/// What a plan reads of some stores of a universe.
struct Read {
    rows: Vec<prodrome::view::Entry<Event>>,
    stores: Stores,
    now: fpl::Instant,
}

/// The rows of the stores `kept` of `universe`, in one DAG, and the set of
/// those stores. A store that is not kept is absent from the set, also where
/// a kept store names it.
fn read_of(universe: &Universe, frame: &Frame, kept: &[usize]) -> Read {
    let members: Vec<_> = kept
        .iter()
        .map(|&n| crate::sets::member(n, &log_of(universe, frame, n)))
        .collect();
    let store = crate::nest_histories::union(&members.iter().collect::<Vec<_>>());
    let nodes = crate::nest_histories::dag(&store).nodes().expect("whole");
    let (when, policy) = (common::at(9, 12, 0), Untrusted::none());
    let rows = entries(&nodes, &fpl::Library::new(), when, &policy).expect("folds");
    Read {
        stores: stores_with(&nodes, &fpl::Library::new(), when, &policy, &Stores::new())
            .expect("reads"),
        now: fpl::instant_of(when),
        rows,
    }
}

/// The plan of `read` under the objective `objective`.
fn priced(read: &Read, frame: &Frame, objective: Of) -> Plan {
    Plan::read_with(
        &read.rows,
        &frame.located(objective.store, objective.todo()),
        read.now,
        &read.stores,
    )
    .expect("builds")
}

/// The groups of the stores `kept`.
fn groups_of(universe: &Universe, kept: &[usize]) -> Vec<Of> {
    kept.iter()
        .flat_map(|&store| {
            (0..universe.stores[store].groups.len()).map(move |j| Of {
                store,
                name: Name::Group(j),
            })
        })
        .collect()
}

/// The actions of the stores `kept`, each as its store and its number.
fn actions_of(universe: &Universe, kept: &[usize]) -> Vec<(usize, usize)> {
    kept.iter()
        .flat_map(|&store| (0..universe.stores[store].actions.len()).map(move |k| (store, k)))
        .collect()
}

/// The tree of `of` from the definition: a group is the mean of its
/// members, a todo that is not a group is its leaf, and a group that is its
/// own member, at any depth, and a todo that no store holds read `∅`.
fn tree(universe: &Universe, frame: &Frame, of: Of, path: &mut Vec<Of>) -> Term {
    let Name::Group(j) = of.name else {
        return frame.leaf(of);
    };
    match universe.stores[of.store].groups.get(j) {
        Some(group) if !path.contains(&of) => {
            path.push(of);
            let members = group
                .links
                .iter()
                .map(|link| {
                    let child = tree(universe, frame, link.of, path);
                    let term = if link.offset == 0.0 {
                        child
                    } else {
                        mk_offset(link.offset, child).expect("valid")
                    };
                    Member {
                        weight: link.weight,
                        term,
                    }
                })
                .collect();
            path.pop();
            mk_mean(members, group.exponent).expect("valid")
        }
        Some(_) | None => fpl::mk_absent(),
    }
}

/// The names of the situations of `local` that are done.
fn done_of(local: &Local) -> Vec<&'static str> {
    SITUATIONS
        .iter()
        .zip(local.done)
        .filter(|(_, done)| *done)
        .map(|((name, _), _)| *name)
        .collect()
}

/// The actions of `local`, each with its name.
fn named_actions(local: &Local) -> Vec<(String, Action)> {
    let actions = local.actions.iter().enumerate();
    actions
        .map(|(k, action)| (format!("a{k}"), action.clone()))
        .collect()
}

/// The kernel's input for the stores `kept` of `universe`.
fn kernel_input(universe: &Universe, frame: &Frame, kept: &[usize]) -> World {
    let mut world = World::default();
    for &n in kept {
        let local = &universe.stores[n];
        let levels: Vec<(&'static str, f64)> = SITUATIONS
            .iter()
            .zip(local.levels)
            .map(|((name, _), level)| (*name, level))
            .collect();
        world.add(
            &frame.prodrome(n),
            &levels,
            &done_of(local),
            &named_actions(local),
        );
    }
    world
}

/// The value of the kernel's objective over `tree`, and its price of each
/// action of `world`, by store and then by name.
fn kernel_reading(tree: &Term, world: &World) -> (Option<f64>, BTreeMap<plan::Key, f64>) {
    let (value, prices) = world.prices(tree, world.todos.keys());
    (value, world.todos.keys().cloned().zip(prices).collect())
}

/// The situations that the tree of `of` names, and whether it names a
/// todo of the store `h`.
fn reached(universe: &Universe, of: Of, h: usize) -> (Vec<(usize, usize)>, bool) {
    fn walk(
        universe: &Universe,
        of: Of,
        h: usize,
        seen: &mut Vec<Of>,
        found: &mut (Vec<(usize, usize)>, bool),
    ) {
        found.1 |= of.store == h;
        match of.name {
            Name::Situation(i) => found.0.push((of.store, i)),
            Name::Group(j) => {
                if seen.contains(&of) {
                    return;
                }
                seen.push(of);
                if let Some(group) = universe.stores[of.store].groups.get(j) {
                    for link in &group.links {
                        walk(universe, link.of, h, seen, found);
                    }
                }
            }
        }
    }
    let mut found = (Vec::new(), false);
    walk(universe, of, h, &mut Vec::new(), &mut found);
    found
}

proptest! {
    #![proptest_config(common::cases::cases(256))]

    /// Law 194: one store is an instance. For a set of one store, under any
    /// of its groups, the reading of each group and the price of each action
    /// are the kernel's over the tree of the definition, with the todos named
    /// by their keys alone: equal to the last bit.
    #[test]
    fn law_194_one_store_is_an_instance(universe in a_universe(1, 1)) {
        let (frame, old) = (Frame::of(1), Frame::legacy());
        let read = read_of(&universe, &frame, &[0]);
        let input = kernel_input(&universe, &old, &[0]);
        let reference = |of: Of| kernel_reading(&tree(&universe, &old, of, &mut Vec::new()), &input);
        for objective in groups_of(&universe, &[0]) {
            let plan = priced(&read, &frame, objective);
            for group in groups_of(&universe, &[0]) {
                let located = frame.located(0, group.todo());
                prop_assert_eq!(plan.reading(&located), reference(group).0);
            }
            let (_, prices) = reference(objective);
            for (action, price) in prices {
                let located = frame.located(0, id(&action.key));
                prop_assert_eq!(plan.price(&located), Some(price));
            }
        }
    }

    /// Law 195: a referrer changes nothing. Adding a store that no store of
    /// the set names leaves the reading of each group, the root of each
    /// store, and the price of each action of the set under each group of
    /// the set unchanged.
    #[test]
    fn law_195_a_referrer_changes_nothing(universe in a_universe(3, 2)) {
        let frame = Frame::of(3);
        let (without, with) = (read_of(&universe, &frame, &[0, 1]), read_of(&universe, &frame, &[0, 1, 2]));
        for objective in groups_of(&universe, &[0, 1]) {
            let (alone, joined) = (priced(&without, &frame, objective), priced(&with, &frame, objective));
            for group in groups_of(&universe, &[0, 1]) {
                let located = frame.located(group.store, group.todo());
                prop_assert_eq!(alone.reading(&located), joined.reading(&located));
            }
            for (store, k) in actions_of(&universe, &[0, 1]) {
                let located = frame.located(store, id(&format!("a{k}")));
                prop_assert_eq!(alone.price(&located), joined.price(&located));
            }
            for store in 0..2 {
                prop_assert_eq!(alone.root(&frame.prodrome(store)), joined.root(&frame.prodrome(store)));
            }
        }
    }

    /// Law 196: inlining. Replacing the member `RefIn(h, k)` of a group `O`,
    /// where `k` is a group of `h` over situations, with the term of `k`, its
    /// own unqualified references qualified by `h`, leaves the reading of
    /// `O` and the price of each action unchanged.
    #[test]
    fn law_196_a_qualified_member_is_its_term_qualified(
        mut universe in a_universe(2, 2),
        weight in prop::sample::select(vec![1.0, 2.0]),
        offset in prop::sample::select(vec![0.0, 0.3, 0.5]),
    ) {
        // The group `g0` of store 1 names situations only, and the last group
        // of store 0 names it first.
        let inner = &mut universe.stores[1].groups[0];
        inner.links.retain(|link| matches!(link.of.name, Name::Situation(_)));
        if inner.links.is_empty() {
            inner.links.push(Link { of: Of { store: 1, name: Name::Situation(0) }, weight: 1.0, offset: 0.0 });
        }
        let inner = inner.clone();
        let inlined = Of { store: 1, name: Name::Group(0) };
        let last = universe.stores[0].groups.len() - 1;
        let outer = &mut universe.stores[0].groups[last];
        outer.links.insert(0, Link { of: inlined, weight, offset });
        outer.links = distinct(std::mem::take(&mut outer.links));
        let (outer, objective) = (outer.clone(), Of { store: 0, name: Name::Group(last) });

        let frame = Frame::of(2);
        let read = read_of(&universe, &frame, &[0, 1]);
        let plan = priced(&read, &frame, objective);
        // The term of `O`, with the member `RefIn(h, k)` replaced by the term
        // of `k`.
        let term_of = |link: &Link, child: Term| {
            if link.offset == 0.0 { child } else { mk_offset(link.offset, child).expect("valid") }
        };
        let members: Vec<Member<Term>> = outer.links.iter().map(|link| {
            let child = if link.of == inlined {
                let inner_members = inner.links.iter()
                    .map(|inner| Member { weight: inner.weight, term: term_of(inner, frame.leaf(inner.of)) })
                    .collect();
                mk_mean(inner_members, inner.exponent).expect("valid")
            } else {
                tree(&universe, &frame, link.of, &mut vec![objective])
            };
            Member { weight: link.weight, term: term_of(link, child) }
        }).collect();
        let by_hand = mk_mean(members, outer.exponent).expect("valid");
        let input = kernel_input(&universe, &frame, &[0, 1]);
        let (value, prices) = kernel_reading(&by_hand, &input);
        prop_assert_eq!(plan.reading(&frame.located(0, objective.todo())), value);
        for (action, price) in prices {
            prop_assert_eq!(plan.price(&(action.prodrome, id(&action.key))), Some(price));
        }
    }

    /// Law 197: the absent store is the identity. Where a store `h` is not in
    /// the set, a group reads as it reads with each member that names `h`
    /// removed, at any depth, and the reading names `h` in its lacks where
    /// its tree reaches a member of `h`.
    #[test]
    fn law_197_the_absent_store_is_the_identity(mut universe in a_universe(3, 3)) {
        // Each group of stores 0 and 1 keeps a member of its own store, so that
        // removing the members of store 2 leaves a group.
        for (n, local) in universe.stores.iter_mut().enumerate().take(2) {
            for group in &mut local.groups {
                group.links[0].of = Of { store: n, name: Name::Situation(0) };
                group.links = distinct(std::mem::take(&mut group.links));
            }
        }
        let mut removed = universe.clone();
        for local in &mut removed.stores {
            for group in &mut local.groups {
                group.links.retain(|link| link.of.store != 2);
            }
        }
        let frame = Frame::of(3);
        let (absent, identity) = (read_of(&universe, &frame, &[0, 1]), read_of(&removed, &frame, &[0, 1]));
        for objective in groups_of(&universe, &[0, 1]) {
            let (with, without) = (priced(&absent, &frame, objective), priced(&identity, &frame, objective));
            for group in groups_of(&universe, &[0, 1]) {
                let located = frame.located(group.store, group.todo());
                prop_assert_eq!(with.reading(&located), without.reading(&located));
            }
            for (store, k) in actions_of(&universe, &[0, 1]) {
                let located = frame.located(store, id(&format!("a{k}")));
                prop_assert_eq!(with.price(&located), without.price(&located));
            }
            let names_h = |plan: &Plan| {
                plan.lacks(&frame.located(objective.store, objective.todo()))
                    .iter()
                    .any(|lack| matches!(lack, fpl::Lack::Store { store, .. } if *store == frame.hexes[2]))
            };
            prop_assert_eq!(names_h(&with), reached(&universe, objective, 2).1);
            prop_assert!(!names_h(&without));
        }
    }

    /// Law 198: an action outside the objective. Where the tree of a group
    /// names no situation that an action costs, the price of the action
    /// under the group is 1.
    #[test]
    fn law_198_an_action_outside_the_objective_has_the_price_1(universe in a_universe(3, 3)) {
        let frame = Frame::of(3);
        let read = read_of(&universe, &frame, &[0, 1, 2]);
        for objective in groups_of(&universe, &[0, 1, 2]) {
            let plan = priced(&read, &frame, objective);
            let (named, _) = reached(&universe, objective, 3);
            for (store, k) in actions_of(&universe, &[0, 1, 2]) {
                let leaves = &universe.stores[store].actions[k].leaves;
                let costs = |place: usize| leaves.contains_key(SITUATIONS[place].0);
                if !named.iter().any(|(of, place)| *of == store && costs(*place)) {
                    let price = plan.price(&frame.located(store, id(&format!("a{k}")))).expect("priced");
                    prop_assert!((price - 1.0).abs() < 1e-9, "{price}");
                }
            }
        }
    }
}

/// The todos `bills`, `paid`, `late` and `weekly`, and the group `all` of
/// `root` and `bills`. The last three todos cost `bills`, which reads 0.9 with
/// them done. `paid` is completed on the day `done`, `late` has the deadline
/// `deadline`, which is before the day of the reading, and `weekly` recurs and
/// reads 0.7 on that day.
fn three_costs(done: u32, deadline: u32, lefts: [f64; 3]) -> Vec<Event> {
    let [paid, late, weekly] = lefts.map(|left| Action::on("bills", left));
    let late = Action {
        due: Some(deadline),
        ..late
    };
    let mut log = vec![
        written("bills", mk_flat(0.9).expect("valid")),
        written("all", group(vec![edge("root", 0.0), edge("bills", 0.0)])),
    ];
    log.extend(acting("paid", &paid));
    log.push(mk_completed("paid", common::at(done, 12, 0), "ada", "").expect("valid"));
    log.extend(acting("late", &late));
    log.extend(costing("weekly", recurring("weekly"), &weekly));
    log
}

/// A function of the todo `todo` that recurs. It reads 0.2 until the day 4
/// and 0.7 after it, so a link to it has a factor that is not 1.
fn recurring(todo: &str) -> Term {
    let flat = |level| mk_flat(level).expect("valid");
    let day = |day| fpl::instant_of(common::at(day, 12, 0));
    let pending = mk_piecewise(flat(0.2), vec![(day(4), flat(0.7))]).expect("valid");
    fpl::mk_recur(todo.to_owned(), day(1), flat(0.5), pending).expect("a recur")
}

/// Each account below `account` is the account of its todo, and has the level
/// that `plan` gives the todo.
fn members_agree(
    account: &Accounted<Located>,
    plan: &Plan,
    of: &impl Fn(&Located) -> Option<Accounted<Located>>,
) -> Result<(), TestCaseError> {
    match account {
        Accounted::Todo(_) => Ok(()),
        Accounted::Group { members, .. } => members.iter().try_for_each(|(member, below)| {
            let alone = of(member);
            prop_assert_eq!(Some(below), alone.as_ref());
            prop_assert_eq!(below.level(), plan.level(member));
            members_agree(below, plan, of)
        }),
    }
}

proptest! {
    #![proptest_config(common::cases::cases(256))]

    /// Law 257: for each todo and each group of a set, the level of
    /// `Plan::account_with` is `Plan::level`, and the account of a group holds
    /// the account of each member. Each case has a todo that is done, a todo
    /// that is late and a todo that recurs, and the actions `book`, `pay`,
    /// `pack` and `ask` add random costs on the small tree. Each of them can
    /// be completed, and can recur.
    #[test]
    fn law_257_an_account_ends_at_the_level(
        actions in prop::collection::vec((an_action(), any::<bool>()), 4),
        done in prop::collection::vec(
            (prop::sample::select(vec!["book", "pay", "pack", "ask"]), 1u32..10),
            0..4,
        ),
        (paid, deadline) in (2u32..9, 3u32..9),
        lefts in prop::array::uniform3(0.1f64..0.9),
    ) {
        let mut log = log(&[], 0.5);
        log.extend(three_costs(paid, deadline, lefts));
        for (todo, (action, recurs)) in ["book", "pay", "pack", "ask"].into_iter().zip(&actions) {
            let spec = if *recurs { recurring(todo) } else { action.spec() };
            log.extend(costing(todo, spec, action));
        }
        for (todo, day) in done {
            log.push(mk_completed(todo, common::at(day, 12, 0), "ada", "").expect("valid"));
        }

        let (rows, now, stores) = rows_of(&log);
        let plan = Plan::read_unpriced(&rows, now, &stores).expect("builds");
        let of = |todo: &Located| Plan::account_with(&rows, todo, now, &stores).expect("accounts");
        for row in &rows {
            let todo = (Prodrome::Legacy, row.key.clone());
            let account = of(&todo);
            prop_assert_eq!(account.as_ref().and_then(Accounted::level), plan.level(&todo));
            if let Some(account) = &account {
                members_agree(account, &plan, &of)?;
            }
        }

        let Some(Accounted::Todo(bills)) = of(&at("bills")) else {
            return Err(TestCaseError::fail("bills has the account of a todo"));
        };
        let [_, late, weekly] = lefts;
        prop_assert_eq!(bills.full, 0.9);
        prop_assert_eq!(
            bills.factors.into_iter().collect::<BTreeMap<_, _>>(),
            BTreeMap::from([
                (at("late"), late),
                (at("weekly"), weekly + (1.0 - weekly) * 0.7),
            ])
        );
        let all = of(&at("all"));
        let is_group = matches!(&all, Some(Accounted::Group { .. }));
        prop_assert!(is_group);
        prop_assert!(all.is_some_and(|all| all.held_down()));
    }
}
