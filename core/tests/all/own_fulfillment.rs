//! The own fulfillment of a todo and the goals that derive from it (SPEC §7.6,
//! laws 230 to 240).
//!
//! A tree has a goal with a judged level and the todos `alpha` and `beta`. The
//! goal holds its judged level as one `Flat` row, and one inner mean holds the
//! todos, each as `Offset(d, Ref todo)`. The course of a todo is its own fulfillment: `Offset(p, Flat(0))`, or for a deadline the
//! translation of `Decay(0.98, p, deadline, lead)`. A todo moves only
//! itself, to the level 1, with the likelihood 1.

use std::collections::BTreeMap;

use crate::common::cases::cases;
use crate::common::terms::{moment, ok};
use crate::common::todos::{Leaves, TodoState};
use chrono::Duration;
use prodrome::fpl::{self, Closed, Env, Prodrome};
use prodrome::plan::{self, Course, Key, Objective, Plan};
use prodrome::term::{expand, Bodies, Expanded, Member, LIMIT};
use proptest::prelude::*;

fn key(todo: &str) -> Key {
    Key::new(Prodrome::Legacy, todo)
}

/// The goal `M_p([Flat(judged), M_p([Offset(d, Ref t), ...])])` over the
/// links `(todo, d)`.
fn goal_of(judged: f64, exponent: f64, links: &[(String, f64)]) -> Expanded {
    let member = |term| Member { weight: 1.0, term };
    let linked = links
        .iter()
        .map(|(todo, d)| {
            let reference = ok(fpl::mk_ref(todo.clone()));
            member(ok(fpl::mk_offset(*d, reference)))
        })
        .collect();
    let mut members = vec![member(ok(fpl::mk_flat(judged)))];
    if !links.is_empty() {
        members.push(member(ok(fpl::mk_mean(linked, exponent))));
    }
    let tree = ok(fpl::mk_mean(members, exponent));
    expand(&tree, &Bodies::default(), LIMIT)
}

/// The goal over `alpha` and `beta`, each with the offset 0.8, at the
/// exponent -4.
fn goal(judged: f64) -> Expanded {
    let links = [("alpha".to_owned(), 0.8), ("beta".to_owned(), 0.8)];
    goal_of(judged, -4.0, &links)
}

/// The value of a tree with no todo done and no action taken.
fn level(tree: &Expanded, todos: &BTreeMap<Key, TodoState>) -> f64 {
    let leaves = Leaves::of(todos);
    let env = Env::new();
    Objective {
        tree,
        situations: &leaves.situations,
        actions: &leaves.actions,
        anchors: &leaves.anchors,
        env: &env,
        envs: &[],
        now: moment(0),
        exponent: plan::PLAN_EXPONENT,
    }
    .value(&Plan::new())
    .expect("a counted tree")
}

/// The power mean with exponent `p` (not 0) of equal weights.
fn power_mean(p: f64, values: &[f64]) -> f64 {
    let sum: f64 = values.iter().map(|v| v.powf(p)).sum();
    (sum / values.len() as f64).powf(1.0 / p)
}

/// The links, the todos and the mapped values of `linked_todos`.
struct Linked {
    links: Vec<(String, f64)>,
    todos: BTreeMap<Key, TodoState>,
    mapped: Vec<f64>,
}

/// The goal over the todos `t0`, `t1`, ... with percents `percents`, each
/// linked with the offset `d`, and the value of each link as the goal reads it.
fn linked_todos(percents: &[f64], d: f64) -> Linked {
    let names: Vec<String> = (0..percents.len()).map(|i| format!("t{i}")).collect();
    let links = names.iter().map(|n| (n.clone(), d)).collect();
    let todos = names
        .iter()
        .zip(percents)
        .map(|(n, p)| (key(n), TodoState::Live(plain(*p))))
        .collect();
    let mapped = percents.iter().map(|p| d + (1.0 - d) * p).collect();
    Linked {
        links,
        todos,
        mapped,
    }
}

