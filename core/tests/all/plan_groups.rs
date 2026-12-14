//! The groups of a store and the price of each todo against the root
//! (SPEC §7.6, `docs/design-plan-value.md`), on one small tree.
//!
//! The tree has a root `all of trip, home (offset 0.5)`, and a group
//! `trip`, `all of flights, hotel`. The root is strict, so the weakest member
//! decides. The situations are `flights`, `hotel` and `home`, and one action
//! moves each of them. The test builds the same tree again as one term, with
//! the kernel's constructors, and reads it with the kernel's objective. The
//! prices of the store must be the prices of that objective.

use crate::common::{self, chain_of};
use prodrome::event::{
    mk_cancelled, mk_completed, mk_effects_revised, mk_outcome, Bound, Effects, Level, Likelihood,
    Move, TodoEvent,
};
use prodrome::fpl::{self, mk_flat, mk_mean, mk_offset, mk_ref, Env, Prodrome, Stores};
use prodrome::group::{Edge, Group, Referent, ALL_OF};
use prodrome::groups::{in_force, Groups, Located, Moves, Plan, Root};
use prodrome::plan::{self, Action, Objective, PLAN_EXPONENT};
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo as Payload};
use prodrome::term::{expand, Bodies, Member, Term, LIMIT};
use prodrome::view::{entries, stores_with};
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

/// The plan of the legacy chain `log`, priced under its root where it has
/// one, with the todos `situations` as its situations.
fn plan_with(log: &[Event], situations: &[&str]) -> Plan {
    let nodes = chain_of(log);
    let (when, policy) = (common::at(9, 12, 0), Untrusted::none());
    let rows = entries(&nodes, &fpl::Library::new(), when, &policy).expect("folds");
    let stores =
        stores_with(&nodes, &fpl::Library::new(), when, &policy, &Stores::new()).expect("reads");
    let (now, moves) = (
        fpl::instant_of(when),
        situations.iter().map(|name| at(name)).collect::<Moves>(),
    );
    match Groups::read(&rows, now, &stores).root(&Prodrome::Legacy) {
        Root::One(root) => Plan::read_with(&rows, &(Prodrome::Legacy, root), now, &moves, &stores),
        Root::Several(_) | Root::Missing => Plan::read_unpriced(&rows, now, &moves, &stores),
    }
    .expect("builds")
}

/// The plan of `log` with the situations of the small tree.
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
        env: &env,
        envs: &[],
        now: fpl::instant_of(common::at(9, 12, 0)),
        exponent: PLAN_EXPONENT,
    })
}

/// The kernel's price of the action `name` of the legacy chain over `tree`,
/// where each situation of `levels` is at its level and each action of
/// `actions` has its effects.
fn kernel_price(
    tree: &Term,
    levels: &[(&str, f64)],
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
        .map(|(name, effects)| (key(name), action_of(&Prodrome::Legacy, effects)))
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
    kernel_price(&small_tree(home_offset), &levels, &actions, name)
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
        any::<bool>(),
        0u32..=10,
        prop::sample::select(vec![0.3, 0.6, 1.0]),
    )
        .prop_map(|(gain, level, likelihood)| {
            let level = Level::new(f64::from(level) / 10.0).expect("a level");
            Move {
                bound: if gain {
                    Bound::AtLeast { level }
                } else {
                    Bound::AtMost { level }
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
                        Bound::AtMost { .. } => 1.0,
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

/// The action that some effects give, as the kernel states it.
fn action_of(store: &Prodrome, effects: &Effects) -> Action {
    let key = |todo: &prodrome::event::TodoId| plan::Key::new(store.clone(), todo.as_str());
    match effects {
        Effects::Open { moves } => Action::Open(
            moves
                .iter()
                .map(|(todo, done)| (key(todo), *done))
                .collect(),
        ),
        Effects::Due { deadline, moves } => Action::Due {
            deadline: fpl::instant_of(*deadline),
            moves: moves
                .iter()
                .map(|(todo, outcome)| (key(todo), *outcome))
                .collect(),
        },
    }
}

proptest! {
    #![proptest_config(common::cases::cases(256))]

    /// Law 173: the price of each open todo that is not a situation is the
    /// price of the kernel over the tree of the root, the situations of the
    /// store, and the actions that the effects in force of the todos give.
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
            let want = kernel_price(&small_tree(0.5), &levels, &actions, name);
            let price = plan.price(&at(name)).expect("an open action has a price");
            prop_assert!((price - want).abs() <= 1e-12, "{name}: {price} against {want}");
        }
        for name in ["flights", "hotel", "home", "trip", "root"] {
            prop_assert_eq!(plan.price(&at(name)), None);
        }
    }
}
