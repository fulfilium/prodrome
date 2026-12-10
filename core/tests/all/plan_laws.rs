//! The laws of the value of a plan and of the price of a todo (SPEC §7.6,
//! laws 146 to 151), and of the translation of the authored terms (law
//! 154), over generated trees of todos, and the worked example and cases 1,
//! 7 and 8 of `docs/design-plan-value.md`.
//!
//! A tree is an expanded term whose references name the todos `TODOS`. The
//! laws of order (147, 149 and 150) hold where doing a todo raises each
//! reading of the tree. Their trees therefore hold no todo under the gate of
//! a `Gate`, and their courses read a number at every instant.

use crate::common;

use chrono::Duration;
use common::terms::{
    a_closed_leaf, a_term, a_valued_term, hours, members_of, moment, ok, refs_onto, TODOS,
};
use prodrome::fpl::{self, Closed, Env, Instant};
use prodrome::plan::{
    self, Answer, Course, Key, Objective, Plan, Todo, Todos, HORIZON, PLAN_EXPONENT,
};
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
            (
                prop::collection::vec((0.25f64..4.0, inner.clone()), 1..4),
                prop::sample::select(vec![-8.0, -4.0, -1.0, 0.0]),
            )
                .prop_map(|(members, p)| ok(fpl::mk_mean(members_of(members), p))),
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

    /// Law 157: the price of some todos together is at most the price of
    /// any part of them.
    #[test]
    fn law_157_the_price_of_todos_together_is_at_most_the_price_of_a_part(
        tree in a_tree(true),
        todos in some_todos(),
        env in common::terms::an_env(),
        plan in a_plan(),
        together in prop::sample::subsequence(TODOS.to_vec(), 0..=TODOS.len()),
        cut in 0usize..=TODOS.len(),
        now in hours(),
        exponent in an_exponent(),
    ) {
        let keys: Vec<Key> = together.iter().map(|todo| key(todo)).collect();
        let part = &keys[..cut.min(keys.len())];
        let at = objective(&tree, &todos, &env, moment(now), exponent);
        let whole = at.price_of(&plan, &keys);
        let less = at.price_of(&plan, part);
        prop_assert!(whole <= less + 1e-12, "{whole} > {less}");
        if let [one] = &keys[..] {
            prop_assert_eq!(whole, at.price(&plan, one));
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

/// A deadline of the command line: a decay from `start` to `end`, with
/// `end ≤ start ≤ 0.98`, a deadline and a lead-up on the hourly grid, and
/// now and then a start date.
#[derive(Debug, Clone)]
struct Deadline {
    term: Closed,
    end: f64,
    end_date: Instant,
    lead_up: Duration,
    start_date: Option<Instant>,
}

impl Deadline {
    /// Whether the decay reads 0.98 at `at`, before its lead-up: at or
    /// after its start date, and before `end_date - lead_up`.
    fn before_the_lead_up(&self, at: Instant) -> bool {
        self.start_date.is_none_or(|from| from <= at) && at < self.end_date - self.lead_up
    }
}

fn a_deadline() -> impl Strategy<Value = Deadline> {
    (
        0.0f64..=0.98,
        0.0f64..=1.0,
        -100i64..900,
        1i64..400,
        prop::option::of(-200i64..900),
    )
        .prop_map(|(start, share, deadline, lead, from)| {
            let (end, end_date, lead_up, start_date) = (
                start * share,
                moment(deadline),
                Duration::hours(lead),
                from.map(moment),
            );
            let decay = ok(fpl::mk_decay(start, end, end_date, lead_up, start_date));
            Deadline {
                term: closed(&decay),
                end,
                end_date,
                lead_up,
                start_date,
            }
        })
}

/// The instant `day` days after `now`.
fn days_after(now: Instant, day: u32) -> Instant {
    now + Duration::days(i64::from(day))
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 154: the translation of a priority reads as the priority at each
    /// of the seven instants of a plan. The translation of a deadline reads
    /// as the deadline, to 1e-12, except before the lead-up, where it reads
    /// `0.98 + 0.02·e` in place of 0.98, for the end `e` of the decay. The
    /// gap is at most 0.0196, and 0.001 for an end of 0.05.
    #[test]
    fn law_154_the_translation_reads_as_the_authored_term(
        priority in 0.0f64..=1.0,
        deadline in a_deadline(),
        now in -200i64..900,
    ) {
        let (env, now) = (Env::new(), moment(now));
        let flat = closed(&ok(fpl::mk_flat(priority)));
        let translated = plan::translate(&flat).expect("a priority translates");
        let (authored, translated) = (Course::Open(flat), Course::Open(translated));
        for day in HORIZON {
            let at = days_after(now, day);
            prop_assert_eq!(translated.answer(at, &env), authored.answer(at, &env));
        }
        let translated = plan::translate(&deadline.term).expect("a falling decay translates");
        let authored = Course::Missable { term: deadline.term.clone(), deadline: deadline.end_date };
        let translated = Course::Missable { term: translated, deadline: deadline.end_date };
        for day in HORIZON {
            let at = days_after(now, day);
            let gap = if deadline.before_the_lead_up(at) { 0.02 * deadline.end } else { 0.0 };
            match (authored.answer(at, &env), translated.answer(at, &env)) {
                (Answer::Ongoing(Some(a)), Answer::Ongoing(Some(t)))
                | (Answer::Missed(Some(a)), Answer::Missed(Some(t))) => {
                    prop_assert!((t - a - gap).abs() <= 1e-12, "{t} against {a} + {gap}");
                }
                (a, t) => prop_assert!(false, "{t:?} against {a:?}"),
            }
        }
    }
}

/// `translate` leaves every term but a priority and a falling decay, and a
/// decay that rises, untranslated.
#[test]
fn only_a_priority_and_a_falling_decay_translate() {
    let rising = ok(fpl::mk_decay(
        0.2,
        0.5,
        moment(100),
        Duration::hours(10),
        None,
    ));
    let conj = ok(fpl::mk_conj(vec![ok(fpl::mk_flat(0.5))], -1.0));
    for term in [rising, conj, fpl::mk_absent()] {
        assert_eq!(plan::translate(&closed(&term)), None);
    }
}

/// The objective of a test: `tree` over `todos`, with no environment.
struct Tree {
    tree: Expanded,
    todos: Todos,
    env: Env,
}

impl Tree {
    fn new(tree: &Term, todos: Vec<(&str, Todo)>) -> Tree {
        Tree {
            tree: expanded(tree),
            todos: todos
                .into_iter()
                .map(|(todo, state)| (key(todo), state))
                .collect(),
            env: Env::new(),
        }
    }

    /// The price of `todo` under the empty plan, at `now`.
    fn price(&self, now: Instant, todo: &str) -> f64 {
        objective(&self.tree, &self.todos, &self.env, now, PLAN_EXPONENT)
            .price(&Plan::new(), &key(todo))
    }
}

/// `Mean` of `members`, each a weight and a term.
fn mean(members: Vec<(f64, Term)>, p: f64) -> Term {
    ok(fpl::mk_mean(members_of(members), p))
}

/// The reference to `todo`, under the offset `d` of its importance.
fn leaf(todo: &str, d: f64) -> Term {
    ok(fpl::mk_offset(d, ok(fpl::mk_ref(todo.to_owned()))))
}

/// An open todo at the progress `f`.
fn open(f: f64) -> Todo {
    Todo::Live(plan::progress(f).expect("a progress in [0, 1]"))
}

fn near(price: f64, expected: f64) -> bool {
    (price - expected).abs() < 5e-5
}

/// Case 1 of `docs/design-plan-value.md`, section 10.2, in form C: five
/// objectives with the exponents 0, -0.5, -1, -2 and -4, each with three
/// done todos and one open todo at progress 0 and importance 0.3. A done
/// todo reads 1, so the strictest objective's todo is the most urgent.
#[test]
fn case_1_a_done_todo_reads_1() {
    let mut todos = Vec::new();
    let mut objectives = Vec::new();
    let names: Vec<(String, Vec<String>)> = (0..5)
        .map(|i| {
            (
                format!("open{i}"),
                (0..3).map(|j| format!("done{i}x{j}")).collect(),
            )
        })
        .collect();
    for ((open_todo, done), p) in names.iter().zip([0.0, -0.5, -1.0, -2.0, -4.0]) {
        todos.push((open_todo.as_str(), open(0.0)));
        todos.extend(done.iter().map(|name| (name.as_str(), Todo::Done)));
        let members = done
            .iter()
            .chain([open_todo])
            .map(|name| (1.0, leaf(name, 0.3)))
            .collect();
        objectives.push((1.0, mean(members, p)));
    }
    let tree = Tree::new(&mean(objectives, 0.0), todos);
    for (todo, price) in [("open0", 0.9416), ("open2", 0.9122), ("open4", 0.8414)] {
        let found = tree.price(moment(0), todo);
        assert!(near(found, price), "{todo}: {found} against {price}");
    }
}

/// Case 7 of `docs/design-plan-value.md`, section 10.2, in form C: a wish,
/// and a todo of the same importance due on day 8 with a lead time of 3
/// days, beside one open todo at progress 0.5. On day 9 `due` is missed:
/// it keeps its missed reading in the tree, and its price is 1.
#[test]
fn case_7_a_missed_todo_keeps_its_reading() {
    let origin = moment(0);
    let due = plan::due(days_after(origin, 8), Duration::days(3)).expect("a deadline");
    let tree = Tree::new(
        &mean(
            ["wish", "due", "other"]
                .iter()
                .map(|todo| (1.0, leaf(todo, 0.3)))
                .collect(),
            0.0,
        ),
        vec![
            ("wish", open(0.0)),
            ("due", Todo::Live(due)),
            ("other", open(0.5)),
        ],
    );
    let days = [
        (0, 0.9194),
        (3, 0.8884),
        (4, 0.8480),
        (5, 0.8126),
        (7, 0.6991),
        (8, 0.6694),
        (9, 1.0),
    ];
    for (day, price) in days {
        let now = days_after(origin, day);
        let (wish, due) = (tree.price(now, "wish"), tree.price(now, "due"));
        assert!(near(wish, 0.6694), "day {day}: wish {wish}");
        assert!(near(due, price), "day {day}: due {due} against {price}");
    }
}

/// Case 8 of `docs/design-plan-value.md`, section 10.2, in form C: one todo
/// beside three siblings under an objective at exponent -1, and the same
/// work split into two halves, each with the weight 1/2. The weights keep
/// the price of every sibling.
#[test]
fn case_8_weights_keep_the_price_of_a_sibling() {
    let siblings = || {
        vec![
            ("sib1", open(0.5), 0.0),
            ("sib2", open(0.5), 0.0),
            ("sib3", open(0.0), 0.3),
        ]
    };
    let tree = |parts: Vec<(&'static str, Todo, f64)>, weight: f64| {
        let members = parts
            .iter()
            .map(|(todo, _, d)| {
                let weight = if todo.starts_with("sib") { 1.0 } else { weight };
                (weight, leaf(todo, *d))
            })
            .collect();
        let todos = parts
            .into_iter()
            .map(|(todo, state, _)| (todo, state))
            .collect();
        Tree::new(&mean(members, -1.0), todos)
    };
    let mut whole = siblings();
    whole.push(("whole", open(0.0), 0.2));
    let whole = tree(whole, 1.0);
    let mut split = siblings();
    split.extend([("half1", open(0.0), 0.2), ("half2", open(0.0), 0.2)]);
    let split = tree(split, 0.5);
    let now = moment(0);
    for (tree, todo, price) in [
        (&whole, "sib1", 0.8000),
        (&whole, "sib3", 0.6316),
        (&whole, "whole", 0.5000),
        (&split, "sib1", 0.8000),
        (&split, "sib3", 0.6316),
        (&split, "half1", 0.6667),
    ] {
        let found = tree.price(now, todo);
        assert!(near(found, price), "{todo}: {found} against {price}");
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
