//! The DEPOSIT schema, beside the tests rather than in one: an item whose
//! content is held in sealed slots (`prodrome::slot`), for the laws of
//! sealed slots (SPEC §3, laws 142 to 145). A deposit holds a tuple of
//! slots, each sealed under one key. A label is clear text. A husk drops
//! each slot to the name of its key.
//!
//! The letter schema (`letter.rs`) has its own sealed parts, with no
//! cipher, because the vectors of `conformance/husk.py` hold its prints.

use prodrome::event::{Actor, Hash};
use prodrome::fold::{Discrete, Frontier, Product, Register, RegisterType};
use prodrome::literal::codec::Constructor;
use prodrome::literal::{Call, Datetime, ProdromeError, Signature, Table, Value, Vocabulary};
use prodrome::payload::{datetime_field, string_field, tuple_field};
use prodrome::registers::Stamp;
use prodrome::schema::Schema;
use prodrome::slot::{Slot, DROPPED, SEALED};
use prodrome::store::{HuskObject, Husking, Other};

/// An item's name: any text.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub String);

/// What an event says beside its item, instant and actor.
#[derive(Debug, Clone, PartialEq)]
pub enum Says {
    /// The item's content, in slots.
    Deposited(Vec<Slot>),
    /// The item's label, in the clear.
    Labelled(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Deposit {
    pub item: Id,
    pub at: Datetime,
    pub actor: Actor,
    pub says: Says,
}

impl Deposit {
    /// The slots of the event, none for a label.
    pub fn slots(&self) -> &[Slot] {
        match &self.says {
            Says::Deposited(slots) => slots,
            Says::Labelled(_) => &[],
        }
    }
}

/// The events' constructors and a whole's slot: what a store reads.
const SIGNATURES: &[Constructor] = &[
    ("Deposited", &["item", "at", "actor", "slots"]),
    ("Labelled", &["item", "at", "actor", "label"]),
    SEALED,
];

/// The events' constructors and a husk's slot.
const HUSK_SIGNATURES: &[Constructor] = &[
    ("Deposited", &["item", "at", "actor", "slots"]),
    ("Labelled", &["item", "at", "actor", "label"]),
    DROPPED,
];

#[derive(Debug, Clone, Default)]
pub struct DepositVocabulary;

impl Vocabulary for DepositVocabulary {
    fn signature(&self, name: &str) -> Option<Signature<'_>> {
        Table(SIGNATURES).find(name)
    }
}

#[derive(Debug, Clone, Default)]
pub struct HuskVocabulary;

impl Vocabulary for HuskVocabulary {
    fn signature(&self, name: &str) -> Option<Signature<'_>> {
        Table(HUSK_SIGNATURES).find(name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Field {
    Content,
    Label,
}

pub struct ContentRegister;
pub struct LabelRegister;

/// The content register reads the key of each slot, so a whole and its
/// husk write one value.
impl RegisterType<Deposit> for ContentRegister {
    type Value<'e> = Discrete<Vec<&'e Hash>>;
    fn value(event: &Deposit) -> Option<Discrete<Vec<&Hash>>> {
        match &event.says {
            Says::Deposited(slots) => Some(Discrete(slots.iter().map(Slot::key).collect())),
            Says::Labelled(_) => None,
        }
    }
}

impl RegisterType<Deposit> for LabelRegister {
    type Value<'e> = Discrete<&'e str>;
    fn value(event: &Deposit) -> Option<Discrete<&str>> {
        match &event.says {
            Says::Labelled(label) => Some(Discrete(label.as_str())),
            Says::Deposited(_) => None,
        }
    }
}

/// An item's registers: a product of two frontiers.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Registers<'a> {
    content: Frontier<'a, Deposit>,
    label: Frontier<'a, Deposit>,
}

impl<'a> Product<'a> for Registers<'a> {
    type Schema = Deposit;

    fn registers(&self) -> Vec<Field> {
        vec![Field::Content, Field::Label]
    }

    fn frontier(&self, field: Field) -> &Frontier<'a, Deposit> {
        match field {
            Field::Content => &self.content,
            Field::Label => &self.label,
        }
    }

    fn join_to(&mut self, field: Field, stamp: &'a Stamp<Deposit>) {
        match field {
            Field::Content => self.content.join(stamp),
            Field::Label => self.label.join(stamp),
        }
    }

    fn reading(&self, field: Field) -> Vec<&'a Stamp<Deposit>> {
        match field {
            Field::Content => self.content.reading::<ContentRegister>(),
            Field::Label => self.label.reading::<LabelRegister>(),
        }
    }

    fn grows(&self, _: &Deposit) -> Result<(), ProdromeError> {
        Ok(())
    }

    fn climbed(&self, _: &Self) -> Result<(), ProdromeError> {
        Ok(())
    }

    fn climbing(&self) -> Vec<Field> {
        Vec::new()
    }
}

