//! The registers of an entity of a composed schema: the product of the
//! entity's own schema, over the writes of that schema that the composed
//! writes lend it.

use crate::event::Hash;
use crate::fold::{Frontier, Product, Register as _};
use crate::literal::ProdromeError;
use crate::schema::both::{Both, Listed};
use crate::schema::side::Side;
use crate::schema::Schema;
use crate::stamp::Stamp;

/// A register of `Both<A, B>`: a register of `A` or of `B`.
type Named<A, B> = Side<<A as Schema>::Register, <B as Schema>::Register>;

/// A register of `Both<A, B>`, and its frontier of composed writes.
type Held<'a, A, B> = (Named<A, B>, Frontier<'a, Both<A, B>>);

/// The registers of an entity of `Both<A, B>`: the product of the entity's
/// own schema, `A`'s for a key of `A` and `B`'s for a key of `B`.
///
/// Each write of the entity lends the product a copy of itself at the
/// schema of its side. The stamp makes the copy once and keeps it, so a
/// write is copied once and not for each question. The side's product joins
/// the copies and answers every question about a register, as it answers in
/// a store of its schema alone. Beside it, this product keeps
/// each register's [`Frontier`] of the composed writes, and the entity's
/// stream, in which it finds the composed write of each lent write that a
/// reading names.
#[derive(Debug, Clone)]
pub struct Registers<'a, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    side: Sided<'a, A, B>,
    /// Where the product finds the composed write that a lent write of a
    /// reading was copied from.
    writes: Writes<'a, A, B>,
    /// The frontier of each register that a write joined.
    /// A schema has few registers, so a list costs less than a map.
    frontiers: Vec<Held<'a, A, B>>,
    /// The frontier of every other register.
    unwritten: Frontier<'a, Both<A, B>>,
}

/// Where a product finds the composed writes that its readings name.
#[derive(Debug, Clone)]
enum Writes<'a, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    /// The entity's stream ([`Product::of_stream`]), in the order of the
    /// writes' places. A lent write keeps the place of its composed write,
    /// so a binary search by place finds it.
    Stream(&'a [Stamp<Both<A, B>>]),
    /// Every write that the product joined, for a product that a program
    /// made without a stream.
    Joined(Vec<&'a Stamp<Both<A, B>>>),
}

/// Which registers a write joins.
#[derive(Debug, Clone, Copy)]
enum Into<R> {
    /// Every register that the write names, and every component that its
    /// schema's product routes itself ([`Product::join`]).
    Every,
    /// This register alone ([`Product::join_to`]).
    One(R),
}

/// The product of the entity's schema.
#[derive(Debug, Clone)]
enum Sided<'a, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    /// The product of no entity ([`Default`]): it has no write, and no key
    /// gives its side. A first write gives it the write's side.
    Unkeyed,
    Left(A::Registers<'a>),
    Right(B::Registers<'a>),
}

impl<A, B> Default for Registers<'_, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    fn default() -> Self {
        Registers::sided(Sided::Unkeyed, Writes::Joined(Vec::new()))
    }
}

/// Two products are equal where their sides' products are equal. The
/// product of no entity is equal to the empty product of each side.
impl<A, B> PartialEq for Registers<'_, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    fn eq(&self, other: &Self) -> bool {
        match (&self.side, &other.side) {
            (Sided::Unkeyed, Sided::Unkeyed) => true,
            (Sided::Left(mine), Sided::Left(theirs)) => mine == theirs,
            (Sided::Right(mine), Sided::Right(theirs)) => mine == theirs,
            (Sided::Unkeyed, Sided::Left(left)) | (Sided::Left(left), Sided::Unkeyed) => {
                *left == A::Registers::default()
            }
            (Sided::Unkeyed, Sided::Right(right)) | (Sided::Right(right), Sided::Unkeyed) => {
                *right == B::Registers::default()
            }
            (Sided::Left(_), Sided::Right(_)) | (Sided::Right(_), Sided::Left(_)) => false,
        }
    }
}

