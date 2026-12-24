//! The walks over a graph that `prodrome::topo` gives.

use prodrome::topo::reach;
use proptest::prelude::*;

const KEYS: usize = 6;

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// With so few keys, that many steps outward from the start find all of
    /// it.
    #[test]
    fn reach_is_every_step_outward(
        graph in prop::collection::vec(prop::collection::btree_set(0..KEYS, 0..3), KEYS),
        from in prop::collection::btree_set(0..KEYS, 0..3),
    ) {
        let stepped = (0..KEYS).fold(from.clone(), |held, _| {
            held.iter().flat_map(|&key| &graph[key]).chain(&held).copied().collect()
        });
        prop_assert_eq!(reach(from, |&key| graph[key].iter().copied()), stepped);
    }
}
