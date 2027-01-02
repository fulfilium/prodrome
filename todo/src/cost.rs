//! What a todo costs a goal, and what somebody saw of a goal (SPEC §4,
//! `CostRevised` and `GoalRead`).

use std::collections::BTreeMap;

use prodrome_data::event::TodoId;
use prodrome_data::level::Left;
use prodrome_data::literal::codec::Literal;
use prodrome_data::literal::{Datetime, ProdromeError, Value};
use prodrome_term::term::Term;

use crate::event::{EventKind, TodoEvent};
use crate::header::Header;

/// What a `CostRevised` says: from its instant, its todo leaves `left` of the
/// level of `goal` while nothing of the todo is done. The number 1 takes the
/// cost away.
#[derive(Debug, Clone, PartialEq)]
pub struct CostRevised {
    pub goal: TodoId,
    pub left: Left,
    pub note: String,
}

impl CostRevised {
    /// The values of the fields `goal, left, note`.
    pub(crate) fn values(&self) -> Vec<Value> {
        vec![
            self.goal.to_value(),
            self.left.to_value(),
            Value::str(self.note.clone()),
        ]
    }
}

/// What each todo left of a goal at the instant of a reading: one number for
/// each todo, and at least one todo. A reading with no todo is a
/// `SpecRevised`, so each reading has one print.
#[derive(Debug, Clone, PartialEq)]
pub struct Over(BTreeMap<TodoId, Left>);

impl Over {
    /// What each todo of `left` left of the goal.
    ///
    /// # Errors
    ///
    /// Refuses a map with no todo.
    pub fn new(left: BTreeMap<TodoId, Left>) -> Result<Over, ProdromeError> {
        if left.is_empty() {
            return Err(ProdromeError::invalid(
                "GoalRead.over cannot be empty: a reading over no todo is a SpecRevised",
            ));
        }
        Ok(Over(left))
    }

    /// The todos with what each one left, in the order of the ids.
    #[must_use]
    pub fn left(&self) -> &BTreeMap<TodoId, Left> {
        &self.0
    }
}

impl Literal for Over {
    fn to_value(&self) -> Value {
        self.0.to_value()
    }

    fn from_value(value: Value) -> Result<Over, ProdromeError> {
        Over::new(BTreeMap::from_value(value)?)
    }
}

/// What a `GoalRead` says: at its instant somebody saw the goal at `spec`,
/// while each todo of `over` left of the goal what `over` gives for it.
#[derive(Debug, Clone, PartialEq)]
pub struct GoalRead {
    pub spec: Term,
    pub over: Over,
    pub note: String,
}

impl GoalRead {
    /// The values of the fields `spec, over, note`.
    pub(crate) fn values(&self) -> Vec<Value> {
        vec![
            self.spec.to_value(),
            self.over.to_value(),
            Value::str(self.note.clone()),
        ]
    }
}

/// The revision of what `todo` costs `goal`.
///
/// # Errors
///
/// `todo` or `actor` is not valid, or `goal` is `todo`: a todo does not hold
/// itself down.
pub fn mk_cost_revised<P>(
    todo: &str,
    at: Datetime,
    actor: &str,
    goal: TodoId,
    left: Left,
    note: &str,
) -> Result<TodoEvent<P>, ProdromeError> {
    let header = Header::new(todo, at, actor)?;
    if goal == header.todo {
        return Err(ProdromeError::invalid(format!(
            "CostRevised.goal is the todo {goal} itself: a todo holds down another todo"
        )));
    }
    Ok(TodoEvent {
        header,
        kind: EventKind::CostRevised(Box::new(CostRevised {
            goal,
            left,
            note: note.to_owned(),
        })),
    })
}

/// A reading of the goal `todo`, over what each todo left of it.
///
/// # Errors
///
/// `todo` or `actor` is not valid.
pub fn mk_goal_read<P>(
    todo: &str,
    at: Datetime,
    actor: &str,
    spec: Term,
    over: Over,
    note: &str,
) -> Result<TodoEvent<P>, ProdromeError> {
    Ok(TodoEvent {
        header: Header::new(todo, at, actor)?,
        kind: EventKind::GoalRead(Box::new(GoalRead {
            spec,
            over,
            note: note.to_owned(),
        })),
    })
}
