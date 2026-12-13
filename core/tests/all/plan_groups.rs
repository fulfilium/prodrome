//! The groups of a store and the price of each todo against the root
//! (SPEC §7.6, `docs/design-plan-value.md`), on one small tree.
//!
//! The tree has a root `all of trip, home (offset 0.5)`, and a group
//! `trip`, `all of flights, hotel`. The root is strict, so the weakest member
//! decides. The test builds the same tree again as one term, with the
//! kernel's constructors, and reads it with the kernel's objective. The
//! prices of the store must be the prices of that objective.

use crate::common::{self, chain_of};
use prodrome::event::{
    mk_cancelled, mk_completed, mk_effects_revised, mk_outcome, Bound, Effects, Level, Likelihood,
    Move, TodoEvent,
};
use prodrome::fpl::{self, mk_flat, mk_mean, mk_offset, mk_ref, Env};
use prodrome::group::{Edge, Group, ALL_OF};
use prodrome::groups::{in_force, Groups, Moves, Plan, Root};
use prodrome::plan::{self, Action, Against, Leaf, Objective, PLAN_EXPONENT};
use prodrome::policy::Untrusted;
use prodrome::reference::{mk_authored, Todo as Payload};
use prodrome::term::{expand, Bodies, Member, Term, LIMIT};
use prodrome::view::entries;
use proptest::prelude::*;

type Event = TodoEvent<Payload>;

fn id(text: &str) -> prodrome::event::TodoId {
    prodrome::event::TodoId::new(text).expect("a valid id")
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
        member: id(member),
        weight: 1.0,
        offset,
    }
}

/// The log of the small tree, and the log after `done` is completed.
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
    log.extend(
        done.iter()
            .map(|todo| mk_completed(todo, common::at(2, 12, 0), "ada", "").expect("valid")),
    );
    log
}

fn plan_of(log: &[Event]) -> Plan {
    plan_with(log, &Moves::Own, Against::EveryOtherDone)
}

fn plan_with(log: &[Event], moves: &Moves, against: Against) -> Plan {
    let at = common::at(9, 12, 0);
    let rows =
        entries(&chain_of(log), &fpl::Library::new(), at, &Untrusted::none()).expect("folds");
    Plan::read(&rows, &Env::default(), fpl::instant_of(at), moves, against).expect("builds")
}

/// The kernel's price of `left` over the tree as one term.
fn kernel_price(done: &[&str], home_offset: f64, left: &[&str]) -> f64 {
    let reference = |todo: &str| mk_ref(todo.to_owned()).expect("valid");
    let member = |term: Term| Member { weight: 1.0, term };
    let trip = mk_mean(
        vec![member(reference("flights")), member(reference("hotel"))],
        ALL_OF,
    )
    .expect("valid");
    let home = mk_offset(home_offset, reference("home")).expect("valid");
    let tree = mk_mean(vec![member(trip), member(home)], ALL_OF).expect("valid");
    let course = |value: f64| Leaf::Live(plan::progress(value).expect("valid"));
    let state = |name: &str, value: f64| {
        let todo = if done.contains(&name) {
            Leaf::Done
        } else {
            course(value)
        };
        ((None, name.to_owned()), todo)
    };
    let (situations, actions) = plan::leaves([
        state("flights", 0.2),
        state("hotel", 0.8),
        state("home", 0.8),
    ])
    .expect("valid");
    let env = Env::default();
    let at = common::at(9, 12, 0);
    let tree = expand(&tree, &Bodies::default(), LIMIT);
    let objective = Objective {
        tree: &tree,
        situations: &situations,
        actions: &actions,
        env: &env,
        now: fpl::instant_of(at),
        exponent: PLAN_EXPONENT,
    };
    let keys: Vec<plan::Key> = left.iter().map(|todo| (None, (*todo).to_owned())).collect();
    objective.price_of(&plan::Plan::new(), &keys, Against::EveryOtherDone)
}

#[test]
fn a_price_is_the_price_of_the_kernel_over_the_tree_of_the_root() {
    let plan = plan_of(&log(&[], 0.5));
    for (todo, left) in [
        ("flights", vec!["flights"]),
        ("hotel", vec!["hotel"]),
        ("home", vec!["home"]),
        ("trip", vec!["flights", "hotel"]),
        ("root", vec!["flights", "hotel", "home"]),
    ] {
        let price = plan.price(&id(todo)).expect("priced");
        let want = kernel_price(&[], 0.5, &left);
        assert!(
            (price - want).abs() < 1e-12,
            "{todo}: {price} against {want}"
        );
    }
    // The strict group makes its weakest member the urgent one.
    let price = |todo: &str| plan.price(&id(todo)).expect("priced");
    assert!(price("flights") < price("hotel"));
    // The offset on the edge of `home` makes `home` count for less: without
    // the offset its price is lower.
    let without = plan_of(&log(&[], 0.0));
    assert!(price("home") > without.price(&id("home")).expect("priced"));
}

