//! Three forms of the value of a plan over a tree of todos, compared on the
//! same generated stores (`docs/design-plan-value.md`, section 10). Run it BY
//! HAND (`cargo run --example plan_forms -p prodrome-core`); nothing under
//! `cargo test` runs it. It prints Markdown tables, which the design note
//! quotes.
//!
//! FORM A is stage 1 of the module `plan`: a leaf is a course that holds
//! both how done the todo is and how much it matters, and a done todo and a
//! todo that is missed now read `∅`. The program writes `Absent()` in place
//! of the reference to such a todo, and reads the tree with the module
//! `plan`. It reads the tree at each of the seven instants of `HORIZON`, and
//! joins the seven readings of the root by a weighted power mean at exponent
//! 0.5. The price of a todo is the value with every other todo done and this
//! one left, divided by the value with every todo done.
//!
//! FORM B reads each todo's own state first. A leaf is 1 when the todo is
//! done, its progress when it is open, and it falls toward its progress over
//! the lead time before a deadline. The program reads each leaf over the
//! seven instants to one number, by the weighted mean at exponent 1 (`B1`)
//! or 0.5 (`B½`). The tree is then a tree of numbers: each member of a group
//! has a weight and an offset `[x]_d = d + (1 − d)·x`, and each group has an
//! exponent. The price of a todo is the value of the tree as it is, divided
//! by the value with this todo done now. The columns `∂ln F/∂ln r` and
//! `∂ln F/∂r` are the derivatives of `log F` by the log of the todo's read
//! and by the read itself, under `B1`.
//!
//! FORM C is stage 2 of the module `plan`. It takes the leaves and the edges
//! of form B: a group is a `Mean` of the kernel, and a leaf is a course of
//! the builders `plan::progress` and `plan::due`. It reads the tree at each
//! of the seven instants and joins the readings as form A does, and takes
//! the price of form A. The column `C marginal` is the marginal price of
//! form C: the value as it is, divided by the value with this todo done
//! now.
//!
//! A low price means an urgent todo, and rank 1 is the most urgent todo.

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use chrono::{Duration, NaiveDate};
use prodrome::fpl::{
    self, mk_absent, mk_conj, mk_curve, mk_decay, mk_flat, mk_mean, mk_offset, mk_ref,
    weighted_power_mean, Closed, Env, Instant, Prodrome,
};
use prodrome::plan::{
    self, Actions, Anchors, Course, Key, Objective, Plan, Situations, HORIZON, PLAN_EXPONENT,
};
use prodrome::term::{self as kernel, expand, Bodies, CurvePoint, Expanded, KernelF, Term, LIMIT};

#[path = "../tests/common/todos.rs"]
mod todos;

use todos::{Leaves, TodoState};

type Res<T> = Result<T, Box<dyn Error>>;

/// The fulfillment at which the CLI starts the lead-up of a `--deadline`
/// (`--start 55`).
const DEADLINE_START: f64 = 0.55;

/// The own state of a todo, which both forms read.
#[derive(Debug, Clone, Copy)]
enum Own {
    Done,
    /// Open, with a progress in `[0, 1]`.
    Open(f64),
    /// Open at progress 0, due `days` after the origin, and the work needs
    /// `lead` days.
    Due {
        days: f64,
        lead: f64,
    },
    /// Open, and bad on one day only: a reading of 0 on that day and of 1
    /// half a day before and after it.
    Dip(u32),
}

/// A todo: its name, its own state, and its importance as an offset `d`.
/// An importance of 0 means "matters most".
#[derive(Debug, Clone)]
struct Todo {
    name: String,
    own: Own,
    d: f64,
}

/// A tree: a todo, or a group with an exponent and its members.
#[derive(Debug, Clone)]
enum Shape {
    Todo(String),
    Group { p: f64, members: Vec<Member> },
}

/// A member of a group: a weight, an offset and a tree.
#[derive(Debug, Clone)]
struct Member {
    weight: f64,
    offset: f64,
    shape: Shape,
}

#[derive(Debug, Clone)]
struct Store {
    todos: Vec<Todo>,
    root: Shape,
}

/// The time read of a leaf in form B: the exponent of the mean over the
/// seven days.
#[derive(Debug, Clone, Copy)]
enum TimeRead {
    Plain,
    Half,
}

impl TimeRead {
    fn exponent(self) -> f64 {
        match self {
            TimeRead::Plain => 1.0,
            TimeRead::Half => 0.5,
        }
    }
}

/// The prices of one open todo under the three readings, and the
/// derivatives of `log F` by its read under `B1`.
#[derive(Debug, Clone)]
struct Row {
    name: String,
    own: Own,
    d: f64,
    a: f64,
    b1: f64,
    b_half: f64,
    c: f64,
    c_marginal: f64,
    elastic: f64,
    slope: f64,
}

// --- Building blocks --------------------------------------------------------

fn origin() -> Res<Instant> {
    NaiveDate::from_ymd_opt(2026, 9, 1)
        .and_then(|day| day.and_hms_opt(9, 0, 0))
        .ok_or_else(|| "2026-09-01 09:00 is an instant".into())
}

fn at_days(now: Instant, days: f64) -> Instant {
    now + span(days)
}

