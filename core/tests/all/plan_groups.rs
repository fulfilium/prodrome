//! The groups of a store and the price of each todo against the root
//! (SPEC §7.6, `docs/design-plan-value.md`), on one small tree.
//!
//! The tree has a root `all of trip, home (offset 0.5)`, and a group
//! `trip`, `all of flights, hotel`. The root is strict, so the weakest member
//! decides. The situations are `flights`, `hotel` and `home`, and one action
//! moves each of them. The test builds the same tree again as one term, with
//! the kernel's constructors, and reads it with the kernel's objective. The
//! prices of the store must be the prices of that objective.

use std::collections::BTreeMap;

use crate::common::{self, chain_of};
use prodrome::event::{
    mk_cancelled, mk_completed, mk_effects_revised, mk_outcome, Bound, Effects, Level, Likelihood,
    Move, Share, TodoEvent,
};
use prodrome::fpl::{
    self, mk_flat, mk_mean, mk_offset, mk_piecewise, mk_ref, Env, Instant, Prodrome, Stores,
};
use prodrome::group::{Edge, Group, Referent, ALL_OF};
use prodrome::groups::{in_force, Accounted, Cause, Groups, Located, Moves, Plan, Root, Step};
use prodrome::plan::{self, Action, Objective, PLAN_EXPONENT};
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo as Payload};
use prodrome::term::{expand, Bodies, Member, Term, LIMIT};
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

/// The three situations of the small tree, each with its level.
const SITUATIONS: [(&str, f64); 3] = [("flights", 0.2), ("hotel", 0.8), ("home", 0.8)];

/// The actions of the small tree: `fly` raises `flights`, `stay` raises
/// `hotel` and `water` raises `home`, each to the level 1.
const RAISES: [(&str, &str); 3] = [("fly", "flights"), ("stay", "hotel"), ("water", "home")];

/// The effects of an action that raises `situation` to the level 1.
fn raising(situation: &str) -> Effects {
    let raise = Move {
        bound: Bound::AtLeast { level: Level::ONE },
        likelihood: Likelihood::CERTAIN,
    };
    Effects::Open {
        moves: [(id(situation), raise)].into(),
    }
}

/// The write of the effects of the todo `todo`, and the todo before it.
fn acting(todo: &str, effects: Effects) -> [Event; 2] {
    [
        written(todo, mk_flat(0.5).expect("valid")),
        mk_effects_revised(todo, common::at(2, 12, 0), "ada", effects, "").expect("valid"),
    ]
}

/// The log of the small tree and its three actions, and the log after each
/// todo of `done` is completed.
fn log(done: &[&str], home_offset: f64) -> Vec<Event> {
    let mut log = vec![
        written("flights", mk_flat(0.2).expect("valid")),
        written("hotel", mk_flat(0.8).expect("valid")),
        written("home", mk_flat(0.8).expect("valid")),
        written(
            "trip",
            group(vec![edge("flights", 0.0), edge("hotel", 0.0)]),
        ),
        written(
            "root",
            group(vec![edge("trip", 0.0), edge("home", home_offset)]),
        ),
    ];
    for (action, situation) in RAISES {
        log.extend(acting(action, raising(situation)));
    }
    log.extend(
        done.iter()
            .map(|todo| mk_completed(todo, common::at(2, 12, 0), "ada", "").expect("valid")),
    );
    log
}

/// What a reader of the legacy chain `log` holds: its rows, the instant of
/// the reading, the todos `situations` as its situations, and the stores.
fn rows_of(log: &[Event], situations: &[&str]) -> (Vec<Entry<Event>>, Instant, Moves, Stores) {
    let nodes = chain_of(log);
    let (when, policy) = (common::at(9, 12, 0), Untrusted::none());
    let rows = entries(&nodes, &fpl::Library::new(), when, &policy).expect("folds");
    let stores =
        stores_with(&nodes, &fpl::Library::new(), when, &policy, &Stores::new()).expect("reads");
    let moves = situations.iter().map(|name| at(name)).collect::<Moves>();
    (rows, fpl::instant_of(when), moves, stores)
}

