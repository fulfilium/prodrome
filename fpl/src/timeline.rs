//! The level of a situation as a fold over the time since its judgment
//! (SPEC §7.6).
//!
//! The level starts from the reading of the course of the situation. Each
//! event after the judgment is a map on the shortfall, `1 − level`. A share
//! multiplies it, a floor caps it, and a cost or a deadline that passes undone
//! raises it to a number. No map depends on the instant at which somebody
//! wrote a link.

use std::cmp::Ordering;

use prodrome_data::moves::{Bound, Move};

use crate::action::{Action, Fulfillment};
use crate::extreme::lesser;
use crate::fpl::{Env, Instant};
use crate::plan::{Key, Objective};
use crate::shortfall::{factor, level};

/// What an event does to the level. The order of the variants is the order of
/// the events of one instant: a floor holds before a share closes its part of
/// what remains, and a cost or a missed deadline caps the result. The floors
/// of one instant apply from the lowest, so the levels that they expect are
/// exact ([`Gift::mixed`]).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
enum Change {
    /// The level becomes at least `level` with the probability `likelihood`:
    /// the change gives the expected level.
    AtLeast { level: f64, likelihood: f64 },
    /// The shortfall is multiplied by the factor.
    Times(f64),
    /// The level becomes at most the number.
    AtMost(f64),
}

impl Change {
    /// The level after the change. A level that is `∅` counts as 0 for a floor
    /// and for a factor, and becomes the number of a change that is `AtMost`.
    fn apply(self, before: Option<f64>) -> Option<f64> {
        let from = before.unwrap_or(0.0);
        match self {
            Change::AtLeast { level, .. } if level <= from => Some(from),
            Change::AtLeast { level, likelihood } => {
                Some((1.0 - likelihood) * from + likelihood * level)
            }
            Change::Times(factor) => Some(level(from, factor)),
            Change::AtMost(most) => lesser(before, Some(most)),
        }
    }
}

/// An event of the history or of a plan.
type Event = (Instant, Change);

/// The level after `events` from the level `before`, in the order of time.
fn after(before: Option<f64>, mut events: Vec<Event>) -> Option<f64> {
    // Each number of a change is finite, so each two events have an order.
    events.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    events
        .into_iter()
        .fold(before, |level, (_, change)| change.apply(level))
}

/// What an action gives to the level from now on.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Gift {
    event: Option<Event>,
    /// The factor of an action that recurs. It is a state at the instant of
    /// the reading and no event, so it applies last.
    state: Option<f64>,
}

