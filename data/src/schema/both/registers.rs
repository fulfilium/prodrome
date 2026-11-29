//! The registers of an entity of a composed schema: the product of the
//! entity's own schema, over the writes of that schema that the composed
//! writes lend it.

use std::collections::BTreeMap;

use crate::event::Hash;
use crate::fold::{Frontier, Product, Register as _};
use crate::literal::ProdromeError;
use crate::schema::both::{Both, Listed};
use crate::schema::side::Side;
use crate::schema::Schema;
use crate::stamp::Stamp;

/// A register of `Both<A, B>`: a register of `A` or of `B`.
type Named<A, B> = Side<<A as Schema>::Register, <B as Schema>::Register>;

/// The registers of an entity of `Both<A, B>`: the product of the entity's
/// own schema, `A`'s for a key of `A` and `B`'s for a key of `B`.
///
/// Each write of the entity lends the product a copy of itself at the
/// schema of its side ([`Stamp::lend`]). The stamp makes the copy once and
/// keeps it, so a write is copied once and not for each question. The side's
/// product joins the copies and answers every question about a register, as
/// it answers in a store of its schema alone. Beside it, this product keeps
/// each register's [`Frontier`] of the composed writes, and the composed
/// writes that the side's readings can name.
#[derive(Debug, Clone)]
pub struct Registers<'a, A, B>
where
    A: Schema<Vocabulary: Listed>,
    B: Schema<Vocabulary: Listed>,
{
    side: Sided<'a, A, B>,
    /// The composed writes that a reading of the side's product can name:
    /// the writes of each reading and of each frontier, and those joined
    /// since [`Registers::name`] last let go of the others.
    named: Vec<&'a Stamp<Both<A, B>>>,
    /// How many writes `named` held after it last let go of the others.
    kept: usize,
    /// The frontier of each register that a write joined.
    frontiers: BTreeMap<Named<A, B>, Frontier<'a, Both<A, B>>>,
    /// The frontier of every other register.
    unwritten: Frontier<'a, Both<A, B>>,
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
        Registers::sided(Sided::Unkeyed)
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
        Registers::sided(match key {
            Side::Left(key) => Sided::Left(A::Registers::of(key)),
            Side::Right(key) => Sided::Right(B::Registers::of(key)),
        })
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
                self.frontiers.entry(register).or_default().join(stamp);
            }
            self.name(stamp);
        }
    }

    fn frontier(&self, register: Named<A, B>) -> &Frontier<'a, Both<A, B>> {
        self.frontiers.get(&register).unwrap_or(&self.unwritten)
    }

    /// Joins `stamp` into the register of its side. A register of the
    /// other side joins nothing, because no write of the entity writes it.
    fn join_to(&mut self, register: Named<A, B>, stamp: &'a Stamp<Both<A, B>>) {
        if self.joins(stamp, Into::One(register)) {
            self.frontiers.entry(register).or_default().join(stamp);
            self.name(stamp);
        }
    }

    fn reading(&self, register: Named<A, B>) -> Vec<&'a Stamp<Both<A, B>>> {
        let names: Vec<&Hash> = match (&self.side, register) {
            (Sided::Left(left), Side::Left(register)) => left
                .reading(register)
                .into_iter()
                .map(|stamp| &stamp.name)
                .collect(),
            (Sided::Right(right), Side::Right(register)) => right
                .reading(register)
                .into_iter()
                .map(|stamp| &stamp.name)
                .collect(),
            (Sided::Unkeyed | Sided::Right(_), Side::Left(_))
            | (Sided::Unkeyed | Sided::Left(_), Side::Right(_)) => Vec::new(),
        };
        names
            .into_iter()
            .filter_map(|name| self.named.iter().find(|held| held.name == *name).copied())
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
    fn sided(side: Sided<'a, A, B>) -> Self {
        Registers {
            side,
            named: Vec::new(),
            kept: 0,
            frontiers: BTreeMap::new(),
            unwritten: Frontier::default(),
        }
    }

    /// Joins the write that `stamp` lends into the side's product, `into`
    /// the registers that `into` names, and answers whether the product took
    /// it. A product of no entity takes the side of its first write. A
    /// product of one side takes no write of the other side, because that
    /// write is of another entity, and no register of the other side.
    fn joins(&mut self, stamp: &'a Stamp<Both<A, B>>, into: Into<Named<A, B>>) -> bool {
        if let Sided::Unkeyed = self.side {
            self.side = match stamp.event.side() {
                Side::Left(event) => Sided::Left(A::Registers::of(event.key())),
                Side::Right(event) => Sided::Right(B::Registers::of(event.key())),
            };
        }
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

    /// Keeps `stamp` among the writes that a reading can name. Once the
    /// writes kept have doubled, it lets go of each write that no reading and
    /// no frontier holds any more, so each join costs a constant share of
    /// that work. A write that leaves every reading never comes back to one,
    /// because the reading of more writes is among the reading of fewer and
    /// the new write. So the product holds at most about twice what the
    /// side's product holds, and not every write that it joined.
    fn name(&mut self, stamp: &'a Stamp<Both<A, B>>) {
        self.named.push(stamp);
        if self.named.len() <= 2 * self.kept + 2 {
            return;
        }
        let mut kept: Vec<&Hash> = match &self.side {
            Sided::Unkeyed => Vec::new(),
            Sided::Left(left) => left
                .registers()
                .into_iter()
                .flat_map(|register| left.reading(register))
                .map(|stamp| &stamp.name)
                .collect(),
            Sided::Right(right) => right
                .registers()
                .into_iter()
                .flat_map(|register| right.reading(register))
                .map(|stamp| &stamp.name)
                .collect(),
        };
        kept.extend(
            self.frontiers
                .values()
                .flat_map(|frontier| frontier.writes().iter().copied())
                .map(|stamp| &stamp.name),
        );
        kept.sort_unstable();
        kept.dedup();
        self.named
            .sort_unstable_by(|one, other| one.name.cmp(&other.name));
        self.named.dedup_by(|one, other| one.name == other.name);
        self.named
            .retain(|held| kept.binary_search(&&held.name).is_ok());
        self.kept = self.named.len();
    }
}
