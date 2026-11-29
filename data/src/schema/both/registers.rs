//! The registers of an entity of a composed schema: the registers of the
//! entity's own schema, over the same writes.

use std::collections::{BTreeMap, BTreeSet};

use crate::event::Hash;
use crate::fold::{Frontier, Product, Register as _};
use crate::literal::ProdromeError;
use crate::schema::both::{Both, Listed};
use crate::schema::side::Side;
use crate::schema::Schema;
use crate::stamp::Stamp;

/// A register of `Both<A, B>`: a register of `A` or of `B`.
type Named<A, B> = Side<<A as Schema>::Register, <B as Schema>::Register>;

/// The writes of one side, as writes of its schema `E`, each with the
/// registers of `E` that it joined.
type Projected<E> = Vec<(Stamp<E>, To<<E as Schema>::Register>)>;

/// The registers of an entity of `Both<A, B>`: the product of `A`'s
/// registers and `B`'s, each over the writes of its own schema.
///
/// A register of `A` reads exactly as `A`'s product reads it over the same
/// writes, and so for `B`. The product keeps the writes that it joined and
/// each register's [`Frontier`]. Each other answer projects the writes of a
/// side to writes of that side's schema and asks that schema's product, so
/// it costs a copy of each write of the side and of its event. A reader of
/// one schema reads the nodes of its side and pays none of this.
#[derive(Debug, Clone)]
pub struct Registers<'a, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    /// Each write joined, by name, with the registers that it joined.
    joined: BTreeMap<&'a Hash, Joined<'a, A, B>>,
    /// The frontier of each register that a write joined.
    frontiers: BTreeMap<Named<A, B>, Frontier<'a, Both<A, B>>>,
    /// The frontier of every other register.
    unwritten: Frontier<'a, Both<A, B>>,
}

/// A write, and the registers that it joined.
#[derive(Debug, Clone)]
struct Joined<'a, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    stamp: &'a Stamp<Both<A, B>>,
    to: To<Named<A, B>>,
}

/// The registers that a write joined.
#[derive(Debug, Clone)]
enum To<R> {
    /// Every register that the write names, and every component that its
    /// schema's product routes itself ([`Product::join`]).
    Every,
    /// These registers alone ([`Product::join_to`]).
    Only(BTreeSet<R>),
}

impl<A, B> Default for Registers<'_, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    fn default() -> Self {
        Registers {
            joined: BTreeMap::new(),
            frontiers: BTreeMap::new(),
            unwritten: Frontier::default(),
        }
    }
}

/// Two products are equal where each side's product is equal, as the
/// readings of a schema compare.
impl<A, B> PartialEq for Registers<'_, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    fn eq(&self, other: &Self) -> bool {
        self.equal::<Left>(other) && self.equal::<Right>(other)
    }
}

impl<'a, A, B> Product<'a> for Registers<'a, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    type Schema = Both<A, B>;

    /// The registers of `A`'s product, then those of `B`'s, each where the
    /// product holds a write of that side.
    fn registers(&self) -> Vec<Named<A, B>> {
        let mut registers = self.registers_of::<Left>();
        registers.extend(self.registers_of::<Right>());
        registers
    }

    fn join(&mut self, stamp: &'a Stamp<Both<A, B>>) {
        for register in stamp.event.writes() {
            self.frontiers.entry(register).or_default().join(stamp);
        }
        self.joined.insert(
            &stamp.name,
            Joined {
                stamp,
                to: To::Every,
            },
        );
    }

    fn frontier(&self, register: Named<A, B>) -> &Frontier<'a, Both<A, B>> {
        self.frontiers.get(&register).unwrap_or(&self.unwritten)
    }

    fn join_to(&mut self, register: Named<A, B>, stamp: &'a Stamp<Both<A, B>>) {
        self.frontiers.entry(register).or_default().join(stamp);
        let joined = self.joined.entry(&stamp.name).or_insert(Joined {
            stamp,
            to: To::Only(BTreeSet::new()),
        });
        match &mut joined.to {
            To::Every => {}
            To::Only(registers) => {
                registers.insert(register);
            }
        }
    }

    fn reading(&self, register: Named<A, B>) -> Vec<&'a Stamp<Both<A, B>>> {
        match register {
            Side::Left(register) => self.reading_of::<Left>(register),
            Side::Right(register) => self.reading_of::<Right>(register),
        }
    }

    /// The refusal of the event's own schema.
    fn grows(&self, event: &Both<A, B>) -> Result<(), ProdromeError> {
        match event.side() {
            Side::Left(event) => self.grows_of::<Left>(event),
            Side::Right(event) => self.grows_of::<Right>(event),
        }
    }

    fn climbed(&self, earlier: &Self) -> Result<(), ProdromeError> {
        self.climbed_of::<Left>(earlier)?;
        self.climbed_of::<Right>(earlier)
    }

    fn climbing(&self) -> Vec<Named<A, B>> {
        let mut climbing = self.climbing_of::<Left>();
        climbing.extend(self.climbing_of::<Right>());
        climbing
    }
}

