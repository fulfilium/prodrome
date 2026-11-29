//! Two small schemas of the tests of a composed schema (`../all/both.rs`)
//! and of `../../examples/both_cost.rs`: MARK, whose one register may go
//! back, and PEAK, whose one register is inflationary.

use std::convert::Infallible;

use prodrome::event::Actor;
use prodrome::fold::sole::{One, Only, Sole, Whole};
use prodrome::fold::{Climb, Inflationary, Order, RegisterType};
use prodrome::literal::codec::{no_arm, Constructor, Fields, Literal};
use prodrome::literal::{Datetime, ProdromeError, Value};
use prodrome::schema::both::{Both, Union};
use prodrome::schema::headed::{Body, Constructors, Event as HeadedEvent};

const MARKED: Constructor = ("Marked", &["item", "at", "actor", "mark"]);
const GLANCED: Constructor = ("Glanced", &["item", "at", "actor"]);

/// What an event of the MARK schema says of its item: a new mark, which
/// writes the item's one register, or a glance, which writes none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Marking {
    Marked(String),
    Glanced,
}

/// The MARK schema: `Marked(item, at, actor, mark)` and `Glanced(item, at,
/// actor)`. Its register may go back, so two concurrent marks conflict.
pub type Mark = HeadedEvent<Marking>;

impl Body for Marking {
    type Key = String;
    type Register = Only;
    type Registers<'a> = One<'a, Whole<Mark>>;
    type Refusal = Infallible;

    const NAME: &'static str = "Marking";

    const EVENTS: &'static [Constructor] = &[MARKED, GLANCED];

    fn writes(&self) -> impl Iterator<Item = Only> {
        match self {
            Marking::Marked(_) => Some(Only),
            Marking::Glanced => None,
        }
        .into_iter()
    }

    fn fields(&self) -> (Constructor, Vec<Value>) {
        match self {
            Marking::Marked(mark) => (MARKED, vec![mark.to_value()]),
            Marking::Glanced => (GLANCED, Vec::new()),
        }
    }

    fn parse(fields: &Fields<'_>) -> Result<Mark, ProdromeError> {
        let marking = match fields.name() {
            "Marked" => Marking::Marked(fields.get("mark")?),
            "Glanced" => Marking::Glanced,
            other => return Err(no_arm(Self::NAME, other)),
        };
        Ok(HeadedEvent::of(
            fields.get("item")?,
            fields.get("at")?,
            fields.get("actor")?,
            marking,
        ))
    }
}

const RAISED: Constructor = ("Raised", &["peak", "at", "actor", "height"]);

/// The height of a peak, which only rises.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Height(u64);

impl Order for Height {
    fn le(&self, other: &Self) -> bool {
        self.0 <= other.0
    }
}

impl Inflationary for Height {}

/// The PEAK schema: `Raised(peak, at, actor, height)`. Its one register is
/// inflationary, so an append refuses a height below the reading.
pub type Peak = HeadedEvent<Height>;

/// The register type of a peak's height.
pub struct Rises;

impl RegisterType<Peak> for Rises {
    type Value<'e> = Height;

    fn value(event: &Peak) -> Option<Height> {
        Some(*event.body())
    }
}

impl Sole for Rises {
    type Schema = Peak;
    type Held<'a> = Climb<'a, Peak>;
}

impl Body for Height {
    type Key = String;
    type Register = Only;
    type Registers<'a> = One<'a, Rises>;
    type Refusal = Infallible;

    const NAME: &'static str = "Height";

    const EVENTS: &'static [Constructor] = &[RAISED];

    fn writes(&self) -> impl Iterator<Item = Only> {
        std::iter::once(Only)
    }

    fn fields(&self) -> (Constructor, Vec<Value>) {
        (RAISED, vec![self.0.to_value()])
    }

    fn parse(fields: &Fields<'_>) -> Result<Peak, ProdromeError> {
        Ok(HeadedEvent::of(
            fields.get("peak")?,
            fields.get("at")?,
            fields.get("actor")?,
            Height(fields.get("height")?),
        ))
    }
}

/// The two small schemas, composed.
pub type Pair = Both<Mark, Peak>;

pub fn pair() -> Union<Constructors<Marking>, Constructors<Height>> {
    Union::new(Constructors::default(), Constructors::default()).expect("the names are disjoint")
}

pub fn actor(name: &str) -> Actor {
    Actor::new(name).expect("a valid actor")
}

pub fn marked(item: &str, at: Datetime, by: &str, mark: &str) -> Mark {
    HeadedEvent::of(
        item.to_owned(),
        at,
        actor(by),
        Marking::Marked(mark.to_owned()),
    )
}

pub fn raised(peak: &str, at: Datetime, by: &str, height: u64) -> Peak {
    HeadedEvent::of(peak.to_owned(), at, actor(by), Height(height))
}