fn field(name: &str, value: Value) -> (String, Value) {
    (name.to_owned(), value)
}

/// The event that `value` prints. The vocabulary that parsed `value`
/// decides which form of a slot it holds.
fn deposit(value: Value) -> Result<Deposit, ProdromeError> {
    let mut call: Call = prodrome::literal::codec::call(value)?;
    let call = &mut call;
    let says = match call.name.as_str() {
        "Deposited" => Says::Deposited(
            tuple_field(call, "slots")?
                .into_iter()
                .map(Slot::from_value)
                .collect::<Result<_, _>>()?,
        ),
        "Labelled" => Says::Labelled(string_field(call, "label")?),
        other => return Err(prodrome::literal::codec::no_arm("Deposit", other)),
    };
    Ok(Deposit {
        item: Id(string_field(call, "item")?),
        at: datetime_field(call, "at")?,
        actor: Actor::new(string_field(call, "actor")?)?,
        says,
    })
}

impl Schema for Deposit {
    type Vocabulary = DepositVocabulary;
    type Key = Id;
    type Register = Field;
    type Registers<'a> = Registers<'a>;

    fn registers(_: &DepositVocabulary) -> Vec<Field> {
        vec![Field::Content, Field::Label]
    }

    fn to_value(&self) -> Value {
        let (name, last) = match &self.says {
            Says::Deposited(slots) => (
                "Deposited",
                field(
                    "slots",
                    Value::Tuple(slots.iter().map(Slot::to_value).collect()),
                ),
            ),
            Says::Labelled(label) => ("Labelled", field("label", Value::str(label.as_str()))),
        };
        Value::call(
            name,
            vec![
                field("item", Value::str(self.item.0.as_str())),
                field("at", Value::Datetime(self.at)),
                field("actor", Value::str(self.actor.as_str())),
                last,
            ],
        )
    }

    /// A whole: its vocabulary has no `DroppedSlot`, so a husk's print
    /// never parses as a whole.
    fn from_value(_: &DepositVocabulary, value: Value) -> Result<Deposit, ProdromeError> {
        deposit(value)
    }

    fn key(&self) -> &Id {
        &self.item
    }

    fn at(&self) -> Datetime {
        self.at
    }

    fn actor(&self) -> &Actor {
        &self.actor
    }

    fn writes(&self) -> impl Iterator<Item = Field> {
        std::iter::once(match self.says {
            Says::Deposited(_) => Field::Content,
            Says::Labelled(_) => Field::Label,
        })
    }

    fn husk(print: &Other<'_>) -> Option<HuskObject<Self>> {
        HuskObject::of_other(print).ok()
    }

    fn filled(&self) -> Deposit {
        match &self.says {
            Says::Deposited(slots) => Deposit {
                says: Says::Deposited(slots.iter().map(Slot::filled).collect()),
                ..self.clone()
            },
            Says::Labelled(_) => self.clone(),
        }
    }
}

impl Husking for Deposit {
    type Seal = Hash;
    type Husks = HuskVocabulary;

    fn drop_sealed(&self) -> Option<Deposit> {
        let slots = self.slots();
        slots
            .iter()
            .any(|slot| matches!(slot, Slot::Sealed(_)))
            .then(|| Deposit {
                says: Says::Deposited(slots.iter().map(Slot::dropped).collect()),
                ..self.clone()
            })
    }

    /// The husk vocabulary has no `SealedSlot`, so every slot that
    /// `value` holds is dropped.
    fn read_dropped(value: Value) -> Result<Deposit, ProdromeError> {
        deposit(value)
    }

    fn sealed_under(&self) -> impl Iterator<Item = &Hash> {
        self.slots().iter().map(Slot::key)
    }
}

/// The stored names of the deposit schema. A changed name of a constructor
/// or a field, or a changed order of the fields, fails this test.
#[test]
fn the_deposit_schema_pins_its_stored_names() {
    prodrome::literal::codec::assert_pinned(
        SIGNATURES,
        "
        Deposited(item, at, actor, slots)
        Labelled(item, at, actor, label)
        SealedSlot(key, nonce, box)
        ",
    );
    prodrome::literal::codec::assert_pinned(
        HUSK_SIGNATURES,
        "
        Deposited(item, at, actor, slots)
        Labelled(item, at, actor, label)
        DroppedSlot(key)
        ",
    );
}
