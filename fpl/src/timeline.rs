//! The level of a situation as a fold over the time since its judgment
//! (SPEC §7.6).
//!
//! The level starts from the reading of the course of the situation. Each
//! event after the judgment changes the level. A gain that is done multiplies
//! the shortfall by the factor of its link. A cost that is done, and a
//! deadline that passes undone, take the level down to a number. A link says
//! a level about the instant at which it is stated, so its factor comes from
//! the level that the fold has at that instant.

use prodrome_data::moves::{Bound, Move};

use crate::action::{Action, Fulfillment};
use crate::extreme::lesser;
use crate::fpl::{Env, Instant};
use crate::plan::{Key, Objective};
use crate::shortfall::{level, Link};

/// What an action does once. The order is the order of the events of one
/// instant: a cost caps the gains of its instant, and a deadline passes after
/// its instant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Event {
    Raises,
    Lowers,
    Misses,
}

/// A step of the fold over the history. A statement speaks about the level
/// before the events of its instant, so it comes first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Step {
    States,
    Happens(Event),
}

/// What an event does to the level.
#[derive(Debug, Clone, Copy)]
enum Change {
    /// The shortfall is multiplied by the factor.
    Times(f64),
    /// The level becomes at most the number.
    AtMost(f64),
}

impl Change {
    /// The level after the change. A level that is `∅` counts as 0 for a
    /// factor, and becomes the number of a change that is `AtMost`.
    fn apply(self, before: Option<f64>) -> Option<f64> {
        match self {
            Change::Times(factor) => Some(level(before.unwrap_or(0.0), factor)),
            Change::AtMost(most) => lesser(before, Some(most)),
        }
    }
}

/// What an action gives to the level from now on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Gift {
    event: Option<(Instant, Event, Change)>,
    /// The factor of an action that recurs. It is a state at the instant of
    /// the reading and no event, so it applies last.
    state: Option<f64>,
}

impl Gift {
    /// The gift with the expected factor where the action gives the factor of
    /// `done` with the probability `share`, and the factor of `self`
    /// otherwise. An event of `self` stays, and a cost of `done` is no factor.
    pub fn mixed(self, done: Gift, share: f64) -> Gift {
        let mix = |from: f64, to: f64| from + share * (to - from);
        Gift {
            event: match (self.event, done.event) {
                (None, Some((instant, event, Change::Times(factor)))) => {
                    Some((instant, event, Change::Times(mix(1.0, factor))))
                }
                (idle, _) => idle,
            },
            state: match (self.state, done.state) {
                (None, None) => None,
                (from, to) => Some(mix(from.unwrap_or(1.0), to.unwrap_or(1.0))),
            },
        }
    }
}

/// An action that moves the situation.
pub(crate) struct Mover<'o> {
    pub key: &'o Key,
    pub done: Move,
    action: &'o Action,
    /// The deadline of the action and the missed level of the situation.
    missed: Option<(Instant, f64)>,
    fulfillment: &'o Fulfillment,
    /// The environment of the prodrome of the action.
    env: &'o Env,
    /// The link of a gain that is stated and that has an effect.
    link: Option<Link>,
}

impl Mover<'_> {
    /// The factor at `at` of an action that recurs and is done at `done`. The
    /// factor 1 is no factor.
    fn state(&self, at: Instant, done: Option<Instant>) -> Option<f64> {
        match self.fulfillment {
            Fulfillment::Once | Fulfillment::Done { .. } => None,
            Fulfillment::Recurring { .. } => {
                let factor = self.link?.factor(self.fulfillment.at(at, done, self.env)?);
                (factor != 1.0).then_some(factor)
            }
        }
    }

    /// What `event` does to the level. A gain whose link has no effect does
    /// nothing.
    fn change(&self, event: Event) -> Option<Change> {
        match event {
            Event::Raises => Some(Change::Times(self.link?.factor(1.0))),
            Event::Lowers => {
                let (Bound::AtLeast { level } | Bound::AtMost { level }) = self.done.bound;
                Some(Change::AtMost(level.get()))
            }
            Event::Misses => self.missed.map(|(_, level)| Change::AtMost(level)),
        }
    }
}

/// The level of one situation at one instant, as a function of the days on
/// which a plan does the actions.
pub(crate) struct Timeline<'o> {
    now: Instant,
    at: Instant,
    judged: Option<Instant>,
    /// The level at `at` where nothing happens from now on, without the
    /// factors of the actions that recur.
    past: Option<f64>,
    /// The actions that move the situation, in the order of their keys.
    movers: Vec<Mover<'o>>,
}

