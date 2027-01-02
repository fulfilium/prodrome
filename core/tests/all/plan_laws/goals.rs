//! The laws of a goal and of what its open todos leave of it (SPEC §7.6, laws
//! 161, 163 to 165, 171, 199, 202 to 206, 212, 256, 278, 291 and 292), over
//! generated trees.
//!
//! A world has the situations `TODOS`: goals, todos that cost no goal, and now
//! and then a todo that is done. The todos `WORK` cost the goals.

use std::collections::{BTreeMap, BTreeSet};

use chrono::Duration;
use prodrome::fpl::{self, weighted_power_mean, Env, Instant};
use prodrome::plan::{
    Course, Fulfillment, Goal, Key, Objective, Plan, Situation, Situations, Step, Todos, FLOOR,
    HORIZON, PLAN_EXPONENT,
};
use prodrome::term::{Expanded, ExpandedF, KernelF};
use proptest::prelude::*;

use super::{
    a_plan_over, a_tree, an_exponent, closed, days_after, doing, expanded, key, objective, without,
    World,
};
use crate::common::terms::{
    a_valued_term, an_env, an_exact_term, hours, members_of, moment, ok, refs_onto, TODOS,
};

/// The todos that cost the goals of a generated world.
const WORK: [&str; 4] = ["work0", "work1", "work2", "work3"];

/// What a todo leaves of a goal, with the ends of the range drawn often.
fn a_left() -> impl Strategy<Value = f64> {
    prop_oneof![1 => Just(1.0), 1 => Just(0.001), 6 => 0.05f64..1.0]
}

fn some_lefts() -> impl Strategy<Value = BTreeMap<Key, f64>> {
    prop::collection::btree_map(names(&WORK), a_left(), 0..=WORK.len())
}

/// A goal with one or two readings, each drawn from `term`.
fn a_goal(term: impl Strategy<Value = fpl::Closed> + 'static) -> impl Strategy<Value = Situation> {
    (
        prop::collection::vec((term, some_lefts()), 1..3),
        some_lefts(),
    )
        .prop_map(|(readings, costs)| Situation::Goal(Goal::new(readings, costs)))
}

fn a_valued_closed() -> impl Strategy<Value = fpl::Closed> {
    a_valued_term().prop_map(|term| closed(&term))
}

/// One situation for each of `TODOS`: a goal in most cases.
fn some_situations() -> impl Strategy<Value = Situations> {
    situations_of(prop_oneof![
        1 => Just(Situation::Settled),
        1 => a_valued_closed().prop_map(Situation::Todo),
        5 => a_goal(a_valued_closed()),
    ])
}

fn situations_of(situation: impl Strategy<Value = Situation>) -> impl Strategy<Value = Situations> {
    prop::collection::vec(situation, TODOS.len())
        .prop_map(|states| TODOS.iter().map(|todo| key(todo)).zip(states).collect())
}

/// A todo that recurs: from each pass it falls from 0.98, and before the
/// first pass it reads at most 0.98. A pass of the todo `TODOS[0]` can be in
/// the environment.
fn a_rhythm() -> impl Strategy<Value = Course> {
    (
        prop::sample::select(vec![WORK[0], TODOS[0]]),
        hours(),
        1i64..400,
        1i64..400,
        0.0f64..0.98,
    )
        .prop_map(|(todo, anchor, falls, lead, felt)| {
            let end = moment(anchor + falls);
            let lead = Duration::hours(lead.min(falls));
            let fall = ok(fpl::mk_decay(0.98, 0.0, end, lead, None));
            let pending = ok(fpl::mk_least(vec![ok(fpl::mk_flat(felt)), fall.clone()]));
            let term = fpl::mk_recur(todo.to_owned(), moment(anchor), fall, pending);
            Course::Recurs {
                todo: todo.to_owned(),
                term: closed(&ok(term)),
            }
        })
}

fn some_courses() -> impl Strategy<Value = Vec<Course>> {
    let course = prop_oneof![
        3 => a_valued_closed().prop_map(Course::Once),
        1 => a_rhythm(),
    ];
    prop::collection::vec(course, 0..3)
}

/// A todo that is completed, cancelled, or open in most cases, with the
/// courses that `courses` draws.
fn a_fulfillment(
    courses: impl Strategy<Value = Vec<Course>>,
) -> impl Strategy<Value = Fulfillment> {
    (0..7, courses).prop_map(|(roll, courses)| match roll {
        0 => Fulfillment::Done,
        1 => Fulfillment::Cancelled(courses),
        _ => Fulfillment::Open(courses),
    })
}

