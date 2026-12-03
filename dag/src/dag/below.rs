//! `verify`'s check that no write falls below what it rests on (SPEC §6,
//! law 32), in one pass over each entity's stream.

use std::collections::BTreeSet;

use super::known::Known;
use crate::dag::Finding;
use crate::registers::{fold, inflationary, Folded, Stamp};
use prodrome_data::bitset::BitSet;
use prodrome_data::event::{Envelope, Hash};
use prodrome_data::fold::Product;
use prodrome_data::schema::Schema;

/// Every write to an inflationary register that does not stand on the
/// reading of the writes to its entity that it rests on, the empty reading
/// of a first write included: the writes that the append would have
/// refused ([`Product::grows`], law 70).
///
/// An entity whose product has no inflationary register
/// ([`Product::climbing`]) costs one join. Otherwise each write to an
/// inflationary register is checked against the product of the writes to
/// those registers beneath it. That product is the product of the writes of
/// the readings of its nearest such writes' products, each kept as it was
/// made ([`Product::of_writes`]), so each write costs a join for each write
/// of those readings and not for each write beneath it. In a chain, a write
/// has one nearest write, whose reading holds one write for each value it
/// reads, and the pass is linear in the writes.
pub(super) fn findings<E: Schema>(folded: &Folded<E>) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (_, stream) in folded.entities() {
        let climbing = inflationary(stream);
        if climbing.is_empty() {
            continue;
        }
        let writes: Vec<&Stamp<E>> = stream
            .iter()
            .filter(|stamp| stamp.event.writes().any(|r| climbing.contains(&r)))
            .collect();
        let mut held = BitSet::default();
        for write in &writes {
            held.insert(write.position());
        }
        // Each write's product: of every write beneath it, and itself.
        let mut closed: Vec<E::Registers<'_>> = Vec::with_capacity(writes.len());
        for (at, write) in writes.iter().enumerate() {
            // The reading of each inflationary register is what the check
            // compares, so the readings' writes of the nearest products are
            // enough.
            let readings: Vec<&Stamp<E>> = nearest(&writes, at, &held)
                .into_iter()
                .flat_map(|other| closed[other].readings(&climbing))
                .collect();
            let mut beneath = E::Registers::of_writes(stream, readings);
            if let Err(why) = beneath.grows(&write.event) {
                findings.push(Finding::Below {
                    write: write.name.clone(),
                    why,
                });
            }
            beneath.join(write);
            closed.push(beneath);
        }
    }
    findings
}

/// Whether a write among `objects` writes an inflationary register, so
/// that a write among them can fall below what it rests on.
///
/// The product of a write says whether its register is inflationary
/// ([`Product::climbing`]). A composed schema's writes are of two schemas,
/// so one write of each register that a write names is asked. Where none is
/// inflationary, no write of `objects` can fall, and a check needs no fold.
pub(super) fn climbs<'o, E: Schema + 'o>(
    known: &Known<'_, E>,
    objects: impl IntoIterator<Item = (&'o Hash, &'o Envelope<E>)>,
) -> bool {
    let mut asked = BTreeSet::new();
    let mut probes = Vec::new();
    for (name, object) in objects {
        let Some(event) = object.event() else {
            continue;
        };
        let mut fresh = false;
        for register in event.writes() {
            fresh |= asked.insert(register);
        }
        if fresh {
            probes.extend(known.node(name));
        }
    }
    fold(&probes)
        .entities()
        .any(|(_, stream)| !inflationary(stream).is_empty())
}

/// The positions in `writes` of the writes that `writes[at]` rests on and
/// that no other such write rests on, nearest first. `held` holds the
/// writes' positions in their scope. The walk goes back from `at` and stops
/// once the writes found and what they rest on cover every write beneath.
fn nearest<E: Schema>(writes: &[&Stamp<E>], at: usize, held: &BitSet) -> Vec<usize> {
    let write = writes[at];
    let beneath = write.ancestry().count_within(held);
    let mut covered = BitSet::default();
    let mut found = Vec::new();
    let mut count = 0;
    for earlier in (0..at).rev() {
        if count == beneath {
            break;
        }
        let other = writes[earlier];
        if write.descends(other) && !covered.contains(other.position()) {
            found.push(earlier);
            covered.insert(other.position());
            covered.union_with(other.ancestry());
            count = covered.count_within(held);
        }
    }
    found
}