impl<'o> Timeline<'o> {
    /// The timeline of `situation` at `at`, `None` where `situation` is not
    /// one of the situations of `objective`. It folds the history before now.
    pub fn new(objective: &'o Objective<'o>, situation: &Key, at: Instant) -> Option<Self> {
        let course = objective.situations.get(situation)?;
        let anchors = objective.anchors;
        let mut timeline = Timeline {
            now: objective.now,
            at,
            judged: anchors.judged.get(situation).copied(),
            past: course.answer(at, objective.env_of(situation)).reading(),
            movers: objective
                .actions
                .moving(situation)
                .map(|(key, action, done)| Mover {
                    key,
                    done,
                    action,
                    missed: action.missed_level(situation),
                    fulfillment: anchors.fulfillment(key, situation),
                    env: objective.env_of(key),
                    link: None,
                })
                .collect(),
        };
        // `None` sorts before each instant.
        let mut steps: Vec<(Option<Instant>, Step, usize)> = Vec::new();
        for (index, mover) in timeline.movers.iter().enumerate() {
            let stated = anchors.statement(mover.key, situation);
            if stated.is_none_or(|stated| stated <= at) {
                steps.push((stated, Step::States, index));
            }
            if let Some((instant, event)) = timeline.event(mover, None) {
                if instant < timeline.now {
                    steps.push((Some(instant), Step::Happens(event), index));
                }
            }
        }
        steps.sort_unstable();
        for (instant, step, index) in steps {
            match step {
                Step::States => timeline.movers[index].link = timeline.link(index, instant),
                Step::Happens(event) => {
                    if let Some(change) = timeline.movers[index].change(event) {
                        timeline.past = change.apply(timeline.past);
                    }
                }
            }
        }
        Some(timeline)
    }

    /// The link of the mover `index` that is stated at `stated`, where the
    /// fold is at that instant: the level that it says, against the level that
    /// the situation has then. A cost has no link.
    fn link(&self, index: usize, stated: Option<Instant>) -> Option<Link> {
        let mover = &self.movers[index];
        match mover.done.bound {
            Bound::AtMost { .. } => None,
            Bound::AtLeast { level } => {
                let (before, phi) = match stated {
                    None => (self.past, 0.0),
                    Some(stated) => (
                        times(self.past, self.movers.iter().map(|m| m.state(stated, None))),
                        mover.fulfillment.at(stated, None, mover.env)?,
                    ),
                };
                Link::new(before.unwrap_or(0.0), level.get(), phi)
            }
        }
    }

    /// What `mover` does once by `at`, and when, where a plan does it `day`
    /// days after now. What the history holds counts only after the judgment.
    fn event(&self, mover: &Mover, day: Option<u32>) -> Option<(Instant, Event)> {
        let since = |instant: Instant| self.judged.is_none_or(|judged| judged < instant);
        let Some(done) = mover.action.done_at(mover.fulfillment, self.now, day) else {
            let (deadline, _) = mover.missed?;
            return (since(deadline) && deadline < self.at).then_some((deadline, Event::Misses));
        };
        let counts = match mover.fulfillment {
            Fulfillment::Done { .. } => since(done),
            Fulfillment::Once | Fulfillment::Recurring { .. } => true,
        };
        let event = match (mover.done.bound, mover.fulfillment) {
            (Bound::AtMost { .. }, _) => Event::Lowers,
            (Bound::AtLeast { .. }, Fulfillment::Once | Fulfillment::Done { .. }) => Event::Raises,
            (Bound::AtLeast { .. }, Fulfillment::Recurring { .. }) => return None,
        };
        (counts && done <= self.at).then_some((done, event))
    }

    /// What `mover` gives from now on, where a plan does it `day` days after
    /// now.
    pub fn gift(&self, mover: &Mover, day: Option<u32>) -> Gift {
        let done = mover.action.done_at(mover.fulfillment, self.now, day);
        Gift {
            event: self
                .event(mover, day)
                .filter(|(instant, _)| *instant >= self.now)
                .and_then(|(instant, event)| Some((instant, event, mover.change(event)?))),
            state: mover.state(self.at, done),
        }
    }

    /// The level where each action gives the gift that `gift` says: the events
    /// in the order of time, and then the factors of the actions that recur.
    pub fn level(&self, gift: impl Fn(&Mover<'o>) -> Gift) -> Option<f64> {
        let gifts: Vec<Gift> = self.movers.iter().map(gift).collect();
        let mut events: Vec<_> = gifts.iter().filter_map(|gift| gift.event).collect();
        events.sort_by_key(|(instant, event, _)| (*instant, *event));
        let level = events
            .into_iter()
            .fold(self.past, |level, (_, _, change)| change.apply(level));
        times(level, gifts.iter().map(|gift| gift.state))
    }
}

/// The level `before` with its shortfall multiplied by each of `factors`.
fn times(before: Option<f64>, factors: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    match factors.flatten().reduce(|a, b| a * b) {
        None => before,
        Some(factor) => Change::Times(factor).apply(before),
    }
}
