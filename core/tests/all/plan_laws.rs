//! The laws of the value of a plan and of the price of a todo (SPEC §7.6,
//! laws 146 to 151), of the translation of the authored terms (law 154), and
//! of the situations that actions move (laws 160 to 166 and 169 to 172), over
//! generated trees, and the worked examples and cases 1, 7 and 8 of
//! `docs/design-plan-value.md`.
//!
//! A tree is an expanded term whose references name the situations
//! `TODOS`. The laws of order (147, 149, 150, 161, 165 and 172) hold where
//! doing an action raises each reading of the tree: every move of the action
//! is a gain. Their trees therefore hold no situation under the gate of a
//! `Gate`, and their courses read a number at every instant.

use crate::common;

use std::collections::BTreeMap;

use chrono::Duration;
use common::terms::{
    a_closed_leaf, a_term, a_valued_term, hours, members_of, moment, ok, refs_onto, TODOS,
};
use prodrome::fpl::{self, Closed, Env, Instant};
use prodrome::plan::{
    self, mk_outcome, Action, Actions, Against, Answer, Bound, Course, Holds, Key, Leaf, Level,
    Likelihood, Move, Objective, Plan, Situations, World, HORIZON, PLAN_EXPONENT,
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

/// The state of each todo that the tree names.
type Todos = BTreeMap<Key, Leaf>;

/// The situations and the actions of a tree of todos (law 160).
struct Leaves {
    situations: Situations,
    actions: Actions,
}

impl Leaves {
    fn of(todos: &Todos) -> Leaves {
        let (situations, actions) =
            plan::leaves(todos.clone()).expect("the leaves are built from the constant 1");
        Leaves {
            situations,
            actions,
        }
    }
}

/// One state for each of `TODOS`: done now and then, live otherwise.
fn some_todos() -> impl Strategy<Value = Todos> {
    let todo = prop_oneof![1 => Just(Leaf::Done), 5 => a_course().prop_map(Leaf::Live)];
    prop::collection::vec(todo, TODOS.len())
        .prop_map(|todos| TODOS.iter().map(|todo| key(todo)).zip(todos).collect())
}

/// A plan over some of `TODOS`, each done 0 to 40 days after now.
fn a_plan() -> impl Strategy<Value = Plan> {
    a_plan_over(TODOS)
}

/// A plan over some of `names`, each done 0 to 40 days after now.
fn a_plan_over(names: [&'static str; 4]) -> impl Strategy<Value = Plan> {
    prop::collection::btree_map(
        prop::sample::select(names.to_vec()).prop_map(key),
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
    leaves: &'a Leaves,
    env: &'a Env,
    now: Instant,
    exponent: f64,
) -> Objective<'a> {
    Objective {
        tree,
        situations: &leaves.situations,
        actions: &leaves.actions,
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
        let leaves = Leaves::of(&todos);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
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
            Leaf::Live(Course::Missable {
                term: closed(&term),
                deadline: moment(now + i64::from(due)),
            }),
        );
        let leaves = Leaves::of(&todos);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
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
        todos.insert(key(whole), Leaf::Live(Course::Open(closed(&ok(fpl::mk_flat(1.0))))));
        let leaves = Leaves::of(&todos);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
        for todo in TODOS {
            let price = at.price(&plan, &key(todo), Against::EveryOtherDone);
            prop_assert!((0.0..=1.0 + 1e-12).contains(&price), "{todo}: {price}");
        }
        prop_assert_eq!(at.price(&plan, &key(whole), Against::EveryOtherDone), 1.0);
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
        let leaves = Leaves::of(&todos);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
        if let Some(value) = at.value(&plan) {
            for todo in TODOS {
                let price = at.price(&plan, &key(todo), Against::EveryOtherDone);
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
        let leaves = Leaves::of(&todos);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
        let whole = at.price_of(&plan, &keys, Against::EveryOtherDone);
        let less = at.price_of(&plan, part, Against::EveryOtherDone);
        prop_assert!(whole <= less + 1e-12, "{whole} > {less}");
        if let [one] = &keys[..] {
            prop_assert_eq!(whole, at.price(&plan, one, Against::EveryOtherDone));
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
            .map(|todo| (key(todo), Leaf::Live(Course::Open(closed(&flat())))))
            .collect();
        let leaves = Leaves::of(&todos);
        let env = Env::new();
        for exponent in [exponent, 0.0] {
            let value = objective(&tree, &leaves, &env, moment(now), exponent)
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
    leaves: Leaves,
    env: Env,
}

impl Tree {
    fn new(tree: &Term, todos: Vec<(&str, Leaf)>) -> Tree {
        let todos: Todos = todos
            .into_iter()
            .map(|(todo, state)| (key(todo), state))
            .collect();
        Tree {
            tree: expanded(tree),
            leaves: Leaves::of(&todos),
            env: Env::new(),
        }
    }

    /// The price of `todo` under the empty plan, at `now`.
    fn price(&self, now: Instant, todo: &str) -> f64 {
        objective(&self.tree, &self.leaves, &self.env, now, PLAN_EXPONENT).price(
            &Plan::new(),
            &key(todo),
            Against::EveryOtherDone,
        )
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
fn open(f: f64) -> Leaf {
    Leaf::Live(plan::progress(f).expect("a progress in [0, 1]"))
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
        todos.extend(done.iter().map(|name| (name.as_str(), Leaf::Done)));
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
            ("due", Leaf::Live(due)),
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
    let tree = |parts: Vec<(&'static str, Leaf, f64)>, weight: f64| {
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
    let flat = |value: f64| Leaf::Live(Course::Open(closed(&ok(fpl::mk_flat(value)))));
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
    let leaves = Leaves::of(&todos);
    let at = objective(&tree, &leaves, &env, moment(0), PLAN_EXPONENT);
    let near = |left: f64, right: f64| (left - right).abs() < 5e-5;

    let none = Plan::new();
    assert!(near(at.value(&none).expect("counted"), 0.2627));
    assert!(near(
        at.price(&none, &key("a"), Against::EveryOtherDone),
        0.2630
    ));
    assert!(near(
        at.price(&none, &key("b"), Against::EveryOtherDone),
        0.9066
    ));
    assert!(near(
        at.price(&none, &key("c"), Against::EveryOtherDone),
        0.9066
    ));

    let a_on_day_4: Plan = [(key("a"), 4)].into();
    assert!(near(at.value(&a_on_day_4).expect("counted"), 0.4461));
    assert!(near(
        at.price(&a_on_day_4, &key("a"), Against::EveryOtherDone),
        0.4885
    ));
    assert!(near(
        at.price(&a_on_day_4, &key("b"), Against::EveryOtherDone),
        0.9066
    ));
}

// --- Situations and actions (laws 160 to 166) ----------------------------------

/// The keys of the actions of a generated world. Each action moves some of
/// the situations `TODOS`.
const ACTIONS: [&str; 4] = ["act0", "act1", "act2", "act3"];

/// An action before the instant now is known: its deadline in hours after
/// now, and each move as a situation, the move, and the missed level.
#[derive(Debug, Clone)]
struct Spec {
    deadline: Option<i64>,
    moves: Vec<(&'static str, Move, Level)>,
}

impl Spec {
    /// The action, for the instant now `now` hours after the origin.
    fn action(&self, now: i64) -> Action {
        match self.deadline {
            None => Action::Open(
                self.moves
                    .iter()
                    .map(|(situation, done, _)| (key(situation), *done))
                    .collect(),
            ),
            Some(hours) => Action::Due {
                deadline: moment(now + hours),
                moves: self
                    .moves
                    .iter()
                    .map(|(situation, done, missed)| {
                        let outcome =
                            mk_outcome(*done, *missed).expect("the missed level is not above");
                        (key(situation), outcome)
                    })
                    .collect(),
            },
        }
    }

    /// A day, drawn from `raw`, at which the action is done on time: at or
    /// before its deadline, which is not before now.
    fn on_time(&self, raw: u32) -> u32 {
        match self.deadline {
            None => raw,
            Some(hours) => raw % (u32::try_from(hours / 24).expect("a deadline from now") + 1),
        }
    }

    /// Whether the action is done by the instant `hours` after now, in a
    /// plan that does it on `day`.
    fn done_by(&self, day: u32, hours: i64) -> bool {
        let done = i64::from(day) * 24;
        done <= hours && self.deadline.is_none_or(|deadline| done <= deadline)
    }

    /// The same action with each likelihood set by `likelihood`, which
    /// takes the index of the move and its likelihood.
    fn with_likelihoods(&self, likelihood: impl Fn(usize, Likelihood) -> Likelihood) -> Spec {
        let moves = self
            .moves
            .iter()
            .enumerate()
            .map(|(index, (s, done, missed))| {
                let done = Move {
                    likelihood: likelihood(index, done.likelihood),
                    ..*done
                };
                (*s, done, *missed)
            });
        Spec {
            deadline: self.deadline,
            moves: moves.collect(),
        }
    }
}

fn a_level() -> impl Strategy<Value = Level> {
    (0u32..=20).prop_map(|n| Level::new(f64::from(n) / 20.0).expect("a level in [0, 1]"))
}

fn a_likelihood() -> impl Strategy<Value = Likelihood> {
    prop::sample::select(vec![0.2, 0.4, 0.6, 0.8, 1.0])
        .prop_map(|p| Likelihood::new(p).expect("a likelihood in (0, 1]"))
}

/// Whether the moves of an action raise, or can lower, in a generated spec.
#[derive(Debug, Clone, Copy)]
enum Moves {
    /// Every move is a gain.
    Gains,
    /// A move is a gain or a cost.
    Any,
}

/// An action that moves up to three of `TODOS`, with a deadline in the
/// range `deadlines` hours after now, or none. For a gain, the missed level
/// is not above the done level, as `mk_outcome` requires.
fn a_spec(deadlines: std::ops::Range<i64>, moves: Moves) -> impl Strategy<Value = Spec> {
    let bound = match moves {
        Moves::Gains => Just(true).boxed(),
        Moves::Any => any::<bool>().boxed(),
    };
    let moves = prop::collection::btree_map(
        prop::sample::select(TODOS.to_vec()),
        (bound, a_level(), a_level(), a_likelihood()),
        0..=3,
    );
    (prop::option::of(deadlines), moves).prop_map(|(deadline, moves)| Spec {
        deadline,
        moves: moves
            .into_iter()
            .map(|(situation, (gain, a, b, likelihood))| {
                let (level, missed) = if gain == (a >= b) { (a, b) } else { (b, a) };
                let bound = if gain {
                    Bound::AtLeast { level }
                } else {
                    Bound::AtMost { level }
                };
                (situation, Move { bound, likelihood }, missed)
            })
            .collect(),
    })
}

/// One spec for each of `ACTIONS`.
fn some_specs(deadlines: std::ops::Range<i64>, moves: Moves) -> impl Strategy<Value = Vec<Spec>> {
    prop::collection::vec(a_spec(deadlines, moves), ACTIONS.len())
}

fn actions_of(specs: &[Spec], now: i64) -> Actions {
    ACTIONS
        .iter()
        .zip(specs)
        .map(|(name, spec)| (key(name), spec.action(now)))
        .collect()
}

/// A world over `ACTIONS`: each action holds no move, or the moves with a
/// likelihood of at least one of the likelihoods that a spec draws.
fn a_world() -> impl Strategy<Value = World> {
    let holds = prop_oneof![
        1 => Just(Holds::Nothing),
        4 => a_likelihood().prop_map(Holds::AtLeast),
    ];
    prop::collection::vec(holds, ACTIONS.len()).prop_map(|holds| {
        ACTIONS
            .iter()
            .zip(holds)
            .fold(World::default(), |world, (name, holds)| {
                world.with(key(name), holds)
            })
    })
}

/// One course that reads a number at every instant, for each of `TODOS`.
fn some_situations() -> impl Strategy<Value = Situations> {
    prop::collection::vec(a_course(), TODOS.len())
        .prop_map(|courses| TODOS.iter().map(|todo| key(todo)).zip(courses).collect())
}

/// The state of a test: the situations, and the actions of `specs`.
fn world_of(situations: Situations, specs: &[Spec], now: i64) -> Leaves {
    Leaves {
        situations,
        actions: actions_of(specs, now),
    }
}

/// The reading of a todo that the objective gave before it read
/// situations: 1 where the todo is done, or where the plan does it at an
/// instant that is not after `at` and where the course answers ongoing, and
/// else the reading of the course.
fn read_as_a_todo(
    todo: &Leaf,
    day: Option<u32>,
    now: Instant,
    at: Instant,
    env: &Env,
) -> Option<f64> {
    let course = match todo {
        Leaf::Done => return Some(1.0),
        Leaf::Live(course) => course,
    };
    let done = day
        .map(|day| days_after(now, day))
        .filter(|done| *done <= at && matches!(course.answer(*done, env), Answer::Ongoing(_)));
    match done {
        Some(_) => Some(1.0),
        None => course.answer(at, env).reading(),
    }
}

/// The value that the objective gave before it read situations, for the
/// tree `Conj(refs of TODOS, p)`: the power mean over the days of the
/// kernel's reading of the todos as [`read_as_a_todo`] reads them.
fn value_as_todos(
    todos: &Todos,
    plan: &Plan,
    p: f64,
    now: Instant,
    env: &Env,
    exponent: f64,
) -> Option<f64> {
    let readings = HORIZON.iter().filter_map(|&day| {
        let at = days_after(now, day);
        let members = todos
            .iter()
            .map(|(todo, state)| {
                match read_as_a_todo(state, plan.get(todo).copied(), now, at, env) {
                    Some(reading) => ok(fpl::mk_flat(reading)),
                    None => fpl::mk_absent(),
                }
            })
            .collect();
        let reading = fpl::fulfillment(&closed(&ok(fpl::mk_conj(members, p))), at, env)?;
        Some((0.1f64.powf(f64::from(day) / 32.0), reading))
    });
    fpl::weighted_power_mean(readings, exponent)
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 160: a tree of todos is an instance. For any todos, plan,
    /// environment, instant and exponent, the level of each todo, and the
    /// value and the price against every other done of the tree
    /// `Conj(todos, p)`, are bit for bit the reading, the value and the
    /// price that the objective of todos gave, where each missable course
    /// reads a number.
    #[test]
    fn law_160_a_tree_of_todos_is_an_instance(
        todos in some_todos(),
        env in common::terms::an_env(),
        plan in a_plan(),
        now in hours(),
        later in -100i64..1500,
        p in prop::sample::select(vec![-4.0, -1.0, 0.0]),
        exponent in an_exponent(),
    ) {
        let (now, leaves) = (moment(now), Leaves::of(&todos));
        let refs = TODOS.iter().map(|todo| ok(fpl::mk_ref((*todo).to_owned()))).collect();
        let tree = expanded(&ok(fpl::mk_conj(refs, p)));
        let at = objective(&tree, &leaves, &env, now, exponent);
        let value = |plan: &Plan| value_as_todos(&todos, plan, p, now, &env, exponent);
        prop_assert_eq!(at.value(&plan), value(&plan));
        for todo in TODOS {
            let key = key(todo);
            let instant = now + Duration::hours(later);
            prop_assert_eq!(
                at.level(&plan, &key, instant),
                read_as_a_todo(&todos[&key], plan.get(&key).copied(), now, instant, &env)
            );
            let mut done: Plan = todos.keys().map(|todo| (todo.clone(), 0)).collect();
            let full = value(&done);
            match plan.get(&key) {
                Some(day) => done.insert(key.clone(), *day),
                None => done.remove(&key),
            };
            let price = match (value(&done), full) {
                (Some(left), Some(full)) if full > 0.0 => left / full,
                _ => 1.0,
            };
            prop_assert_eq!(at.price(&plan, &key, Against::EveryOtherDone), price);
        }
    }

    /// Law 161: doing a gain never lowers a level. For an action whose
    /// moves all raise, on a day not past its deadline, in any world, at
    /// any likelihood, the level of a situation whose course reads a number
    /// does not fall at any instant. So the value of a tree with no
    /// situation under a `Gate` does not fall, and the expected value of
    /// the plan with the action is at least the value of the plan without it.
    #[test]
    fn law_161_doing_a_gain_never_lowers_a_level(
        tree in a_tree(true),
        situations in some_situations(),
        specs in some_specs(0..1000, Moves::Gains),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        world in a_world(),
        index in 0..ACTIONS.len(),
        raw_day in 0u32..40,
        later in -100i64..1500,
        now in hours(),
        exponent in an_exponent(),
    ) {
        let leaves = world_of(situations, &specs, now);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
        let action = key(ACTIONS[index]);
        let (before, after) = (
            without(&plan, &action),
            doing(&plan, &action, specs[index].on_time(raw_day)),
        );
        for todo in TODOS {
            let instant = moment(now + later);
            let (low, high) = (
                at.level_in(&before, &key(todo), instant, &world),
                at.level_in(&after, &key(todo), instant, &world),
            );
            prop_assert!(high >= low, "{todo}: {high:?} < {low:?}");
        }
        match (at.value_in(&before, &world), at.value_in(&after, &world)) {
            (Some(before), Some(after)) => prop_assert!(after >= before - 1e-12, "{after} < {before}"),
            (before, after) => prop_assert_eq!(before, after),
        }
        match (at.value(&before), at.expected(&after, &[action])) {
            (Some(value), Some(expected)) => prop_assert!(expected >= value - 1e-12, "{expected} < {value}"),
            (value, expected) => prop_assert_eq!(value, expected),
        }
    }

    /// Law 162: doing an action after its deadline changes no level and no
    /// value, in any tree, any world, for any bound and likelihood.
    #[test]
    fn law_162_doing_an_action_late_changes_nothing(
        tree in a_tree(false),
        situations in some_situations(),
        specs in some_specs(0..1000, Moves::Any),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        world in a_world(),
        index in 0..ACTIONS.len(),
        due in 0i64..1000,
        late in 1u32..6,
        later in -100i64..1500,
        now in hours(),
        exponent in an_exponent(),
    ) {
        let mut specs = specs;
        specs[index].deadline = Some(due);
        let leaves = world_of(situations, &specs, now);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
        let action = key(ACTIONS[index]);
        let day = u32::try_from(due / 24).expect("a deadline from now") + late;
        let (before, after) = (without(&plan, &action), doing(&plan, &action, day));
        for todo in TODOS {
            let instant = moment(now + later);
            prop_assert_eq!(
                at.level_in(&after, &key(todo), instant, &world),
                at.level_in(&before, &key(todo), instant, &world)
            );
        }
        prop_assert_eq!(at.value_in(&after, &world), at.value_in(&before, &world));
    }
}

/// Some distinct actions, each with a day.
type Pairs = Vec<(Key, u32)>;

/// The same pairs of an action and a day, in two orders.
fn some_orders() -> impl Strategy<Value = (Pairs, Pairs)> {
    prop::sample::subsequence(ACTIONS.to_vec(), 0..=ACTIONS.len())
        .prop_flat_map(|names| {
            let days = prop::collection::vec(0u32..40, names.len());
            (Just(names), days)
        })
        .prop_map(|(names, days)| names.into_iter().map(key).zip(days).collect::<Vec<_>>())
        .prop_flat_map(|done| (Just(done.clone()), Just(done).prop_shuffle()))
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 163: the level of a situation and the value are functions of the
    /// set of pairs of an action and a day, and of the world. A plan built
    /// from the pairs in one order reads as a plan built from them in
    /// another order.
    #[test]
    fn law_163_the_order_of_the_actions_does_not_matter(
        tree in a_tree(false),
        situations in some_situations(),
        specs in some_specs(-48..1000, Moves::Any),
        env in common::terms::an_env(),
        orders in some_orders(),
        world in a_world(),
        later in -100i64..1500,
        now in hours(),
        exponent in an_exponent(),
    ) {
        let leaves = world_of(situations, &specs, now);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
        let (first, second): (Plan, Plan) = (orders.0.into_iter().collect(), orders.1.into_iter().collect());
        for todo in TODOS {
            let instant = moment(now + later);
            prop_assert_eq!(
                at.level_in(&first, &key(todo), instant, &world),
                at.level_in(&second, &key(todo), instant, &world)
            );
        }
        prop_assert_eq!(at.value_in(&first, &world), at.value_in(&second, &world));
        for action in ACTIONS {
            let (first, second) = (doing(&first, &key(action), 0), doing(&second, &key(action), 0));
            prop_assert_eq!(at.expected(&first, &[key(action)]), at.expected(&second, &[key(action)]));
        }
    }

    /// Law 164: an action that moves no situation that the tree names, or
    /// that moves nothing, has the price 1 against either base, at any
    /// likelihood. The expected value adds the weighted values of worlds
    /// that read alike, so the price is 1 to within rounding.
    #[test]
    fn law_164_an_action_that_moves_nothing_has_the_price_1(
        tree in a_tree(false),
        situations in some_situations(),
        specs in some_specs(-48..1000, Moves::Any),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        idle_day in prop::option::of(0u32..40),
        idle in prop_oneof![
            Just(Action::Open(BTreeMap::new())),
            a_move().prop_map(|done| Action::Open([(key("unnamed"), done)].into())),
            (a_move(), 0i64..1000).prop_map(|(done, due)| Action::Due {
                deadline: moment(due),
                moves: [(key("unnamed"), ok_outcome(done))].into(),
            }),
        ],
        now in hours(),
        exponent in an_exponent(),
    ) {
        let mut leaves = world_of(situations, &specs, now);
        leaves.situations.insert(key("unnamed"), Course::Open(closed(&ok(fpl::mk_flat(0.5)))));
        leaves.actions = leaves
            .actions
            .iter()
            .map(|(name, action)| (name.clone(), action.clone()))
            .chain([(key("idle"), idle)])
            .collect();
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
        let mut plan = plan;
        if let Some(day) = idle_day {
            plan.insert(key("idle"), day);
        }
        for against in [Against::EveryOtherDone, Against::ThePlan] {
            let price = at.price(&plan, &key("idle"), against);
            prop_assert!((price - 1.0).abs() <= 1e-12, "{price}");
        }
    }

    /// Law 165: where every move of an action raises, and doing an action
    /// never lowers the value, the price of an action that the plan does not
    /// do, against the plan, is at least the value of the plan and at most 1,
    /// at any likelihood.
    #[test]
    fn law_165_a_price_against_the_plan_lies_between_the_value_and_1(
        tree in a_tree(true),
        situations in some_situations(),
        specs in some_specs(-48..1000, Moves::Gains),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        now in hours(),
        exponent in an_exponent(),
    ) {
        let leaves = world_of(situations, &specs, now);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
        for action in ACTIONS {
            let plan = without(&plan, &key(action));
            let price = at.price(&plan, &key(action), Against::ThePlan);
            prop_assert!(price <= 1.0 + 1e-12, "{action}: {price}");
            if let Some(value) = at.value(&plan) {
                prop_assert!(price >= value - 1e-12, "{action}: {price} < {value}");
            }
        }
    }

    /// Law 169: for any action, with gains and costs, the price against the
    /// plan lies in `[value(P), 1 / E]`, where `E` is the expected value of
    /// the plan with the action done now and `E > 0`.
    #[test]
    fn a_price_lies_between_the_plan_and_the_inverse_of_the_mix(
        tree in a_tree(false),
        situations in some_situations(),
        specs in some_specs(-48..1000, Moves::Any),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        now in hours(),
        exponent in an_exponent(),
    ) {
        let leaves = world_of(situations, &specs, now);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
        for action in ACTIONS {
            let action = key(action);
            let price = at.price(&plan, &action, Against::ThePlan);
            let expected = at.expected(&doing(&plan, &action, 0), &[action]);
            if let (Some(value), Some(expected)) = (at.value(&plan), expected) {
                if expected > 0.0 {
                    prop_assert!(price >= value - 1e-12, "{price} < {value}");
                    prop_assert!(price * expected <= 1.0 + 1e-12, "{price} · {expected} > 1");
                }
            }
        }
    }

    /// Law 166: an action with a deadline that is not done by its deadline,
    /// or whose move fails in the world, holds each situation that it moves
    /// at or below its missed level at every instant after the deadline,
    /// unless another action that is done by that instant, and whose gain
    /// holds, gives a higher done level.
    #[test]
    fn law_166_a_miss_is_a_ceiling(
        situations in some_situations(),
        specs in some_specs(-48..1000, Moves::Any),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        world in a_world(),
        index in 0..ACTIONS.len(),
        due in 0i64..1000,
        day in prop::option::of(0u32..60),
        after in 1i64..600,
        now in hours(),
    ) {
        let mut specs = specs;
        specs[index].deadline = Some(due);
        let leaves = world_of(situations, &specs, now);
        let tree = expanded(&fpl::mk_absent());
        let at = objective(&tree, &leaves, &env, moment(now), PLAN_EXPONENT);
        let action = key(ACTIONS[index]);
        let plan = match day {
            None => without(&plan, &action),
            Some(day) => doing(&plan, &action, day),
        };
        let hours = due + after;
        let on_time = day.is_some_and(|day| specs[index].done_by(day, due));
        for (situation, done, missed) in &specs[index].moves {
            if on_time && world.holds(&action, done.likelihood) {
                continue;
            }
            let bound = missed.get().max(raised(&specs, &plan, &world, situation, hours, index));
            let level = at.level_in(&plan, &key(situation), moment(now + hours), &world);
            prop_assert!(level.is_none_or(|level| level <= bound), "{situation}: {level:?} > {bound}");
        }
    }

    /// Law 170: a cost is a cap. An action that is done by day `k` holds
    /// each situation that it lowers, where the move holds in the world, at
    /// or below its done level at every instant from `now + k` on, unless
    /// another action that is done by that instant, and whose gain holds,
    /// gives a higher done level.
    #[test]
    fn a_cost_is_a_cap(
        situations in some_situations(),
        specs in some_specs(0..1000, Moves::Any),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        world in a_world(),
        index in 0..ACTIONS.len(),
        raw_day in 0u32..40,
        after in 0i64..600,
        now in hours(),
    ) {
        let leaves = world_of(situations, &specs, now);
        let tree = expanded(&fpl::mk_absent());
        let at = objective(&tree, &leaves, &env, moment(now), PLAN_EXPONENT);
        let action = key(ACTIONS[index]);
        let day = specs[index].on_time(raw_day);
        let plan = doing(&plan, &action, day);
        let hours = i64::from(day) * 24 + after;
        for (situation, done, _) in &specs[index].moves {
            if let Bound::AtMost { level } = done.bound {
                if world.holds(&action, done.likelihood) {
                    let bound = level.get().max(raised(&specs, &plan, &world, situation, hours, index));
                    let read = at.level_in(&plan, &key(situation), moment(now + hours), &world);
                    prop_assert!(read.is_none_or(|read| read <= bound), "{situation}: {read:?} > {bound}");
                }
            }
        }
    }

    /// Law 171: doing moves only what it moves. Adding an action to a plan,
    /// on any day, leaves the level of each situation that the action does
    /// not move unchanged, in every world.
    #[test]
    fn doing_moves_only_what_it_moves(
        situations in some_situations(),
        specs in some_specs(-48..1000, Moves::Any),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        world in a_world(),
        index in 0..ACTIONS.len(),
        day in 0u32..60,
        later in -100i64..1500,
        now in hours(),
    ) {
        let leaves = world_of(situations, &specs, now);
        let tree = expanded(&fpl::mk_absent());
        let at = objective(&tree, &leaves, &env, moment(now), PLAN_EXPONENT);
        let action = key(ACTIONS[index]);
        let (before, after) = (without(&plan, &action), doing(&plan, &action, day));
        for todo in TODOS {
            if specs[index].moves.iter().all(|(moved, ..)| *moved != todo) {
                let instant = moment(now + later);
                prop_assert_eq!(
                    at.level_in(&after, &key(todo), instant, &world),
                    at.level_in(&before, &key(todo), instant, &world)
                );
            }
        }
    }

    /// Law 172: a likelihood never raises the price of a gain. For an action
    /// whose moves all raise, that the plan does not do, over a tree with no
    /// situation under a `Gate`, raising the likelihood of one move never
    /// raises the price against the plan. Where its moves share one
    /// likelihood `p`, the expected value of the plan with the action is
    /// `p · value(P with the action) + (1 − p) · value(P)`.
    #[test]
    fn a_likelihood_never_raises_the_price_of_a_gain(
        tree in a_tree(true),
        situations in some_situations(),
        specs in some_specs(0..1000, Moves::Gains),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        index in 0..ACTIONS.len(),
        (low, high) in (a_likelihood(), a_likelihood()).prop_map(|(a, b)| if a.get() <= b.get() { (a, b) } else { (b, a) }),
        moved in 0usize..3,
        now in hours(),
        exponent in an_exponent(),
    ) {
        let action = key(ACTIONS[index]);
        let plan = without(&plan, &action);
        let price_with = |spec: Spec| {
            let mut specs = specs.clone();
            specs[index] = spec;
            let leaves = world_of(situations.clone(), &specs, now);
            let at = objective(&tree, &leaves, &env, moment(now), exponent);
            (
                at.price(&plan, &action, Against::ThePlan),
                at.expected(&doing(&plan, &action, 0), std::slice::from_ref(&action)),
                at.value(&doing(&plan, &action, 0)),
                at.value(&plan),
            )
        };
        let set = |to: Likelihood| specs[index].with_likelihoods(|at, was| if at == moved { to } else { was });
        let (lower, _, _, _) = price_with(set(low));
        let (higher, _, _, _) = price_with(set(high));
        prop_assert!(higher <= lower + 1e-12, "{higher} > {lower}");

        let same = specs[index].with_likelihoods(|_, _| high);
        let (_, expected, done, value) = price_with(same);
        if let (Some(expected), Some(done), Some(value)) = (expected, done, value) {
            let p = high.get();
            let mixed = if specs[index].moves.is_empty() { done } else { p * done + (1.0 - p) * value };
            prop_assert!((expected - mixed).abs() <= 1e-12, "{expected} != {mixed}");
        }
    }
}

/// The greatest done level, at or below 1, of a gain that holds in `world`,
/// that moves `situation`, and whose action is done by `hours` after now in
/// `plan`, among the actions other than the action `skip`. 0 where there is
/// none.
fn raised(
    specs: &[Spec],
    plan: &Plan,
    world: &World,
    situation: &str,
    hours: i64,
    skip: usize,
) -> f64 {
    let mut level = 0.0f64;
    for (index, (name, spec)) in ACTIONS.iter().zip(specs).enumerate() {
        let day = plan.get(&key(name)).copied();
        if index == skip || !day.is_some_and(|day| spec.done_by(day, hours)) {
            continue;
        }
        for (moved, done, _) in &spec.moves {
            if let Bound::AtLeast { level: to } = done.bound {
                if *moved == situation && world.holds(&key(name), done.likelihood) {
                    level = level.max(to.get());
                }
            }
        }
    }
    level
}

fn a_move() -> impl Strategy<Value = Move> {
    (any::<bool>(), a_level(), a_likelihood()).prop_map(|(gain, level, likelihood)| Move {
        bound: if gain {
            Bound::AtLeast { level }
        } else {
            Bound::AtMost { level }
        },
        likelihood,
    })
}

fn ok_outcome(done: Move) -> prodrome::plan::Outcome {
    let level = Level::new(0.0).expect("a level");
    mk_outcome(done, level).expect("a missed level of 0 is not above a done level")
}

/// The situations `backlog`, `gate` and `filing`, and a tree whose root is
/// "all of" over `system` and `paperwork`, as `docs/design-plan-value.md`,
/// section 12.6, states them. The kernel numbers are the weighted power mean
/// with each member at least 0.001, and the seven days at exponent 0.5.
struct Example {
    situations: Situations,
    tree: Expanded,
    env: Env,
    now: Instant,
}

fn level(value: f64) -> Level {
    Level::new(value).expect("a level in [0, 1]")
}

fn likelihood(value: f64) -> Likelihood {
    Likelihood::new(value).expect("a likelihood in (0, 1]")
}

fn gain(to: f64, likelihood: Likelihood) -> Move {
    Move {
        bound: Bound::AtLeast { level: level(to) },
        likelihood,
    }
}

fn cost(to: f64, likelihood: Likelihood) -> Move {
    Move {
        bound: Bound::AtMost { level: level(to) },
        likelihood,
    }
}

impl Example {
    fn new() -> Example {
        let situation = |value: f64| Course::Open(closed(&ok(fpl::mk_flat(value))));
        let reference = |name: &str| ok(fpl::mk_ref(name.to_owned()));
        let system = ok(fpl::mk_conj(
            vec![reference("backlog"), reference("gate")],
            -4.0,
        ));
        let paperwork = ok(fpl::mk_offset(0.5, reference("filing")));
        Example {
            situations: [
                (key("backlog"), situation(0.5)),
                (key("gate"), situation(0.8)),
                (key("filing"), situation(0.6)),
            ]
            .into(),
            tree: expanded(&ok(fpl::mk_conj(
                vec![ok(fpl::mk_offset(0.0, system)), paperwork],
                -4.0,
            ))),
            env: Env::new(),
            now: moment(0),
        }
    }

    /// An action with no deadline, with each move a gain of the likelihood 1.
    fn open(gains: &[(&str, f64)]) -> Action {
        Action::Open(
            gains
                .iter()
                .map(|(s, to)| (key(s), gain(*to, Likelihood::CERTAIN)))
                .collect(),
        )
    }

    /// The action `f`: due in `days` days, `filing` to 1 and missed 0.1.
    fn due(&self, days: i64) -> Action {
        Action::Due {
            deadline: self.now + Duration::days(days),
            moves: [(
                key("filing"),
                mk_outcome(gain(1.0, Likelihood::CERTAIN), level(0.1)).expect("0.1 is not above 1"),
            )]
            .into(),
        }
    }

    /// The objective over the actions `actions` and `f`, due in `due_in` days.
    fn leaves(&self, actions: &[(&str, Action)], due_in: i64) -> Leaves {
        Leaves {
            situations: self.situations.clone(),
            actions: actions
                .iter()
                .map(|(name, action)| (key(name), action.clone()))
                .chain([(key("f"), self.due(due_in))])
                .collect(),
        }
    }

    fn price(
        &self,
        actions: &[(&str, Action)],
        due_in: i64,
        plan: &Plan,
        action: &str,
        against: Against,
    ) -> f64 {
        let leaves = self.leaves(actions, due_in);
        objective(&self.tree, &leaves, &self.env, self.now, PLAN_EXPONENT).price(
            plan,
            &key(action),
            against,
        )
    }
}

fn near_to(found: f64, expected: f64) {
    assert!(
        (found - expected).abs() < 5e-6,
        "{found} against {expected}"
    );
}

/// The worked example of `docs/design-plan-value.md`, section 12.6: the
/// actions `a`, `b`, `f` and `n`, which only raise, with the likelihood 1.
#[test]
fn the_worked_example_of_situations() {
    let example = Example::new();
    let open = Example::open;
    let others = [
        ("a", open(&[("backlog", 0.9)])),
        ("b", open(&[("backlog", 0.6), ("gate", 1.0)])),
        ("n", open(&[])),
    ];
    let with_a_copy = [&others[..], &[("a2", open(&[("backlog", 0.9)]))]].concat();
    let none = Plan::new();
    let price = |actions: &[(&str, Action)], due_in, plan: &Plan, action, against| {
        example.price(actions, due_in, plan, action, against)
    };

    let leaves = example.leaves(&others, 4);
    let at = objective(
        &example.tree,
        &leaves,
        &example.env,
        example.now,
        PLAN_EXPONENT,
    );
    for (day, reading) in [(0, 0.64352), (4, 0.64352), (8, 0.56130), (32, 0.56130)] {
        near_to(
            at.reading(&none, days_after(example.now, day))
                .expect("counted"),
            reading,
        );
    }
    near_to(at.value(&none).expect("counted"), 0.62526);

    for (action, against, expected) in [
        ("a", Against::ThePlan, 0.80561),
        ("a", Against::EveryOtherDone, 0.80608),
        ("b", Against::ThePlan, 0.88553),
        ("b", Against::EveryOtherDone, 0.93319),
        ("f", Against::ThePlan, 0.94011),
        ("f", Against::EveryOtherDone, 0.83193),
        ("n", Against::ThePlan, 1.0),
        ("n", Against::EveryOtherDone, 1.0),
    ] {
        near_to(price(&others, 4, &none, action, against), expected);
    }
    for (days, expected) in [(30, 0.96473), (10, 0.95583), (4, 0.94011), (1, 0.89564)] {
        near_to(price(&others, days, &none, "f", Against::ThePlan), expected);
    }
    let after_b: Plan = [(key("b"), 0)].into();
    near_to(price(&others, 4, &after_b, "a", Against::ThePlan), 0.87527);
    near_to(price(&others, 4, &after_b, "f", Against::ThePlan), 0.90334);
    for action in ["a", "a2"] {
        near_to(
            price(&with_a_copy, 4, &none, action, Against::ThePlan),
            0.80561,
        );
        near_to(
            price(&with_a_copy, 4, &none, action, Against::EveryOtherDone),
            1.0,
        );
    }
}

/// The worked example of a cost, `docs/design-plan-value.md`, section 12.6:
/// the action `c` raises `filing` to 1 and lowers `gate` to 0.5 with the
/// likelihood 0.3, and `k` only lowers `gate`.
#[test]
fn the_worked_example_of_a_cost() {
    let example = Example::new();
    let others = [
        ("a", Example::open(&[("backlog", 0.9)])),
        ("b", Example::open(&[("backlog", 0.6), ("gate", 1.0)])),
        ("n", Example::open(&[])),
    ];
    let hire = |gate: Likelihood| {
        Action::Open(
            [
                (key("filing"), gain(1.0, Likelihood::CERTAIN)),
                (key("gate"), cost(0.5, gate)),
            ]
            .into(),
        )
    };
    let lower = Action::Open([(key("gate"), cost(0.5, likelihood(0.3)))].into());
    let with = |extra: (&'static str, Action)| [&others[..], &[extra]].concat();
    let (certain, risky, only) = (
        with(("c", hire(Likelihood::CERTAIN))),
        with(("c", hire(likelihood(0.3)))),
        with(("k", lower)),
    );
    let none = Plan::new();
    let value = |actions: &[(&str, Action)], plan: &Plan, world: &World| {
        let leaves = example.leaves(actions, 4);
        objective(
            &example.tree,
            &leaves,
            &example.env,
            example.now,
            PLAN_EXPONENT,
        )
        .value_in(plan, world)
        .expect("counted")
    };
    let now = |action: &str| -> Plan { [(key(action), 0)].into() };
    let world = |action: &str, least: f64| {
        World::default().with(key(action), Holds::AtLeast(likelihood(least)))
    };

    // `c` has the worlds 1 (the gain alone, weight 0.7) and 2 (both moves,
    // weight 0.3); the world 0 has the weight 0 and is not read.
    near_to(value(&risky, &none, &World::default()), 0.62526);
    near_to(value(&risky, &now("c"), &world("c", 1.0)), 0.66510);
    near_to(value(&risky, &now("c"), &world("c", 0.3)), 0.58566);
    near_to(0.7 * 0.66510 + 0.3 * 0.58566, 0.64127);
    let price = |actions: &[(&str, Action)], name: &str| {
        let leaves = example.leaves(actions, 4);
        let at = objective(
            &example.tree,
            &leaves,
            &example.env,
            example.now,
            PLAN_EXPONENT,
        );
        let expected = at.expected(&now(name), &[key(name)]).expect("counted");
        (at.price(&none, &key(name), Against::ThePlan), expected)
    };
    let (c_price, c_expected) = price(&risky, "c");
    near_to(c_expected, 0.64127);
    near_to(c_price, 0.97504);
    // `c` ranks after `f`, which has the price 0.94011.
    assert!(c_price > price(&risky, "f").0);
    // With the cost certain, `c` has one world, and doing it costs value.
    near_to(price(&certain, "c").0, 1.06762);
    // `k` has the worlds 0 (weight 0.7) and 2 (weight 0.3).
    let (k_price, k_expected) = price(&only, "k");
    near_to(k_expected, 0.60642);
    near_to(k_price, 1.03108);
    assert!(k_price >= 0.62526 && k_price <= 1.0 / k_expected);
}
