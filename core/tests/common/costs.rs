//! Generators of what a todo leaves of a goal (SPEC §4, `CostRevised` and
//! `GoalRead`).

use prodrome::event::{Left, Over, TodoId};
use proptest::prelude::*;

use super::TODOS;

/// What a todo leaves of a goal, with the ends of its range drawn often.
pub fn a_left() -> impl Strategy<Value = Left> {
    prop_oneof![Just(1.0), Just(f64::MIN_POSITIVE), f64::MIN_POSITIVE..=1.0]
        .prop_map(|left| Left::new(left).expect("in (0, 1]"))
}

/// What some of `TODOS`, at least one, left of a goal.
pub fn an_over() -> impl Strategy<Value = Over> {
    let todo =
        prop::sample::select(TODOS.to_vec()).prop_map(|todo| TodoId::new(todo).expect("valid"));
    prop::collection::btree_map(todo, a_left(), 1..=TODOS.len())
        .prop_map(|left| Over::new(left).expect("at least one todo"))
}

/// `beta` left everything: an `Over` for a draft that is no reading.
pub fn over_beta() -> Over {
    let beta = TodoId::new("beta").expect("valid");
    Over::new([(beta, Left::ALL)].into()).expect("one todo")
}