/// The own course of a todo with percent `p`, no deadline.
fn plain(p: f64) -> Course {
    let flat = Closed::of(&ok(fpl::mk_flat(p))).expect("a closed flat");
    Course::Open(plan::translate(&flat).expect("a flat translates"))
}

/// The own course of a todo with percent `p` and a deadline `due` hours from
/// the origin, with the lead-up `lead` hours.
fn due(p: f64, due: i64, lead: i64) -> Course {
    let decay = ok(fpl::mk_decay(
        0.98,
        p,
        moment(due),
        Duration::hours(lead),
        None,
    ));
    let decay = Closed::of(&decay).expect("a closed decay");
    Course::Missable {
        term: plan::translate(&decay).expect("a decay translates"),
        deadline: moment(due),
    }
}

fn price(tree: &Expanded, todos: &BTreeMap<Key, TodoState>, now: i64, todo: &str) -> f64 {
    let leaves = Leaves::of(todos);
    let env = Env::new();
    Objective {
        tree,
        situations: &leaves.situations,
        actions: &leaves.actions,
        anchors: &leaves.anchors,
        env: &env,
        envs: &[],
        now: moment(now),
        exponent: plan::PLAN_EXPONENT,
    }
    .price(&Plan::new(), &key(todo))
}

fn two(alpha: TodoState, beta: TodoState) -> BTreeMap<Key, TodoState> {
    BTreeMap::from([(key("alpha"), alpha), (key("beta"), beta)])
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 230: two todos that are members of one goal with the same links
    /// rank by their own fulfillment. The todo with the lower percent has the
    /// lower price, and two todos with the same percent have the same price.
    #[test]
    fn law_230_two_todos_on_one_goal_rank_by_their_own_fulfillment(
        judged in 0.05f64..=1.0,
        low in 1u32..90,
        gap in 1u32..10,
        now in -100i64..100,
    ) {
        let (low, high) = (f64::from(low) / 100.0, f64::from(low + gap) / 100.0);
        let tree = goal(judged);
        let ranked = two(TodoState::Live(plain(low)), TodoState::Live(plain(high)));
        let (a, b) = (price(&tree, &ranked, now, "alpha"), price(&tree, &ranked, now, "beta"));
        prop_assert!(a < b, "{a} >= {b}");
        let same = two(TodoState::Live(plain(low)), TodoState::Live(plain(low)));
        prop_assert!((price(&tree, &same, now, "alpha") - price(&tree, &same, now, "beta")).abs() <= 1e-12);
    }

    /// Law 231: the price of a todo depends on its own course, its links and
    /// the tree. A swap of the two courses swaps the two prices, and a todo
    /// that is not under the goal changes no price of the goal.
    #[test]
    fn law_231_a_price_depends_only_on_the_course_the_links_and_the_tree(
        judged in 0.05f64..=1.0,
        p in 1u32..100,
        q in 1u32..100,
        now in -100i64..100,
    ) {
        let (p, q) = (f64::from(p) / 100.0, f64::from(q) / 100.0);
        let tree = goal(judged);
        let before = two(TodoState::Live(plain(p)), TodoState::Live(plain(q)));
        let swapped = two(TodoState::Live(plain(q)), TodoState::Live(plain(p)));
        prop_assert!((price(&tree, &before, now, "alpha") - price(&tree, &swapped, now, "beta")).abs() <= 1e-12);
        prop_assert!((price(&tree, &before, now, "beta") - price(&tree, &swapped, now, "alpha")).abs() <= 1e-12);
        let mut more = before.clone();
        more.insert(key("delta"), TodoState::Live(plain(q)));
        prop_assert!((price(&tree, &before, now, "alpha") - price(&tree, &more, now, "alpha")).abs() <= 1e-12);
    }

    /// Law 232: a todo with a deadline `T` and an offset `d < 1` does not fall
    /// in gain as `T` comes nearer, and it rises where both instants lie inside the lead-up
    /// and the percent is under 0.9.
    #[test]
    fn law_232_a_deadline_todo_gains_more_as_the_deadline_nears(
        judged in 0.05f64..=1.0,
        p in 1u32..90,
        q in 1u32..100,
        lead in 48i64..400,
        first in 0i64..300,
        step in 1i64..48,
    ) {
        let (p, q) = (f64::from(p) / 100.0, f64::from(q) / 100.0);
        let tree = goal(judged);
        let deadline = first + step + lead / 2;
        let todos = two(TodoState::Live(due(p, deadline, lead)), TodoState::Live(plain(q)));
        let (early, late) = (
            price(&tree, &todos, first, "alpha"),
            price(&tree, &todos, first + step, "alpha"),
        );
        prop_assert!(late <= early + 1e-12, "{late} > {early}");
        if first >= deadline - lead {
            prop_assert!(late < early, "{late} >= {early}");
        }
    }

    /// Law 233: a todo that is done reads 1 at every instant, in every plan.
    /// A todo that is missed reads its percent in every plan, so its price is
    /// 1 and it has no gain.
    #[test]
    fn law_233_a_done_todo_reads_one_and_a_missed_todo_reads_its_percent(
        judged in 0.05f64..=1.0,
        p in 1u32..90,
        lead in 24i64..200,
        deadline in 0i64..200,
        late in 1i64..100,
        now in -100i64..100,
    ) {
        let p = f64::from(p) / 100.0;
        let tree = goal(judged);
        let todos = two(TodoState::Done, TodoState::Live(due(p, deadline, lead)));
        let leaves = Leaves::of(&todos);
        let env = Env::new();
        let at = |now: i64| Objective {
            tree: &tree,
            situations: &leaves.situations,
            actions: &leaves.actions,
            anchors: &leaves.anchors,
            env: &env,
            envs: &[],
            now: moment(now),
            exponent: plan::PLAN_EXPONENT,
        };
        prop_assert_eq!(at(now).level(&Plan::new(), &key("alpha"), moment(now)), Some(1.0));
        let after = deadline + late;
        for plan in [Plan::new(), Plan::from([(key("beta"), 0)])] {
            let read = at(after).level(&plan, &key("beta"), moment(after)).expect("a level");
            prop_assert!((read - p).abs() <= 1e-9, "{read} != {p}");
        }
        prop_assert!((price(&tree, &todos, after, "beta") - 1.0).abs() <= 1e-9);
    }

    /// Law 234: a group whose only member is `Flat(l)` reads `l`, and the
    /// level of a goal does not fall as its todos are done: the judged row is
    /// a member of the outer mean, and a done todo reads 1.
    #[test]
    fn law_234_a_goal_moves_toward_its_judged_row_as_todos_are_done(
        judged in 0.05f64..=1.0,
        p in 1u32..100,
        q in 1u32..100,
        now in -100i64..100,
    ) {
        let (p, q) = (f64::from(p) / 100.0, f64::from(q) / 100.0);
        let env = Env::new();
        let only = expand(&ok(fpl::mk_mean(vec![Member { weight: 1.0, term: ok(fpl::mk_flat(judged)) }], -4.0)), &Bodies::default(), LIMIT);
        let none = Leaves::of(&BTreeMap::new());
        let value = |tree: &Expanded, leaves: &Leaves, plan: &Plan| {
            Objective {
                tree,
                situations: &leaves.situations,
                actions: &leaves.actions,
                anchors: &leaves.anchors,
                env: &env,
                envs: &[],
                now: moment(now),
                exponent: plan::PLAN_EXPONENT,
            }
            .value(plan)
            .expect("a counted tree")
        };
        prop_assert!((value(&only, &none, &Plan::new()) - judged).abs() <= 1e-9);
        let tree = goal(judged);
        let live = Leaves::of(&two(TodoState::Live(plain(p)), TodoState::Live(plain(q))));
        let one = Plan::from([(key("alpha"), 0)]);
        let both = Plan::from([(key("alpha"), 0), (key("beta"), 0)]);
        let (none, one, both) = (
            value(&tree, &live, &Plan::new()),
            value(&tree, &live, &one),
            value(&tree, &live, &both),
        );
        prop_assert!(none <= one + 1e-12 && one <= both + 1e-12, "{none} {one} {both}");
    }

    /// Law 237: for any number of todos, the level lies in the band
    /// `M_p(J, min m)` to `M_p(J, 1)`, where `m` is the value of a link as the
    /// goal reads it. The bounds do not depend on the number of todos.
    #[test]
    fn law_237_the_level_lies_in_a_band_that_does_not_depend_on_the_number_of_todos(
        judged in 0.05f64..=0.95,
        d in 0.0f64..=0.95,
        exponent in prop::sample::select(vec![-4.0, -2.0, -1.0, -0.5]),
        percents in prop::collection::vec(1u32..=100, 1..12),
    ) {
        let percents: Vec<f64> = percents.into_iter().map(|p| f64::from(p) / 100.0).collect();
        let Linked { links, todos, mapped } = linked_todos(&percents, d);
        let read = level(&goal_of(judged, exponent, &links), &todos);
        let lowest = mapped.iter().copied().fold(f64::INFINITY, f64::min);
        let (floor, ceiling) = (power_mean(exponent, &[judged, lowest]), power_mean(exponent, &[judged, 1.0]));
        prop_assert!(floor - 1e-9 <= read && read <= ceiling + 1e-9, "{floor} {read} {ceiling}");
    }

    /// Law 238: a goal with a judged row and no linked todo reads the judged
    /// level.
    #[test]
    fn law_238_a_goal_with_a_judged_row_and_no_todo_reads_the_belief(
        judged in 0.05f64..=1.0,
        exponent in prop::sample::select(vec![-4.0, -2.0, -1.0, -0.5]),
    ) {
        let read = level(&goal_of(judged, exponent, &[]), &BTreeMap::new());
        prop_assert!((read - judged).abs() <= 1e-9, "{read} != {judged}");
    }

    /// Law 239: of two todos on one goal with the same percent and the same
    /// course shape, the todo with the lower mapped value `m` has the higher
    /// gain, which is the lower price.
    #[test]
    fn law_239_the_lower_mapped_value_has_the_higher_gain(
        judged in 0.05f64..=0.95,
        low in 0.0f64..0.5,
        gap in 0.05f64..0.5,
        p in 1u32..90,
        now in -100i64..100,
    ) {
        let p = f64::from(p) / 100.0;
        let links = [("alpha".to_owned(), low), ("beta".to_owned(), low + gap)];
        let tree = goal_of(judged, -4.0, &links);
        let todos = two(TodoState::Live(plain(p)), TodoState::Live(plain(p)));
        let (a, b) = (price(&tree, &todos, now, "alpha"), price(&tree, &todos, now, "beta"));
        prop_assert!(a < b, "{a} >= {b}");
    }

    /// Law 240: adding a todo with the mapped value `m` to `n` todos with the
    /// mean `T` changes `level^p` by exactly `(m^p - T^p) / (2 (n + 1))`.
    #[test]
    fn law_240_one_added_todo_changes_the_level_by_a_fixed_amount(
        judged in 0.05f64..=0.95,
        d in 0.0f64..=0.95,
        exponent in prop::sample::select(vec![-4.0, -2.0, -1.0, -0.5]),
        percents in prop::collection::vec(1u32..=100, 1..10),
        added in 1u32..=100,
    ) {
        let mut percents: Vec<f64> = percents.into_iter().map(|p| f64::from(p) / 100.0).collect();
        let added = f64::from(added) / 100.0;
        let Linked { links, todos, mapped } = linked_todos(&percents, d);
        let before = level(&goal_of(judged, exponent, &links), &todos);
        percents.push(added);
        let Linked { links, todos, .. } = linked_todos(&percents, d);
        let after = level(&goal_of(judged, exponent, &links), &todos);
        let n = mapped.len() as f64;
        let mean = power_mean(exponent, &mapped);
        let m = d + (1.0 - d) * added;
        let expected = (m.powf(exponent) - mean.powf(exponent)) / (2.0 * (n + 1.0));
        let change = after.powf(exponent) - before.powf(exponent);
        prop_assert!((change - expected).abs() <= 1e-9, "{change} != {expected}");
    }
}
