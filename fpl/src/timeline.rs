//! The level of a situation as a fold over the time since its judgment
//! (SPEC §7.6).
//!
//! The level starts from the reading of the course of the situation. Each
//! event after the judgment is a map on the shortfall, `1 − level`. A share
//! multiplies it, a floor caps it, and a cost or a deadline that passes undone
//! raises it to a number. No map depends on the instant at which somebody
//! wrote a link.

use std::cmp::Ordering;

use chrono::Duration;

use prodrome_data::moves::{Bound, Move};

use crate::action::{Action, Fulfillment};
use crate::extreme::lesser;
use crate::fpl::{advance, Closed, Env, Instant};
use crate::plan::Plan;
use crate::plan::{Key, Objective};
use crate::shortfall::{factor, level};

/// What an event does to the level. The order of the variants is the order of
/// the events of one instant: a floor holds before a share closes its part of
/// what remains, a cost caps the result, and a missed deadline comes last,
/// because a deadline passes right after its instant. The floors
/// of one instant apply from the lowest, so the levels that they expect are
/// exact ([`Gift::mixed`]).
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub(crate) enum Change {
    /// The level becomes at least `level` with the probability `likelihood`:
    /// the change gives the expected level.
    AtLeast { level: f64, likelihood: f64 },
    /// The shortfall is multiplied by the factor.
    Times(f64),
    /// The level becomes at most the number: a cost that is done.
    AtMost(f64),
    /// The level becomes at most the number, and a level that is `∅` stays
    /// `∅`: a deadline that passes with its action not done.
    Missed(f64),
}

impl Change {
    /// The level after the change. A level that is `∅` counts as 0 for a floor
    /// and for a factor, becomes the number of a cost, and stays `∅` for a
    /// missed deadline, so no miss raises a level.
    fn apply(self, before: Option<f64>) -> Option<f64> {
        let from = before.unwrap_or(0.0);
        match self {
            Change::AtLeast { level, .. } if level <= from => Some(from),
            Change::AtLeast { level, likelihood } => {
                Some((1.0 - likelihood) * from + likelihood * level)
            }
            Change::Times(factor) => Some(level(from, factor)),
            Change::AtMost(most) => lesser(before, Some(most)),
            Change::Missed(missed) => before.map(|level| level.min(missed)),
        }
    }

    /// The level at which the change bends, as a function of the level before
    /// it: between two bends it is a line. The likelihood of a floor that a
    /// mover gives is 1.
    fn bend(self) -> Option<f64> {
        match self {
            Change::AtLeast { level, .. } | Change::AtMost(level) | Change::Missed(level) => {
                Some(level)
            }
            // A share that opens what remains reaches 0 at `1 - 1/k`.
            Change::Times(factor) => (factor > 1.0).then(|| 1.0 - 1.0 / factor),
        }
    }

    /// The level before the change that gives `after` where the change is not
    /// constant.
    fn pull(self, after: f64) -> Option<f64> {
        match self {
            Change::AtLeast { level, .. } => (after > level).then_some(after),
            Change::AtMost(most) | Change::Missed(most) => (after < most).then_some(after),
            Change::Times(factor) => (factor > 0.0).then(|| 1.0 - (1.0 - after) / factor),
        }
    }
}

/// An event of the history or of a plan.
pub(crate) type Event = (Instant, Change);

/// The order of time, and of the changes of one instant. Events that are equal
/// keep the order in which they are given.
fn in_order<T>(events: &mut [(Event, T)]) {
    // Each number of a change is finite, so each two events have an order.
    events.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(Ordering::Equal));
}

/// The one fold of the level. It starts from `before` and applies `events` in
/// the order of time. It then applies `states`, the factors of the actions that
/// recur, to the result as one product. `see` gets the tag of each item and the
/// level after it, and the last of those levels is the result.
fn after<T>(
    before: Option<f64>,
    mut events: Vec<(Event, T)>,
    states: impl Iterator<Item = (f64, T)>,
    mut see: impl FnMut(T, Option<f64>),
) -> Option<f64> {
    in_order(&mut events);
    let once = events
        .into_iter()
        .fold(before, |level, ((_, change), tag)| {
            let level = change.apply(level);
            see(tag, level);
            level
        });
    let mut product = 1.0;
    states.fold(once, |_, (factor, tag)| {
        product *= factor;
        let level = Change::Times(product).apply(once);
        see(tag, level);
        level
    })
}