/// `days` as a span of whole minutes, which is enough for these cases.
fn span(days: f64) -> Duration {
    #[allow(clippy::cast_possible_truncation)]
    let minutes = (days * 24.0 * 60.0).round() as i64;
    Duration::minutes(minutes)
}

/// The weight of the reading `day` days after now: the weight of the module
/// `plan`, `0.1^(day/32)`.
fn weight(day: u32) -> f64 {
    0.1f64.powf(f64::from(day) / 32.0)
}

fn closed(term: &Term) -> Res<Closed> {
    Closed::of(term).ok_or_else(|| "a leaf term holds no Ref and no Call".into())
}

fn dip(origin: Instant, day: u32) -> Res<Term> {
    let point = |days: f64, value: f64, label: &str| CurvePoint {
        at: at_days(origin, days),
        value,
        label: label.to_owned(),
    };
    let day = f64::from(day);
    Ok(mk_curve(vec![
        point(day - 0.5, 1.0, "before"),
        point(day, 0.0, "bad"),
        point(day + 0.5, 1.0, "after"),
    ])?)
}

/// The course of a todo in form A: the authored term holds the importance.
/// A priority is a flat reading `[progress]_d`, and a deadline is the CLI's
/// decay from 0.55 to `d` over the lead time.
fn course_a(todo: &Todo, origin: Instant) -> Res<TodoState> {
    let own = |progress: f64| mk_offset(todo.d, mk_flat(progress)?);
    Ok(match todo.own {
        Own::Done => TodoState::Done,
        Own::Open(progress) => TodoState::Live(Course::Open(closed(&own(progress)?)?)),
        Own::Due { days, lead } => {
            let deadline = at_days(origin, days);
            let end = todo.d;
            let term = mk_decay(DEADLINE_START.max(end), end, deadline, span(lead), None)?;
            TodoState::Live(Course::Missable {
                term: closed(&term)?,
                deadline,
            })
        }
        Own::Dip(day) => TodoState::Live(Course::Open(closed(&mk_offset(
            todo.d,
            dip(origin, day)?,
        )?)?)),
    })
}

/// The course of a todo in forms B and C: its own state only, from the
/// builders of the module `plan`. A deadline is the builder `due`: the leaf
/// reads 0.98 until the lead time before the deadline, falls to 0 at the
/// deadline, and is missed at 0 after it.
fn course_own(todo: &Todo, origin: Instant) -> Res<TodoState> {
    Ok(match todo.own {
        Own::Done => TodoState::Done,
        Own::Open(progress) => TodoState::Live(plan::progress(progress)?),
        Own::Due { days, lead } => TodoState::Live(plan::due(at_days(origin, days), span(lead))?),
        Own::Dip(day) => TodoState::Live(Course::Open(closed(&dip(origin, day)?)?)),
    })
}

/// The tree of form A: a group is a `Conj`, and an offset is an `Offset`.
/// A `Conj` has no weights, so form A drops them. The reference to a todo of
/// `unread` is `Absent()`.
fn tree_a(shape: &Shape, unread: &BTreeSet<String>) -> Res<Term> {
    Ok(match shape {
        Shape::Todo(name) if unread.contains(name) => mk_absent(),
        Shape::Todo(name) => mk_ref(name.clone())?,
        Shape::Group { p, members } => mk_conj(
            members
                .iter()
                .map(|member| {
                    mk_offset(member.offset, tree_a(&member.shape, unread)?).map_err(Into::into)
                })
                .collect::<Res<Vec<_>>>()?,
            *p,
        )?,
    })
}

/// The tree of form C: a group is a `Mean` whose members are under their
/// offsets, and a todo is its reference under its importance `d`.
fn tree_c(shape: &Shape, d: &BTreeMap<String, f64>) -> Res<Term> {
    Ok(match shape {
        Shape::Todo(name) => mk_offset(d[name], mk_ref(name.clone())?)?,
        Shape::Group { p, members } => mk_mean(
            members
                .iter()
                .map(|member| {
                    Ok(kernel::Member {
                        weight: member.weight,
                        term: mk_offset(member.offset, tree_c(&member.shape, d)?)?,
                    })
                })
                .collect::<Res<Vec<_>>>()?,
            *p,
        )?,
    })
}

// --- Forms A and C: the module `plan` ------------------------------------------

/// A store as the module `plan` reads it: the expanded tree and the course
/// of each todo.
struct Kernel {
    tree: Expanded,
    situations: Situations,
    actions: Actions,
    anchors: Anchors,
    env: Env,
}

impl Kernel {
    fn new(tree: &Term, todos: Vec<(String, TodoState)>) -> Res<Kernel> {
        let todos: BTreeMap<Key, TodoState> = todos
            .into_iter()
            .map(|(name, todo)| (Key::new(Prodrome::Legacy, name), todo))
            .collect();
        let Leaves {
            situations,
            actions,
            anchors,
        } = Leaves::of(&todos);
        Ok(Kernel {
            tree: expand(tree, &Bodies::default(), LIMIT),
            situations,
            actions,
            anchors,
            env: Env::default(),
        })
    }

