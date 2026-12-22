//! Stores in the form of `migrate-links`, as the writes that make them, and the
//! links that the effects of a todo hold. The tests of `prodrome::migrate` and
//! of the verbs `link` and `migrate-work` include this file.
//!
//! The function [`old_form`] builds the function of a goal in that form, as
//! the builds before `migrate-work` wrote it: the mean of the judged level and
//! of one mean of the links, each link under its offset.
#![allow(dead_code)]

use std::collections::BTreeMap;

use prodrome::event::{
    mk_completed, mk_effects_revised, mk_outcome, mk_spec_revised, Bound, Effects, Level,
    Likelihood, Move, TodoEvent, TodoId,
};
use prodrome::fpl::{delta_from_hours, instant_of, mk_decay, mk_flat, mk_mean, mk_offset, mk_ref};
use prodrome::literal::Datetime;
use prodrome::payload::Payload;
use prodrome::term::{Member, Term};
use prodrome::view::Entry;
use proptest::prelude::*;

type Row<P> = Entry<TodoEvent<P>>;

/// The instant `hour` hours after 2026-12-02, in December.
pub fn hour(hour: u32) -> Datetime {
    Datetime::new(2026, 12, 2 + hour / 24, hour % 24, 0, 0, 0).expect("an instant")
}

/// The day of December of a deadline, and the day of a newer deadline.
pub const DUE: u32 = 10;
pub const NEWER: u32 = 12;

/// The instant of the deadline `day`: `--deadline` means 17:00 of the day.
pub fn evening(day: u32) -> Datetime {
    Datetime::new(2026, 12, day, 17, 0, 0, 0).expect("an instant")
}

pub fn id(name: &str) -> TodoId {
    TodoId::new(name).expect("an id")
}

pub fn level(at: f64) -> Level {
    Level::new(at).expect("a level")
}

pub fn certain(done: f64) -> Move {
    Move {
        bound: Bound::AtLeast { level: level(done) },
        likelihood: Likelihood::CERTAIN,
    }
}

pub fn entry<'a, P: Payload>(rows: &'a [Row<P>], name: &str) -> &'a Row<P> {
    rows.iter()
        .find(|entry| entry.key == id(name))
        .expect("the todo is in the store")
}

/// The effects in force of a todo with one writer.
pub fn effects<P: Payload>(rows: &[Row<P>], name: &str) -> Effects {
    match &entry(rows, name).reading.effects[..] {
        [effects] => effects.clone(),
        more => panic!("{} effects of {name}", more.len()),
    }
}

/// For each goal, the share of its shortfall that the todo closes, and its
/// missed level where the todo has a deadline.
pub type Shares = BTreeMap<String, (f64, Option<f64>)>;

/// The deadline of the todo `name`, and its links.
pub fn links<P: Payload>(rows: &[Row<P>], name: &str) -> (Option<Datetime>, Shares) {
    let done = |done: Move| match done.bound {
        Bound::Closes { share } => share.get(),
        Bound::AtLeast { .. } | Bound::AtMost { .. } => panic!("{name} holds a level: {done:?}"),
    };
    match effects(rows, name) {
        Effects::Open { moves } => (
            None,
            moves
                .into_iter()
                .map(|(goal, made)| (goal.to_string(), (done(made), None)))
                .collect(),
        ),
        Effects::Due { deadline, moves } => (
            Some(deadline),
            moves
                .into_iter()
                .map(|(goal, made)| {
                    let missed = made.missed().get();
                    (goal.to_string(), (done(made.done()), Some(missed)))
                })
                .collect(),
        ),
    }
}

/// Whether each goal has the share and the missed level of `wanted`.
pub fn same(links: &Shares, wanted: &Shares) -> Result<(), TestCaseError> {
    prop_assert_eq!(
        links.keys().collect::<Vec<_>>(),
        wanted.keys().collect::<Vec<_>>()
    );
    for ((share, missed), (wanted, stated)) in links.values().zip(wanted.values()) {
        prop_assert!((share - wanted).abs() <= 1e-9, "{share} != {wanted}");
        prop_assert_eq!(missed, stated);
    }
    Ok(())
}

