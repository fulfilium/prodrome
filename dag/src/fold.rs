//! The reading of an entity's registers from its events under a policy
//! (SPEC §6). The register algebra, such as [`Product`] and [`Frontier`], is
//! defined in `prodrome-data` and re-exported here.
//!
//! A write joins its register when it is dated at or before the moment asked
//! and the policy binds it. Only ancestry decides what a write supersedes: no
//! clock and no linearisation picks a winner.

use std::collections::BTreeMap;

pub use prodrome_data::fold::*;

use prodrome_data::instant::{instant_of, Instant};
use prodrome_data::schema::Schema;
use prodrome_data::stamp::Stamp;

use crate::policy::Policy;

/// An entity's registers at `at` (`None`: ever) under `policy`, which is the
/// last value of `fold::readings` of `prodrome-core`.
#[must_use]
pub fn read<'a, E: Schema>(
    stream: &'a [Stamp<E>],
    at: Option<Instant>,
    policy: &impl Policy<E>,
) -> E::Registers<'a> {
    scan(stream, at, policy, |_, _| {})
}

/// For this library's own code; no promise. The admitted writes joined instant by instant.
//
// `each` is shown the registers as they stand at every instant at which a
// write is dated. The product is a semilattice, so the order in which the
// writes join, within an instant or across the stream, changes nothing.
#[doc(hidden)]
pub fn scan<'a, E: Schema>(
    stream: &'a [Stamp<E>],
    at: Option<Instant>,
    policy: &impl Policy<E>,
    mut each: impl FnMut(Instant, &E::Registers<'a>),
) -> E::Registers<'a> {
    let mut dated: BTreeMap<Instant, Vec<&'a Stamp<E>>> = BTreeMap::new();
    for stamp in stream.iter().filter(|stamp| admits(stamp, at, policy)) {
        dated
            .entry(instant_of(stamp.event.at()))
            .or_default()
            .push(stamp);
    }
    let mut registers = E::Registers::of_stream(stream);
    for (instant, stamps) in dated {
        for stamp in stamps {
            registers.join(stamp);
        }
        each(instant, &registers);
    }
    registers
}

/// For this library's own code; no promise. Whether `stamp` joins its registers at `at` under `policy`.
//
// It joins where it is dated by then and the policy binds it: the reference
// policy binds an event the schema does not ask about whoever wrote it (a
// todo's record, §6.2, §6.3), and a policy that requires signatures binds
// only what the history proves (§5).
#[doc(hidden)]
pub fn admits<E: Schema>(stamp: &Stamp<E>, at: Option<Instant>, policy: &impl Policy<E>) -> bool {
    at.is_none_or(|at| instant_of(stamp.event.at()) <= at)
        && policy.standing(&stamp.name, &stamp.event).binds()
}