    /// The store of form A at `now`: each todo that is done or missed now
    /// is `Absent()` in the tree.
    fn form_a(store: &Store, origin: Instant, now: Instant) -> Res<Kernel> {
        let todos = store
            .todos
            .iter()
            .map(|todo| Ok((todo.name.clone(), course_a(todo, origin)?)))
            .collect::<Res<Vec<_>>>()?;
        let env = Env::default();
        let unread = todos
            .iter()
            .filter(|(_, todo)| match todo {
                TodoState::Done => true,
                TodoState::Live(course) => {
                    matches!(course.answer(now, &env), plan::Answer::Missed(_))
                }
            })
            .map(|(name, _)| name.clone())
            .collect();
        Kernel::new(&tree_a(&store.root, &unread)?, todos)
    }

    fn form_c(store: &Store, origin: Instant) -> Res<Kernel> {
        let d = store
            .todos
            .iter()
            .map(|todo| (todo.name.clone(), todo.d))
            .collect();
        let todos = store
            .todos
            .iter()
            .map(|todo| Ok((todo.name.clone(), course_own(todo, origin)?)))
            .collect::<Res<Vec<_>>>()?;
        Kernel::new(&tree_c(&store.root, &d)?, todos)
    }

    fn objective(&self, now: Instant) -> Objective<'_> {
        Objective {
            tree: &self.tree,
            situations: &self.situations,
            actions: &self.actions,
            anchors: &self.anchors,
            env: &self.env,
            envs: &[],
            now,
            exponent: PLAN_EXPONENT,
        }
    }

    /// The value of the empty plan, which is counted in every case here.
    fn value(&self, now: Instant) -> f64 {
        self.objective(now).value(&Plan::new()).unwrap_or(f64::NAN)
    }

    /// The price of each todo under the empty plan.
    fn prices(&self, now: Instant) -> BTreeMap<String, f64> {
        let objective = self.objective(now);
        self.situations
            .keys()
            .map(|key| (key.key.clone(), every_other_done(&objective, key)))
            .collect()
    }

    /// The marginal price of each todo: the value of the empty plan, divided
    /// by the value of the plan that does this todo now.
    fn marginal(&self, now: Instant) -> BTreeMap<String, f64> {
        let objective = self.objective(now);
        let value = objective.value(&Plan::new());
        self.situations
            .keys()
            .map(|key| {
                let done = objective.value(&[(key.clone(), 0)].into());
                let price = match (value, done) {
                    (Some(value), Some(done)) if done > 0.0 => value / done,
                    _ => 1.0,
                };
                (key.key.clone(), price)
            })
            .collect()
    }
}

/// The price of form A: the value with every other todo done now and `key`
/// as it is, divided by the value with every todo done now. The module
/// `plan` prices a todo under a plan only, so the example states this
/// quotient itself.
fn every_other_done(objective: &Objective<'_>, key: &Key) -> f64 {
    let mut done: Plan = objective
        .actions
        .keys()
        .map(|key| (key.clone(), 0))
        .collect();
    let everything = objective.value(&done);
    done.remove(key);
    match (objective.value(&done), everything) {
        (Some(dividend), Some(divisor)) if divisor > 0.0 => dividend / divisor,
        _ => 1.0,
    }
}

// --- Form B: a leaf is the todo's own state, read over the days first ------

/// How a scene reads one todo: as it is, or done now.
#[derive(Debug, Clone, Copy)]
enum Now {
    AsIs,
    Done,
}

/// A state of the whole store that a price of form B compares.
#[derive(Debug, Clone, Copy)]
enum Scene<'a> {
    /// Every todo as it is.
    AsIs,
    /// Every todo as it is but this one, which is done now.
    OnlyDone(&'a str),
}

impl Scene<'_> {
    fn of(self, name: &str) -> Now {
        match self {
            Scene::AsIs => Now::AsIs,
            Scene::OnlyDone(done) if done == name => Now::Done,
            Scene::OnlyDone(_) => Now::AsIs,
        }
    }
}

/// A store whose leaves hold the own state of each todo (form B).
struct OwnStore<'a> {
    root: &'a Shape,
    todos: BTreeMap<String, TodoState>,
    d: BTreeMap<String, f64>,
}

impl OwnStore<'_> {
    fn new(store: &Store, origin: Instant) -> Res<OwnStore<'_>> {
        Ok(OwnStore {
            root: &store.root,
            todos: store
                .todos
                .iter()
                .map(|todo| Ok((todo.name.clone(), course_own(todo, origin)?)))
                .collect::<Res<_>>()?,
            d: store
                .todos
                .iter()
                .map(|todo| (todo.name.clone(), todo.d))
                .collect(),
        })
    }

    /// The reading at `at` of each todo in `scene`. A done todo reads 1. A
    /// todo done now reads 1, unless its course is missed now: then doing it
    /// changes nothing, and it keeps the reading of its course.
    fn readings(&self, scene: Scene<'_>, now: Instant, at: Instant) -> BTreeMap<String, f64> {
        let env = Env::default();
        self.todos
            .iter()
            .map(|(name, todo)| {
                let reading = match todo {
                    TodoState::Done => 1.0,
                    TodoState::Live(course) => match (scene.of(name), course.answer(now, &env)) {
                        (Now::Done, plan::Answer::Ongoing(_)) => 1.0,
                        (Now::Done, plan::Answer::Missed(_))
                        | (Now::AsIs, plan::Answer::Ongoing(_) | plan::Answer::Missed(_)) => {
                            course.answer(at, &env).reading().unwrap_or(0.0)
                        }
                    },
                };
                (name.clone(), reading)
            })
            .collect()
    }

    /// The read of each todo in form B: the weighted mean of its readings over
    /// the seven days, with the exponent of `time`.
    fn reads(&self, scene: Scene<'_>, now: Instant, time: TimeRead) -> BTreeMap<String, f64> {
        let days: Vec<(f64, BTreeMap<String, f64>)> = HORIZON
            .iter()
            .map(|&day| {
                (
                    weight(day),
                    self.readings(scene, now, at_days(now, f64::from(day))),
                )
            })
            .collect();
        self.todos
            .keys()
            .map(|name| {
                let members = days.iter().map(|(w, readings)| (*w, readings[name]));
                let read = weighted_power_mean(members, time.exponent()).unwrap_or(0.0);
                (name.clone(), read)
            })
            .collect()
    }
}

