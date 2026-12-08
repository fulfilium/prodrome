//! A todo as a plan reads it (`docs/design-plan-value.md`, section 2): a
//! todo is done, or it has a course. A course is a function from an instant
//! to a reading that is marked ongoing or missed.

use prodrome_term::term::Closed;

use crate::fpl::{fulfillment, Env, Instant};

/// The state of a todo, as a plan reads it.
#[derive(Debug, Clone, PartialEq)]
pub enum Todo {
    /// The todo is done. The state carries no instant: the history of
    /// events records when the todo was done.
    Done,
    /// The todo is not done, and it reads its course.
    Live(Course),
}

/// What a course answers at an instant: the fulfillment of its term, `None`
/// for `∅`, marked ongoing or missed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    Ongoing(Option<f64>),
    Missed(Option<f64>),
}

impl Answer {
    /// The fulfillment that the answer holds, ongoing or missed.
    #[must_use]
    pub fn reading(self) -> Option<f64> {
        match self {
            Answer::Ongoing(reading) | Answer::Missed(reading) => reading,
        }
    }
}

/// The course of a todo that is not done: a closed term, read at each
/// instant, and the mark of each instant.
///
/// `Missable` is the only course that answers missed, and it takes the
/// deadline after which it is missed. No course answers ongoing after it
/// answered missed (law 146).
#[derive(Debug, Clone, PartialEq)]
pub enum Course {
    /// The term, read at each instant, and ongoing at every instant.
    Open(Closed),
    /// The term, read at each instant up to and at `deadline`, and ongoing
    /// there. After `deadline`, the course is missed, and it reads the
    /// fulfillment of the term at `deadline`.
    Missable { term: Closed, deadline: Instant },
}

impl Course {
    /// The answer of the course at `at`, with its term read against `env`.
    #[must_use]
    pub fn answer(&self, at: Instant, env: &Env) -> Answer {
        match self {
            Course::Open(term) => Answer::Ongoing(fulfillment(term, at, env)),
            Course::Missable { term, deadline } if at <= *deadline => {
                Answer::Ongoing(fulfillment(term, at, env))
            }
            Course::Missable { term, deadline } => {
                Answer::Missed(fulfillment(term, *deadline, env))
            }
        }
    }
}
