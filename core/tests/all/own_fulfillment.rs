//! The own fulfillment of a todo, and the groups that read it (SPEC §7.6, laws
//! 230 to 233 and 239).
//!
//! A tree is the group of the parts `alpha` and `beta`, each as
//! `Offset(d, Ref todo)`. The course of a todo is its own fulfillment:
//! `Offset(p, Flat(0))`, or for a deadline the translation of
//! `Decay(0.98, p, deadline, lead)`. A todo moves only itself, to the level 1,
//! with the likelihood 1.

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

/// The group `M_p([Offset(d, Ref t), ...])` over the parts `(t, d)`, with the
/// exponent -4.
fn group_of(parts: [(&str, f64); 2]) -> Expanded {
    let members = parts
        .into_iter()
        .map(|(todo, d)| Member {
            weight: 1.0,
            term: ok(fpl::mk_offset(d, ok(fpl::mk_ref(todo.to_owned())))),
        })
        .collect();
    let tree = ok(fpl::mk_mean(members, -4.0));
    expand(&tree, &Bodies::default(), LIMIT)
}

/// The group of `alpha` and `beta`, each with the offset `offset`.
fn group(offset: f64) -> Expanded {
    group_of([("alpha", offset), ("beta", offset)])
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

    /// Law 230: two todos that are parts of one group with the same offset
    /// rank by their own fulfillment. The todo with the lower percent has the
    /// lower price, and two todos with the same percent have the same price.
    #[test]
    fn law_230_two_parts_of_one_group_rank_by_their_own_fulfillment(
        offset in 0.0f64..0.9,
        low in 1u32..90,
        gap in 1u32..10,
        now in -100i64..100,
    ) {
        let (low, high) = (f64::from(low) / 100.0, f64::from(low + gap) / 100.0);
        let tree = group(offset);
        let ranked = two(TodoState::Live(plain(low)), TodoState::Live(plain(high)));
        let (a, b) = (price(&tree, &ranked, now, "alpha"), price(&tree, &ranked, now, "beta"));
        prop_assert!(a < b, "{a} >= {b}");
        let same = two(TodoState::Live(plain(low)), TodoState::Live(plain(low)));
        prop_assert!((price(&tree, &same, now, "alpha") - price(&tree, &same, now, "beta")).abs() <= 1e-12);
    }

    /// Law 231: the price of a todo depends on its own course and on
    /// the tree. A swap of the two courses swaps the two prices, and a todo
    /// that is not in the group changes no price of the group.
    #[test]
    fn law_231_a_price_depends_only_on_the_course_and_the_tree(
        offset in 0.0f64..0.9,
        p in 1u32..100,
        q in 1u32..100,
        now in -100i64..100,
    ) {
        let (p, q) = (f64::from(p) / 100.0, f64::from(q) / 100.0);
        let tree = group(offset);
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
        offset in 0.0f64..0.9,
        p in 1u32..90,
        q in 1u32..100,
        lead in 48i64..400,
        first in 0i64..300,
        step in 1i64..48,
    ) {
        let (p, q) = (f64::from(p) / 100.0, f64::from(q) / 100.0);
        let tree = group(offset);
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
        offset in 0.0f64..0.9,
        p in 1u32..90,
        lead in 24i64..200,
        deadline in 0i64..200,
        late in 1i64..100,
        now in -100i64..100,
    ) {
        let p = f64::from(p) / 100.0;
        let tree = group(offset);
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

    /// Law 239: of two todos in one group with the same percent and the same
    /// course shape, the todo with the lower mapped value `m` has the higher
    /// gain, which is the lower price.
    #[test]
    fn law_239_the_lower_mapped_value_has_the_higher_gain(
        low in 0.0f64..0.5,
        gap in 0.05f64..0.5,
        p in 1u32..90,
        now in -100i64..100,
    ) {
        let p = f64::from(p) / 100.0;
        let tree = group_of([("alpha", low), ("beta", low + gap)]);
        let todos = two(TodoState::Live(plain(p)), TodoState::Live(plain(p)));
        let (a, b) = (price(&tree, &todos, now, "alpha"), price(&tree, &todos, now, "beta"));
        prop_assert!(a < b, "{a} >= {b}");
    }
}
