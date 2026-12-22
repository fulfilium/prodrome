//! A generator of the effects of a todo (SPEC §4, `EffectsRevised`): both
//! variants, each bound, every likelihood, the empty map included.

use std::collections::BTreeMap;

use prodrome::event::{
    mk_outcome, Bound, Effects, Level, Likelihood, Move, Outcome, Share, TodoId,
};
use proptest::prelude::*;

use super::{moment, TODOS, WINDOW};

/// A level, with the ends of its range drawn often.
fn a_level() -> impl Strategy<Value = Level> {
    prop_oneof![Just(0.0), Just(1.0), 0.0f64..=1.0]
        .prop_map(|value| Level::new(value).expect("in [0, 1]"))
}

fn a_likelihood() -> impl Strategy<Value = Likelihood> {
    prop_oneof![Just(1.0), f64::MIN_POSITIVE..=1.0]
        .prop_map(|value| Likelihood::new(value).expect("in (0, 1]"))
}

fn a_share() -> impl Strategy<Value = Share> {
    prop_oneof![Just(1.0), f64::MIN_POSITIVE..=1.0]
        .prop_map(|value| Share::new(value).expect("in (0, 1]"))
}

fn a_bound() -> impl Strategy<Value = Bound> {
    prop_oneof![
        a_share().prop_map(|share| Bound::Closes { share }),
        a_level().prop_map(|level| Bound::AtLeast { level }),
        a_level().prop_map(|level| Bound::AtMost { level }),
    ]
}

fn a_move() -> impl Strategy<Value = Move> {
    (a_bound(), a_likelihood()).prop_map(|(bound, likelihood)| Move { bound, likelihood })
}

/// An outcome: under an `AtLeast` bound, a `missed` level not above it.
fn an_outcome() -> impl Strategy<Value = Outcome> {
    (a_move(), a_level()).prop_map(|(done, missed)| {
        let missed = match done.bound {
            Bound::AtLeast { level } if missed > level => level,
            Bound::Closes { .. } | Bound::AtLeast { .. } | Bound::AtMost { .. } => missed,
        };
        mk_outcome(done, missed).expect("the missed level is admitted")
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
        moves(a_move()).prop_map(|moves| Effects::Open { moves }),
        (0..WINDOW, moves(an_outcome())).prop_map(|(at, moves)| Effects::Due {
            deadline: moment(at),
            moves,
        }),
    ]
}
