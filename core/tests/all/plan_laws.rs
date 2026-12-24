//! The laws of the value of a plan and of the price of a todo (SPEC §7.6,
//! laws 146 to 148, 151 and 157), of the translation of the authored terms (law 154), and
//! of the situations that actions move (laws 161 to 166, 169 to 172 and 199), of
//! the pull and the cover of a situation (laws 202 to 206), and of a missed
//! deadline (law 278), over generated trees, and the worked examples and cases
//! 1, 7 and 8 of `docs/design-plan-value.md`.
//!
//! A tree is an expanded term whose references name the situations
//! `TODOS`. The laws of order (147, 161, 165 and 172) hold where
//! doing an action raises each reading of the tree: every move of the action
//! is a gain. Their trees therefore hold no situation under the gate of a
//! `Gate`, and their courses read a number at every instant.

use crate::common;

mod link_reading;

use std::collections::{BTreeMap, BTreeSet};

use chrono::Duration;
use common::terms::{
    a_closed_leaf, a_term, a_valued_term, an_exact_term, hours, members_of, moment, ok, refs_onto,
    TODOS,
};
use common::todos::{Leaves, TodoState};
use prodrome::fpl::{self, Closed, Env, Instant, Prodrome};
use prodrome::plan::{
    self, mk_outcome, Action, Actions, Anchors, Answer, Bound, Course, Fulfillment, Holds, Key,
    Level, Likelihood, Move, Objective, Plan, Share, Situations, Step, World, HORIZON,
    PLAN_EXPONENT,
};
use prodrome::schedule::Schedule;
use prodrome::term::{expand, Bodies, Expanded, ExpandedF, KernelF, Term, LIMIT};
use proptest::prelude::*;

fn key(todo: &str) -> Key {
    Key::new(Prodrome::Legacy, todo)
}

fn closed(term: &Term) -> Closed {
    Closed::of(term).expect("the generators build no Ref and no Call")
}

fn expanded(term: &Term) -> Expanded {
    expand(term, &Bodies::default(), LIMIT)
}