/// How the level of a situation came about: the reading of its course, and then
/// each step that changed the level, in the order of [`Objective::level`]. `K`
/// names the action of a step.
#[derive(Debug, Clone, PartialEq)]
pub struct Account<K> {
    /// The instant of the latest judgment ([`Anchors`](crate::plan::Anchors)).
    pub judged: Option<Instant>,
    /// The reading of the course at the instant of the account. It is not the
    /// reading at the judgment: a function that falls has moved since then.
    /// The steps start from this reading.
    pub from: Option<f64>,
    pub steps: Vec<Happened<K>>,
}

/// One change of the level.
#[derive(Debug, Clone, PartialEq)]
pub struct Happened<K> {
    /// The action that changed the level.
    pub by: K,
    pub cause: Cause,
    /// The level after the step.
    pub level: Option<f64>,
}

/// What made a step of an [`Account`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// The action was done at the instant.
    Done(Instant),
    /// The deadline passed at the instant, and the action was not done.
    Missed(Instant),
    /// The action recurs: its factor is a state at the instant of the account.
    Recurs,
}

impl<K> Account<K> {
    /// The level that the account explains.
    #[must_use]
    pub fn level(&self) -> Option<f64> {
        self.steps.last().map_or(self.from, |step| step.level)
    }

    /// The account with each action named by `name`. No step is left out.
    ///
    /// # Errors
    ///
    /// The first refusal of `name`.
    pub fn try_map<L, E>(self, mut name: impl FnMut(K) -> Result<L, E>) -> Result<Account<L>, E> {
        let steps = self.steps.into_iter().map(|step| {
            Ok(Happened {
                by: name(step.by)?,
                cause: step.cause,
                level: step.level,
            })
        });
        Ok(Account {
            judged: self.judged,
            from: self.from,
            steps: steps.collect::<Result<_, E>>()?,
        })
    }
}

/// An event of the action `by`, its cause, and the first instant at which the
/// level counts it: the instant of the event, or the instant after a deadline
/// that passes.
pub(crate) struct Happening<'o> {
    pub event: Event,
    pub from: Instant,
    cause: Cause,
    by: &'o Key,
}