/// The instant at which the rhythm of each todo of `world` begins.
fn begins(world: &World) -> Vec<Instant> {
    let courses = world.todos.values().flat_map(|todo| match todo {
        Fulfillment::Done => &[][..],
        Fulfillment::Cancelled(courses) | Fulfillment::Open(courses) => courses,
    });
    courses
        .filter_map(|course| match course {
            Course::Once(_) => None,
            Course::Recurs { term, .. } => Some(term),
        })
        .filter_map(|term| match term.out() {
            KernelF::Recur { anchor, .. } => Some(*anchor),
            _ => None,
        })
        .collect()
}

/// `now`, or the last instant at which a rhythm of `world` begins, where that
/// is later. To do a todo before its rhythm begins brings its next fall nearer.
fn when_begun(world: &World, now: Instant) -> Instant {
    begins(world).into_iter().fold(now, Instant::max)
}

fn todos_of(fulfillment: impl Strategy<Value = Fulfillment>) -> impl Strategy<Value = Todos> {
    prop::collection::vec(fulfillment, WORK.len())
        .prop_map(|todos| WORK.iter().map(|todo| key(todo)).zip(todos).collect())
}

fn a_world() -> impl Strategy<Value = World> {
    (some_situations(), todos_of(a_fulfillment(some_courses())))
        .prop_map(|(situations, todos)| World { situations, todos })
}

/// `world` with the fulfillment of `todo` replaced.
fn with(world: &World, todo: &Key, fulfillment: Fulfillment) -> World {
    let mut world = world.clone();
    world.todos.insert(todo.clone(), fulfillment);
    world
}