impl<'a, A, B> Product<'a> for Registers<'a, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    type Schema = Both<A, B>;

    /// The empty product of the schema that `key` is a key of.
    fn of(key: &Side<A::Key, B::Key>) -> Self {
        Registers::sided(Registers::side_of(key), Writes::Joined(Vec::new()))
    }

    /// The empty product of the schema of the stream's key, which finds the
    /// writes of its readings in `stream`.
    fn of_stream(stream: &'a [Stamp<Both<A, B>>]) -> Self {
        let side = stream.first().map_or(Sided::Unkeyed, |stamp| {
            Registers::side_of(stamp.event.key())
        });
        Registers::sided(side, Writes::Stream(stream))
    }

    /// The registers of the side's product.
    fn registers(&self) -> Vec<Named<A, B>> {
        match &self.side {
            Sided::Unkeyed => Vec::new(),
            Sided::Left(left) => left.registers().into_iter().map(Side::Left).collect(),
            Sided::Right(right) => right.registers().into_iter().map(Side::Right).collect(),
        }
    }

    fn join(&mut self, stamp: &'a Stamp<Both<A, B>>) {
        if self.joins(stamp, Into::Every) {
            for register in stamp.event.writes() {
                self.frontier_of(register).join(stamp);
            }
        }
    }

    fn frontier(&self, register: Named<A, B>) -> &Frontier<'a, Both<A, B>> {
        self.frontiers
            .iter()
            .find(|(held, _)| *held == register)
            .map_or(&self.unwritten, |(_, frontier)| frontier)
    }

    /// Joins `stamp` into the register of its side. A register of the
    /// other side joins nothing, because no write of the entity writes it.
    fn join_to(&mut self, register: Named<A, B>, stamp: &'a Stamp<Both<A, B>>) {
        if self.joins(stamp, Into::One(register.clone())) {
            self.frontier_of(register).join(stamp);
        }
    }

    /// The conflict of the side's product. A lent write keeps the name of
    /// its composed write.
    fn conflict(&self, register: Named<A, B>) -> Option<Vec<Hash>> {
        match (&self.side, register) {
            (Sided::Left(left), Side::Left(register)) => left.conflict(register),
            (Sided::Right(right), Side::Right(register)) => right.conflict(register),
            (Sided::Unkeyed | Sided::Right(_), Side::Left(_))
            | (Sided::Unkeyed | Sided::Left(_), Side::Right(_)) => None,
        }
    }

    fn reading(&self, register: Named<A, B>) -> Vec<&'a Stamp<Both<A, B>>> {
        let lent: Vec<(&Hash, usize)> = match (&self.side, register) {
            (Sided::Left(left), Side::Left(register)) => left
                .reading(register)
                .into_iter()
                .map(|stamp| (&stamp.name, stamp.position()))
                .collect(),
            (Sided::Right(right), Side::Right(register)) => right
                .reading(register)
                .into_iter()
                .map(|stamp| (&stamp.name, stamp.position()))
                .collect(),
            (Sided::Unkeyed | Sided::Right(_), Side::Left(_))
            | (Sided::Unkeyed | Sided::Left(_), Side::Right(_)) => Vec::new(),
        };
        lent.into_iter()
            .filter_map(|(name, position)| self.writes.find(name, position))
            .collect()
    }

    /// The refusal of the side's product. An event of a side that the product
    /// holds no write of is asked of that side's empty product.
    fn grows(&self, event: &Both<A, B>) -> Result<(), ProdromeError> {
        match (&self.side, event.side()) {
            (Sided::Left(left), Side::Left(event)) => left.grows(event),
            (Sided::Right(right), Side::Right(event)) => right.grows(event),
            (Sided::Unkeyed | Sided::Right(_), Side::Left(event)) => {
                A::Registers::of(event.key()).grows(event)
            }
            (Sided::Unkeyed | Sided::Left(_), Side::Right(event)) => {
                B::Registers::of(event.key()).grows(event)
            }
        }
    }

    /// Law 32 on the side's product. A product of no write, or of the other
    /// side, has read nothing that this product could fall below.
    fn climbed(&self, earlier: &Self) -> Result<(), ProdromeError> {
        match (&self.side, &earlier.side) {
            (Sided::Left(now), Sided::Left(then)) => now.climbed(then),
            (Sided::Right(now), Sided::Right(then)) => now.climbed(then),
            (Sided::Unkeyed, Sided::Left(then)) => A::Registers::default().climbed(then),
            (Sided::Unkeyed, Sided::Right(then)) => B::Registers::default().climbed(then),
            (Sided::Unkeyed | Sided::Left(_) | Sided::Right(_), Sided::Unkeyed)
            | (Sided::Left(_), Sided::Right(_))
            | (Sided::Right(_), Sided::Left(_)) => Ok(()),
        }
    }

    fn climbing(&self) -> Vec<Named<A, B>> {
        match &self.side {
            Sided::Unkeyed => Vec::new(),
            Sided::Left(left) => left.climbing().into_iter().map(Side::Left).collect(),
            Sided::Right(right) => right.climbing().into_iter().map(Side::Right).collect(),
        }
    }
}

