//! The laws of the value of a plan and of the price of a todo (SPEC §7.6,
//! laws 146 to 151), over generated trees of todos, and the worked example
//! of `docs/design-plan-value.md`.
//!
//! A tree is an expanded term whose references name the todos `TODOS`. The
//! laws of order (147, 149 and 150) hold where doing a todo raises each
//! reading of the tree. Their trees therefore hold no todo under the gate of
//! a `Gate`, and their courses read a number at every instant.

use crate::common;

use common::terms::{a_closed_leaf, a_term, a_valued_term, hours, moment, ok, refs_onto, TODOS};
use prodrome::fpl::{self, Closed, Env, Instant};
use prodrome::plan::{Answer, Course, Key, Objective, Plan, Todo, Todos, PLAN_EXPONENT};
use prodrome::term::{expand, Bodies, Expanded, Term, LIMIT};
use proptest::prelude::*;

fn key(todo: &str) -> Key {
    (None, todo.to_owned())
}

fn closed(term: &Term) -> Closed {
    Closed::of(term).expect("the generators build no Ref and no Call")
}

fn expanded(term: &Term) -> Expanded {
    expand(term, &Bodies::default(), LIMIT)
}

/// A course whose term reads a number at every instant: open, or missable
/// with a deadline on the hourly grid.
fn a_course() -> impl Strategy<Value = Course> {
    (a_valued_term(), prop::option::of(-100i64..900)).prop_map(|(term, deadline)| {
        let term = closed(&term);
        match deadline {
            None => Course::Open(term),
            Some(hours) => Course::Missable {
                term,
                deadline: moment(hours),
            },
        }
    })
}

/// One state for each of `TODOS`: done now and then, live otherwise.
fn some_todos() -> impl Strategy<Value = Todos> {
    let todo = prop_oneof![1 => Just(Todo::Done), 5 => a_course().prop_map(Todo::Live)];
    prop::collection::vec(todo, TODOS.len())
        .prop_map(|todos| TODOS.iter().map(|todo| key(todo)).zip(todos).collect())
}

/// A plan over some of `TODOS`, each done 0 to 40 days after now.
fn a_plan() -> impl Strategy<Value = Plan> {
    prop::collection::btree_map(
        prop::sample::select(TODOS.to_vec()).prop_map(key),
        0u32..40,
        0..4,
    )
}

fn an_exponent() -> impl Strategy<Value = f64> {
    prop::sample::select(vec![-4.0, -1.0, 0.0, 0.5, 1.0, 2.0])
}

/// A tree over closed leaves and references to `TODOS`, with every
/// constructor but `Within`. Where `monotone`, the gate of a `Gate` is a
/// closed term, so that no todo stands under it.
fn a_tree(monotone: bool) -> impl Strategy<Value = Expanded> {
    let leaf = prop_oneof![1 => a_closed_leaf(), 2 => refs_onto(TODOS.to_vec())];
    leaf.prop_recursive(3, 24, 3, move |inner| {
        let gate = if monotone {
            a_term().boxed()
        } else {
            inner.clone()
        };
        prop_oneof![
            (
                prop::collection::vec(inner.clone(), 1..4),
                prop::sample::select(vec![-8.0, -4.0, -1.0, 0.0]),
            )
                .prop_map(|(ts, p)| ok(fpl::mk_conj(ts, p))),
            prop::collection::vec(inner.clone(), 1..3).prop_map(|ts| ok(fpl::mk_least(ts))),
            (-0.9f64..0.9, inner.clone()).prop_map(|(d, t)| ok(fpl::mk_offset(d, t))),
            (gate, inner.clone()).prop_map(|(g, b)| ok(fpl::mk_gate(g, b))),
            (inner.clone(), inner.clone()).prop_map(|(d, t)| ok(fpl::mk_offset_by(d, t))),
            (hours(), inner.clone())
                .prop_map(|(h, t)| ok(fpl::mk_shift(chrono::Duration::hours(h), t))),
            (0.3f64..2.5, inner.clone()).prop_map(|(w, t)| ok(fpl::mk_importance(w, t))),
            (1i64..400, hours(), inner).prop_map(|(p, a, t)| ok(fpl::mk_periodic(
                chrono::Duration::hours(p),
                moment(a),
                t
            ))),
        ]
    })
    .prop_map(|term| expanded(&term))
}