/// The value of the tree of form B over `reads`, and the derivative
/// `∂ value / ∂ read` of each todo, by the chain rule down its path. A todo
/// is a leaf `[read]_d`. A group is the weighted power mean of its members
/// `y = max([x]_offset, 0.001)`, with `∂M/∂y = M·share/y`, where `share` is
/// the member's part `w·y^p / Σ w·y^p` (or `w / Σ w` at `p = 0`).
fn eval_b(
    shape: &Shape,
    reads: &BTreeMap<String, f64>,
    d: &BTreeMap<String, f64>,
) -> (f64, BTreeMap<String, f64>) {
    match shape {
        Shape::Todo(name) => (
            fpl::offset(reads[name], d[name]),
            BTreeMap::from([(name.clone(), 1.0 - d[name])]),
        ),
        Shape::Group { p, members } => {
            let ys: Vec<(f64, f64, f64, BTreeMap<String, f64>)> = members
                .iter()
                .map(|member| {
                    let (x, slopes) = eval_b(&member.shape, reads, d);
                    let y = fpl::offset(x, member.offset).max(0.001);
                    (member.weight, y, 1.0 - member.offset, slopes)
                })
                .collect();
            let value =
                weighted_power_mean(ys.iter().map(|(w, y, _, _)| (*w, *y)), *p).unwrap_or(1.0);
            let part = |w: f64, y: f64| if *p == 0.0 { w } else { w * y.powf(*p) };
            let total: f64 = ys.iter().map(|(w, y, _, _)| part(*w, *y)).sum();
            let slopes = ys
                .into_iter()
                .flat_map(|(w, y, keep, slopes)| {
                    let factor = value * part(w, y) / total / y * keep;
                    slopes.into_iter().map(move |(k, s)| (k, s * factor))
                })
                .collect();
            (value, slopes)
        }
    }
}

struct PricesB {
    value: f64,
    prices: BTreeMap<String, f64>,
    /// `∂ log F / ∂ log read` of each todo.
    elastic: BTreeMap<String, f64>,
    /// `∂ log F / ∂ read` of each todo.
    slope: BTreeMap<String, f64>,
}

fn prices_b(store: &Store, origin: Instant, now: Instant, time: TimeRead) -> Res<PricesB> {
    let own = OwnStore::new(store, origin)?;
    let reads = own.reads(Scene::AsIs, now, time);
    let (value, slopes) = eval_b(own.root, &reads, &own.d);
    let slope: BTreeMap<String, f64> = slopes
        .into_iter()
        .map(|(name, s)| (name, s / value))
        .collect();
    let elastic = slope
        .iter()
        .map(|(name, s)| (name.clone(), s * reads[name]))
        .collect();
    let prices = own
        .todos
        .keys()
        .map(|name| {
            let done = own.reads(Scene::OnlyDone(name), now, time);
            let (with, _) = eval_b(own.root, &done, &own.d);
            (name.clone(), if with > 0.0 { value / with } else { 1.0 })
        })
        .collect();
    Ok(PricesB {
        value,
        prices,
        elastic,
        slope,
    })
}

// --- Rows, ranks and tables --------------------------------------------------

fn rows(store: &Store, origin: Instant, now: Instant) -> Res<Vec<Row>> {
    let a = Kernel::form_a(store, origin, now)?.prices(now);
    let b1 = prices_b(store, origin, now, TimeRead::Plain)?;
    let b_half = prices_b(store, origin, now, TimeRead::Half)?;
    let c = Kernel::form_c(store, origin)?;
    let (c, c_marginal) = (c.prices(now), c.marginal(now));
    Ok(store
        .todos
        .iter()
        .filter(|todo| !matches!(todo.own, Own::Done))
        .map(|todo| Row {
            name: todo.name.clone(),
            own: todo.own,
            d: todo.d,
            a: a[&todo.name],
            b1: b1.prices[&todo.name],
            b_half: b_half.prices[&todo.name],
            c: c[&todo.name],
            c_marginal: c_marginal[&todo.name],
            elastic: b1.elastic[&todo.name],
            slope: b1.slope[&todo.name],
        })
        .collect())
}

/// The rank of each price: 1 for the lowest, and equal prices share a rank.
fn ranks(prices: &[f64]) -> Vec<usize> {
    prices
        .iter()
        .map(|price| 1 + prices.iter().filter(|other| **other < price - 1e-9).count())
        .collect()
}

