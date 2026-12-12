//! A generator of the effects of a todo (SPEC §4, `EffectsRevised`): both
//! variants, the empty map included.

use std::collections::BTreeMap;

use prodrome::event::{Effects, TodoId};
use prodrome::plan::{Level, Outcome};
use proptest::prelude::*;

use super::{moment, TODOS, WINDOW};

fn a_level() -> impl Strategy<Value = Level> {
    (0.0f64..=1.0).prop_map(|value| Level::new(value).expect("in [0, 1]"))
}

fn an_outcome() -> impl Strategy<Value = Outcome> {
    (a_level(), a_level()).prop_map(|(one, other)| {
        let (done, missed) = if one >= other {
            (one, other)
        } else {
            (other, one)
        };
        Outcome::new(done, missed).expect("the missed level is not above the done level")
    })
}

fn moves<V: std::fmt::Debug>(
    value: impl Strategy<Value = V>,
) -> impl Strategy<Value = BTreeMap<TodoId, V>> {
    prop::collection::btree_map(
        prop::sample::select(TODOS.to_vec()).prop_map(|todo| TodoId::new(todo).expect("valid")),
        value,
        0..=TODOS.len(),
    )
}

/// The effects of a todo: no deadline, or a deadline in the generator's
/// window.
pub fn an_effects() -> impl Strategy<Value = Effects> {
    prop_oneof![
        moves(a_level()).prop_map(|moves| Effects::Open { moves }),
        (0..WINDOW, moves(an_outcome())).prop_map(|(at, moves)| Effects::Due {
            deadline: moment(at),
            moves,
        }),
    ]
}