/// A resolved group is no group: a completed subgroup reads 1 as one todo,
/// and a cancelled group that no group names is not a second root.
#[test]
fn a_resolved_group_is_a_todo_that_is_done() {
    let mut done = log(&["trip"], 0.5);
    let plan = plan_of(&done);
    assert!(plan.group(&id("trip")).is_none());
    let price = plan.price(&id("home")).expect("priced");
    let want = kernel_price(&["flights", "hotel"], 0.5, &["home"]);
    assert!((price - want).abs() < 1e-12, "{price} against {want}");

    done = log(&[], 0.5);
    done.push(written("old", mk_flat(0.4).expect("valid")));
    done.push(written("lastweek", group(vec![edge("old", 0.0)])));
    done.push(mk_cancelled("lastweek", common::at(2, 12, 0), "ada", "").expect("valid"));
    let plan = plan_of(&done);
    assert_eq!(plan.root(), &Root::One(id("root")));
    let price = plan.price(&id("flights")).expect("priced");
    let want = kernel_price(&[], 0.5, &["flights"]);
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
        plan.groups_of(&id(todo))
            .map(|group| group.as_str().to_owned())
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
    assert_eq!(
        plan.price(&id("flights")),
        None,
        "a todo that is done has no price"
    );
    let price = plan.price(&id("hotel")).expect("priced");
    let want = kernel_price(&["flights"], 0.5, &["hotel"]);
    assert!((price - want).abs() < 1e-12);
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
    /// `Plan::read`.
    #[test]
    fn law_159_the_groups_of_the_terms_in_force_are_the_groups_of_the_plan(log in a_store()) {
        let at = common::at(9, 12, 0);
        let rows = entries(&chain_of(&log), &fpl::Library::new(), at, &Untrusted::none())
            .expect("folds");
        let now = fpl::instant_of(at);
        let plan = Plan::read(&rows, &Env::default(), now, &Moves::Own, Against::EveryOtherDone)
            .expect("builds");
        let groups = Groups::of(
            rows.iter()
                .filter(|entry| entry.is_open())
                .map(|entry| (entry.key.clone(), in_force(entry.spec(), now))),
        );
        prop_assert_eq!(groups.root(), plan.root());
        for name in common::terms::TODOS.iter().chain(&["unknown"]) {
            let todo = id(name);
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
            .map(|(member, (weight, offset))| Edge { member: id(member), weight, offset })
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

/// The three situations of the small tree, each with its level.
const SITUATIONS: [(&str, f64); 3] = [("flights", 0.2), ("hotel", 0.8), ("home", 0.8)];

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
fn action_of(effects: &Effects) -> Action {
    let key = |todo: &prodrome::event::TodoId| (None, todo.as_str().to_owned());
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

    /// Law 173: under `Moves::Stated`, the price of each open todo that is
    /// not a situation is the price of the kernel over the tree of the root,
    /// the situations of the store, and the actions that the effects in force
    /// of the todos give. A group and a situation have no price.
    #[test]
    fn under_stated_each_open_action_has_the_price_of_the_kernel(
        book in some_effects(),
        pay in some_effects(),
        done in prop::sample::subsequence(vec!["flights", "hotel"], 0..=2),
        against in prop::sample::select(vec![Against::EveryOtherDone, Against::ThePlan]),
    ) {
        let mut store = log(&done, 0.5);
        for (todo, effects) in [("book", &book), ("pay", &pay)] {
            store.push(written(todo, mk_flat(0.5).expect("valid")));
            store.push(
                mk_effects_revised(todo, common::at(2, 12, 0), "ada", effects.clone(), "")
                    .expect("valid"),
            );
        }
        let stated = Moves::Stated(SITUATIONS.iter().map(|(name, _)| id(name)).collect());
        let plan = plan_with(&store, &stated, against);

        let reference = |todo: &str| mk_ref(todo.to_owned()).expect("valid");
        let member = |term: Term| Member { weight: 1.0, term };
        let trip = mk_mean(
            vec![member(reference("flights")), member(reference("hotel"))],
            ALL_OF,
        )
        .expect("valid");
        let home = mk_offset(0.5, reference("home")).expect("valid");
        let tree = mk_mean(vec![member(trip), member(home)], ALL_OF).expect("valid");
        let tree = expand(&tree, &Bodies::default(), LIMIT);
        let situations: plan::Situations = SITUATIONS
            .iter()
            .map(|(name, level)| {
                let level = if done.contains(name) { 1.0 } else { *level };
                ((None, (*name).to_owned()), plan::progress(level).expect("valid"))
            })
            .collect();
        let actions: plan::Actions = [("book", &book), ("pay", &pay)]
            .into_iter()
            .map(|(name, effects)| ((None, name.to_owned()), action_of(effects)))
            .collect();
        let env = Env::default();
        let objective = Objective {
            tree: &tree,
            situations: &situations,
            actions: &actions,
            env: &env,
            now: fpl::instant_of(common::at(9, 12, 0)),
            exponent: PLAN_EXPONENT,
        };
        for name in ["book", "pay"] {
            let want = objective.price(&plan::Plan::new(), &(None, name.to_owned()), against);
            let price = plan.price(&id(name)).expect("an open action has a price");
            prop_assert!((price - want).abs() <= 1e-12, "{name}: {price} against {want}");
        }
        for name in ["flights", "hotel", "home", "trip", "root"] {
            prop_assert_eq!(plan.price(&id(name)), None);
        }
    }
}