fn own_text(own: Own) -> String {
    match own {
        Own::Done => "done".to_owned(),
        Own::Open(progress) => format!("open {progress}"),
        Own::Due { days, lead } => format!("open 0, due day {days}, lead {lead}"),
        Own::Dip(day) => format!("bad on day {day}"),
    }
}

/// The start of the decay under the offset of a translated deadline.
fn decay_start(term: &Closed) -> Option<f64> {
    if let KernelF::Offset { term, .. } = term.out() {
        if let KernelF::Decay { start, .. } = term.out() {
            return Some(*start);
        }
    }
    None
}

fn table(headers: &[&str], rows: &[Vec<String>]) {
    println!("| {} |", headers.join(" | "));
    println!("|{}", "---|".repeat(headers.len()));
    for row in rows {
        println!("| {} |", row.join(" | "));
    }
    println!();
}

/// The rank under each form of each row, in the order of [`FORMS`].
fn ranked(rows: &[Row]) -> [Vec<usize>; 4] {
    FORMS.map(|form| ranks(&rows.iter().map(|row| form.price(row)).collect::<Vec<_>>()))
}

/// The price and the rank of the row `i` under each form.
fn cells(rows: &[Row], ranked: &[Vec<usize>; 4], i: usize) -> Vec<String> {
    FORMS
        .iter()
        .zip(ranked)
        .map(|(form, ranks)| format!("{:.4} ({})", form.price(&rows[i]), ranks[i]))
        .collect()
}

fn price_table(rows: &[Row], shown: &[&str]) {
    let ranked = ranked(rows);
    let lines: Vec<Vec<String>> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| shown.is_empty() || shown.contains(&row.name.as_str()))
        .map(|(i, row)| {
            [
                vec![row.name.clone(), own_text(row.own), format!("{}", row.d)],
                cells(rows, &ranked, i),
                vec![
                    format!("{:.4}", row.c_marginal),
                    format!("{:.3}", row.elastic),
                    format!("{:.3}", row.slope),
                ],
            ]
            .concat()
        })
        .collect();
    let headers = [
        vec!["todo", "own state", "d"],
        FORMS.map(Form::name).to_vec(),
        vec!["C marginal", "∂ln F/∂ln r", "∂ln F/∂r"],
    ]
    .concat();
    table(&headers, &lines);
}

/// The three readings that the tables compare.
#[derive(Debug, Clone, Copy)]
enum Form {
    A,
    B1,
    BHalf,
    C,
}

const FORMS: [Form; 4] = [Form::A, Form::B1, Form::BHalf, Form::C];

impl Form {
    fn name(self) -> &'static str {
        match self {
            Form::A => "A",
            Form::B1 => "B1",
            Form::BHalf => "B½",
            Form::C => "C",
        }
    }

    fn price(self, row: &Row) -> f64 {
        match self {
            Form::A => row.a,
            Form::B1 => row.b1,
            Form::BHalf => row.b_half,
            Form::C => row.c,
        }
    }
}

// --- Stores ------------------------------------------------------------------

fn todo(name: &str, own: Own, d: f64) -> Todo {
    Todo {
        name: name.to_owned(),
        own,
        d,
    }
}

fn leaf(name: &str) -> Member {
    Member {
        weight: 1.0,
        offset: 0.0,
        shape: Shape::Todo(name.to_owned()),
    }
}

fn group(p: f64, members: Vec<Member>) -> Member {
    Member {
        weight: 1.0,
        offset: 0.0,
        shape: Shape::Group { p, members },
    }
}

fn leaves(names: &[String]) -> Vec<Member> {
    names.iter().map(|name| leaf(name)).collect()
}

fn store(todos: Vec<Todo>, root: Member) -> Store {
    Store {
        todos,
        root: root.shape,
    }
}

/// Case 1: one todo not done under each of five objectives with the
/// exponents 0, -0.5, -1, -2 and -4. Each objective also holds three done
/// todos.
fn case_1() -> Store {
    let exponents = [0.0, -0.5, -1.0, -2.0, -4.0];
    let mut todos = Vec::new();
    let mut objectives = Vec::new();
    for (i, p) in exponents.iter().enumerate() {
        let open = format!("open{i}");
        let names: Vec<String> = (0..3).map(|j| format!("done{i}x{j}")).collect();
        todos.push(todo(&open, Own::Open(0.0), 0.3));
        todos.extend(names.iter().map(|name| todo(name, Own::Done, 0.3)));
        let mut members = leaves(&names);
        members.push(leaf(&open));
        objectives.push(group(*p, members));
    }
    store(todos, group(0.0, objectives))
}

/// Case 2: a strict objective (-4) and a lenient one (0), each with one
/// todo under study and three open siblings at progress 0.9. The lenient
/// todo is at 0; the strict todo is at `progress`.
fn case_2(progress: f64) -> Store {
    let mut todos = vec![
        todo("strict", Own::Open(progress), 0.0),
        todo("lenient", Own::Open(0.0), 0.0),
    ];
    let sibs = |tag: &str| (0..3).map(|j| format!("{tag}{j}")).collect::<Vec<_>>();
    let (s, l) = (sibs("s"), sibs("l"));
    todos.extend(
        s.iter()
            .chain(&l)
            .map(|name| todo(name, Own::Open(0.9), 0.0)),
    );
    let mut strict = leaves(&s);
    strict.push(leaf("strict"));
    let mut lenient = leaves(&l);
    lenient.push(leaf("lenient"));
    store(
        todos,
        group(0.0, vec![group(-4.0, strict), group(0.0, lenient)]),
    )
}