/// The function of a goal in the form of `migrate-links`.
pub fn old_form(judged: f64, links: &[(usize, f64)]) -> Term {
    let row = |term| Member { weight: 1.0, term };
    let inner = links
        .iter()
        .map(|(todo, offset)| {
            let todo = mk_ref(format!("t{todo}")).expect("a reference");
            row(mk_offset(*offset, todo).expect("a link"))
        })
        .collect();
    let mut rows = vec![row(mk_flat(judged).expect("a level"))];
    if !links.is_empty() {
        rows.push(row(mk_mean(inner, -4.0).expect("the links")));
    }
    mk_mean(rows, -4.0).expect("a goal")
}

/// One write of a store in the old form.
#[derive(Debug, Clone)]
pub enum Step {
    /// The goal gets a link of the todo, with the offset.
    Links(usize, usize, f64),
    /// Somebody judges the goal, and the program keeps the links.
    Judges(usize, f64),
    /// Somebody judges the goal with a plain level, which drops the links.
    Drops(usize, f64),
    /// The todo is done.
    Does(usize),
}

pub fn a_step() -> impl Strategy<Value = Step> {
    let offset = prop_oneof![1 => Just(0.0), 1 => Just(1.0), 6 => 0.01f64..0.99];
    prop_oneof![
        5 => (0usize..2, 0usize..4, offset).prop_map(|(goal, todo, d)| Step::Links(goal, todo, d)),
        2 => (0usize..2, 0.05f64..0.95).prop_map(|(goal, judged)| Step::Judges(goal, judged)),
        1 => (0usize..2, 0.05f64..0.95).prop_map(|(goal, judged)| Step::Drops(goal, judged)),
        2 => (0usize..4).prop_map(Step::Does),
    ]
}

/// The deadline of a todo in the old form: its effects before `migrate-links`
/// held a deadline and one missed level, and a later write of its function
/// can hold a newer deadline.
#[derive(Debug, Clone, Copy)]
pub enum Due {
    Never,
    Effects(f64),
    Function(f64),
}

pub fn a_due() -> impl Strategy<Value = Due> {
    prop_oneof![
        Just(Due::Never),
        (0.0f64..0.5).prop_map(Due::Effects),
        (0.0f64..0.5).prop_map(Due::Function),
    ]
}

/// What the script says about one goal.
pub struct Goal {
    pub judged: f64,
    /// The offset of each link of the latest group.
    pub links: BTreeMap<usize, f64>,
    /// The todos done since the latest judgment.
    pub done: Vec<usize>,
    pub dropped: bool,
}