fn names(names: &[&'static str]) -> impl Strategy<Value = Key> {
    prop::sample::select(names.to_vec()).prop_map(key)
}

/// The price of `left` under `plan` by its definition (SPEC §7.6): the value
/// of `plan`, divided by the value of `plan` with each todo of `left` done
/// now, and 1 where either is not counted or the divisor is 0.
fn price_by_definition(at: &Objective, plan: &Plan, left: &[Key]) -> f64 {
    let done = left
        .iter()
        .fold(plan.clone(), |plan, todo| doing(&plan, todo, 0));
    match (at.value(plan), at.value(&done)) {
        (Some(dividend), Some(divisor)) if divisor > 0.0 => dividend / divisor,
        _ => 1.0,
    }
}

/// Some distinct todos, each with a day.
type Pairs = Vec<(Key, u32)>;

/// The same pairs of a todo and a day, in two orders.
fn some_orders() -> impl Strategy<Value = (Pairs, Pairs)> {
    prop::sample::subsequence(WORK.to_vec(), 0..=WORK.len())
        .prop_flat_map(|names| {
            let days = prop::collection::vec(0u32..40, names.len());
            (Just(names), days)
        })
        .prop_map(|(names, days)| names.into_iter().map(key).zip(days).collect::<Vec<_>>())
        .prop_flat_map(|done| (Just(done.clone()), Just(done).prop_shuffle()))
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 161: doing a todo, on any day, never lowers a level, where each
    /// rhythm begins at or before the instant of the plan.
    #[test]
    fn law_161_doing_a_todo_never_lowers_a_level(
        world in a_world(),
        env in an_env(),
        plan in a_plan_over(WORK),
        todo in names(&WORK),
        day in 0u32..60,
        later in -100i64..1500,
        now in hours(),
    ) {
        let tree = expanded(&fpl::mk_absent());
        let now = when_begun(&world, moment(now));
        let at = objective(&tree, &world, &env, now, PLAN_EXPONENT);
        let (before, after) = (without(&plan, &todo), doing(&plan, &todo, day));
        let instant = now + Duration::hours(later);
        for goal in TODOS {
            match (at.level(&before, &key(goal), instant), at.level(&after, &key(goal), instant)) {
                (Some(before), Some(after)) => prop_assert!(after >= before - 1e-12, "{after} < {before}"),
                (before, after) => prop_assert_eq!(before, after),
            }
        }
    }

    /// Law 292: a todo that is done late is done. Where the todo does not
    /// recur, the level of each goal from the day on which a plan does the
    /// todo does not depend on the course of the todo.
    #[test]
    fn law_292_a_late_todo_is_done(
        world in a_world(),
        env in an_env(),
        plan in a_plan_over(WORK),
        todo in names(&WORK),
        (first, second) in (a_valued_closed(), a_valued_closed()),
        day in 0u32..60,
        later in 0i64..1500,
        now in hours(),
    ) {
        let tree = expanded(&fpl::mk_absent());
        let plan = doing(&plan, &todo, day);
        let instant = days_after(moment(now), day) + Duration::hours(later);
        let levels = |term: fpl::Closed| {
            let world = with(&world, &todo, Fulfillment::Open(vec![Course::Once(term)]));
            let at = objective(&tree, &world, &env, moment(now), PLAN_EXPONENT);
            TODOS.map(|goal| at.level(&plan, &key(goal), instant))
        };
        prop_assert_eq!(levels(first), levels(second));
    }

    /// Law 163: the level of a situation and the value are functions of the
    /// set of pairs of a todo and a day. A plan built from the pairs in one
    /// order reads as a plan built from them in another order.
    #[test]
    fn law_163_the_order_of_the_todos_does_not_matter(
        tree in a_tree(false),
        world in a_world(),
        env in an_env(),
        orders in some_orders(),
        later in -100i64..1500,
        now in hours(),
        exponent in an_exponent(),
    ) {
        let at = objective(&tree, &world, &env, moment(now), exponent);
        let (first, second): (Plan, Plan) = (orders.0.into_iter().collect(), orders.1.into_iter().collect());
        for goal in TODOS {
            let instant = moment(now + later);
            prop_assert_eq!(
                at.level(&first, &key(goal), instant),
                at.level(&second, &key(goal), instant)
            );
        }
        prop_assert_eq!(at.value(&first), at.value(&second));
        for todo in WORK {
            prop_assert_eq!(at.price(&first, &key(todo)), at.price(&second, &key(todo)));
        }
    }

    /// Law 164: a todo that costs no goal that the tree names has the price 1.
    #[test]
    fn law_164_a_todo_that_costs_nothing_has_the_price_1(
        tree in a_tree(false),
        world in a_world(),
        env in an_env(),
        plan in a_plan_over(WORK),
        idle_day in prop::option::of(0u32..40),
        idle in some_courses(),
        left in a_left(),
        now in hours(),
        exponent in an_exponent(),
    ) {
        let mut world = with(&world, &key("idle"), Fulfillment::Open(idle));
        let half = closed(&ok(fpl::mk_flat(0.5)));
        let unnamed = Goal::new(vec![(half, BTreeMap::new())], [(key("idle"), left)].into());
        world.situations.insert(key("unnamed"), Situation::Goal(unnamed));
        let at = objective(&tree, &world, &env, moment(now), exponent);
        let mut plan = plan;
        if let Some(day) = idle_day {
            plan.insert(key("idle"), day);
        }
        prop_assert_eq!(at.price(&plan, &key("idle")), 1.0);
    }

    /// Law 165: over a tree with no situation under the gate of a `Gate`, the
    /// price of a todo that the plan does not do is at least the value of the
    /// plan and at most 1. The rhythm of each todo began by the instant of the
    /// reading: to do a todo before its rhythm begins brings its next fall
    /// nearer.
    #[test]
    fn law_165_a_price_lies_between_the_value_and_1(
        tree in a_tree(true),
        world in a_world(),
        env in an_env(),
        plan in a_plan_over(WORK),
        now in hours(),
        exponent in an_exponent(),
    ) {
        let now = when_begun(&world, moment(now));
        let at = objective(&tree, &world, &env, now, exponent);
        for todo in WORK {
            let plan = without(&plan, &key(todo));
            let price = at.price(&plan, &key(todo));
            prop_assert!(price <= 1.0 + 1e-12, "{todo}: {price}");
            if let Some(value) = at.value(&plan) {
                prop_assert!(price >= value - 1e-12, "{todo}: {price} < {value}");
            }
        }
    }

    /// Law 171: doing moves only what it costs. Adding a todo to a plan, on
    /// any day, leaves the level of each goal unchanged of which the todo
    /// leaves everything.
    #[test]
    fn law_171_doing_moves_only_what_the_todo_costs(
        world in a_world(),
        readings in prop::collection::vec((a_valued_closed(), some_lefts()), 1..3),
        costs in some_lefts(),
        env in an_env(),
        plan in a_plan_over(WORK),
        todo in names(&WORK),
        named in any::<bool>(),
        day in 0u32..60,
        later in -100i64..1500,
        now in hours(),
    ) {
        let mut costs = costs;
        if named {
            costs.insert(todo.clone(), 1.0);
        } else {
            costs.remove(&todo);
        }
        let mut world = world;
        world.situations.insert(key("apart"), Situation::Goal(Goal::new(readings, costs)));
        let tree = expanded(&fpl::mk_absent());
        let at = objective(&tree, &world, &env, moment(now), PLAN_EXPONENT);
        let (before, after) = (without(&plan, &todo), doing(&plan, &todo, day));
        let instant = moment(now + later);
        prop_assert_eq!(
            at.level(&after, &key("apart"), instant),
            at.level(&before, &key("apart"), instant)
        );
    }

    /// Law 199: the prices of a batch are the prices of the definition. For
    /// any tree, any world, any plan and any sets `lefts` of todos,
    /// `prices_of(plan, lefts)[i]` is, bit for bit, the value of `plan`
    /// divided by the value of `plan` with each todo of `lefts[i]` done now. A
    /// key that names no todo is in some set.
    #[test]
    fn law_199_the_prices_of_a_batch_are_the_prices_of_the_definition(
        tree in a_tree(false),
        world in a_world(),
        env in an_env(),
        plan in a_plan_over(WORK),
        lefts in prop::collection::vec(
            prop::sample::subsequence(vec!["work0", "work1", "work2", "work3", TODOS[0], "ghost"], 0..=6),
            0..5,
        ),
        now in hours(),
        exponent in an_exponent(),
    ) {
        let at = objective(&tree, &world, &env, moment(now), exponent);
        let lefts: Vec<Vec<Key>> = lefts
            .iter()
            .map(|names| names.iter().map(|name| key(name)).collect())
            .collect();
        let slices: Vec<&[Key]> = lefts.iter().map(Vec::as_slice).collect();
        let batched = at.prices_of(&plan, &slices);
        prop_assert_eq!(batched.len(), lefts.len());
        for (left, batched) in lefts.iter().zip(batched) {
            let defined = price_by_definition(&at, &plan, left);
            prop_assert_eq!(batched.to_bits(), defined.to_bits(), "{:?}: {} != {}", left, batched, defined);
            prop_assert_eq!(at.price_of(&plan, left).to_bits(), defined.to_bits());
        }
    }

    /// Law 212: the level of a goal is a line in the fulfillment of each todo,
    /// and it does not fall as the fulfillment rises.
    #[test]
    fn law_212_a_level_is_a_line_in_each_fulfillment(
        world in a_world(),
        env in an_env(),
        todo in names(&WORK),
        (low, high) in (0.0f64..=1.0, 0.0f64..=1.0),
        between in 0.0f64..=1.0,
        later in -100i64..1500,
        now in hours(),
    ) {
        let (low, high) = (low.min(high), low.max(high));
        let tree = expanded(&fpl::mk_absent());
        let levels = |f: f64| {
            let felt = Course::Once(closed(&ok(fpl::mk_flat(f.min(1.0)))));
            let world = with(&world, &todo, Fulfillment::Open(vec![felt]));
            let at = objective(&tree, &world, &env, moment(now), PLAN_EXPONENT);
            TODOS.map(|goal| {
                at.level(&Plan::new(), &key(goal), moment(now + later)).expect("counted")
            })
        };
        let (first, middle, last) = (levels(low), levels(low + (high - low) * between), levels(high));
        for ((first, middle), last) in first.into_iter().zip(middle).zip(last) {
            prop_assert!(first <= last + 1e-12, "{first} > {last}");
            let line = first + (last - first) * between;
            prop_assert!((middle - line).abs() <= 1e-12, "{middle} is not {line}");
        }
    }

    /// Law 291: a level is explained. It is the level with every open todo
    /// done, times what each open todo leaves of it. The todos here do not
    /// recur, because a todo that recurs is never done for ever.
    #[test]
    fn law_291_a_level_is_explained(
        situations in some_situations(),
        todos in todos_of(a_fulfillment(
            prop::collection::vec(a_valued_closed().prop_map(Course::Once), 0..3),
        )),
        env in an_env(),
        now in hours(),
    ) {
        let world = World { situations, todos };
        let tree = expanded(&fpl::mk_absent());
        let at = objective(&tree, &world, &env, moment(now), PLAN_EXPONENT);
        let all: Plan = world
            .todos
            .iter()
            .filter(|(_, todo)| matches!(todo, Fulfillment::Open(_)))
            .map(|(todo, _)| (todo.clone(), 0))
            .collect();
        for (goal, state) in &world.situations {
            let account = at.account(goal, at.now).expect("counted");
            let product: f64 = account.factors.iter().map(|(_, left)| left).product();
            let level = at.level(&Plan::new(), goal, at.now).expect("counted");
            prop_assert!((account.full * product - level).abs() <= 1e-12);
            prop_assert!(account.factors.iter().all(|(_, left)| (0.0..1.0).contains(left)));
            if matches!(state, Situation::Goal(_)) {
                let done = at.level(&all, goal, at.now).expect("counted");
                prop_assert!((account.full - done).abs() <= 1e-12, "{} is not {done}", account.full);
            }
        }
    }
}

fn a_step() -> impl Strategy<Value = Step> {
    prop::sample::select(vec![0.05, 0.2, 0.5, 1.0])
        .prop_map(|step| Step::new(step).expect("a step in (0, 1]"))
}

/// The value of `plan` over a tree that reads no situation at another instant,
/// where each reference reads the number that `level` gives it at the instant:
/// the mean of SPEC §7.6 over the seven days, each tree with its references
/// replaced by their numbers.
fn value_where(
    at: &Objective,
    plan: &Plan,
    level: impl Fn(&Key, fpl::Instant) -> Option<f64>,
) -> Option<f64> {
    let readings = HORIZON.into_iter().filter_map(|day| {
        let instant = days_after(at.now, day);
        let tree = at.tree.cata(|layer| match layer {
            ExpandedF::Ref { entity, .. } => expanded(&match level(&key(&entity), instant) {
                Some(level) => ok(fpl::mk_flat(level)),
                None => fpl::mk_absent(),
            }),
            ExpandedF::Kernel(_) | ExpandedF::Unexpanded(_) => Expanded::new(layer),
        });
        let reading = Objective { tree: &tree, ..*at }.reading(plan, instant)?;
        Some((0.1f64.powf(f64::from(day) / 32.0), reading))
    });
    weighted_power_mean(readings.collect::<Vec<_>>(), at.exponent)
}

/// The pull of `situation` under `plan` by its definition (SPEC §7.6): the
/// value of `plan` with the level of `situation` multiplied by `to / L`, and
/// at most 1, divided by the value of `plan`. `L` is the level now, and `to`
/// is `min(1, L + step)`. The pull is 1 where the two values are equal or
/// either is not counted.
fn pull_by_definition(at: &Objective, plan: &Plan, situation: &Key, step: Step) -> f64 {
    let Some(from) = at.level(plan, situation, at.now) else {
        return 1.0;
    };
    let to = (from + step.get()).min(1.0);
    let raised = value_where(at, plan, |goal, instant| {
        let level = at.level(plan, goal, instant)?;
        Some(if goal == situation {
            (level.max(FLOOR) * to / from.max(FLOOR)).min(1.0)
        } else {
            level
        })
    });
    match (raised, at.value(plan)) {
        (Some(raised), Some(value)) if raised != value => raised / value,
        _ => 1.0,
    }
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 202: the pull of a situation that the tree does not reach is 1.
    #[test]
    fn law_202_a_situation_outside_the_tree_has_the_pull_1(
        tree in a_tree(false),
        world in a_world(),
        unnamed in a_goal(a_valued_closed()),
        env in an_env(),
        plan in a_plan_over(WORK),
        now in hours(),
        exponent in an_exponent(),
        step in a_step(),
    ) {
        let mut world = world;
        world.situations.insert(key("unnamed"), unnamed);
        let at = objective(&tree, &world, &env, moment(now), exponent);
        let gaps = at.gaps(&plan, step);
        prop_assert_eq!(gaps.len(), TODOS.len() + 1);
        for gap in gaps.iter().filter(|gap| gap.situation == key("unnamed")) {
            prop_assert_eq!(gap.pull, 1.0);
        }
    }

    /// Law 203: over a tree with no situation under the gate of a `Gate`,
    /// the pull of each situation is at least 1, and for every tree it is at
    /// most `1 / value(P)`.
    #[test]
    fn law_203_a_pull_lies_between_1_and_the_inverse_of_the_value(
        tree in a_tree(true),
        world in a_world(),
        env in an_env(),
        plan in a_plan_over(WORK),
        now in hours(),
        exponent in an_exponent(),
        step in a_step(),
    ) {
        let at = objective(&tree, &world, &env, moment(now), exponent);
        for gap in at.gaps(&plan, step) {
            prop_assert!(gap.pull >= 1.0 - 1e-12, "{:?}", gap);
            if let Some(value) = at.value(&plan).filter(|value| *value > 0.0) {
                prop_assert!(gap.pull * value <= 1.0 + 1e-12, "{:?}, {}", gap, value);
            }
        }
    }

    /// Law 204: under "all of", a `Mean` with a negative exponent, the pull
    /// of a situation does not rise as its level rises, with the levels of
    /// the other situations fixed.
    #[test]
    fn law_204_under_all_of_a_higher_level_has_no_higher_pull(
        weights in prop::collection::vec(0.25f64..4.0, TODOS.len()),
        p in prop::sample::select(vec![-8.0, -4.0, -1.0]),
        levels in prop::collection::vec(0.0f64..=1.0, TODOS.len()),
        index in 0..TODOS.len(),
        (low, high) in (0.0f64..=1.0, 0.0f64..=1.0),
        now in hours(),
        exponent in an_exponent(),
        step in a_step(),
    ) {
        let (low, high) = (low.min(high), low.max(high));
        let members = weights
            .into_iter()
            .zip(TODOS)
            .map(|(weight, todo)| (weight, ok(fpl::mk_ref(todo.to_owned()))))
            .collect();
        let tree = expanded(&ok(fpl::mk_mean(members_of(members), p)));
        let env = Env::new();
        let pull_at = |level: f64| {
            let mut levels = levels.clone();
            levels[index] = level;
            let situations: Situations = TODOS
                .iter()
                .zip(levels)
                .map(|(todo, at)| (key(todo), Situation::Todo(closed(&ok(fpl::mk_flat(at))))))
                .collect();
            let world = World::from(situations);
            let at = objective(&tree, &world, &env, moment(now), exponent);
            at.gaps(&Plan::new(), step)[index].pull
        };
        let (lower, higher) = (pull_at(low), pull_at(high));
        prop_assert!(lower >= higher * (1.0 - 1e-12), "{lower} < {higher}");
    }

    /// Law 205: a cover lies in `[0, 1]`. It is 0 for a goal of which every
    /// open todo leaves everything.
    #[test]
    fn law_205_a_cover_is_a_share_of_the_step(
        world in a_world(),
        env in an_env(),
        plan in a_plan_over(WORK),
        now in hours(),
        step in a_step(),
    ) {
        let tree = expanded(&fpl::mk_absent());
        let at = objective(&tree, &world, &env, moment(now), PLAN_EXPONENT);
        for gap in at.gaps(&plan, step) {
            prop_assert!((0.0..=1.0).contains(&gap.cover), "{gap:?}");
        }
        let done = WORK.iter().map(|todo| (key(todo), Fulfillment::Done)).collect();
        let world = World { todos: done, ..world.clone() };
        let at = objective(&tree, &world, &env, moment(now), PLAN_EXPONENT);
        for gap in at.gaps(&plan, step) {
            if matches!(world.situations[&gap.situation], Situation::Goal(_)) {
                prop_assert_eq!(gap.cover, 0.0, "{:?}", gap);
            }
        }
    }

    /// Law 206: the pulls of a batch are the pulls of the definition. For any
    /// tree of groups, any world, any plan and any step, the pull of each
    /// situation is, bit for bit, the value of the plan with the rise divided
    /// by `value(P)`, the dividend of each price of `prices_of` (law 199).
    #[test]
    fn law_206_the_pulls_of_a_batch_are_the_pulls_of_the_definition(
        tree in a_group_tree(true),
        world in a_world(),
        env in an_env(),
        plan in a_plan_over(WORK),
        now in hours(),
        exponent in an_exponent(),
        step in a_step(),
    ) {
        let at = objective(&tree, &world, &env, moment(now), exponent);
        let defined = value_where(&at, &plan, |goal, instant| at.level(&plan, goal, instant));
        prop_assert_eq!(at.value(&plan).map(f64::to_bits), defined.map(f64::to_bits));
        let gaps = at.gaps(&plan, step);
        let order: Vec<&Key> = world.situations.keys().collect();
        prop_assert_eq!(gaps.iter().map(|gap| &gap.situation).collect::<Vec<_>>(), order);
        for gap in &gaps {
            let defined = pull_by_definition(&at, &plan, &gap.situation, step);
            prop_assert_eq!(gap.pull.to_bits(), defined.to_bits(), "{:?}: {}", gap, defined);
        }
    }
}

/// A tree of groups over references to `TODOS`: the least of members, or
/// their mean, each member with an offset or none, and groups below groups.
/// Without `means` every group is a least, so the knots can be exact.
fn a_group_tree(means: bool) -> impl Strategy<Value = Expanded> {
    let member = (0.25f64..4.0, -0.9f64..0.9, any::<bool>());
    refs_onto(TODOS.to_vec())
        .prop_recursive(2, 12, 4, move |inner| {
            (
                prop::collection::vec((member.clone(), inner), 1..5),
                prop::sample::select(vec![-8.0, -4.0, -1.0, 0.0]),
            )
                .prop_map(move |(members, p)| {
                    let members = members.into_iter().map(|((weight, offset, moved), term)| {
                        let term = if moved {
                            ok(fpl::mk_offset(offset, term))
                        } else {
                            term
                        };
                        (weight, term)
                    });
                    ok(if means {
                        fpl::mk_mean(members_of(members.collect()), p)
                    } else {
                        fpl::mk_least(members.map(|(_, term)| term).collect())
                    })
                })
        })
        .prop_map(|term| expanded(&term))
}

/// The todos that `tree` reads at the instant at which it is read: those that
/// its references name outside every `Shift`.
fn refs_of(tree: &Expanded) -> Vec<&str> {
    match tree.out() {
        ExpandedF::Kernel(KernelF::Shift { .. }) | ExpandedF::Unexpanded(_) => Vec::new(),
        ExpandedF::Kernel(layer) => layer
            .children()
            .into_iter()
            .flat_map(|child| refs_of(child))
            .collect(),
        ExpandedF::Ref { entity, .. } => vec![entity.as_str()],
    }
}

/// A world whose terms are piecewise linear in most cases, `∅` among their
/// readings. A todo that recurs is rare, because it makes a series sampled.
fn an_exact_world() -> impl Strategy<Value = World> {
    let term = || {
        prop_oneof![
            15 => an_exact_term().prop_map(|term| closed(&term)),
            1 => a_valued_closed(),
        ]
    };
    let situation = prop_oneof![
        1 => Just(Situation::Settled),
        2 => term().prop_map(Situation::Todo),
        5 => a_goal(term()),
    ];
    let courses = prop_oneof![
        6 => prop::collection::vec(term().prop_map(Course::Once), 0..2),
        1 => some_courses(),
    ];
    (situations_of(situation), todos_of(a_fulfillment(courses)))
        .prop_map(|(situations, todos)| World { situations, todos })
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 256: the knots of a reading over an interval are the reading. Each
    /// knot holds the reading at its instant. Where the knots are exact, the
    /// line between two knots that are more than a second apart is the reading
    /// too, and no line joins a number and `∅`. A jump of a situation that
    /// the tree reads at the same instant has a knot on each side, also where the tree is sampled.
    #[test]
    fn law_256_the_knots_of_a_reading_are_the_reading(
        tree in prop_oneof![4 => a_group_tree(false), 1 => a_group_tree(true), 1 => a_tree(false)],
        world in an_exact_world(),
        plan in a_plan_over(WORK),
        env in an_env(),
        now in hours(),
        (start, span) in (-200i64..400, 1i64..720),
        exponent in an_exponent(),
        probes in prop::collection::vec(0.001f64..0.999, 8),
    ) {
        let at = objective(&tree, &world, &env, moment(now), exponent);
        let (from, to) = (moment(now + start), moment(now + start + span));
        let series = at.reading_series(&plan, from, to, |_, _| env.clone());
        prop_assert_eq!(series.knots.first().map(|knot| knot.at), Some(from));
        prop_assert_eq!(series.knots.last().map(|knot| knot.at), Some(to));
        for knot in &series.knots {
            prop_assert_eq!(knot.value, at.reading(&plan, knot.at), "at {}", knot.at);
        }
        let instants: BTreeSet<_> = series.knots.iter().map(|knot| knot.at).collect();
        for todo in refs_of(&tree) {
            let reference = expanded(&ok(fpl::mk_ref(todo.to_owned())));
            let alone = objective(&reference, &world, &env, moment(now), exponent)
                .reading_series(&plan, from, to, |_, _| env.clone());
            // Only the knot before a jump is one second before the next one:
            // the generated instants are whole hours.
            for pair in alone.knots.windows(2) {
                if alone.exact && pair[1].at - pair[0].at == Duration::seconds(1) {
                    prop_assert!(
                        instants.contains(&pair[0].at) && instants.contains(&pair[1].at),
                        "the jump of {todo} at {}", pair[1].at,
                    );
                }
            }
        }
        if series.exact {
            for pair in series.knots.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if b.at - a.at <= Duration::seconds(1) {
                    continue;
                }
                let gap = (b.at - a.at).num_microseconds().expect("under 30 days");
                for probe in &probes {
                    let within = (gap as f64 * probe) as i64;
                    let instant = a.at + Duration::microseconds(within);
                    let real = at.reading(&plan, instant);
                    match (a.value, b.value) {
                        (Some(x), Some(y)) => {
                            let line = x + (y - x) * within as f64 / gap as f64;
                            prop_assert!(
                                real.is_some_and(|real| (line - real).abs() <= 1e-9),
                                "{line} and {real:?} at {instant} between {a:?} and {b:?}",
                            );
                        }
                        (None, None) => prop_assert_eq!(real, None),
                        ends => return Err(TestCaseError::fail(format!("{ends:?} at {instant}"))),
                    }
                }
            }
        }
    }

    /// Law 278: a later deadline lowers no reading. For a todo that falls
    /// towards a deadline, moving the deadline to a later instant lowers the
    /// level of no goal at any instant, and not the value of a tree with no
    /// situation under the gate of a `Gate`.
    #[test]
    fn law_278_a_later_deadline_lowers_no_reading(
        world in a_world(),
        tree in a_tree(true),
        env in an_env(),
        plan in a_plan_over(WORK),
        todo in names(&WORK),
        (felt, lead) in (0.0f64..=0.98, 1i64..400),
        (due, more) in (-400i64..900, 0i64..900),
        later in -100i64..1500,
        now in hours(),
        exponent in an_exponent(),
    ) {
        let read = |due: i64| {
            let fall = ok(fpl::mk_decay(0.98, 0.0, moment(now + due), Duration::hours(lead), None));
            let course = ok(fpl::mk_least(vec![ok(fpl::mk_flat(felt)), fall]));
            let world = with(&world, &todo, Fulfillment::Open(vec![Course::Once(closed(&course))]));
            let at = objective(&tree, &world, &env, moment(now), exponent);
            let levels = TODOS.map(|goal| at.level(&plan, &key(goal), moment(now + later)));
            (levels, at.value(&plan))
        };
        let ((first, value), (second, higher)) = (read(due), read(due + more));
        for (sooner, later) in first.into_iter().zip(second).chain([(value, higher)]) {
            match (sooner, later) {
                (Some(sooner), Some(later)) => prop_assert!(sooner <= later + 1e-12, "{sooner} > {later}"),
                (sooner, later) => prop_assert_eq!(sooner, later),
            }
        }
    }
}

