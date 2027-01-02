//! The form of release 0.14.0, in which one event of a todo, an
//! `EffectsRevised`, says what the todo does to each goal. The module parses
//! that event and gives the level that the form read.
//!
//! Only [`super`] and the verb `migrate-costs` call it, for the store that
//! they move.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use prodrome_data::event::{Actor, TodoId};
use prodrome_data::fold::sole::{One, Only, Whole};
use prodrome_data::instant::{instant_of, Instant};
use prodrome_data::level::{Left, Level};
use prodrome_data::literal::codec::{Constructor, Literal};
use prodrome_data::literal::{Datetime, ProdromeError, Signature, Table, Value, Vocabulary};
use prodrome_data::schema::both::Listed;
use prodrome_data::schema::Schema;
use prodrome_fpl::fpl::{fulfillment, Env};
use prodrome_term::term::Closed;
use prodrome_todo::event::TodoEvent;
use prodrome_todo::payload::Payload;
use prodrome_todo::todo::TodoVocabulary;

/// An event of a todo in the form of release 0.14.0.
#[derive(Debug, Clone, PartialEq)]
pub enum Then<P> {
    /// An event that this release holds too.
    Todo(Box<TodoEvent<P>>),
    Effects(Box<EffectsRevised>),
}

/// What a todo does to each goal, from the instant of the event.
#[derive(Debug, Clone, PartialEq, Literal)]
#[literal(crate = prodrome_data)]
pub struct EffectsRevised {
    todo: TodoId,
    at: Datetime,
    actor: Actor,
    pub(super) effects: Effects,
    note: String,
}

#[derive(Debug, Clone, PartialEq, Literal)]
#[literal(crate = prodrome_data)]
pub(super) enum Effects {
    Open {
        moves: BTreeMap<TodoId, Move>,
    },
    Due {
        deadline: Datetime,
        moves: BTreeMap<TodoId, Outcome>,
    },
}

/// What a todo that is done does to one goal, with the probability that it
/// does so.
#[derive(Debug, Clone, Copy, PartialEq, Literal)]
#[literal(crate = prodrome_data)]
pub(super) struct Move {
    pub bound: Bound,
    pub likelihood: Left,
}

#[derive(Debug, Clone, Copy, PartialEq, Literal)]
#[literal(crate = prodrome_data)]
pub(super) enum Bound {
    /// The goal loses this share of what it lacks.
    Closes {
        share: Left,
    },
    AtLeast {
        level: Level,
    },
    /// A cost of the work: the goal has at most this level.
    AtMost {
        level: Level,
    },
}

/// What a todo with a deadline does to one goal: the move where it is done by
/// then, and the level that the goal has at most where it is not.
#[derive(Debug, Clone, Copy, PartialEq, Literal)]
#[literal(crate = prodrome_data)]
pub(super) struct Outcome {
    done: Move,
    missed: Level,
}

impl Effects {
    pub fn deadline(&self) -> Option<Instant> {
        match self {
            Effects::Open { .. } => None,
            Effects::Due { deadline, .. } => Some(instant_of(*deadline)),
        }
    }

    /// What the todo does to each goal once it is done.
    pub fn moves(&self) -> Vec<(&TodoId, Move)> {
        match self {
            Effects::Open { moves } => moves.iter().map(|(goal, done)| (goal, *done)).collect(),
            Effects::Due { moves, .. } => moves
                .iter()
                .map(|(goal, outcome)| (goal, outcome.done))
                .collect(),
        }
    }

    pub fn missed(&self, goal: &TodoId) -> Option<f64> {
        match self {
            Effects::Open { .. } => None,
            Effects::Due { moves, .. } => moves.get(goal).map(|outcome| outcome.missed.get()),
        }
    }
}

impl<P> Then<P> {
    pub(super) fn effects(&self) -> Option<&Effects> {
        match self {
            Then::Todo(_) => None,
            Then::Effects(revised) => Some(&revised.effects),
        }
    }
}

// --- the schema ---------------------------------------------------------------

/// The names that [`Then`] adds to those of the todo schema, in two tables:
/// the event, and the constructors that its fields nest.
const EVENTS: &[Constructor] = EffectsRevised::CONSTRUCTORS;
const NESTED: [&[Constructor]; 4] = [
    Effects::CONSTRUCTORS,
    Move::CONSTRUCTORS,
    Bound::CONSTRUCTORS,
    Outcome::CONSTRUCTORS,
];

/// The names that [`Then`] parses.
#[derive(Debug, Clone)]
pub struct ThenVocabulary<P>(TodoVocabulary<P>);