fn objective<'a>(
    tree: &'a Expanded,
    todos: &'a Todos,
    env: &'a Env,
    now: Instant,
    exponent: f64,
) -> Objective<'a> {
    Objective {
        tree,
        todos,
        env,
        now,
        exponent,
    }
}

/// `plan` with `todo` done `day` days after now.
fn doing(plan: &Plan, todo: &Key, day: u32) -> Plan {
    let mut plan = plan.clone();
    plan.insert(todo.clone(), day);
    plan
}

/// `plan` with `todo` not done.
fn without(plan: &Plan, todo: &Key) -> Plan {
    let mut plan = plan.clone();
    plan.remove(todo);
    plan
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 146: a course never answers ongoing after it answered missed,
    /// and its missed reading does not move. A missable course answers
    /// ongoing exactly up to and at its deadline.
    #[test]
    fn law_146_a_course_does_not_return_from_missed(
        course in a_course(),
        env in common::terms::an_env(),
        first in -200i64..1200,
        later in 0i64..800,
    ) {
        let (first, later) = (moment(first), moment(first + later));
        if let Answer::Missed(reading) = course.answer(first, &env) {
            prop_assert_eq!(course.answer(later, &env), Answer::Missed(reading));
        }
        if let Course::Missable { deadline, .. } = &course {
            prop_assert_eq!(
                matches!(course.answer(first, &env), Answer::Ongoing(_)),
                first <= *deadline
            );
        }
    }

    /// Law 147: doing a todo that answers ongoing now, on any day, never
    /// lowers the value of a plan.
    #[test]
    fn law_147_doing_a_todo_never_lowers_the_value(
        tree in a_tree(true),
        todos in some_todos(),
        env in common::terms::an_env(),
        plan in a_plan(),
        todo in prop::sample::select(TODOS.to_vec()),
        day in 0u32..40,
        now in hours(),
        exponent in an_exponent(),
    ) {
        let todo = key(todo);
        let at = objective(&tree, &todos, &env, moment(now), exponent);
        let (before, after) = (at.value(&without(&plan, &todo)), at.value(&doing(&plan, &todo, day)));
        match (before, after) {
            (Some(before), Some(after)) => prop_assert!(after >= before - 1e-12, "{after} < {before}"),
            (before, after) => prop_assert_eq!(before, after),
        }
    }

    /// Law 148: doing a missable todo after its deadline changes nothing,
    /// in any tree.
    #[test]
    fn law_148_doing_a_todo_after_its_deadline_changes_nothing(
        tree in a_tree(false),
        todos in some_todos(),
        env in common::terms::an_env(),
        plan in a_plan(),
        todo in prop::sample::select(TODOS.to_vec()),
        term in a_valued_term(),
        due in 0u32..800,
        late in 1u32..6,
        now in hours(),
        exponent in an_exponent(),
    ) {
        let todo = key(todo);
        let mut todos = todos;
        todos.insert(
            todo.clone(),
            Todo::Live(Course::Missable {
                term: closed(&term),
                deadline: moment(now + i64::from(due)),
            }),
        );
        let at = objective(&tree, &todos, &env, moment(now), exponent);
        let day = due / 24 + late;
        prop_assert_eq!(at.value(&doing(&plan, &todo, day)), at.value(&without(&plan, &todo)));
    }

    /// Law 149: every price lies in `[0, 1]`, and a todo that reads 1 at
    /// every instant has the price 1.
    #[test]
    fn law_149_a_price_lies_in_the_unit_interval(
        tree in a_tree(true),
        todos in some_todos(),
        env in common::terms::an_env(),
        plan in a_plan(),
        whole in prop::sample::select(TODOS.to_vec()),
        now in hours(),
        exponent in an_exponent(),
    ) {
        let mut todos = todos;
        todos.insert(key(whole), Todo::Live(Course::Open(closed(&ok(fpl::mk_flat(1.0))))));
        let at = objective(&tree, &todos, &env, moment(now), exponent);
        for todo in TODOS {
            let price = at.price(&plan, &key(todo));
            prop_assert!((0.0..=1.0 + 1e-12).contains(&price), "{todo}: {price}");
        }
        prop_assert_eq!(at.price(&plan, &key(whole)), 1.0);
    }

    /// Law 150: every price is at least the value of the plan.
    #[test]
    fn law_150_a_price_is_at_least_the_value_of_the_plan(
        tree in a_tree(true),
        todos in some_todos(),
        env in common::terms::an_env(),
        plan in a_plan(),
        now in hours(),
        exponent in an_exponent(),
    ) {
        let at = objective(&tree, &todos, &env, moment(now), exponent);
        if let Some(value) = at.value(&plan) {
            for todo in TODOS {
                let price = at.price(&plan, &key(todo));
                prop_assert!(price >= value - 1e-12, "{todo}: {price} < {value}");
            }
        }
    }

    /// Law 151: a tree that reads one number `c` at every instant has the
    /// value `c` at every exponent.
    #[test]
    fn law_151_a_constant_tree_has_its_constant_as_its_value(
        c in 0.001f64..=1.0,
        shape in 0usize..3,
        p in prop::sample::select(vec![-8.0, -4.0, -1.0, 0.0]),
        now in hours(),
        exponent in -8.0f64..8.0,
    ) {
        let flat = || ok(fpl::mk_flat(c));
        let reference = |todo: &str| ok(fpl::mk_ref(todo.to_owned()));
        let tree = expanded(&match shape {
            0 => flat(),
            1 => ok(fpl::mk_least(vec![reference(TODOS[0]), flat()])),
            _ => ok(fpl::mk_conj(vec![reference(TODOS[0]), reference(TODOS[1])], p)),
        });
        let todos: Todos = TODOS
            .iter()
            .map(|todo| (key(todo), Todo::Live(Course::Open(closed(&flat())))))
            .collect();
        let env = Env::new();
        for exponent in [exponent, 0.0] {
            let value = objective(&tree, &todos, &env, moment(now), exponent)
                .value(&Plan::new())
                .expect("a tree of flats is counted at every instant");
            prop_assert!((value - c).abs() <= 1e-12, "{value} != {c}");
        }
    }
}