/// The todos that `tree` reads at the instant at which it is read: those that
/// its references name outside every `Shift`.
fn refs_of(tree: &Expanded) -> Vec<&str> {
    match tree.out() {
        ExpandedF::Kernel(KernelF::Shift { .. }) => Vec::new(),
        ExpandedF::Kernel(layer) => layer
            .children()
            .into_iter()
            .flat_map(|child| refs_of(child))
            .collect(),
        ExpandedF::Ref { entity, .. } => vec![entity.as_str()],
        ExpandedF::Unexpanded(_) => Vec::new(),
    }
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
type Todos = BTreeMap<Key, TodoState>;

/// One state for each of `TODOS`: done now and then, live otherwise.
fn some_todos() -> impl Strategy<Value = Todos> {
    let todo = prop_oneof![1 => Just(TodoState::Done), 5 => a_course().prop_map(TodoState::Live)];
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
        anchors: &leaves.anchors,
        env,
        envs: &[],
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
            TodoState::Live(Course::Missable {
                term: closed(&term),
                deadline: moment(now + i64::from(due)),
            }),
        );
        let leaves = Leaves::of(&todos);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
        let day = due / 24 + late;
        prop_assert_eq!(at.value(&doing(&plan, &todo, day)), at.value(&without(&plan, &todo)));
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
            .map(|todo| (key(todo), TodoState::Live(Course::Open(closed(&flat())))))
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
    fn new(tree: &Term, todos: Vec<(&str, TodoState)>) -> Tree {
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
        objective(&self.tree, &self.leaves, &self.env, now, PLAN_EXPONENT)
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
fn open(f: f64) -> TodoState {
    TodoState::Live(plan::progress(f).expect("a progress in [0, 1]"))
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
        todos.extend(done.iter().map(|name| (name.as_str(), TodoState::Done)));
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
            ("due", TodoState::Live(due)),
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
    let tree = |parts: Vec<(&'static str, TodoState, f64)>, weight: f64| {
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
        (&whole, "sib1", 0.9189),
        (&whole, "sib3", 0.8108),
        (&whole, "whole", 0.6757),
        (&split, "sib1", 0.9189),
        (&split, "sib3", 0.8108),
        (&split, "half1", 0.8378),
    ] {
        let found = tree.price(now, todo);
        assert!(near(found, price), "{todo}: {found} against {price}");
    }
}

/// The worked example of `docs/design-plan-value.md`, section 5: three
/// todos that read 0.2, 0.8 and 0.8 under one mean with exponent -4.
#[test]
fn the_worked_example_of_the_design_note() {
    let flat = |value: f64| TodoState::Live(Course::Open(closed(&ok(fpl::mk_flat(value)))));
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
    assert!(near(at.price(&none, &key("a")), 0.3109));
    assert!(near(at.price(&none, &key("b")), 0.9994));
    assert!(near(at.price(&none, &key("c")), 0.9994));

    let a_on_day_4: Plan = [(key("a"), 4)].into();
    assert!(near(at.value(&a_on_day_4).expect("counted"), 0.4461));
    assert!(near(at.price(&a_on_day_4, &key("a")), 0.5279));
    assert!(near(at.price(&a_on_day_4, &key("b")), 0.9632));
}

// --- Situations and actions (laws 161 to 166) ----------------------------------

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
/// range `deadlines` hours after now, or none. For a floor, the missed level
/// is not above the level of the floor, as `mk_outcome` requires.
/// What a move does to a situation: it closes a share of the shortfall, raises
/// the level to a floor, or holds it under a cap.
#[derive(Debug, Clone, Copy)]
enum Pull {
    Closes,
    Raises,
    Lowers,
}

impl Pull {
    /// The bound of the number `level`. A share is above 0.
    fn bound(self, level: Level) -> Bound {
        match self {
            Pull::Closes => Bound::Closes {
                share: Share::new(level.get().max(f64::MIN_POSITIVE)).expect("in (0, 1]"),
            },
            Pull::Raises => Bound::AtLeast { level },
            Pull::Lowers => Bound::AtMost { level },
        }
    }
}

fn a_spec(deadlines: std::ops::Range<i64>, moves: Moves) -> impl Strategy<Value = Spec> {
    let pull = match moves {
        Moves::Gains => prop::sample::select(vec![Pull::Closes, Pull::Raises]),
        Moves::Any => prop::sample::select(vec![Pull::Closes, Pull::Raises, Pull::Lowers]),
    };
    let moves = prop::collection::btree_map(
        prop::sample::select(TODOS.to_vec()),
        (pull, a_level(), a_level(), a_likelihood()),
        0..=3,
    );
    (prop::option::of(deadlines), moves).prop_map(|(deadline, moves)| Spec {
        deadline,
        moves: moves
            .into_iter()
            .map(|(situation, (pull, a, b, likelihood))| {
                let (low, high) = if a >= b { (b, a) } else { (a, b) };
                let (level, missed) = match pull {
                    Pull::Closes => (a, b),
                    Pull::Raises => (high, low),
                    Pull::Lowers => (low, high),
                };
                let bound = pull.bound(level);
                (situation, Move { bound, likelihood }, missed)
            })
            .collect(),
    })
}

/// One spec for each of `ACTIONS`.
fn some_specs(deadlines: std::ops::Range<i64>, moves: Moves) -> impl Strategy<Value = Vec<Spec>> {
    prop::collection::vec(a_spec(deadlines, moves), ACTIONS.len())
}

/// `plan` without the actions that raise a situation and that it does later
/// than `hours` after now.
fn without_gains_after(plan: Plan, specs: &[Spec], hours: i64) -> Plan {
    let raises = |spec: &Spec| {
        spec.moves
            .iter()
            .any(|(_, done, _)| !matches!(done.bound, Bound::AtMost { .. }))
    };
    plan.into_iter()
        .filter(|(action, day)| {
            i64::from(*day) * 24 <= hours
                || !ACTIONS
                    .iter()
                    .zip(specs)
                    .any(|(name, spec)| key(name) == *action && raises(spec))
        })
        .collect()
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

/// What happened before now, each in hours before now: the judgment of each
/// situation, and for each action its completion and a deadline that passed.
#[derive(Debug, Clone)]
struct History {
    judged: Vec<Option<i64>>,
    done: Vec<Option<i64>>,
    missed: Vec<Option<i64>>,
}

fn a_history() -> impl Strategy<Value = History> {
    let some = |count| prop::collection::vec(prop::option::of(1i64..200), count);
    let actions = ACTIONS.len();
    (some(TODOS.len()), some(actions), some(actions)).prop_map(|(judged, done, missed)| History {
        judged,
        done,
        missed,
    })
}

impl History {
    /// The anchors at `now`, where the action `open` is not done.
    fn anchors(&self, now: i64, open: usize) -> Anchors {
        let instants = |names: &[&str], hours: &[Option<i64>]| -> BTreeMap<Key, Instant> {
            names
                .iter()
                .zip(hours)
                .filter_map(|(name, hours)| Some((key(name), moment(now - (*hours)?))))
                .collect()
        };
        let mut done = instants(&ACTIONS, &self.done);
        done.remove(&key(ACTIONS[open]));
        Anchors {
            judged: instants(&TODOS, &self.judged),
            fulfillments: done
                .into_iter()
                .map(|(action, at)| (action, Fulfillment::Done { at }))
                .collect(),
        }
    }
}

/// The state of a test: the situations, and the actions of `specs`.
fn world_of(situations: Situations, specs: &[Spec], now: i64) -> Leaves {
    Leaves {
        situations,
        actions: actions_of(specs, now),
        anchors: Anchors::default(),
    }
}

/// The price of `left` under `plan` by its definition (SPEC §7.6): the value
/// of `plan`, divided by the expected value of `plan` with each action of
/// `left` done now, and 1 where either is not counted or the divisor is 0.
fn price_by_definition(at: &Objective, plan: &Plan, left: &[Key]) -> f64 {
    let done = left
        .iter()
        .fold(plan.clone(), |plan, action| doing(&plan, action, 0));
    match (at.value(plan), at.expected(&done, left)) {
        (Some(dividend), Some(divisor)) if divisor > 0.0 => dividend / divisor,
        _ => 1.0,
    }
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 161: doing a gain never lowers a level. For an action whose
    /// moves all raise, on a day not past its deadline, in any world, at
    /// any likelihood, the level of a situation whose course reads a number
    /// does not fall at any instant, whatever was judged, done or missed
    /// before now. So the value of a tree with no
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
        past in a_history(),
        now in hours(),
        exponent in an_exponent(),
    ) {
        let mut specs = specs;
        for (i, missed) in past.missed.iter().enumerate() {
            if i != index {
                specs[i].deadline = missed.map(|hours| -hours).or(specs[i].deadline);
            }
        }
        let mut leaves = world_of(situations, &specs, now);
        leaves.anchors = past.anchors(now, index);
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
    /// that moves nothing, has the price 1, at any likelihood. The expected value adds the weighted values of worlds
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
        let price = at.price(&plan, &key("idle"));
        prop_assert!((price - 1.0).abs() <= 1e-12, "{price}");
    }

    /// Law 165: where every move of an action raises, and doing an action
    /// never lowers the value, the price of an action that the plan does not
    /// do, is at least the value of the plan and at most 1,
    /// at any likelihood.
    #[test]
    fn law_165_a_price_lies_between_the_value_and_1(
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
            let price = at.price(&plan, &key(action));
            prop_assert!(price <= 1.0 + 1e-12, "{action}: {price}");
            if let Some(value) = at.value(&plan) {
                prop_assert!(price >= value - 1e-12, "{action}: {price} < {value}");
            }
        }
    }

    /// Law 169: for any action, with gains and costs, the price lies in `[value(P), 1 / E]`, where `E` is the expected value of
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
            let price = at.price(&plan, &action);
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
    /// at or below its missed level at every instant after the deadline, until
    /// a gain that is done after the deadline raises the situation.
    #[test]
    fn law_166_a_miss_holds_until_a_later_gain(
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
        let plan = without_gains_after(plan, &specs, due);
        let hours = due + after;
        let on_time = day.is_some_and(|day| specs[index].done_by(day, due));
        for (situation, done, missed) in &specs[index].moves {
            if on_time && world.holds(&action, done.likelihood) {
                continue;
            }
            let bound = missed.get();
            let level = at.level_in(&plan, &key(situation), moment(now + hours), &world);
            prop_assert!(level.is_none_or(|level| level <= bound), "{situation}: {level:?} > {bound}");
        }
    }

    /// Law 170: a cost holds. An action that is done on day `k` holds each
    /// situation that it lowers, where the move holds in the world, at or
    /// below its done level at every instant from `now + k` on, until a gain
    /// that is done after day `k` raises the situation.
    #[test]
    fn a_cost_holds_until_a_later_gain(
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
        let done = i64::from(day) * 24;
        let plan = without_gains_after(doing(&plan, &action, day), &specs, done);
        let hours = done + after;
        for (situation, done, _) in &specs[index].moves {
            if let Bound::AtMost { level } = done.bound {
                if world.holds(&action, done.likelihood) {
                    let bound = level.get();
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
    /// raises the price. Where its moves share one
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
                at.price(&plan, &action),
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

    /// Law 199: the prices of a batch are the prices of the definition. For
    /// any tree, actions with gains, costs, deadlines and likelihoods, any
    /// plan and any sets `lefts` of actions, `prices_of(plan, lefts)[i]` is,
    /// bit for bit, the value of `plan` divided by the expected value of
    /// `plan` with each action of `lefts[i]` done now. A key that names no
    /// action is in some set.
    #[test]
    fn law_199_the_prices_of_a_batch_are_the_prices_of_the_definition(
        tree in a_tree(false),
        situations in some_situations(),
        specs in some_specs(-48..1000, Moves::Any),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        lefts in prop::collection::vec(
            prop::sample::subsequence(vec!["act0", "act1", "act2", "act3", "ghost"], 0..=5),
            0..5,
        ),
        now in hours(),
        exponent in an_exponent(),
    ) {
        let leaves = world_of(situations, &specs, now);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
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
}

fn a_move() -> impl Strategy<Value = Move> {
    let pull = prop::sample::select(vec![Pull::Closes, Pull::Raises, Pull::Lowers]);
    (pull, a_level(), a_likelihood()).prop_map(|(pull, level, likelihood)| Move {
        bound: pull.bound(level),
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

/// The levels that the situations of the example have.
const PRESENT: [(&str, f64); 3] = [("backlog", 0.5), ("gate", 0.8), ("filing", 0.6)];

/// The certain gain that takes `situation` from its level in the example to
/// the level `to`.
fn gain(situation: &str, to: f64) -> Move {
    let (_, from) = PRESENT
        .into_iter()
        .find(|(key, _)| *key == situation)
        .expect("a situation of the example");
    let share = plan::share(1.0 - from, 1.0 - to, 0.0).expect("no judgment counts it");
    Move {
        bound: Bound::Closes {
            share: Share::new(share).expect("a share in (0, 1]"),
        },
        likelihood: Likelihood::CERTAIN,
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
        let reference = |name: &str| ok(fpl::mk_ref(name.to_owned()));
        let system = ok(fpl::mk_conj(
            vec![reference("backlog"), reference("gate")],
            -4.0,
        ));
        let paperwork = ok(fpl::mk_offset(0.5, reference("filing")));
        Example {
            situations: PRESENT
                .into_iter()
                .map(|(name, level)| (key(name), Course::Open(closed(&ok(fpl::mk_flat(level))))))
                .collect(),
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
        Action::Open(gains.iter().map(|(s, to)| (key(s), gain(s, *to))).collect())
    }

    /// The action `f`: due in `days` days, `filing` to 1 and missed 0.1.
    fn due(&self, days: i64) -> Action {
        Action::Due {
            deadline: self.now + Duration::days(days),
            moves: [(
                key("filing"),
                mk_outcome(gain("filing", 1.0), level(0.1))
                    .expect("a share takes each missed level"),
            )]
            .into(),
        }
    }

    /// The objective over the actions `actions` and `f`, due in `due_in` days.
    fn leaves(&self, actions: &[(&str, Action)], due_in: i64) -> Leaves {
        Leaves {
            situations: self.situations.clone(),
            anchors: Anchors::default(),
            actions: actions
                .iter()
                .map(|(name, action)| (key(name), action.clone()))
                .chain([(key("f"), self.due(due_in))])
                .collect(),
        }
    }

    fn price(&self, actions: &[(&str, Action)], due_in: i64, plan: &Plan, action: &str) -> f64 {
        let leaves = self.leaves(actions, due_in);
        objective(&self.tree, &leaves, &self.env, self.now, PLAN_EXPONENT).price(plan, &key(action))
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
    let price = |actions: &[(&str, Action)], due_in, plan: &Plan, action| {
        example.price(actions, due_in, plan, action)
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

    for (action, expected) in [("a", 0.80561), ("b", 0.88553), ("f", 0.94011), ("n", 1.0)] {
        near_to(price(&others, 4, &none, action), expected);
    }
    for (days, expected) in [(30, 0.96473), (10, 0.95583), (4, 0.94011), (1, 0.89564)] {
        near_to(price(&others, days, &none, "f"), expected);
    }
    let after_b: Plan = [(key("b"), 0)].into();
    near_to(price(&others, 4, &after_b, "a"), 0.87196);
    near_to(price(&others, 4, &after_b, "f"), 0.90334);
    for action in ["a", "a2"] {
        near_to(price(&with_a_copy, 4, &none, action), 0.80561);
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
                (key("filing"), gain("filing", 1.0)),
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
    near_to(value(&risky, &now("c"), &world("c", 1.0)), 0.64191);
    near_to(value(&risky, &now("c"), &world("c", 0.3)), 0.57159);
    near_to(0.7 * 0.64191 + 0.3 * 0.57159, 0.62081);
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
        (at.price(&none, &key(name)), expected)
    };
    let (c_price, c_expected) = price(&risky, "c");
    near_to(c_expected, 0.62081);
    near_to(c_price, 1.00717);
    // `c` ranks after `f`, which has the price 0.94011.
    assert!(c_price > price(&risky, "f").0);
    // With the cost certain, `c` has one world, and doing it costs more.
    near_to(price(&certain, "c").0, 1.09390);
    // `k` has the worlds 0 (weight 0.7) and 2 (weight 0.3).
    let (k_price, k_expected) = price(&only, "k");
    near_to(k_expected, 0.60642);
    near_to(k_price, 1.03108);
    assert!(k_price >= 0.62526 && k_price <= 1.0 / k_expected);
}

fn a_step() -> impl Strategy<Value = Step> {
    prop::sample::select(vec![0.05, 0.2, 0.5, 1.0])
        .prop_map(|step| Step::new(step).expect("a step in (0, 1]"))
}

/// The pull of `situation` under `plan` by its definition (SPEC §7.6): the
/// value of `plan` over the tree in which each reference to `situation` has
/// the offset of the rise from now on, divided by the value of `plan`, and 1
/// where the two values are equal or either is not counted. `L` is the level
/// of `situation` now, and the pull is 1 where `L` is not counted. The rise
/// takes `L` to `min(1, L + step)`.
fn pull_by_definition(at: &Objective, plan: &Plan, situation: &Key, step: Step) -> f64 {
    let Some(now) = at.level(plan, situation, at.now) else {
        return 1.0;
    };
    let to = (now + step.get()).min(1.0);
    let delta = if to < 1.0 {
        (to - now) / (1.0 - now)
    } else {
        1.0
    };
    let tree = at.tree.cata(|layer| {
        let same = Expanded::new(layer);
        match same.out() {
            ExpandedF::Ref { entity, .. } if *entity == situation.key => {
                let term = same.clone();
                let raised = Expanded::new(ExpandedF::Kernel(KernelF::Offset { delta, term }));
                let from_now = Schedule::of(same, [(at.now, raised)].into());
                Expanded::new(ExpandedF::Kernel(KernelF::Piecewise(from_now)))
            }
            ExpandedF::Ref { .. } | ExpandedF::Kernel(_) | ExpandedF::Unexpanded(_) => same,
        }
    });
    let raised = Objective { tree: &tree, ..*at };
    match (raised.value(plan), at.value(plan)) {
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
        situations in some_situations(),
        specs in some_specs(-48..1000, Moves::Any),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        to in a_level(),
        now in hours(),
        exponent in an_exponent(),
        step in a_step(),
    ) {
        let mut leaves = world_of(situations, &specs, now);
        leaves.situations.insert(key("unnamed"), Course::Open(closed(&ok(fpl::mk_flat(to.get())))));
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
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
        situations in some_situations(),
        specs in some_specs(-48..1000, Moves::Any),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        now in hours(),
        exponent in an_exponent(),
        step in a_step(),
    ) {
        let leaves = world_of(situations, &specs, now);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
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
        levels in prop::collection::vec(a_level(), TODOS.len()),
        index in 0..TODOS.len(),
        (low, high) in (a_level(), a_level()).prop_map(|(a, b)| if a.get() <= b.get() { (a, b) } else { (b, a) }),
        now in hours(),
        exponent in an_exponent(),
        step in a_step(),
    ) {
        let members = weights
            .into_iter()
            .zip(TODOS)
            .map(|(weight, todo)| (weight, ok(fpl::mk_ref(todo.to_owned()))))
            .collect();
        let tree = expanded(&ok(fpl::mk_mean(members_of(members), p)));
        let env = Env::new();
        let pull_at = |at_level: Level| {
            let mut levels = levels.clone();
            levels[index] = at_level;
            let leaves = Leaves {
                situations: TODOS
                    .iter()
                    .zip(&levels)
                    .map(|(todo, at)| (key(todo), Course::Open(closed(&ok(fpl::mk_flat(at.get()))))))
                    .collect(),
                actions: Actions::default(),
                anchors: Anchors::default(),
            };
            let at = objective(&tree, &leaves, &env, moment(now), exponent);
            let gaps = at.gaps(&Plan::new(), step);
            gaps[index].pull
        };
        let (lower, higher) = (pull_at(low), pull_at(high));
        prop_assert!(lower >= higher * (1.0 - 1e-12), "{lower} < {higher}");
    }

    /// Law 205: a cover lies in `[0, 1]`. It is 0 for a situation that no
    /// action that can be done now raises, and raising the likelihood of one
    /// move never lowers a cover.
    #[test]
    fn law_205_a_cover_is_a_share_that_a_likelihood_never_lowers(
        situations in some_situations(),
        specs in some_specs(-48..1000, Moves::Any),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        index in 0..ACTIONS.len(),
        moved in 0usize..3,
        (low, high) in (a_likelihood(), a_likelihood()).prop_map(|(a, b)| if a.get() <= b.get() { (a, b) } else { (b, a) }),
        now in hours(),
        step in a_step(),
    ) {
        let tree = expanded(&fpl::mk_absent());
        let covers = |specs: &[Spec]| {
            let leaves = world_of(situations.clone(), specs, now);
            let at = objective(&tree, &leaves, &env, moment(now), PLAN_EXPONENT);
            at.gaps(&plan, step).into_iter().map(|gap| gap.cover).collect::<Vec<f64>>()
        };
        for (todo, cover) in TODOS.iter().zip(covers(&specs)) {
            prop_assert!((0.0..=1.0).contains(&cover), "{todo}: {cover}");
            let raised = specs.iter().any(|spec| {
                spec.done_by(0, 0)
                    && spec.moves.iter().any(|(moved, done, _)| {
                        *moved == *todo && !matches!(done.bound, Bound::AtMost { .. })
                    })
            });
            if !raised {
                prop_assert_eq!(cover, 0.0, "{}", todo);
            }
        }
        let set = |to: Likelihood| {
            let mut specs = specs.clone();
            specs[index] = specs[index].with_likelihoods(|at, was| if at == moved { to } else { was });
            covers(&specs)
        };
        for (lower, higher) in set(low).into_iter().zip(set(high)) {
            prop_assert!(higher >= lower - 1e-12, "{higher} < {lower}");
        }
    }

    /// Law 206: the pulls of a batch are the pulls of the definition. For any
    /// tree, actions with gains, costs, deadlines and likelihoods, any plan
    /// and any step, the pull of each situation is, bit for bit, the value of
    /// the plan with the rise divided by `value(P)`, the dividend of each
    /// price of `prices_of` (law 199).
    #[test]
    fn law_206_the_pulls_of_a_batch_are_the_pulls_of_the_definition(
        tree in a_tree(false),
        situations in some_situations(),
        specs in some_specs(-48..1000, Moves::Any),
        env in common::terms::an_env(),
        plan in a_plan_over(ACTIONS),
        now in hours(),
        exponent in an_exponent(),
        step in a_step(),
    ) {
        let leaves = world_of(situations, &specs, now);
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
        let gaps = at.gaps(&plan, step);
        let order: Vec<&Key> = leaves.situations.keys().collect();
        prop_assert_eq!(gaps.iter().map(|gap| &gap.situation).collect::<Vec<_>>(), order);
        for gap in &gaps {
            let defined = pull_by_definition(&at, &plan, &gap.situation, step);
            prop_assert_eq!(gap.pull.to_bits(), defined.to_bits(), "{:?}: {}", gap, defined);
        }
    }
}

/// A course whose term is piecewise linear, `∅` among its readings.
fn an_exact_course() -> impl Strategy<Value = Course> {
    (an_exact_term(), prop::option::of(-100i64..900)).prop_map(|(term, deadline)| {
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
        courses in prop::collection::vec(
            prop_oneof![15 => an_exact_course(), 1 => a_course()], TODOS.len()),
        specs in some_specs(-200..900, Moves::Any),
        recurring in prop::option::weighted(0.1, (0..ACTIONS.len(), a_valued_term())),
        past in a_history(),
        plan in a_plan_over(ACTIONS),
        env in common::terms::an_env(),
        now in hours(),
        (start, span) in (-200i64..400, 1i64..720),
        exponent in an_exponent(),
        probes in prop::collection::vec(0.001f64..0.999, 8),
    ) {
        let situations = TODOS.iter().map(|todo| key(todo)).zip(courses).collect();
        let mut leaves = world_of(situations, &specs, now);
        leaves.anchors = past.anchors(now, 0);
        if let Some((action, term)) = recurring {
            leaves.anchors.fulfillments.insert(
                key(ACTIONS[action]),
                Fulfillment::Recurring { todo: ACTIONS[action].to_owned(), term: closed(&term) },
            );
        }
        let at = objective(&tree, &leaves, &env, moment(now), exponent);
        let (from, to) = (moment(now + start), moment(now + start + span));
        let series = at.reading_series(&plan, from, to, |_, _| env.clone());
        prop_assert_eq!(series.knots.first().map(|knot| knot.at), Some(from));
        prop_assert_eq!(series.knots.last().map(|knot| knot.at), Some(to));
        for knot in &series.knots {
            prop_assert_eq!(knot.value, at.reading(&plan, knot.at), "at {}", knot.at);
        }
        let instants: BTreeSet<_> = series.knots.iter().map(|knot| knot.at).collect();
        for todo in refs_of(&tree) {
            let reference = expanded(&common::terms::ok(fpl::mk_ref(todo.to_owned())));
            let alone = objective(&reference, &leaves, &env, moment(now), exponent)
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
}

/// An action whose deadline passed with the action not done, in a plan, a
/// world and a history that are drawn.
#[derive(Debug, Clone)]
struct Miss {
    situations: Situations,
    specs: Vec<Spec>,
    plan: Plan,
    world: World,
    past: History,
    /// The index in `ACTIONS` of the action that is missed.
    index: usize,
    /// The deadline of that action, and the instant that is read, in hours
    /// after now.
    due: i64,
    read: i64,
    now: i64,
}

/// A deadline, in hours after now, that is after each instant that a test
/// reads.
const FAR: i64 = 100_000;

fn a_miss() -> impl Strategy<Value = Miss> {
    let course = prop_oneof![
        2 => a_course(),
        2 => an_exact_course(),
        1 => Just(Course::Open(closed(&fpl::mk_absent()))),
    ];
    let situations = prop::collection::vec(course, TODOS.len())
        .prop_map(|courses| TODOS.iter().map(|todo| key(todo)).zip(courses).collect());
    (
        situations,
        some_specs(-48..1000, Moves::Any),
        a_plan_over(ACTIONS),
        a_world(),
        a_history(),
        0..ACTIONS.len(),
        (-200i64..600, 1i64..600),
        hours(),
    )
        .prop_map(
            |(situations, specs, plan, world, past, index, (due, after), now)| Miss {
                situations,
                specs,
                plan: without(&plan, &key(ACTIONS[index])),
                world,
                past,
                index,
                due,
                read: due + after,
                now,
            },
        )
}

impl Miss {
    /// The state where the deadline of the action is `due` hours after now.
    fn leaves(&self, due: i64) -> Leaves {
        let mut specs = self.specs.clone();
        specs[self.index].deadline = Some(due);
        let mut leaves = world_of(self.situations.clone(), &specs, self.now);
        leaves.anchors = self.past.anchors(self.now, self.index);
        leaves
    }

    /// The level of `todo` at the instant that is read, with the deadline that
    /// passed and with the deadline moved to after that instant.
    fn levels(&self, env: &Env, todo: &str) -> (Option<f64>, Option<f64>) {
        let tree = expanded(&fpl::mk_absent());
        let level = |due| {
            let leaves = self.leaves(due);
            objective(&tree, &leaves, env, moment(self.now), PLAN_EXPONENT).level_in(
                &self.plan,
                &key(todo),
                moment(self.now + self.read),
                &self.world,
            )
        };
        (level(self.due), level(FAR))
    }
}

/// Whether `missed` is at most `moved`, and both are `∅` or neither is.
fn not_above(missed: Option<f64>, moved: Option<f64>) -> bool {
    match (missed, moved) {
        (Some(missed), Some(moved)) => missed <= moved + 1e-12,
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    }
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 278: no miss raises the reading of a goal. Moving the deadline of an
    /// action that is not done from before the instant that is read to after it
    /// lowers the level of no situation, and a situation reads `∅` with the one
    /// deadline exactly where it reads `∅` with the other. The same holds for
    /// the reading and the value of a tree with no situation under the gate of
    /// a `Gate`.
    #[test]
    fn law_278_no_miss_raises_the_reading_of_a_goal(
        miss in a_miss(),
        tree in a_tree(true),
        env in common::terms::an_env(),
        exponent in an_exponent(),
    ) {
        for todo in TODOS {
            let (missed, moved) = miss.levels(&env, todo);
            prop_assert!(not_above(missed, moved), "{todo}: {missed:?}, and {moved:?} with no miss");
        }
        let instant = moment(miss.now + miss.read);
        let read = |due| {
            let leaves = miss.leaves(due);
            let at = objective(&tree, &leaves, &env, moment(miss.now), exponent);
            (at.reading(&miss.plan, instant), at.value_in(&miss.plan, &miss.world))
        };
        let (missed, moved) = (read(miss.due), read(FAR));
        prop_assert!(not_above(missed.0, moved.0), "reading: {missed:?}, {moved:?}");
        prop_assert!(not_above(missed.1, moved.1), "value: {missed:?}, {moved:?}");
    }
}

/// The generator of law 278 draws misses that lower a situation, and misses of
/// an action that moves a situation that reads `∅`. Over 256 draws from a
/// fixed seed, each occurs at least 40 times.
#[test]
fn the_generator_draws_misses_that_lower_a_goal_and_misses_of_no_value() {
    use proptest::strategy::ValueTree;
    let mut runner = proptest::test_runner::TestRunner::deterministic();
    let (mut lowered, mut absent) = (0, 0);
    for _ in 0..256 {
        let (miss, env) = (a_miss(), common::terms::an_env())
            .new_tree(&mut runner)
            .expect("a draw")
            .current();
        let levels: Vec<_> = miss.specs[miss.index]
            .moves
            .iter()
            .map(|(todo, ..)| miss.levels(&env, todo))
            .collect();
        lowered += usize::from(levels.iter().any(|(missed, moved)| missed < moved));
        absent += usize::from(levels.contains(&(None, None)));
    }
    assert!(lowered >= 40, "{lowered} misses lower a situation");
    assert!(
        absent >= 40,
        "{absent} misses leave a situation at no value"
    );
}
