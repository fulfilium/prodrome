use std::collections::BTreeMap;
use std::fmt::Debug;

use crate::event::Hash;
use crate::fold::Frontier;
use crate::literal::ProdromeError;
use crate::schema::Schema;
use crate::stamp::Stamp;

/// An entity's registers: a product of semilattices, one for each register,
/// joined componentwise, so the order of the writes changes no value (SPEC
/// §6.6).
pub trait Product<'a>: Default + Clone + Debug + PartialEq {
    type Schema: Schema;

    /// The product of the entity `key` before any write joins it. A fold
    /// makes each entity's product with it, so that a product with no write
    /// knows its entity. A composed schema's product takes its side from the
    /// key. The default is [`Default::default`].
    fn of(key: &<Self::Schema as Schema>::Key) -> Self {
        let _ = key;
        Self::default()
    }

    /// The product of the entity whose writes are `stream`, in the order of
    /// their places, before any write joins it: [`Product::of`] its key, and
    /// [`Default::default`] for no write. A fold joins the product with
    /// writes of `stream` alone. A composed schema's product keeps the
    /// stream, to name the writes of its readings.
    fn of_stream(stream: &'a [Stamp<Self::Schema>]) -> Self {
        stream
            .first()
            .map_or_else(Self::default, |stamp| Self::of(stamp.event.key()))
    }

    /// The product of the entity whose writes are `stream`, joined with
    /// `writes` alone, which must be writes of `stream`.
    ///
    /// Where `writes` are the writes of the readings of the inflationary
    /// registers of some products ([`Product::readings`]), this product
    /// refuses what the join of those products refuses: `verify` asks it of
    /// the writes beneath a write, and the append of the writes of its
    /// entity.
    fn of_writes(
        stream: &'a [Stamp<Self::Schema>],
        writes: impl IntoIterator<Item = &'a Stamp<Self::Schema>>,
    ) -> Self {
        let mut product = Self::of_stream(stream);
        for write in writes {
            product.join(write);
        }
        product
    }

    /// The registers that a write supersedes in, in the order that a reading
    /// lists them. A declared schema's product lists the registers of the
    /// declaration of its writes, and an empty one lists none.
    fn registers(&self) -> Vec<<Self::Schema as Schema>::Register>;

    /// Joins `stamp` into every register that [`Schema::writes`] names. A
    /// product with a component beside its named registers, such as the
    /// todo's tendings, must route the rest itself.
    fn join(&mut self, stamp: &'a Stamp<Self::Schema>) {
        for register in stamp.event.writes() {
            self.join_to(register, stamp);
        }
    }

    fn frontier(&self, register: <Self::Schema as Schema>::Register)
        -> &Frontier<'a, Self::Schema>;

    /// Joins `stamp` into `register` alone; the fold also builds each
    /// register's earliest writes with it (SPEC §6.4).
    fn join_to(
        &mut self,
        register: <Self::Schema as Schema>::Register,
        stamp: &'a Stamp<Self::Schema>,
    );

    /// The reading of a register, by name (law 31). Only the product knows
    /// the register's [`crate::fold::RegisterType`], so a reader that holds
    /// only a register's name can read any schema.
    fn reading(&self, register: <Self::Schema as Schema>::Register)
        -> Vec<&'a Stamp<Self::Schema>>;

    /// The writes of the readings of `registers`, register by register.
    ///
    /// [`Product::grows`] reads only the readings of the inflationary
    /// registers ([`Product::climbing`]), and the reading of a union of
    /// writes is the join of the readings (law 32). So a product that joins
    /// the writes of those readings, and nothing more, refuses what this
    /// product refuses ([`Product::of_writes`]).
    fn readings(
        &self,
        registers: &[<Self::Schema as Schema>::Register],
    ) -> Vec<&'a Stamp<Self::Schema>> {
        registers
            .iter()
            .flat_map(|register| self.reading(*register))
            .collect()
    }

    /// Refuses an append whose value in an inflationary register stands below
    /// the reading of that register (law 70; SPEC §3).
    ///
    /// The refusal must read only the readings of inflationary registers,
    /// because `verify` joins only the writes to those registers. A schema with
    /// no inflationary register answers `Ok`, and a schema may refuse more than
    /// its order does.
    ///
    /// # Errors
    ///
    /// The value falls below the reading, is incomparable with it, or does not
    /// stand on it, the empty reading included.
    fn grows(&self, event: &Self::Schema) -> Result<(), ProdromeError>;

    /// Law 32: in every inflationary register, each value that `earlier`
    /// reads stands at or below a value that `self` reads. A schema with no
    /// inflationary register answers `Ok`.
    ///
    /// The check passes where the objects of `earlier` are a subset of those of
    /// `self` and both are read under the policy where everything binds,
    /// because the reading of a union is the join of the readings.
    ///
    /// # Errors
    ///
    /// The error names the first register whose reading fell.
    fn climbed(&self, earlier: &Self) -> Result<(), ProdromeError>;

    /// The inflationary registers, which the append holds to
    /// [`Product::grows`]. Where the list is empty, `verify` looks for no write
    /// below its reading. A declared schema's product learns the list from its
    /// first write.
    fn climbing(&self) -> Vec<<Self::Schema as Schema>::Register>;

    /// The names of the writes that stand against each other in
    /// `register`, where it is in conflict: each write of its frontier,
    /// where the frontier holds more than one. A schema whose register is
    /// in conflict for another reason says so here.
    fn conflict(&self, register: <Self::Schema as Schema>::Register) -> Option<Vec<Hash>> {
        let frontier = self.frontier(register);
        frontier.is_conflict().then(|| frontier.names())
    }

    /// Every register in conflict, with [`Product::conflict`]'s names.
    fn conflicts(&self) -> BTreeMap<<Self::Schema as Schema>::Register, Vec<Hash>> {
        self.registers()
            .into_iter()
            .filter_map(|register| Some((register, self.conflict(register)?)))
            .collect()
    }
}