/// Case 3: a bad todo alone under one objective, and a bad todo among 30
/// good siblings (open at 0.9) under another, at the objective exponent
/// `p`.
fn case_3(p: f64) -> Store {
    let siblings: Vec<String> = (1..=30).map(|j| format!("good{j:02}")).collect();
    let mut todos = vec![
        todo("alone", Own::Open(0.1), 0.0),
        todo("among", Own::Open(0.1), 0.0),
    ];
    todos.extend(siblings.iter().map(|name| todo(name, Own::Open(0.9), 0.0)));
    let mut crowd = leaves(&siblings);
    crowd.push(leaf("among"));
    store(
        todos,
        group(0.0, vec![group(p, vec![leaf("alone")]), group(p, crowd)]),
    )
}

/// Case 4: a crowded objective with 20 open todos and a sparse one with 2,
/// all at progress 0 and importance 0.3.
fn case_4() -> Store {
    let crowded: Vec<String> = (1..=20).map(|j| format!("crowd{j:02}")).collect();
    let sparse: Vec<String> = (1..=2).map(|j| format!("sparse{j}")).collect();
    let todos = crowded
        .iter()
        .chain(&sparse)
        .map(|name| todo(name, Own::Open(0.0), 0.3))
        .collect();
    store(
        todos,
        group(
            0.0,
            vec![group(-1.0, leaves(&crowded)), group(-1.0, leaves(&sparse))],
        ),
    )
}

/// Case 5: the todo `x` at `progress` beside two siblings, under a strict
/// objective.
fn case_5(progress: f64) -> Store {
    store(
        vec![
            todo("x", Own::Open(progress), 0.2),
            todo("y", Own::Open(0.5), 0.0),
            todo("z", Own::Open(0.3), 0.4),
        ],
        group(-2.0, vec![leaf("x"), leaf("y"), leaf("z")]),
    )
}

/// Case 6: two objectives with a mix of states.
fn case_6() -> Store {
    store(
        vec![
            todo("ada", Own::Open(0.0), 0.0),
            todo("bob", Own::Open(0.5), 0.0),
            todo("cyd", Own::Open(0.0), 0.5),
            todo("dot", Own::Open(0.0), 0.2),
            todo("eve", Own::Open(0.3), 0.0),
        ],
        group(
            0.0,
            vec![
                group(-2.0, vec![leaf("ada"), leaf("bob"), leaf("cyd")]),
                group(0.0, vec![leaf("dot"), leaf("eve")]),
            ],
        ),
    )
}

/// Case 7: a wish with no deadline and a todo of the same importance due
/// on day 8, with a lead time of 3 days, beside one open sibling.
fn case_7() -> Store {
    store(
        vec![
            todo("wish", Own::Open(0.0), 0.3),
            todo(
                "due",
                Own::Due {
                    days: 8.0,
                    lead: 3.0,
                },
                0.3,
            ),
            todo("other", Own::Open(0.5), 0.3),
        ],
        group(0.0, vec![leaf("wish"), leaf("due"), leaf("other")]),
    )
}

/// How case 8 holds the work of one todo.
#[derive(Debug, Clone, Copy)]
enum Split {
    /// One todo, `whole`.
    Whole,
    /// Two todos, `half1` and `half2`, each with this weight in form B.
    Halves(f64),
}

/// Case 8: the work of one todo, whole or split, beside three siblings.
fn case_8(split: Split) -> Store {
    let mut todos = vec![
        todo("sib1", Own::Open(0.5), 0.0),
        todo("sib2", Own::Open(0.5), 0.0),
        todo("sib3", Own::Open(0.0), 0.3),
    ];
    let mut members = vec![leaf("sib1"), leaf("sib2"), leaf("sib3")];
    match split {
        Split::Whole => {
            todos.push(todo("whole", Own::Open(0.0), 0.2));
            members.push(leaf("whole"));
        }
        Split::Halves(weight) => {
            for name in ["half1", "half2"] {
                todos.push(todo(name, Own::Open(0.0), 0.2));
                members.push(Member {
                    weight,
                    ..leaf(name)
                });
            }
        }
    }
    store(todos, group(-1.0, members))
}

/// Case 9: three categories with the same todos; the category `c` has the
/// offset 0.7 on it.
fn case_9() -> Store {
    let states = [Own::Open(0.0), Own::Open(0.0), Own::Open(0.5)];
    let mut todos = Vec::new();
    let mut categories = Vec::new();
    for category in ["a", "b", "c"] {
        let names: Vec<String> = (1..=3).map(|j| format!("{category}{j}")).collect();
        let ds = [0.0, 0.3, 0.0];
        todos.extend(
            names
                .iter()
                .zip(states.iter().zip(ds))
                .map(|(name, (own, d))| todo(name, *own, d)),
        );
        let mut member = group(-1.0, leaves(&names));
        if category == "c" {
            member.offset = 0.7;
        }
        categories.push(member);
    }
    store(todos, group(0.0, categories))
}

