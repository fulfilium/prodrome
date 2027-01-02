//! The course of a todo: a spec that says how the fulfillment of the todo
//! moves with time while nobody does the todo (SPEC §7.6).
//!
//! [`course`] is the one function from a term to a course. Each reader of a
//! deadline asks it, and so does the plan.

use prodrome_data::instant::{FplError, Instant};
use prodrome_fpl::fpl::Stores;
use prodrome_term::fpl::{mk_decay, mk_flat, mk_least, Delta};
use prodrome_term::term::{expand, Expanded, ExpandedF, KernelF, Term};
use prodrome_todo::event::TodoEvent;
use prodrome_todo::payload::Payload;

use crate::groups::located;
use crate::view::Entry;

/// The course that a spec is.
#[derive(Debug, Clone, PartialEq)]
pub enum Course {
    Due(Due),
    /// A todo that recurs, by the tendings of `todo`.
    Recurs {
        todo: String,
    },
}

/// A fall to a deadline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Due {
    /// The fulfillment before the fall, where the spec states one.
    pub felt: Option<f64>,
    /// The fulfillment from the deadline on.
    pub last: f64,
    /// The deadline of the todo.
    pub end: Instant,
    /// How long before the deadline the fall begins.
    pub lead: Delta,
}

/// The fulfillment that a `Decay` reads before its fall begins, which is the
/// most that a todo with a deadline can have.
pub const FRESH: f64 = 0.98;

impl Due {
    /// The spec of a todo with this deadline whose fulfillment is `felt` at
    /// `now`. Where the fall would read below `felt` at `now`, it begins
    /// later. A number above [`FRESH`] is [`FRESH`].
    ///
    /// # Errors
    ///
    /// A deadline that is not after `now`, which leaves no time to fall.
    pub fn spec(self, felt: f64, now: Instant) -> Result<Term, FplError> {
        let felt = felt.min(FRESH);
        let left = self.end - now;
        // The fall reads `last + (FRESH - last) * left / lead` at `now`.
        let most = left
            .num_microseconds()
            .filter(|_| felt > self.last)
            .map(|left| {
                Delta::microseconds(((FRESH - self.last) * left as f64 / (felt - self.last)) as i64)
            });
        let lead = most.map_or(self.lead, |most| most.min(self.lead));
        mk_least(vec![
            mk_flat(felt)?,
            mk_decay(FRESH, self.last, self.end, lead, None)?,
        ])
    }
}

/// The course that the expanded spec `spec` is: a `Decay`, a `Least` of a
/// `Flat` and a `Decay`, or a `Recur`. `None` for any other spec.
#[must_use]
pub fn course(spec: &Expanded) -> Option<Course> {
    let layer = kernel(spec)?;
    if let KernelF::Recur { todo, .. } = layer {
        return Some(Course::Recurs { todo: todo.clone() });
    }
    let KernelF::Least { terms } = layer else {
        return falls(layer, None);
    };
    let [felt, fall] = &terms[..] else {
        return None;
    };
    let KernelF::Flat { value } = kernel(felt)? else {
        return None;
    };
    falls(kernel(fall)?, Some(*value))
}

/// The course of each spec in force of the todo of `entry`, read with the
/// bodies of `against`: one, or one for each candidate of a conflict that is a
/// course.
#[must_use]
pub fn courses<P: Payload>(entry: &Entry<TodoEvent<P>>, against: &Stores) -> Vec<Course> {
    let bodies = against.bodies(&located(entry).0);
    entry
        .reading
        .seen
        .iter()
        .filter_map(|seen| course(&expand(&seen.spec, bodies, against.limit())))
        .collect()
}

/// The fall that `layer` is, from `felt`.
fn falls(layer: &KernelF<Expanded>, felt: Option<f64>) -> Option<Course> {
    let KernelF::Decay {
        end,
        end_date,
        lead_up,
        ..
    } = layer
    else {
        return None;
    };
    Some(Course::Due(Due {
        felt,
        last: *end,
        end: *end_date,
        lead: *lead_up,
    }))
}

/// The kernel layer at the root of `spec`.
fn kernel(spec: &Expanded) -> Option<&KernelF<Expanded>> {
    match spec.out() {
        ExpandedF::Kernel(layer) => Some(layer),
        ExpandedF::Ref { .. } | ExpandedF::Unexpanded(_) => None,
    }
}