impl Happening<'_> {
    pub fn instant(&self) -> Instant {
        self.event.0
    }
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
            Change::AtMost(_) | Change::Missed(_) => None,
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
    /// The reading of the course at `at`.
    course: Option<f64>,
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
            course: course.answer(at, objective.env_of(situation)).reading(),
            past: None,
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
            .map(|event| (event, ()))
            .collect();
        timeline.past = after(timeline.course, history, std::iter::empty(), |(), _| {});
        Some(timeline)
    }

    /// What `mover` does once, where a plan does it `day` days after now.
    /// What the history holds counts only after the judgment.
    fn happening(&self, mover: &Mover<'o>, day: Option<u32>) -> Option<Happening<'o>> {
        let since = |instant: Instant| self.judged.is_none_or(|judged| judged < instant);
        let Some(done) = mover.action.done_at(mover.fulfillment, self.now, day) else {
            let (deadline, missed) = mover.missed?;
            return since(deadline).then(|| Happening {
                event: (deadline, Change::Missed(missed)),
                // The deadline passes: the level counts it after the deadline.
                from: advance(deadline, Duration::microseconds(1)),
                cause: Cause::Missed(deadline),
                by: mover.key,
            });
        };
        let counts = match mover.fulfillment {
            Fulfillment::Done { .. } => since(done),
            Fulfillment::Once | Fulfillment::Recurring { .. } => true,
        };
        let change = mover.change()?;
        counts.then_some(Happening {
            event: (done, change),
            from: done,
            cause: Cause::Done(done),
            by: mover.key,
        })
    }

    /// What `mover` has done once by `at`, where a plan does it `day` days
    /// after now.
    fn counted(&self, mover: &Mover<'o>, day: Option<u32>) -> Option<Happening<'o>> {
        self.happening(mover, day)
            .filter(|happening| happening.from <= self.at)
    }

    /// What `mover` does once by `at`, and when, where a plan does it `day`
    /// days after now.
    fn event(&self, mover: &Mover<'o>, day: Option<u32>) -> Option<Event> {
        self.counted(mover, day).map(|happening| happening.event)
    }

    /// The factor of `mover` at `at` where its action recurs, and a plan does
    /// it `day` days after now.
    fn factor_of(&self, mover: &Mover, day: Option<u32>) -> Option<f64> {
        let done = mover.action.done_at(mover.fulfillment, self.now, day);
        mover.state(self.at, done)
    }

    /// What each action that moves the situation does once under `plan`, at
    /// any instant.
    pub fn happenings<'s>(&'s self, plan: &'s Plan) -> impl Iterator<Item = Happening<'o>> + 's {
        self.movers
            .iter()
            .filter_map(|mover| self.happening(mover, plan.get(mover.key).copied()))
    }

    /// The actions that recur and close a share, whose factor is a state of
    /// the level: the term of each, and the instant at which `plan` does it.
    pub fn recurrences<'s>(
        &'s self,
        plan: &'s Plan,
    ) -> impl Iterator<Item = (&'o Closed, Option<Instant>)> + 's {
        self.movers
            .iter()
            .filter_map(|mover| match (mover.done.bound, mover.fulfillment) {
                (Bound::Closes { .. }, Fulfillment::Recurring { term, .. }) => {
                    let day = plan.get(mover.key).copied();
                    let done = mover.action.done_at(mover.fulfillment, self.now, day);
                    Some((term, done))
                }
                (Bound::Closes { .. }, Fulfillment::Once | Fulfillment::Done { .. })
                | (Bound::AtLeast { .. } | Bound::AtMost { .. }, _) => None,
            })
    }

    /// The readings of the course at which the level at `at` under `plan`
    /// bends, as a function of that reading: the bends of each change that the
    /// level counts, taken back through the changes before it.
    pub fn bends(&self, plan: &Plan) -> Vec<f64> {
        let mut events: Vec<(Event, ())> = self
            .movers
            .iter()
            .filter_map(|mover| self.event(mover, plan.get(mover.key).copied()))
            .map(|event| (event, ()))
            .collect();
        in_order(&mut events);
        events
            .iter()
            .rev()
            .fold(Vec::new(), |bends, ((_, change), ())| {
                bends
                    .into_iter()
                    .filter_map(|bend| change.pull(bend))
                    .chain(change.bend())
                    .collect()
            })
    }

    /// What `mover` gives from now on, where a plan does it `day` days after
    /// now.
    pub fn gift(&self, mover: &Mover<'o>, day: Option<u32>) -> Gift {
        Gift {
            event: self
                .event(mover, day)
                .filter(|(instant, _)| *instant >= self.now),
            state: self.factor_of(mover, day),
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
        let events = gifts.iter().filter_map(|gift| gift.event);
        after(
            self.past,
            events.map(|event| (event, ())).collect(),
            gifts.iter().filter_map(|gift| Some((gift.state?, ()))),
            |(), _| {},
        )
    }

    /// The account of the level at `at` where no plan does an action. It folds
    /// the events of the history and the later ones in one pass.
    pub fn account(&self) -> Account<Key> {
        let events = self
            .movers
            .iter()
            .filter_map(|mover| self.counted(mover, None))
            .map(|happening| (happening.event, (happening.by, happening.cause)))
            .collect();
        let states = self.movers.iter().filter_map(|mover| {
            let factor = self.factor_of(mover, None)?;
            Some((factor, (mover.key, Cause::Recurs)))
        });
        let mut level = self.course;
        let mut steps = Vec::new();
        after(self.course, events, states, |(by, cause), next| {
            if next != level {
                level = next;
                steps.push(Happened {
                    by: by.clone(),
                    cause,
                    level,
                });
            }
        });
        Account {
            judged: self.judged,
            from: self.course,
            steps,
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