/// The worked example of SPEC §7.6. A new flat reads 0.20, the bed leaves two
/// thirds of it and the heating a half. So the flat reads 0.40 with the
/// heating done, 0.30 with the bed done, and 0.60 with both done.
#[test]
fn the_worked_example_of_a_goal() {
    let costs: BTreeMap<Key, f64> = [(key("bed"), 2.0 / 3.0), (key("heating"), 0.5)].into();
    let seen = closed(&ok(fpl::mk_flat(0.2)));
    let flat = Situation::Goal(Goal::new(vec![(seen, costs.clone())], costs));
    let world = World {
        situations: [(key("flat"), flat)].into(),
        todos: ["bed", "heating"]
            .map(|todo| (key(todo), Fulfillment::Open(vec![])))
            .into(),
    };
    let tree = expanded(&ok(fpl::mk_ref("flat".to_owned())));
    let env = Env::new();
    let at = objective(&tree, &world, &env, moment(0), PLAN_EXPONENT);
    for (done, expected) in [
        (vec![], 0.2),
        (vec!["heating"], 0.4),
        (vec!["bed"], 0.3),
        (vec!["bed", "heating"], 0.6),
    ] {
        let plan: Plan = done.iter().map(|todo| (key(todo), 0)).collect();
        let level = at.level(&plan, &key("flat"), moment(0)).expect("counted");
        assert!((level - expected).abs() < 1e-12, "{done:?}: {level}");
    }
    let price = at.price(&Plan::new(), &key("heating"));
    assert!((price - 0.5).abs() < 1e-12, "{price}");
    let account = at.account(&key("flat"), moment(0)).expect("counted");
    assert!((account.full - 0.6).abs() < 1e-12);
}