/// The loss of form B: two todos that are bad on the same day, or on two
/// different days, under a root with exponent `p`.
fn case_days(first: u32, second: u32, p: f64) -> Store {
    store(
        vec![
            todo("one", Own::Dip(first), 0.0),
            todo("two", Own::Dip(second), 0.0),
        ],
        group(p, vec![leaf("one"), leaf("two")]),
    )
}

// --- The report --------------------------------------------------------------

fn main() -> Res<()> {
    let origin = origin()?;

    println!("## Case 1: one open todo under each of five objectives\n");
    println!("The objectives open0 to open4 have the exponents 0, -0.5, -1, -2 and -4.\n");
    price_table(&rows(&case_1(), origin, origin)?, &[]);

    println!("## Case 2: the crossover between a strict and a lenient objective\n");
    let mut lines = Vec::new();
    for progress in [0.0, 0.1, 0.2, 0.3, 0.5, 0.7] {
        let rows = rows(&case_2(progress), origin, origin)?;
        let pick = |name: &str| rows.iter().find(|row| row.name == name);
        if let (Some(s), Some(l)) = (pick("strict"), pick("lenient")) {
            let first = |form: Form| {
                let (s, l) = (form.price(s), form.price(l));
                let first = if s < l { "strict" } else { "lenient" };
                format!("{s:.4} / {l:.4}: {first}")
            };
            lines.push([vec![format!("{progress}")], FORMS.map(first).to_vec()].concat());
        }
    }
    table(
        &[
            "progress of strict",
            "A: strict / lenient: first",
            "B1",
            "B½",
            "C",
        ],
        &lines,
    );

    for p in [0.0, -4.0] {
        println!(
            "## Case 3: a bad todo alone, and among 30 good siblings (objective exponent {p})\n"
        );
        println!("The rows good02 to good30 equal good01.\n");
        price_table(
            &rows(&case_3(p), origin, origin)?,
            &["alone", "among", "good01"],
        );
    }

    println!("## Case 4: a crowded and a sparse objective\n");
    println!("The rows crowd02 to crowd20 equal crowd01, and sparse2 equals sparse1.\n");
    price_table(&rows(&case_4(), origin, origin)?, &["crowd01", "sparse1"]);

    println!("## Case 5: lowering one leaf\n");
    let mut lines = Vec::new();
    for progress in [1.0, 0.8, 0.6, 0.4, 0.2, 0.0] {
        let rows = rows(&case_5(progress), origin, origin)?;
        if let Some(x) = rows.iter().find(|row| row.name == "x") {
            let prices = FORMS.map(|form| format!("{:.4}", form.price(x)));
            lines.push([vec![format!("{progress}")], prices.to_vec()].concat());
        }
    }
    table(&["progress of x", "A", "B1", "B½", "C"], &lines);

    println!("## Case 6: doing the first-ranked todo, and pricing again\n");
    let before = case_6();
    let rows_before = rows(&before, origin, origin)?;
    price_table(&rows_before, &[]);
    let mut firsts: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for form in FORMS {
        if let Some(row) = rows_before
            .iter()
            .min_by(|x, y| form.price(x).total_cmp(&form.price(y)))
        {
            firsts
                .entry(row.name.clone())
                .or_default()
                .push(form.name());
        }
    }
    for (first, forms) in &firsts {
        let mut after = before.clone();
        for todo in &mut after.todos {
            if todo.name == *first {
                todo.own = Own::Done;
            }
        }
        println!(
            "After `{first}`, the first under {}, is done:\n",
            forms.join(", ")
        );
        price_table(&rows(&after, origin, origin)?, &[]);
    }

    println!("## Case 7: a wish, and a todo of the same importance due on day 8\n");
    let mut lines = Vec::new();
    for day in 0..=9 {
        let now = at_days(origin, f64::from(day));
        let rows = rows(&case_7(), origin, now)?;
        let ranked = ranked(&rows);
        let wish = rows.iter().position(|row| row.name == "wish");
        let due = rows.iter().position(|row| row.name == "due");
        if let (Some(wish), Some(due)) = (wish, due) {
            let (wish, due) = (cells(&rows, &ranked, wish), cells(&rows, &ranked, due));
            let pairs = wish.into_iter().zip(due).flat_map(|(w, d)| [w, d]);
            lines.push([vec![format!("{day}")], pairs.collect()].concat());
        }
    }
    table(
        &[
            "day", "A wish", "A due", "B1 wish", "B1 due", "B½ wish", "B½ due", "C wish", "C due",
        ],
        &lines,
    );

    println!(
        "Under A, the value of the two orders of the wish and `due`, each todo on its own day:\n"
    );
    let mut lines = Vec::new();
    for day in [0, 4, 5, 6, 7] {
        let now = at_days(origin, f64::from(day));
        let order = |first: &str, second: &str| -> Res<String> {
            let plan: Plan = [
                (Key::new(Prodrome::Legacy, first), 0),
                (Key::new(Prodrome::Legacy, second), 1),
            ]
            .into_iter()
            .collect();
            let value = Kernel::form_a(&case_7(), origin, now)?
                .objective(now)
                .value(&plan);
            Ok(format!("{:.4}", value.unwrap_or(f64::NAN)))
        };
        lines.push(vec![
            format!("{day}"),
            order("wish", "due")?,
            order("due", "wish")?,
        ]);
    }
    table(
        &["day", "wish now, due tomorrow", "due now, wish tomorrow"],
        &lines,
    );

    println!("## Case 8: one todo split in two\n");
    for (title, split) in [
        ("The whole todo:", Split::Whole),
        ("Split, each half with weight 1 in B:", Split::Halves(1.0)),
        ("Split, each half with weight 1/2 in B:", Split::Halves(0.5)),
    ] {
        println!("{title}\n");
        price_table(&rows(&case_8(split), origin, origin)?, &[]);
    }

    println!("## Case 9: a category made unimportant by one offset\n");
    let rows9 = rows(&case_9(), origin, origin)?;
    price_table(&rows9, &[]);
    for form in FORMS {
        let holds = rows9.iter().filter(|c| c.name.starts_with('c')).all(|c| {
            rows9
                .iter()
                .filter(|o| {
                    !o.name.starts_with('c') && o.name.chars().last() == c.name.chars().last()
                })
                .all(|o| form.price(c) > form.price(o))
        });
        println!("- {}: each todo of `c` ranks below the todos of `a` and `b` with its own state: {holds}", form.name());
    }
    println!();

    println!("## Bad on the same day, or on different days\n");
    let mut lines = Vec::new();
    for p in [0.0, -4.0] {
        for (first, second) in [(1, 1), (1, 2), (2, 1)] {
            let store = case_days(first, second, p);
            let b1 = prices_b(&store, origin, origin, TimeRead::Plain)?;
            let b_half = prices_b(&store, origin, origin, TimeRead::Half)?;
            lines.push(vec![
                format!("{p}"),
                format!("{first} and {second}"),
                format!(
                    "{:.4}",
                    Kernel::form_a(&store, origin, origin)?.value(origin)
                ),
                format!("{:.4}", b1.value),
                format!("{:.4}", b_half.value),
                format!("{:.4}", Kernel::form_c(&store, origin)?.value(origin)),
            ]);
        }
    }
    table(
        &[
            "root exponent",
            "bad days",
            "A value",
            "B1 value",
            "B½ value",
            "C value",
        ],
        &lines,
    );

    println!("## The authored terms, read by each form over the seven days\n");
    let authored = [
        ("--priority 30", todo("pri", Own::Open(0.0), 0.3)),
        (
            "--deadline day 8 (end 5, lead 3)",
            todo(
                "ddl",
                Own::Due {
                    days: 8.0,
                    lead: 3.0,
                },
                0.05,
            ),
        ),
    ];
    let env = Env::default();
    let mut lines = Vec::new();
    for (words, todo) in &authored {
        let readings = |course: &Course, d: f64| -> Vec<String> {
            [0, 4, 5, 6, 7, 8, 16]
                .iter()
                .map(|&day: &u32| {
                    let reading = course
                        .answer(at_days(origin, f64::from(day)), &env)
                        .reading()
                        .unwrap_or(0.0);
                    format!("{:.3}", fpl::offset(reading, d))
                })
                .collect()
        };
        if let TodoState::Live(course) = course_a(todo, origin)? {
            lines.push([vec![format!("A {words}")], readings(&course, 0.0)].concat());
        }
        if let TodoState::Live(course) = course_own(todo, origin)? {
            lines.push(
                [
                    vec![format!("B and C: offset {} on the leaf", todo.d)],
                    readings(&course, todo.d),
                ]
                .concat(),
            );
        }
        // A stored decay from `start` to `end` keeps its meaning as the leaf
        // `Decay(s, 0)` under the offset `end`, with `[s]_end = start`: the
        // translation of `plan::translate`.
        if let TodoState::Live(Course::Missable { term, deadline }) = course_a(todo, origin)? {
            if let Some((start, term)) = plan::translate(&term).and_then(|term| {
                let start = decay_start(&term)?;
                Some((start, term))
            }) {
                let course = Course::Missable { term, deadline };
                lines.push(
                    [
                        vec![format!(
                            "C: the stored decay as Decay({start:.4}, 0) with offset {}",
                            todo.d
                        )],
                        readings(&course, 0.0),
                    ]
                    .concat(),
                );
            }
        }
    }
    table(&["form", "day 0", "4", "5", "6", "7", "8", "16"], &lines);

    println!("## Nested offsets\n");
    let mut lines = Vec::new();
    for (x, d, e) in [(0.0, 0.3, 0.5), (0.4, 0.2, 0.7), (0.9, 0.6, 0.1)] {
        let nested = fpl::offset(fpl::offset(x, d), e);
        let joined = fpl::offset(x, 1.0 - (1.0 - d) * (1.0 - e));
        lines.push(vec![
            format!("{x}"),
            format!("{d}"),
            format!("{e}"),
            format!("{nested:.12}"),
            format!("{joined:.12}"),
        ]);
    }
    table(&["x", "d", "e", "[[x]_d]_e", "[x]_(1-(1-d)(1-e))"], &lines);
    Ok(())
}