impl<P: Payload> Default for ThenVocabulary<P> {
    fn default() -> ThenVocabulary<P> {
        ThenVocabulary(TodoVocabulary::default())
    }
}

impl<P: Payload> Vocabulary for ThenVocabulary<P> {
    fn signature(&self, name: &str) -> Option<Signature<'_>> {
        std::iter::once(EVENTS)
            .chain(NESTED)
            .find_map(|table| Table(table).find(name))
            .or_else(|| self.0.signature(name))
    }
}

impl<P: Payload> Listed for ThenVocabulary<P> {
    fn events(&self) -> Vec<&str> {
        let old = EVENTS.iter().map(|(name, _)| *name);
        self.0.events().into_iter().chain(old).collect()
    }

    fn nested(&self) -> Vec<&str> {
        let old = NESTED.into_iter().flatten().map(|(name, _)| *name);
        self.0.nested().into_iter().chain(old).collect()
    }
}

/// The one register of an entity is its effects. The registers of the events
/// that this release holds are read from the moved history.
impl<P: Payload> Schema for Then<P> {
    type Vocabulary = ThenVocabulary<P>;
    type Key = TodoId;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<Then<P>>>;

    fn registers(_: &ThenVocabulary<P>) -> Vec<Only> {
        vec![Only]
    }

    fn to_value(&self) -> Value {
        match self {
            Then::Todo(event) => event.to_value(),
            Then::Effects(effects) => effects.to_value(),
        }
    }

    fn from_value(vocabulary: &ThenVocabulary<P>, value: Value) -> Result<Self, ProdromeError> {
        match &value {
            Value::Call(call) if EVENTS.iter().any(|(name, _)| *name == call.name) => Ok(
                Then::Effects(Box::new(<EffectsRevised as Literal>::from_value(value)?)),
            ),
            _ => Ok(Then::Todo(Box::new(Schema::from_value(
                &vocabulary.0,
                value,
            )?))),
        }
    }

    fn key(&self) -> &TodoId {
        match self {
            Then::Todo(event) => event.key(),
            Then::Effects(effects) => &effects.todo,
        }
    }

    fn at(&self) -> Datetime {
        match self {
            Then::Todo(event) => event.at(),
            Then::Effects(effects) => effects.at,
        }
    }

    fn actor(&self) -> &Actor {
        match self {
            Then::Todo(event) => event.actor(),
            Then::Effects(effects) => &effects.actor,
        }
    }

    fn writes(&self) -> impl Iterator<Item = Only> {
        match self {
            Then::Todo(_) => None,
            Then::Effects(_) => Some(Only),
        }
        .into_iter()
    }

    fn asks(&self) -> bool {
        match self {
            Then::Todo(event) => event.asks(),
            Then::Effects(_) => true,
        }
    }
}

// --- the level ----------------------------------------------------------------

/// How the todo of some effects stands at the instant of the move.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Stands {
    /// Not done: the todo is open, or it was cancelled after its deadline.
    Undone,
    Done(Instant),
    /// Open, with a rhythm: the term says how much of the todo is fulfilled.
    Recurs(Closed),
}

/// What an account takes of one todo.
#[derive(Debug, Clone, Copy)]
pub(super) enum What<'a> {
    /// Each todo as it stands.
    Stands,
    /// The todo is done by now and by its deadline.
    Done(&'a TodoId),
    /// Nobody cares for the todo, which recurs.
    Never(&'a TodoId),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Mover {
    pub todo: TodoId,
    pub effects: Effects,
    pub stands: Stands,
}

/// What the old level of one goal starts from: the reading of its own
/// function, and the instant at which somebody wrote that function.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Own {
    pub reading: Option<f64>,
    pub judged: Instant,
}

/// The old level of a goal, from its own reading through each todo that moved
/// it.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Account {
    pub from: Option<f64>,
    pub steps: Vec<(TodoId, Option<f64>)>,
}

impl Account {
    pub fn level(&self) -> Option<f64> {
        self.steps.last().map_or(self.from, |(_, level)| *level)
    }
}

/// What an event does to the level of a goal. The order of the variants is the
/// order of the events of one instant.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
enum Change {
    AtLeast(f64),
    /// What the goal lacks is multiplied by the factor.
    Times(f64),
    AtMost(f64),
    Missed(f64),
}