impl<'a, A, B> Registers<'a, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    fn sided(side: Sided<'a, A, B>, writes: Writes<'a, A, B>) -> Self {
        Registers {
            side,
            writes,
            frontiers: Vec::new(),
            unwritten: Frontier::default(),
        }
    }

    /// The frontier of `register`, which a write joins.
    fn frontier_of(&mut self, register: Named<A, B>) -> &mut Frontier<'a, Both<A, B>> {
        let at = match self
            .frontiers
            .iter()
            .position(|(held, _)| *held == register)
        {
            Some(at) => at,
            None => {
                self.frontiers.push((register, Frontier::default()));
                self.frontiers.len() - 1
            }
        };
        &mut self.frontiers[at].1
    }

    /// The empty product of the schema that `key` is a key of.
    fn side_of(key: &Side<A::Key, B::Key>) -> Sided<'a, A, B> {
        match key {
            Side::Left(key) => Sided::Left(A::Registers::of(key)),
            Side::Right(key) => Sided::Right(B::Registers::of(key)),
        }
    }

    /// Joins the write that `stamp` lends into the side's product, `into`
    /// the registers that `into` names, and answers whether the product took
    /// it. A product of no entity takes the side of its first write. A
    /// product of one side takes no write of the other side, because that
    /// write is of another entity, and no register of the other side.
    fn joins(&mut self, stamp: &'a Stamp<Both<A, B>>, into: Into<Named<A, B>>) -> bool {
        if let Sided::Unkeyed = self.side {
            self.side = Registers::side_of(stamp.event.key());
        }
        let joined = self.join_side(stamp, into);
        if joined {
            match &mut self.writes {
                Writes::Stream(_) => {}
                Writes::Joined(writes) => writes.push(stamp),
            }
        }
        joined
    }

    /// [`Registers::joins`] into the side's product alone.
    fn join_side(&mut self, stamp: &'a Stamp<Both<A, B>>, into: Into<Named<A, B>>) -> bool {
        match (&mut self.side, stamp.event.side()) {
            (Sided::Left(product), Side::Left(event)) => {
                match (stamp.lend(|| event.clone()), into) {
                    (Some(lent), Into::Every) => product.join(lent),
                    (Some(lent), Into::One(Side::Left(register))) => {
                        product.join_to(register, lent);
                    }
                    (Some(_), Into::One(Side::Right(_))) | (None, _) => return false,
                }
                true
            }
            (Sided::Right(product), Side::Right(event)) => {
                match (stamp.lend(|| event.clone()), into) {
                    (Some(lent), Into::Every) => product.join(lent),
                    (Some(lent), Into::One(Side::Right(register))) => {
                        product.join_to(register, lent);
                    }
                    (Some(_), Into::One(Side::Left(_))) | (None, _) => return false,
                }
                true
            }
            (Sided::Unkeyed | Sided::Left(_), Side::Right(_))
            | (Sided::Unkeyed | Sided::Right(_), Side::Left(_)) => false,
        }
    }
}

impl<'a, A, B> Writes<'a, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    /// The composed write named `name` at `position`.
    fn find(&self, name: &Hash, position: usize) -> Option<&'a Stamp<Both<A, B>>> {
        match self {
            Writes::Stream(stream) => stream
                .binary_search_by_key(&position, Stamp::position)
                .ok()
                .map(|at| &stream[at])
                .filter(|stamp| stamp.name == *name),
            Writes::Joined(writes) => writes.iter().find(|stamp| stamp.name == *name).copied(),
        }
    }
}