/// The writes of `ada` in a store of two goals and four todos: their records,
/// which `authored` writes, and `script`. The second value is what the script
/// says about each goal.
pub fn old_events<P: Payload>(
    authored: impl Fn(&str, Datetime, Term) -> TodoEvent<P>,
    judged: [f64; 2],
    dues: &[Due],
    script: &[Step],
) -> (Vec<TodoEvent<P>>, Vec<Goal>) {
    let flat = |level| mk_flat(level).expect("a level");
    let revised =
        |todo: &str, at, term| mk_spec_revised(todo, at, "ada", term, "").expect("a function");
    let mut events = Vec::new();
    let mut goals: Vec<Goal> = Vec::new();
    for (goal, judged) in judged.into_iter().enumerate() {
        events.push(authored(&format!("g{goal}"), hour(0), flat(judged)));
        goals.push(Goal {
            judged,
            links: BTreeMap::new(),
            done: Vec::new(),
            dropped: false,
        });
    }
    for (todo, due) in dues.iter().enumerate() {
        let name = format!("t{todo}");
        events.push(authored(&name, hour(0), flat(0.5)));
        let (Due::Effects(missed) | Due::Function(missed)) = *due else {
            continue;
        };
        let outcome = mk_outcome(certain(1.0), level(missed)).expect("an outcome");
        let moves = [("g0", outcome), ("g1", outcome)]
            .into_iter()
            .map(|(goal, outcome)| (id(goal), outcome))
            .collect();
        let stated = Effects::Due {
            deadline: evening(DUE),
            moves,
        };
        let cleared = Effects::Open {
            moves: BTreeMap::new(),
        };
        for (at, effects) in [(hour(1), stated), (hour(2), cleared)] {
            events.push(mk_effects_revised(&name, at, "ada", effects, "").expect("the effects"));
        }
        if let Due::Function(_) = due {
            let lead_up = delta_from_hours(7.0 * 24.0);
            let decay = mk_decay(0.95, 0.05, instant_of(evening(NEWER)), lead_up, None);
            events.push(revised(&name, hour(3), decay.expect("a deadline")));
        }
    }
    let mut closed = [false; 4];
    for (step, write) in script.iter().enumerate() {
        let at = hour(4 + step as u32);
        let kept = |goal: &Goal| {
            let links: Vec<_> = goal.links.iter().map(|(todo, d)| (*todo, *d)).collect();
            old_form(goal.judged, &links)
        };
        match *write {
            Step::Links(goal, todo, offset) => {
                let held = &mut goals[goal];
                if closed[todo] || !held.dropped && held.links.contains_key(&todo) {
                    continue;
                }
                if std::mem::take(&mut held.dropped) {
                    held.links.clear();
                }
                held.links.insert(todo, offset);
                events.push(revised(&format!("g{goal}"), at, kept(held)));
            }
            Step::Judges(goal, judged) | Step::Drops(goal, judged) => {
                let held = &mut goals[goal];
                held.judged = judged;
                held.done.clear();
                held.dropped |= matches!(write, Step::Drops(..));
                let term = if held.dropped || held.links.is_empty() {
                    flat(judged)
                } else {
                    kept(held)
                };
                events.push(revised(&format!("g{goal}"), at, term));
            }
            Step::Does(todo) => {
                if !std::mem::replace(&mut closed[todo], true) {
                    let name = format!("t{todo}");
                    events.push(mk_completed(&name, at, "ada", "").expect("a completion"));
                    for goal in &mut goals {
                        goal.done.push(todo);
                    }
                }
            }
        }
    }
    (events, goals)
}

/// What the migration does with the links of `goals`.
pub struct Wanted {
    /// The links that each todo has after it.
    pub links: Vec<Shares>,
    /// The levels that the owner of the store gives.
    pub levels: BTreeMap<String, Level>,
    /// The links that need a level.
    pub needed: Vec<String>,
    /// The number of links that are not written.
    pub left_out: usize,
}

/// What the migration does with the links of `goals`, where the owner gives
/// the level 0.97 to each link of the offset 0, and to the link of the offset 1
/// from the goal g to the todo t where `ones[g][t]`.
pub fn wanted(goals: &[Goal], dues: &[Due], ones: &[[bool; 4]; 2]) -> Wanted {
    let mut wanted = Wanted {
        links: vec![BTreeMap::new(); 4],
        levels: BTreeMap::new(),
        needed: Vec::new(),
        left_out: 0,
    };
    for (number, goal) in goals.iter().enumerate() {
        for (todo, offset) in &goal.links {
            if *offset == 1.0 && !ones[number][*todo] {
                wanted.left_out += 1;
                continue;
            }
            let key = format!("g{number}<t{todo}");
            let share = if *offset == 0.0 || *offset == 1.0 {
                if *offset == 0.0 {
                    wanted.needed.push(key.clone());
                }
                wanted.levels.insert(key, level(0.97));
                (0.97 - goal.judged) / (1.0 - goal.judged)
            } else {
                1.0 - offset
            };
            let missed = match dues[*todo] {
                Due::Never => None,
                Due::Effects(missed) | Due::Function(missed) => Some(missed),
            };
            wanted.links[*todo].insert(format!("g{number}"), (share, missed));
        }
    }
    wanted
}