impl<'a, A, B> Registers<'a, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    /// The writes of the side `S`, as writes of its schema, each with the
    /// registers of its schema that it joined.
    #[allow(clippy::type_complexity)]
    fn writes<S: Pick<A, B>>(
        &self,
    ) -> Vec<(Stamp<S::Schema>, To<<S::Schema as Schema>::Register>)> {
        self.joined
            .values()
            .filter_map(|joined| {
                let event = S::event(joined.stamp.event.side())?;
                let to = match &joined.to {
                    To::Every => To::Every,
                    To::Only(registers) => {
                        To::Only(registers.iter().copied().filter_map(S::register).collect())
                    }
                };
                Some((joined.stamp.project(event.clone()), to))
            })
            .collect()
    }

    /// The registers of `S`'s product, and none where `S` has no write, so
    /// that an entity lists the registers of its own schema alone.
    fn registers_of<S: Pick<A, B>>(&self) -> Vec<Named<A, B>> {
        let writes = self.writes::<S>();
        if writes.is_empty() {
            return Vec::new();
        }
        let read = product(&writes);
        read.registers().into_iter().map(S::tag).collect()
    }

    /// The reading of `S`'s product, as the writes of this product that
    /// carry it.
    fn reading_of<S: Pick<A, B>>(
        &self,
        register: <S::Schema as Schema>::Register,
    ) -> Vec<&'a Stamp<Both<A, B>>> {
        let writes = self.writes::<S>();
        let read = product(&writes);
        read.reading(register)
            .into_iter()
            .filter_map(|stamp| self.joined.get(&stamp.name))
            .map(|joined| joined.stamp)
            .collect()
    }

    fn grows_of<S: Pick<A, B>>(&self, event: &S::Schema) -> Result<(), ProdromeError> {
        let writes = self.writes::<S>();
        let read = product(&writes);
        read.grows(event)
    }

    fn climbed_of<S: Pick<A, B>>(&self, earlier: &Self) -> Result<(), ProdromeError> {
        let (now, then) = (self.writes::<S>(), earlier.writes::<S>());
        let (now, then) = (product(&now), product(&then));
        now.climbed(&then)
    }

    /// The inflationary registers of `S`'s product, and none where `S` has no
    /// write, as [`Registers::registers_of`].
    fn climbing_of<S: Pick<A, B>>(&self) -> Vec<Named<A, B>> {
        let writes = self.writes::<S>();
        if writes.is_empty() {
            return Vec::new();
        }
        let read = product(&writes);
        read.climbing().into_iter().map(S::tag).collect()
    }

    fn equal<S: Pick<A, B>>(&self, other: &Self) -> bool {
        let (mine, theirs) = (self.writes::<S>(), other.writes::<S>());
        let (mine, theirs) = (product(&mine), product(&theirs));
        mine == theirs
    }
}

/// The product of `E` over `writes`, each joined as it was joined here.
fn product<E: Schema>(writes: &Projected<E>) -> E::Registers<'_> {
    let mut product = E::Registers::default();
    for (stamp, to) in writes {
        match to {
            To::Every => product.join(stamp),
            To::Only(registers) => {
                for register in registers {
                    product.join_to(*register, stamp);
                }
            }
        }
    }
    product
}

/// One side of `Both<A, B>`, as a type: [`Left`] or [`Right`].
trait Pick<A: Schema, B: Schema> {
    type Schema: Schema;

    /// The event of this side, or `None` for an event of the other side.
    fn event(event: &Side<A, B>) -> Option<&Self::Schema>;

    /// The register of this side, or `None` for a register of the other side.
    fn register(register: Named<A, B>) -> Option<<Self::Schema as Schema>::Register>;

    fn tag(register: <Self::Schema as Schema>::Register) -> Named<A, B>;
}

/// The side of `A`.
struct Left;

/// The side of `B`.
struct Right;

impl<A: Schema, B: Schema> Pick<A, B> for Left {
    type Schema = A;

    fn event(event: &Side<A, B>) -> Option<&A> {
        event.as_ref().left()
    }

    fn register(register: Named<A, B>) -> Option<A::Register> {
        register.left()
    }

    fn tag(register: A::Register) -> Named<A, B> {
        Side::Left(register)
    }
}

impl<A: Schema, B: Schema> Pick<A, B> for Right {
    type Schema = B;

    fn event(event: &Side<A, B>) -> Option<&B> {
        event.as_ref().right()
    }

    fn register(register: Named<A, B>) -> Option<B::Register> {
        register.right()
    }

    fn tag(register: B::Register) -> Named<A, B> {
        Side::Right(register)
    }
}
