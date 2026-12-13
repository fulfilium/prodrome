//! The worlds of an action: which of its moves hold (`docs/design-plan-value.md`,
//! section 12).
//!
//! The moves of one action fail together, so each action has one draw, and
//! its move to a situation holds where the draw is below the likelihood of
//! the move. A move with a lower likelihood then holds only where each move
//! of the same action with a higher likelihood holds, and the action has one
//! world for each distinct likelihood, and one world where no move holds.

use std::collections::BTreeMap;

use prodrome_data::level::Likelihood;

use crate::action::Actions;
use crate::plan::Key;

/// Which moves of one action hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Holds {
    /// No move holds: the plan reads as if the action were not done.
    Nothing,
    /// A move holds where its likelihood is at least this one.
    AtLeast(Likelihood),
}

impl Holds {
    /// Whether a move with `likelihood` holds.
    #[must_use]
    pub fn holds(self, likelihood: Likelihood) -> bool {
        match self {
            Holds::Nothing => false,
            Holds::AtLeast(least) => likelihood.get() >= least.get(),
        }
    }
}

/// Which moves hold, for each action that the world names. Every move of an
/// action that the world does not name holds.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct World(BTreeMap<Key, Holds>);

impl World {
    /// The world `self`, where the moves of `action` hold as `holds` says.
    #[must_use]
    pub fn with(mut self, action: Key, holds: Holds) -> World {
        self.0.insert(action, holds);
        self
    }

    /// Whether the move of `action` with `likelihood` holds.
    #[must_use]
    pub fn holds(&self, action: &Key, likelihood: Likelihood) -> bool {
        self.0
            .get(action)
            .is_none_or(|holds| holds.holds(likelihood))
    }

    /// The worlds of the actions `keys` together, each with its weight: the
    /// product of the weights of its parts, as the actions draw
    /// independently. A key that names no action of `actions` has no part.
    ///
    /// The worlds of one action are nested. With the distinct likelihoods
    /// `q_1 > … > q_k` of its moves, `q_0 = 1` and `q_{k+1} = 0`, it has the
    /// world 0, where no move holds, with the weight `q_0 − q_1`, and for
    /// `j` in `1..=k` the world where each move of likelihood at least `q_j`
    /// holds, with the weight `q_j − q_{j+1}`. A world of weight 0 is left
    /// out. The number of worlds is the product of the numbers of worlds of
    /// the actions.
    #[must_use]
    pub fn mix(actions: &Actions, keys: &[Key]) -> Vec<(World, f64)> {
        let mut worlds = vec![(World::default(), 1.0)];
        for key in keys {
            let Some(action) = actions.get(key) else {
                continue;
            };
            let parts = action.worlds();
            worlds = worlds
                .iter()
                .flat_map(|(world, weight)| {
                    parts.iter().map(move |(holds, part)| {
                        (world.clone().with(key.clone(), *holds), weight * part)
                    })
                })
                .collect();
        }
        worlds
    }
}
