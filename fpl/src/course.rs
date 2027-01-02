//! How much of a todo is fulfilled at an instant (SPEC §7.6).

use prodrome_term::term::Closed;

use crate::breaks::{breakpoints, Breaks};
use crate::fpl::{fulfillment, Env, Instant};

/// A spec of a todo that says how the fulfillment of the todo moves with time
/// while nobody does the todo.
#[derive(Debug, Clone, PartialEq)]
pub enum Course {
    /// A todo that is done once: it reads the term until it is done, and 1
    /// from there.
    Once(Closed),
    /// A todo that recurs. The term is a `Recur` that reads the tendings of
    /// `todo`. To do the todo adds one tending.
    Recurs { todo: String, term: Closed },
}

impl Course {
    /// The reading at `at`, where the todo is done at `done`. A reading `∅`
    /// is 0.
    fn at(&self, at: Instant, done: Option<Instant>, env: &Env) -> f64 {
        match (self, done) {
            (Course::Once(_), Some(done)) if done <= at => 1.0,
            (Course::Once(term), _) | (Course::Recurs { term, .. }, None) => {
                fulfillment(term, at, env).unwrap_or(0.0)
            }
            (Course::Recurs { todo, term }, Some(done)) => {
                let mut passed = env.clone();
                passed.tended.entry(todo.clone()).or_default().insert(done);
                fulfillment(term, at, &passed).unwrap_or(0.0)
            }
        }
    }

    fn breakpoints(&self) -> Breaks {
        match self {
            Course::Once(term) | Course::Recurs { term, .. } => breakpoints(&term.normalize()),
        }
    }
}

/// The state of a todo that costs a goal, and the courses of its specs.
///
/// The fulfillment of the todo is the least reading over its courses. A todo
/// with no course has the fulfillment 0 until it is done.
#[derive(Debug, Clone, PartialEq)]
pub enum Fulfillment {
    /// A todo that is completed: its fulfillment is 1.
    Done,
    /// A todo that nobody will do. What it leaves of a goal is part of what no
    /// todo explains.
    Cancelled(Vec<Course>),
    Open(Vec<Course>),
}

impl Fulfillment {
    /// The fulfillment at `at`, where a plan does the todo at `done`. A plan
    /// does only an open todo.
    pub(crate) fn at(&self, at: Instant, done: Option<Instant>, env: &Env) -> f64 {
        let least = |courses: &[Course], done| {
            courses
                .iter()
                .map(|course| course.at(at, done, env))
                .reduce(f64::min)
        };
        match self {
            Fulfillment::Done => 1.0,
            Fulfillment::Cancelled(courses) => least(courses, None).unwrap_or(0.0),
            Fulfillment::Open(courses) => least(courses, done)
                .unwrap_or_else(|| f64::from(done.is_some_and(|done| done <= at))),
        }
    }

    /// The courses that the fulfillment reads.
    pub(crate) fn courses(&self) -> &[Course] {
        match self {
            Fulfillment::Done => &[],
            Fulfillment::Cancelled(courses) | Fulfillment::Open(courses) => courses,
        }
    }

    /// The breakpoints of the fulfillment, where a plan does the todo at
    /// `done`. They are exact where no course recurs and at most one course is
    /// read.
    pub(crate) fn breakpoints(&self, done: Option<Instant>) -> Breaks {
        let courses = self.courses();
        let mut breaks: Breaks = courses.iter().map(Course::breakpoints).sum();
        breaks.jumps.extend(done);
        breaks.exact &= courses.len() < 2;
        breaks
    }
}