/// The plan of the legacy chain `log`, priced under its root where it has
/// one, with the todos `situations` as its situations.
fn plan_with(log: &[Event], situations: &[&str]) -> Plan {
    let (rows, now, moves, stores) = rows_of(log, situations);
    match Groups::read(&rows, now, &stores).root(&Prodrome::Legacy) {
        Root::One(root) => Plan::read_with(&rows, &(Prodrome::Legacy, root), now, &moves, &stores),
        Root::Several(_) | Root::Missing => Plan::read_unpriced(&rows, now, &moves, &stores),
    }
    .expect("builds")
}

fn plan_of(log: &[Event]) -> Plan {
    plan_with(log, &SITUATIONS.map(|(name, _)| name))
}

/// What `read` finds in the kernel's objective over `tree`, where each
/// situation of `levels` is at its level and each key of `actions` is the
/// action beside it.
fn in_kernel<T>(
    tree: &Term,
    levels: &[(plan::Key, f64)],
    actions: &[(plan::Key, Action)],
    read: impl FnOnce(&Objective<'_>) -> T,
) -> T {
    let tree = expand(tree, &Bodies::default(), LIMIT);
    let situations: plan::Situations = levels
        .iter()
        .map(|(key, level)| (key.clone(), plan::progress(*level).expect("valid")))
        .collect();
    let actions: plan::Actions = actions.iter().cloned().collect();
    let env = Env::default();
    read(&Objective {
        tree: &tree,
        situations: &situations,
        actions: &actions,
        anchors: &plan::Anchors::default(),
        env: &env,
        envs: &[],
        now: fpl::instant_of(common::at(9, 12, 0)),
        exponent: PLAN_EXPONENT,
    })
}

/// The kernel's price of the action `name` of the legacy chain over `tree`,
/// where each situation of `levels` is at its level and each action of
/// `actions` has its effects on the situations outside `done`.
fn kernel_price(
    tree: &Term,
    levels: &[(&str, f64)],
    done: &[&str],
    actions: &[(&str, &Effects)],
    name: &str,
) -> f64 {
    let key = |name: &str| plan::Key::new(Prodrome::Legacy, name);
    let levels: Vec<_> = levels
        .iter()
        .map(|(name, level)| (key(name), *level))
        .collect();
    let actions: Vec<_> = actions
        .iter()
        .map(|(name, effects)| {
            let action = action_of(&Prodrome::Legacy, effects, |todo| !done.contains(&todo));
            (key(name), action)
        })
        .collect();
    in_kernel(tree, &levels, &actions, |objective| {
        objective.price(&plan::Plan::new(), &key(name))
    })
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
    let levels: Vec<(&str, f64)> = SITUATIONS
        .iter()
        .map(|(name, level)| (*name, if done.contains(name) { 1.0 } else { *level }))
        .collect();
    let effects: Vec<(&str, Effects)> = RAISES
        .iter()
        .map(|(action, situation)| (*action, raising(situation)))
        .collect();
    let actions: Vec<(&str, &Effects)> = effects.iter().map(|(name, e)| (*name, e)).collect();
    kernel_price(&small_tree(home_offset), &levels, done, &actions, name)
}

/// The gaps of `Plan::gaps_with` are the gaps of the kernel's objective over
/// the tree of the objective, by the todo of each situation. The store has
/// the situations `flights` and `hotel` under `trip`. The action `fly` moves
/// `flights` and its own situation, and no action moves `hotel`.
#[test]
fn the_gaps_of_a_plan_are_the_gaps_of_the_kernel_by_todo() {
    let mut store = vec![
        written("flights", mk_flat(0.2).expect("valid")),
        written("hotel", mk_flat(0.8).expect("valid")),
        written(
            "trip",
            group(vec![edge("flights", 0.0), edge("hotel", 0.0)]),
        ),
    ];
    store.extend(acting("fly", raising("flights")));
    let (rows, now, moves, stores) = rows_of(&store, &["flights", "hotel"]);
    let read =
        Plan::gaps_with(&rows, &at("trip"), now, &moves, &stores, Step::DEFAULT).expect("builds");

    let key = |name: &str| plan::Key::new(Prodrome::Legacy, name);
    let tree = mk_mean(
        ["flights", "hotel"]
            .map(|todo| Member {
                weight: 1.0,
                term: mk_ref(todo.to_owned()).expect("valid"),
            })
            .to_vec(),
        ALL_OF,
    )
    .expect("valid");
    let action = action_of(&Prodrome::Legacy, &raising("flights"), |_| true);
    let action = action.and_raising(&key("fly")).expect("valid");
    let kernel = in_kernel(
        &tree,
        &[
            (key("flights"), 0.2),
            (key("hotel"), 0.8),
            (key("fly"), 0.5),
        ],
        &[(key("fly"), action)],
        |objective| objective.gaps(&plan::Plan::new(), Step::DEFAULT),
    );
    let expected: BTreeMap<Located, plan::Gap> = kernel
        .into_iter()
        .map(|gap| (at(&gap.situation.key), gap))
        .collect();

    assert_eq!(read, expected);
    assert!(read[&at("flights")].cover > 0.0);
    assert_eq!(read[&at("hotel")].cover, 0.0);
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
    // A situation and a group have no price.
    for todo in ["flights", "hotel", "home", "trip", "root"] {
        assert_eq!(plan.price(&at(todo)), None, "{todo}");
    }
}

/// A resolved group is no group: a completed subgroup is a todo that reads 1,
/// and a cancelled group that no group names is not a second root.
#[test]
fn a_resolved_group_is_a_todo_that_is_done() {
    let mut done = log(&["trip"], 0.5);
    let plan = plan_with(&done, &["trip", "home"]);
    assert!(plan.group(&at("trip")).is_none());
    let price = plan.price(&at("water")).expect("priced");
    let reference = |todo: &str| mk_ref(todo.to_owned()).expect("valid");
    let member = |term: Term| Member { weight: 1.0, term };
    let home = mk_offset(0.5, reference("home")).expect("valid");
    let tree = mk_mean(vec![member(reference("trip")), member(home)], ALL_OF).expect("valid");
    let water = raising("home");
    let want = kernel_price(
        &tree,
        &[("trip", 1.0), ("home", 0.8)],
        &["trip"],
        &[("water", &water)],
        "water",
    );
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
        let plan = Plan::read_unpriced(&rows, now, &Moves::of(&rows), &stores).expect("builds");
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

/// The effects of an action: gains and costs on some situations, and a
/// deadline now and then. A missed level of a gain is not above its level.
fn some_effects() -> impl Strategy<Value = Effects> {
    let situation = prop::sample::select(SITUATIONS.to_vec()).prop_map(|(name, _)| id(name));
    let done = (
        0u32..3,
        0u32..=10,
        prop::sample::select(vec![0.3, 0.6, 1.0]),
    )
        .prop_map(|(kind, tenths, likelihood)| {
            let level = Level::new(f64::from(tenths) / 10.0).expect("a level");
            Move {
                bound: match kind {
                    0 => Bound::Closes {
                        share: Share::new(f64::from(tenths.max(1)) / 10.0).expect("a share"),
                    },
                    1 => Bound::AtLeast { level },
                    _ => Bound::AtMost { level },
                },
                likelihood: Likelihood::new(likelihood).expect("a likelihood"),
            }
        });
    let moves = prop::collection::btree_map(situation, (done, 0u32..=10), 0..=3);
    (prop::option::of(3u32..20), moves).prop_map(|(deadline, moves)| match deadline {
        None => Effects::Open {
            moves: moves
                .into_iter()
                .map(|(todo, (done, _))| (todo, done))
                .collect(),
        },
        Some(day) => Effects::Due {
            deadline: common::at(day, 12, 0),
            moves: moves
                .into_iter()
                .map(|(todo, (done, missed))| {
                    let ceiling = match done.bound {
                        Bound::AtLeast { level } => level.get(),
                        Bound::Closes { .. } | Bound::AtMost { .. } => 1.0,
                    };
                    let missed = (f64::from(missed) / 10.0).min(ceiling);
                    let missed = Level::new(missed).expect("a level");
                    (
                        todo,
                        mk_outcome(done, missed).expect("not above the done level"),
                    )
                })
                .collect(),
        },
    })
}

/// The action that some effects give, as the kernel states it. It holds the
/// moves to the todos that are open: no action moves a settled todo (law 248).
fn action_of(store: &Prodrome, effects: &Effects, open: impl Fn(&str) -> bool) -> Action {
    let key = |todo: &prodrome::event::TodoId| plan::Key::new(store.clone(), todo.as_str());
    match effects {
        Effects::Open { moves } => Action::Open(
            moves
                .iter()
                .filter(|(todo, _)| open(todo.as_str()))
                .map(|(todo, done)| (key(todo), *done))
                .collect(),
        ),
        Effects::Due { deadline, moves } => Action::Due {
            deadline: fpl::instant_of(*deadline),
            moves: moves
                .iter()
                .filter(|(todo, _)| open(todo.as_str()))
                .map(|(todo, outcome)| (key(todo), *outcome))
                .collect(),
        },
    }
}

proptest! {
    #![proptest_config(common::cases::cases(256))]

    /// Law 173: the price of each open todo that is not a situation is the
    /// price of the kernel over the tree of the root, the situations of the
    /// store, and the actions that the effects in force of the todos give on
    /// the situations that are open.
    /// A group and a situation have no price.
    #[test]
    fn under_stated_each_open_action_has_the_price_of_the_kernel(
        book in some_effects(),
        pay in some_effects(),
        done in prop::sample::subsequence(vec!["flights", "hotel"], 0..=2),
    ) {
        let mut store = log(&done, 0.5);
        for (todo, effects) in [("book", &book), ("pay", &pay)] {
            store.push(written(todo, mk_flat(0.5).expect("valid")));
            store.push(
                mk_effects_revised(todo, common::at(2, 12, 0), "ada", effects.clone(), "")
                    .expect("valid"),
            );
        }
        let plan = plan_of(&store);
        let levels: Vec<(&str, f64)> = SITUATIONS
            .iter()
            .map(|(name, level)| (*name, if done.contains(name) { 1.0 } else { *level }))
            .collect();
        let actions = [("book", &book), ("pay", &pay)];
        for name in ["book", "pay"] {
            let want = kernel_price(&small_tree(0.5), &levels, &done, &actions, name);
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
/// is done, its groups, and its actions. An action moves situations of its
/// own store.
#[derive(Debug, Clone)]
struct Local {
    levels: [f64; 3],
    done: [bool; 3],
    groups: Vec<Grouped>,
    actions: Vec<Effects>,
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
        prop::collection::vec(some_effects(), 1..=2),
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

    fn key(&self, store: usize, todo: &str) -> plan::Key {
        plan::Key::new(self.prodrome(store), todo)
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
    for (k, effects) in local.actions.iter().enumerate() {
        log.extend(acting(&format!("a{k}"), effects.clone()));
    }
    log
}

/// What a plan reads of some stores of a universe.
struct Read {
    rows: Vec<prodrome::view::Entry<Event>>,
    stores: Stores,
    moves: Moves,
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
        moves: Moves::of(&rows),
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
        &read.moves,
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

/// The situation that the effects of an action name, as the index of the
/// situation in its store.
fn situation_index(name: &str) -> usize {
    SITUATIONS
        .iter()
        .position(|(situation, _)| *situation == name)
        .expect("a situation of the store")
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

/// The kernel's input for some stores: the level of each situation, and
/// each action.
struct KernelInput {
    levels: Vec<(plan::Key, f64)>,
    actions: Vec<(plan::Key, Action)>,
}

/// The kernel's input for the stores `kept` of `universe`: each situation at
/// its level, and each action.
fn kernel_input(universe: &Universe, frame: &Frame, kept: &[usize]) -> KernelInput {
    let mut levels = Vec::new();
    let mut actions = Vec::new();
    for &n in kept {
        let local = &universe.stores[n];
        for (i, (name, _)) in SITUATIONS.iter().enumerate() {
            let level = if local.done[i] { 1.0 } else { local.levels[i] };
            levels.push((frame.key(n, name), level));
        }
        for (k, effects) in local.actions.iter().enumerate() {
            actions.push((
                frame.key(n, &format!("a{k}")),
                action_of(&frame.prodrome(n), effects, |situation| {
                    !local.done[situation_index(situation)]
                }),
            ));
        }
    }
    KernelInput { levels, actions }
}

/// The value of the kernel's objective over `tree`, and its price of each
/// action of `actions`, in order.
fn kernel_reading(tree: &Term, input: &KernelInput) -> (Option<f64>, Vec<f64>) {
    in_kernel(tree, &input.levels, &input.actions, |objective| {
        (
            objective.value(&plan::Plan::new()),
            input
                .actions
                .iter()
                .map(|(key, _)| objective.price(&plan::Plan::new(), key))
                .collect(),
        )
    })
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
    /// by their keys alone, as the plan of one store named them: equal to
    /// the last bit. The actions of the kernel move the open situations.
    #[test]
    fn law_194_one_store_is_an_instance(universe in a_universe(1, 1)) {
        let (frame, old) = (Frame::of(1), Frame::legacy());
        let read = read_of(&universe, &frame, &[0]);
        let input = kernel_input(&universe, &old, &[0]);
        let reference = |of: Of| kernel_reading(&tree(&universe, &old, of, &mut Vec::new()), &input);
        let actions = actions_of(&universe, &[0]);
        for objective in groups_of(&universe, &[0]) {
            let plan = priced(&read, &frame, objective);
            for group in groups_of(&universe, &[0]) {
                let located = frame.located(0, group.todo());
                prop_assert_eq!(plan.reading(&located), reference(group).0);
            }
            let (_, prices) = reference(objective);
            for ((store, k), price) in actions.iter().zip(prices) {
                let located = frame.located(*store, id(&format!("a{k}")));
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
        for ((store, k), price) in actions_of(&universe, &[0, 1]).into_iter().zip(prices) {
            prop_assert_eq!(plan.price(&frame.located(store, id(&format!("a{k}")))), Some(price));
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
        for n in 0..2 {
            for group in &mut universe.stores[n].groups {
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
    /// names no situation that an action moves, the price of the action
    /// under the group is 1.
    #[test]
    fn law_198_an_action_outside_the_objective_has_the_price_1(universe in a_universe(3, 3)) {
        let frame = Frame::of(3);
        let read = read_of(&universe, &frame, &[0, 1, 2]);
        for objective in groups_of(&universe, &[0, 1, 2]) {
            let plan = priced(&read, &frame, objective);
            let (named, _) = reached(&universe, objective, 3);
            for (store, k) in actions_of(&universe, &[0, 1, 2]) {
                let moves = universe.stores[store].actions[k].situations();
                if moves
                    .into_iter()
                    .all(|todo| !named.contains(&(store, situation_index(todo.as_str()))))
                {
                    let price = plan.price(&frame.located(store, id(&format!("a{k}")))).expect("priced");
                    prop_assert!((price - 1.0).abs() < 1e-9, "{price}");
                }
            }
        }
    }
}

/// The todos `bills`, `paid`, `late` and `weekly`, and the group `all` of
/// `root` and `bills`. Only the last three todos move `bills`, which starts
/// at 0.1, so each case has each cause of a step: `paid` raises it to at
/// least `floor` and is completed on the day `done`, the deadline of `late`
/// passes on the day `deadline` and caps it at `missed`, and `weekly` recurs
/// and closes `share` of what remains.
fn three_causes(done: u32, deadline: u32, floor: f64, missed: f64, share: f64) -> Vec<Event> {
    let bound = Move {
        bound: Bound::AtLeast {
            level: Level::new(floor).expect("a level"),
        },
        likelihood: Likelihood::CERTAIN,
    };
    let due = Effects::Due {
        deadline: common::at(deadline, 12, 0),
        moves: [(
            id("bills"),
            mk_outcome(bound, Level::new(missed).expect("a level")).expect("valid"),
        )]
        .into(),
    };
    let weekly = Effects::Open {
        moves: [(
            id("bills"),
            Move {
                bound: Bound::Closes {
                    share: Share::new(share).expect("a share"),
                },
                likelihood: Likelihood::CERTAIN,
            },
        )]
        .into(),
    };
    let raise = Effects::Open {
        moves: [(id("bills"), bound)].into(),
    };
    let mut log = vec![
        written("bills", mk_flat(0.1).expect("valid")),
        written("all", group(vec![edge("root", 0.0), edge("bills", 0.0)])),
    ];
    log.extend(acting("paid", raise));
    log.push(mk_completed("paid", common::at(done, 12, 0), "ada", "").expect("valid"));
    log.extend(acting("late", due));
    log.push(written("weekly", recurring("weekly")));
    log.push(mk_effects_revised("weekly", common::at(2, 12, 0), "ada", weekly, "").expect("valid"));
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
    /// the account of each member. Each case has a step of each cause, and the
    /// actions `book`, `pay`, `pack` and `ask` add random effects on the small
    /// tree. Each of them can be completed, and can recur.
    #[test]
    fn law_257_an_account_ends_at_the_level(
        effects in prop::collection::vec((some_effects(), any::<bool>()), 4),
        done in prop::collection::vec(
            (prop::sample::select(vec!["book", "pay", "pack", "ask"]), 1u32..10),
            0..4,
        ),
        (paid, deadline) in (2u32..9, 3u32..9),
        (floor, missed, share) in (4u32..10, 0u32..=5, 1u32..=10),
    ) {
        let mut log = log(&[], 0.5);
        log.extend(three_causes(
            paid,
            deadline,
            f64::from(floor) / 10.0,
            f64::from(missed) / 100.0,
            f64::from(share) / 10.0,
        ));
        for (todo, (effects, recurs)) in ["book", "pay", "pack", "ask"].into_iter().zip(effects) {
            let spec = if recurs { recurring(todo) } else { mk_flat(0.5).expect("valid") };
            log.push(written(todo, spec));
            log.push(
                mk_effects_revised(todo, common::at(2, 12, 0), "ada", effects, "").expect("valid"),
            );
        }
        for (todo, day) in done {
            log.push(mk_completed(todo, common::at(day, 12, 0), "ada", "").expect("valid"));
        }

        let situations = ["flights", "hotel", "home", "bills"];
        let (rows, now, moves, stores) = rows_of(&log, &situations);
        let plan = Plan::read_unpriced(&rows, now, &moves, &stores).expect("builds");
        let of = |todo: &Located| {
            Plan::account_with(&rows, todo, now, &moves, &stores).expect("accounts")
        };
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
        let cause = |by: &str| {
            let by = at(by);
            bills.steps.iter().find(|step| step.by == by).map(|step| step.cause)
        };
        let day = |day| fpl::instant_of(common::at(day, 12, 0));
        prop_assert_eq!(cause("paid"), Some(Cause::Done(day(paid))));
        prop_assert_eq!(cause("late"), Some(Cause::Missed(day(deadline))));
        prop_assert_eq!(cause("weekly"), Some(Cause::Recurs));
        let all = of(&at("all"));
        let is_group = matches!(&all, Some(Accounted::Group { .. }));
        prop_assert!(is_group);
        prop_assert!(all.is_some_and(|all| all.moved()));
    }
}