impl Gift {
    /// The gift that is expected where the action gives the gain of `done`
    /// with the probability `likelihood`, and the gift of `self` otherwise. An
    /// event of `self` stays, and a cost of `done` is no gain.
    pub fn mixed(self, done: Gift, likelihood: f64) -> Gift {
        let mix = |from: f64, to: f64| from + likelihood * (to - from);
        let gain = |change| match change {
            Change::AtLeast { level, .. } => Some(Change::AtLeast { level, likelihood }),
            Change::Times(factor) => Some(Change::Times(mix(1.0, factor))),
            Change::AtMost(_) => None,
        };
        Gift {
            event: self.event.or_else(|| {
                done.event
                    .and_then(|(at, change)| Some((at, gain(change)?)))
            }),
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
    /// How much of the action the judgment of the situation counts.
    phi: f64,
}

impl Mover<'_> {
    /// The factor at `at` of a link whose action recurs and is done at `done`.
    /// The factor 1 is no factor.
    fn state(&self, at: Instant, done: Option<Instant>) -> Option<f64> {
        match (self.done.bound, self.fulfillment) {
            (Bound::Closes { share }, Fulfillment::Recurring { .. }) => {
                let factor = factor(
                    share.get(),
                    self.phi,
                    self.fulfillment.at(at, done, self.env)?,
                );
                (factor != 1.0).then_some(factor)
            }
            (Bound::Closes { .. }, Fulfillment::Once | Fulfillment::Done { .. })
            | (Bound::AtLeast { .. } | Bound::AtMost { .. }, _) => None,
        }
    }

    /// What the action does to the level at the instant at which it is done. A
    /// link whose action recurs has no event, because it is a state.
    fn change(&self) -> Option<Change> {
        match (self.done.bound, self.fulfillment) {
            (Bound::Closes { .. }, Fulfillment::Recurring { .. }) => None,
            (Bound::Closes { share }, Fulfillment::Once | Fulfillment::Done { .. }) => {
                Some(Change::Times(factor(share.get(), self.phi, 1.0)))
            }
            (Bound::AtLeast { level }, _) => Some(Change::AtLeast {
                level: level.get(),
                likelihood: 1.0,
            }),
            (Bound::AtMost { level }, _) => Some(Change::AtMost(level.get())),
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
                .map(|(key, action, done)| {
                    let env = objective.env_of(key);
                    Mover {
                        key,
                        done,
                        action,
                        missed: action.missed_level(situation),
                        fulfillment: anchors.fulfillment(key, situation),
                        env,
                        phi: anchors.counted(key, situation, env),
                    }
                })
                .collect(),
        };
        let history = timeline
            .movers
            .iter()
            .filter_map(|mover| timeline.event(mover, None))
            .filter(|(instant, _)| *instant < timeline.now)
            .collect();
        timeline.past = after(timeline.past, history);
        Some(timeline)
    }

    /// What `mover` does once by `at`, and when, where a plan does it `day`
    /// days after now. What the history holds counts only after the judgment.
    fn event(&self, mover: &Mover, day: Option<u32>) -> Option<Event> {
        let since = |instant: Instant| self.judged.is_none_or(|judged| judged < instant);
        let Some(done) = mover.action.done_at(mover.fulfillment, self.now, day) else {
            let (deadline, missed) = mover.missed?;
            return (since(deadline) && deadline < self.at)
                .then_some((deadline, Change::AtMost(missed)));
        };
        let counts = match mover.fulfillment {
            Fulfillment::Done { .. } => since(done),
            Fulfillment::Once | Fulfillment::Recurring { .. } => true,
        };
        let change = mover.change()?;
        (counts && done <= self.at).then_some((done, change))
    }

    /// What `mover` gives from now on, where a plan does it `day` days after
    /// now.
    pub fn gift(&self, mover: &Mover, day: Option<u32>) -> Gift {
        let done = mover.action.done_at(mover.fulfillment, self.now, day);
        Gift {
            event: self
                .event(mover, day)
                .filter(|(instant, _)| *instant >= self.now),
            state: mover.state(self.at, done),
        }
    }

    /// The shortfall at `at` where no plan does an action, before the cut at
    /// the level 0. A situation without a reading has the shortfall 1.
    pub fn shortfall(&self) -> f64 {
        let gifts: Vec<Gift> = self.movers.iter().map(|m| self.gift(m, None)).collect();
        (1.0 - self.past.unwrap_or(0.0)) * recurring(&gifts).unwrap_or(1.0)
    }

    /// The level where each action gives the gift that `gift` says: the events
    /// in the order of time, and then the factors of the actions that recur.
    pub fn level(&self, gift: impl Fn(&Mover<'o>) -> Gift) -> Option<f64> {
        let gifts: Vec<Gift> = self.movers.iter().map(gift).collect();
        let level = after(
            self.past,
            gifts.iter().filter_map(|gift| gift.event).collect(),
        );
        match recurring(&gifts) {
            None => level,
            Some(factor) => Change::Times(factor).apply(level),
        }
    }
}

/// The product of the factors of the actions of `gifts` that recur, where one
/// of them does.
fn recurring(gifts: &[Gift]) -> Option<f64> {
    gifts
        .iter()
        .filter_map(|gift| gift.state)
        .reduce(|a, b| a * b)
}
