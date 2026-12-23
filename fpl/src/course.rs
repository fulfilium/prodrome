//! A course: the function from an instant to a reading that a situation has
//! (`docs/design-plan-value.md`, sections 2 and 12). A reading is marked
//! ongoing or missed.

use prodrome_term::term::{Closed, KernelF};

use crate::breaks::{breakpoints, Breaks};
use crate::fpl::{fulfillment, Delta, Env, FplError, Instant};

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

/// The course of a situation: a closed term, read at each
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
    /// The breakpoints of the answer: those of the term, and the deadline,
    /// from which a missed course is constant.
    pub(crate) fn breakpoints(&self) -> Breaks {
        match self {
            Course::Open(term) => breakpoints(&term.normalize()),
            Course::Missable { term, deadline } => {
                let mut breaks = breakpoints(&term.normalize());
                breaks.slopes.push(*deadline);
                breaks
            }
        }
    }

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

/// The course of an open todo whose own state is the progress `f`:
/// `Open(Flat(f))`, which reads `f` at every instant and is never missed.
///
/// # Errors
///
/// Refuses an `f` outside `[0, 1]`, as `mk_flat` does.
pub fn progress(f: f64) -> Result<Course, FplError> {
    Ok(Course::Open(Closed::checked(KernelF::Flat { value: f })?))
}

/// The course of a todo that is due at `deadline`, whose work takes the
/// lead time `lead`: `Missable` over `Decay(0.98, 0, deadline, lead)`. It
/// reads 0.98 until `lead` before the deadline, and then falls in a line to
/// 0 at the deadline. After the deadline it is missed, and it reads 0.
///
/// # Errors
///
/// Refuses a `lead` that is not positive and an instant that the grammar
/// cannot print, as `mk_decay` does.
pub fn due(deadline: Instant, lead: Delta) -> Result<Course, FplError> {
    let term = Closed::checked(KernelF::Decay {
        start: 0.98,
        end: 0.0,
        end_date: deadline,
        lead_up: lead,
        start_date: None,
    })?;
    Ok(Course::Missable { term, deadline })
}
