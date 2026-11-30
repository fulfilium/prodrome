//! What an append to an entity reads of the entity's stream (SPEC §3,
//! "Appending writes a `Change`"; law 122), kept for each entity while the
//! fold places its writes.

use prodrome_data::event::Hash;
use prodrome_data::fold::Product;
use prodrome_data::schema::Schema;
use prodrome_data::stamp::Stamp;

use crate::fold::read;
use crate::policy::Everything;

/// The writes of one entity's stream that an append reads in place of the
/// whole stream, each held by its index in the stream. `R` is the schema's
/// type of register.
///
/// An append needs two facts about the entity. The first fact is its heads:
/// the writes that no other write of the entity descends from, which are the
/// deps of the change. The second fact is whether the event stands on the
/// readings of the inflationary registers, which [`Product::grows`] asks of
/// the product of every write. A basis keeps the heads, and for each
/// inflationary register the writes of its reading. The fold updates both
/// as it places each write, at a cost that grows with their size and not
/// with the stream's.
#[derive(Debug, Clone)]
pub(super) struct Basis<R> {
    /// The heads, sorted by name.
    heads: Vec<usize>,
    /// For each inflationary register that a write of the entity wrote, the
    /// writes of its reading, in the order of the stream.
    readings: Vec<(R, Vec<usize>)>,
}

impl<R> Default for Basis<R> {
    fn default() -> Self {
        Basis {
            heads: Vec::new(),
            readings: Vec::new(),
        }
    }
}

/// Two bases are equal where their heads are equal.
///
/// Two folds of one set of objects hold the same heads, because the heads are
/// a function of the set. They can hold different writes in `readings`:
/// where concurrent writes carry one value, a reading names one of them, and
/// which one depends on the order in which the writes arrived. Each fold
/// holds a write of every value of each reading, so both refuse the same
/// appends (law 122), and the folds are equal.
impl<R> PartialEq for Basis<R> {
    fn eq(&self, other: &Basis<R>) -> bool {
        self.heads == other.heads
    }
}

impl<R: Copy + Eq> Basis<R> {
    /// The deps of an append: the names of the heads.
    pub(super) fn heads<E: Schema<Register = R>>(&self, stream: &[Stamp<E>]) -> Vec<Hash> {
        self.heads
            .iter()
            .map(|&index| stream[index].name.clone())
            .collect()
    }

    /// The product whose [`Product::grows`] an append asks: the product of
    /// the writes of the readings of the inflationary registers
    /// ([`Product::of_writes`]). It costs a join for each of those writes,
    /// and a join of a write to an inflationary register compares its value
    /// with each value that the register reads: for c such writes, about c²
    /// comparisons.
    pub(super) fn product<'s, E: Schema<Register = R>>(
        &self,
        stream: &'s [Stamp<E>],
    ) -> E::Registers<'s> {
        E::Registers::of_writes(
            stream,
            self.readings
                .iter()
                .flat_map(|(_, writes)| writes.iter().map(|&index| &stream[index])),
        )
    }

    /// Joins the write at the index `at` of `stream`, where the fold has just
    /// inserted it: every index at or after `at` moves up one.
    ///
    /// The fold takes objects parents first, so no write of the stream
    /// descends from the new write. So the new write is a head, and the heads
    /// that it descends from are heads no longer: the rule of
    /// [`prodrome_data::fold::Frontier`], at a cost of one check for each head.
    /// Each reading that the write joins costs a product of two writes for
    /// each write of the reading ([`joined`]); a reading that it does not
    /// join costs nothing.
    pub(super) fn placed<E: Schema<Register = R>>(&mut self, stream: &[Stamp<E>], at: usize) {
        let held = self
            .heads
            .iter_mut()
            .chain(self.readings.iter_mut().flat_map(|(_, writes)| writes));
        for index in held {
            if *index >= at {
                *index += 1;
            }
        }
        let write = &stream[at];
        self.heads.retain(|&index| !write.descends(&stream[index]));
        let slot = self
            .heads
            .partition_point(|&index| stream[index].name < write.name);
        self.heads.insert(slot, at);
        for register in inflationary(stream) {
            if !write.event.writes().any(|written| written == register) {
                continue;
            }
            match self.readings.iter_mut().find(|(held, _)| *held == register) {
                Some((_, writes)) => *writes = joined(stream, register, writes, at),
                None => self.readings.push((register, vec![at])),
            }
        }
    }

    /// Takes the writes of the readings from the product of every write of
    /// `stream`: after the event of a write changed in place, as a husk
    /// replaces a whole, so that a value that a reading held can change.
    pub(super) fn rewritten<E: Schema<Register = R>>(&mut self, stream: &[Stamp<E>]) {
        let product = read(stream, None, &Everything);
        self.readings = inflationary(stream)
            .into_iter()
            .map(|register| {
                let mut writes = indices(stream, &product.reading(register));
                writes.sort_unstable();
                (register, writes)
            })
            .collect();
    }
}

/// The writes of the reading of `register` once the write at `at` joins it,
/// where `held` are the writes of its reading before, in the order of
/// `stream`.
///
/// The values of a reading are an antichain, and by law 32 the reading of
/// the writes with one more is the maximal values among the reading's values
/// and the new one. So the reading is decided for each pair of the new write
/// and a held write, by the reading of the product of the two: a held write
/// stays where that reading holds it, and the new write enters where every
/// such reading holds it. Where two writes carry one value, the product's
/// reading names one of them.
fn joined<E: Schema>(
    stream: &[Stamp<E>],
    register: E::Register,
    held: &[usize],
    at: usize,
) -> Vec<usize> {
    let write = &stream[at];
    let mut enters = true;
    let mut writes = Vec::with_capacity(held.len() + 1);
    for &index in held {
        let mut pair = E::Registers::of_stream(stream);
        pair.join(&stream[index]);
        pair.join(write);
        let reading = pair.reading(register);
        if reading.iter().any(|read| read.name == stream[index].name) {
            writes.push(index);
        }
        enters &= reading.iter().any(|read| read.name == write.name);
    }
    if enters {
        let slot = writes.partition_point(|&index| index < at);
        writes.insert(slot, at);
    }
    writes
}

/// The inflationary registers of the entity whose writes are `stream`: those
/// of the product of its first write ([`Product::climbing`]). Every write of
/// a store is read at the store's one vocabulary, so the product of any of
/// its writes names the same registers.
pub(crate) fn inflationary<E: Schema>(stream: &[Stamp<E>]) -> Vec<E::Register> {
    let mut probe = E::Registers::of_stream(stream);
    if let Some(first) = stream.first() {
        probe.join(first);
    }
    probe.climbing()
}

/// The index of each of `writes` in `stream`, which is sorted by position, as
/// is each scope's stream.
fn indices<E: Schema>(stream: &[Stamp<E>], writes: &[&Stamp<E>]) -> Vec<usize> {
    writes
        .iter()
        .map(|write| stream.partition_point(|stamp| stamp.position() < write.position()))
        .collect()
}