impl Change {
    /// A level that is `∅` counts as 0 for a floor and for a factor, becomes
    /// the number of a cost, and stays `∅` for a missed deadline.
    fn apply(self, before: Option<f64>) -> Option<f64> {
        let from = before.unwrap_or(0.0);
        match self {
            Change::AtLeast(level) => Some(from.max(level)),
            Change::Times(factor) => {
                let level = 1.0 - (1.0 - from) * factor;
                Some(if factor <= 1.0 {
                    level.max(from)
                } else {
                    level.min(from).max(0.0)
                })
            }
            Change::AtMost(most) => Some(before.map_or(most, |level| level.min(most))),
            Change::Missed(missed) => before.map(|level| level.min(missed)),
        }
    }
}

/// The instant of a reading in the old form, and what its store knows then.
#[derive(Debug, Clone, Copy)]
pub(super) struct Clock<'a> {
    pub now: Instant,
    pub env: &'a Env,
}

impl Clock<'_> {
    /// The level of the goal `goal`.
    pub fn account(&self, goal: &TodoId, own: Own, movers: &[Mover], what: What<'_>) -> Account {
        let mut events = Vec::new();
        let mut factors = Vec::new();
        for mover in movers {
            let moves = mover.effects.moves();
            let Some((_, Move { bound, .. })) = moves.into_iter().find(|(moved, _)| *moved == goal)
            else {
                continue;
            };
            let event = self.event(goal, own, mover, bound, what);
            events.extend(event.map(|event| (event, &mover.todo)));
            if let (Bound::Closes { share }, Stands::Recurs(term)) = (bound, &mover.stands) {
                let counted = fulfillment(term, own.judged, self.env).unwrap_or(0.0);
                let fulfilled = match what {
                    What::Done(todo) if *todo == mover.todo => Some(1.0),
                    What::Never(todo) if *todo == mover.todo => Some(0.0),
                    What::Stands | What::Done(_) | What::Never(_) => {
                        fulfillment(term, self.now, self.env)
                    }
                };
                let factor = fulfilled.map(|fulfilled| factor(share, counted, fulfilled));
                factors.extend(factor.map(|factor| (factor, &mover.todo)));
            }
        }
        events.sort_by(|(a, _), (b, _)| a.partial_cmp(b).unwrap_or(Ordering::Equal));
        let mut level = own.reading;
        let mut steps = Vec::new();
        for ((_, change), todo) in events {
            let next = change.apply(level);
            if next != level {
                steps.push((todo.clone(), next));
            }
            level = next;
        }
        let happened = level;
        let mut product = 1.0;
        for (factor, todo) in factors.into_iter().filter(|(factor, _)| *factor != 1.0) {
            product *= factor;
            let next = Change::Times(product).apply(happened);
            if next != level {
                steps.push((todo.clone(), next));
            }
            level = next;
        }
        Account {
            from: own.reading,
            steps,
        }
    }

    /// What `mover` did to the goal by now.
    fn event(
        &self,
        goal: &TodoId,
        own: Own,
        mover: &Mover,
        bound: Bound,
        what: What<'_>,
    ) -> Option<(Instant, Change)> {
        let change = match (bound, &mover.stands) {
            (Bound::Closes { .. }, Stands::Recurs(_)) => None,
            (Bound::Closes { share }, Stands::Undone | Stands::Done(_)) => {
                Some(Change::Times(factor(share, 0.0, 1.0)))
            }
            (Bound::AtLeast { level }, _) => Some(Change::AtLeast(level.get())),
            (Bound::AtMost { level }, _) => Some(Change::AtMost(level.get())),
        };
        let deadline = mover.effects.deadline();
        if matches!(what, What::Done(todo) if *todo == mover.todo) {
            let done = deadline.map_or(self.now, |deadline| deadline.min(self.now));
            return change.map(|change| (done, change));
        }
        if let Stands::Done(at) = mover.stands {
            if deadline.is_none_or(|deadline| at <= deadline) {
                let counts = own.judged < at && at <= self.now;
                return change.filter(|_| counts).map(|change| (at, change));
            }
        }
        let (deadline, missed) = (deadline?, mover.effects.missed(goal)?);
        (own.judged < deadline && deadline < self.now).then_some((deadline, Change::Missed(missed)))
    }
}

/// The factor by which a todo that closes `share` of what a goal lacks changes
/// what it lacks, where `counted` of the todo was fulfilled when somebody wrote
/// the level of the goal, and `fulfilled` of it is so now.
fn factor(share: Left, counted: f64, fulfilled: f64) -> f64 {
    let lacked = 1.0 - share.get() * counted;
    if lacked > 0.0 {
        (1.0 - share.get() * fulfilled) / lacked
    } else {
        1.0
    }
}