/// The worked example of `docs/design-plan-value.md`, section 5: three
/// todos that read 0.2, 0.8 and 0.8 under one mean with exponent -4.
#[test]
fn the_worked_example_of_the_design_note() {
    let flat = |value: f64| Todo::Live(Course::Open(closed(&ok(fpl::mk_flat(value)))));
    let todos: Todos = [
        (key("a"), flat(0.2)),
        (key("b"), flat(0.8)),
        (key("c"), flat(0.8)),
    ]
    .into();
    let tree = expanded(&ok(fpl::mk_conj(
        ["a", "b", "c"]
            .iter()
            .map(|todo| ok(fpl::mk_ref((*todo).to_owned())))
            .collect(),
        -4.0,
    )));
    let env = Env::new();
    let at = objective(&tree, &todos, &env, moment(0), PLAN_EXPONENT);
    let near = |left: f64, right: f64| (left - right).abs() < 5e-5;

    let none = Plan::new();
    assert!(near(at.value(&none).expect("counted"), 0.2627));
    assert!(near(at.price(&none, &key("a")), 0.2630));
    assert!(near(at.price(&none, &key("b")), 0.9066));
    assert!(near(at.price(&none, &key("c")), 0.9066));

    let a_on_day_4: Plan = [(key("a"), 4)].into();
    assert!(near(at.value(&a_on_day_4).expect("counted"), 0.4461));
    assert!(near(at.price(&a_on_day_4, &key("a")), 0.4885));
    assert!(near(at.price(&a_on_day_4, &key("b")), 0.9066));
}
