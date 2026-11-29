//! What an append to an entity reads of the entity's stream (SPEC §3,
//! "Appending writes a `Change`"; law 117), kept for each entity while the
//! fold places its writes.

use prodrome_data::event::Hash;
use prodrome_data::fold::{Frontier, Product, Register as _};
use prodrome_data::schema::Schema;
use prodrome_data::stamp::Stamp;

use crate::fold::read;
use crate::policy::Everything;

/// The writes of one entity's stream that an append reads in place of the
/// whole stream, each held by its index in the stream.
///
/// An append needs two facts about the entity. The first fact is its heads:
/// the writes that no other write of the entity descends from, which are the
/// deps of the change. The second fact is whether the event stands on the
/// readings of the inflationary registers, which [`Product::grows`] asks of
/// the product of every write. The heads are a [`Frontier`] of every write,
/// so the heads of a stream with one more write are the join of the old heads
/// and that write. By law 32, the readings of a union are the maximal values
/// of the readings of its parts, so the writes of the readings, joined with
/// one more write, read what every write and that write read. A basis keeps
/// these two sets of writes, and the fold updates them as it places each
/// write, at a cost that grows with their size and not with the stream's.
#[derive(Debug, Clone, Default)]
pub(super) struct Basis {
    /// The heads, sorted by name, as [`Frontier`] sorts its writes.
    heads: Vec<usize>,
    /// The writes of the readings of the inflationary registers
    /// ([`Product::readings`] of [`Product::climbing`]), in the order of the
    /// stream, each once.
    climbing: Vec<usize>,
}

/// The basis of an entity with no write.
pub(super) static UNWRITTEN: Basis = Basis {
    heads: Vec::new(),
    climbing: Vec::new(),
};

/// Two bases are equal where their heads are equal.
///
/// Two folds of one set of objects hold the same heads, because the heads are
/// a function of the set. They can hold different writes in `climbing`: where
/// concurrent writes carry one value, a reading names one of them, and which
/// one depends on the order in which the writes arrived. Each fold holds a
/// write of every value of each reading, so both refuse the same appends
/// (law 117), and the folds are equal.
impl PartialEq for Basis {
    fn eq(&self, other: &Basis) -> bool {
        self.heads == other.heads
    }
}

impl Basis {
    /// The deps of an append: the names of the heads.
    pub(super) fn heads<E: Schema>(&self, stream: &[Stamp<E>]) -> Vec<Hash> {
        self.heads
            .iter()
            .map(|&index| stream[index].name.clone())
            .collect()
    }

    /// The product whose [`Product::grows`] an append asks: the empty product
    /// of `stream`, joined with the stream's first write, from which a product
    /// learns which of its registers are inflationary, and with the writes of
    /// the readings of those registers.
    pub(super) fn product<'s, E: Schema>(&self, stream: &'s [Stamp<E>]) -> E::Registers<'s> {
        let mut product = E::Registers::of_stream(stream);
        for stamp in stream
            .first()
            .into_iter()
            .chain(self.climbing.iter().map(|&index| &stream[index]))
        {
            product.join(stamp);
        }
        product
    }

    /// Joins the write at the index `at` of `stream`, where the fold has just
    /// inserted it: every index at or after `at` moves up one.
    pub(super) fn placed<E: Schema>(&mut self, stream: &[Stamp<E>], at: usize) {
        for index in self.heads.iter_mut().chain(self.climbing.iter_mut()) {
            if *index >= at {
                *index += 1;
            }
        }
        let write = &stream[at];
        let mut heads = Frontier::default();
        for &index in &self.heads {
            heads.join(&stream[index]);
        }
        heads.join(write);
        self.heads = indices(stream, heads.writes());
        let mut product = self.product(stream);
        product.join(write);
        self.climb(stream, &product);
    }

    /// Takes the writes of the readings from the product of every write of
    /// `stream`: after the event of a write changed in place, as a husk
    /// replaces a whole, so that a value that a reading held can change.
    pub(super) fn rewritten<E: Schema>(&mut self, stream: &[Stamp<E>]) {
        self.climb(stream, &read(stream, None, &Everything));
    }

    /// Holds the writes of the readings of `product`'s inflationary
    /// registers, of which `stream` holds every write.
    fn climb<'s, E: Schema>(&mut self, stream: &'s [Stamp<E>], product: &E::Registers<'s>) {
        let mut climbing = indices(stream, &product.readings(&product.climbing()));
        climbing.sort_unstable();
        climbing.dedup();
        self.climbing = climbing;
    }
}

/// The index of each of `writes` in `stream`, which is sorted by position, as
/// is each scope's stream.
fn indices<E: Schema>(stream: &[Stamp<E>], writes: &[&Stamp<E>]) -> Vec<usize> {
    writes
        .iter()
        .map(|write| stream.partition_point(|stamp| stamp.position() < write.position()))
        .collect()
}
