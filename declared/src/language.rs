//! The schema language: the form of a declared schema, in the literal
//! grammar of SPEC §2, under a closed vocabulary of its own.

use prodrome_data::literal::{parse_literal, print_literal, Call, Table, Value};
use prodrome_data::payload::{bool_field, required, string_field, tuple_field};

use super::{Law, Real, Refusal};

/// The schema language's constructors, name and declared field order. A
/// closed table, as every vocabulary is (§2): a form names nothing else.
const SIGNATURES: &[(&str, &[&str])] = &[
    ("Schema", &["key", "events", "registers"]),
    ("Event", &["name", "fields"]),
    ("Field", &["name", "type"]),
    ("Text", &[]),
    ("Integer", &[]),
    ("Real", &[]),
    ("Instant", &[]),
    ("Reference", &["to"]),
    ("Enum", &["alternatives"]),
    ("List", &["item"]),
    ("Term", &[]),
    ("Register", &["name", "order", "inflationary", "writes"]),
    ("Discrete", &[]),
    ("Total", &["least"]),
    ("Machine", &["covers"]),
    ("Inclusion", &[]),
    ("Write", &["event", "field"]),
];

/// A declared schema as written, before admission checks any law.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Form {
    pub key: String,
    pub events: Vec<Event>,
    pub registers: Vec<Register>,
}

/// One event constructor; its fields are in printed order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub name: String,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub ty: Type,
}

/// A field's type, which constrains its literal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    /// A string.
    Text,
    /// A signed 64-bit integer.
    Integer,
    /// A finite 64-bit float, a [`Real`](crate::Real). Its literal is a float
    /// of SPEC §2 in its canonical print, such as `0.8` or `1.0`. A field of
    /// this type refuses an integer literal (`1`), `-0.0`, and a literal that
    /// is not finite.
    Real,
    /// A `datetime` of SPEC §2.
    Instant,
    /// `Reference()`: an object's name (SPEC §3), 64 lowercase hex digits.
    /// The object may be of any kind, and of another store, so neither an
    /// append nor `verify` checks it.
    Reference,
    /// `Reference(to=…)`: the name of an event of the constructor `to`, which
    /// is an event of this schema, and so of this store's history. An append
    /// refuses a name that the store holds as an object of any other kind.
    /// The append takes a name that the store does not hold, because the
    /// event may arrive later, and `verify` reports each such name until it
    /// does. To name an object of another store, declare `Reference()`.
    ReferenceTo(String),
    /// A string that is one of the alternatives.
    Enum(Vec<String>),
    /// A tuple of values of one type.
    List(Box<Type>),
    /// `Term()`: a term of SPEC §7, such as `Least(terms=(Ref(todo='a'),
    /// Flat(value=0.5)))`. The parse of an event builds the term with the
    /// smart constructors, and it refuses what they refuse. A reference in
    /// the term names an entity of a reading, not an object, so neither an
    /// append nor `verify` checks it.
    Term,
}

/// A register's order (design §3). Each order except `Machine` is a
/// partial order by construction; admission checks that a machine's
/// covering relation is acyclic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Poset {
    /// `a ≤ b` if and only if `a = b`, so every distinct value is a
    /// candidate.
    Discrete,
    /// `Total()`: the order of the numbers, over an integer or a real
    /// field; the reading is the greatest value. The order has no least
    /// value, so a register under it cannot be inflationary.
    Total,
    /// `Total(least=…)`: the order of `Total`, over the numbers at or above
    /// the least value. The least value is an integer over an integer field
    /// and a real over a real field. A write below it is refused, and an
    /// inflationary register under this order reads the least value before
    /// any write.
    TotalFrom(Least),
    /// A finite state machine over an enum's alternatives, given by its
    /// covering relation as `(lower, upper)` pairs; `≤` is the reflexive and
    /// transitive closure of the relation.
    Machine(Vec<(String, String)>),
    /// Lists read as sets, under inclusion.
    Inclusion,
}

/// The least value of a [`Poset::TotalFrom`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Least {
    Integer(i64),
    Real(Real),
}

impl Least {
    fn from_value(value: &Value) -> Result<Least, Refusal> {
        match value {
            Value::Int(int) => int.as_i64().map(Least::Integer).ok_or_else(|| {
                grammar(format!(
                    "the least value {} is outside the 64-bit integers",
                    print_literal(value)
                ))
            }),
            Value::Float(float) => Real::of_literal(*float)
                .map(Least::Real)
                .map_err(|why| grammar(format!("the least value: {why}"))),
            Value::None
            | Value::Bool(_)
            | Value::Str(_)
            | Value::Datetime(_)
            | Value::Timedelta(_)
            | Value::Tuple(_)
            | Value::Call(_) => Err(grammar(format!(
                "the least value of Total(least=…) is a number, an integer such as 0 or a \
                 real such as 0.0, not {}",
                print_literal(value)
            ))),
        }
    }

    fn to_value(self) -> Value {
        match self {
            Least::Integer(int) => Value::int(int),
            Least::Real(real) => real.to_value(),
        }
    }
}

/// A register. Where it is `inflationary`, a write must climb its order
/// (design §3.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Register {
    pub name: String,
    pub order: Poset,
    pub inflationary: bool,
    pub writes: Vec<Write>,
}

/// The event `event` writes its field `field` to the register.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Write {
    pub event: String,
    pub field: String,
}

fn grammar(detail: impl Into<String>) -> Refusal {
    Refusal::new(Law::Grammar, detail)
}

fn call(value: Value, names: &[&str]) -> Result<Call, Refusal> {
    match value {
        Value::Call(call) if names.contains(&call.name.as_str()) => Ok(call),
        other => Err(grammar(format!("expected one of {names:?}, got {other:?}"))),
    }
}

fn text(value: Value) -> Result<String, Refusal> {
    match value {
        Value::Str(text) => Ok(text),
        other => Err(grammar(format!("expected a string, got {other:?}"))),
    }
}

fn each<T>(
    call: &mut Call,
    field: &str,
    read: impl Fn(Value) -> Result<T, Refusal>,
) -> Result<Vec<T>, Refusal> {
    let items = tuple_field(call, field).map_err(|e| grammar(e.to_string()))?;
    items.into_iter().map(read).collect()
}

fn name(call: &mut Call, field: &str) -> Result<String, Refusal> {
    string_field(call, field).map_err(|e| grammar(e.to_string()))
}

impl Form {
    /// Parses `text` in the closed vocabulary of the schema language.
    ///
    /// # Errors
    ///
    /// [`Law::Grammar`]: text that is not one `Schema(...)` of the
    /// language.
    pub fn parse(text: &str) -> Result<Form, Refusal> {
        let value = parse_literal(text, &Table(SIGNATURES)).map_err(|e| grammar(e.to_string()))?;
        let mut schema = call(value, &["Schema"])?;
        Ok(Form {
            key: name(&mut schema, "key")?,
            events: each(&mut schema, "events", Event::from_value)?,
            registers: each(&mut schema, "registers", Register::from_value)?,
        })
    }

    /// The canonical print, with every set sorted, so that two forms of one
    /// schema print as one text. The print keeps the order of the fields,
    /// which is not a set.
    #[must_use]
    pub fn print(&self) -> String {
        print_literal(&self.normalized().to_value())
    }

    fn normalized(&self) -> Form {
        let mut form = self.clone();
        form.events.sort_by(|a, b| a.name.cmp(&b.name));
        for event in &mut form.events {
            for field in &mut event.fields {
                field.ty.normalize();
            }
        }
        form.registers.sort_by(|a, b| a.name.cmp(&b.name));
        for register in &mut form.registers {
            register.writes.sort();
            if let Poset::Machine(covers) = &mut register.order {
                covers.sort();
            }
        }
        form
    }

    fn to_value(&self) -> Value {
        Value::call(
            "Schema",
            vec![
                ("key".to_owned(), Value::str(&self.key)),
                (
                    "events".to_owned(),
                    Value::Tuple(self.events.iter().map(Event::to_value).collect()),
                ),
                (
                    "registers".to_owned(),
                    Value::Tuple(self.registers.iter().map(Register::to_value).collect()),
                ),
            ],
        )
    }
}

impl Event {
    fn from_value(value: Value) -> Result<Event, Refusal> {
        let mut event = call(value, &["Event"])?;
        Ok(Event {
            name: name(&mut event, "name")?,
            fields: each(&mut event, "fields", |value| {
                let mut field = call(value, &["Field"])?;
                Ok(Field {
                    name: name(&mut field, "name")?,
                    ty: Type::from_value(
                        required(&mut field, "type").map_err(|e| grammar(e.to_string()))?,
                    )?,
                })
            })?,
        })
    }

    fn to_value(&self) -> Value {
        let fields = self
            .fields
            .iter()
            .map(|field| {
                Value::call(
                    "Field",
                    vec![
                        ("name".to_owned(), Value::str(&field.name)),
                        ("type".to_owned(), field.ty.to_value()),
                    ],
                )
            })
            .collect();
        Value::call(
            "Event",
            vec![
                ("name".to_owned(), Value::str(&self.name)),
                ("fields".to_owned(), Value::Tuple(fields)),
            ],
        )
    }
}

impl Type {
    fn from_value(value: Value) -> Result<Type, Refusal> {
        let mut ty = call(
            value,
            &[
                "Text",
                "Integer",
                "Real",
                "Instant",
                "Reference",
                "Enum",
                "List",
                "Term",
            ],
        )?;
        Ok(match ty.name.as_str() {
            "Text" => Type::Text,
            "Integer" => Type::Integer,
            "Real" => Type::Real,
            "Instant" => Type::Instant,
            "Reference" => match ty.take("to") {
                None => Type::Reference,
                Some(to) => Type::ReferenceTo(text(to)?),
            },
            "Enum" => Type::Enum(each(&mut ty, "alternatives", text)?),
            "Term" => Type::Term,
            _ => Type::List(Box::new(Type::from_value(
                required(&mut ty, "item").map_err(|e| grammar(e.to_string()))?,
            )?)),
        })
    }

    fn normalize(&mut self) {
        match self {
            Type::Enum(alternatives) => alternatives.sort(),
            Type::List(item) => item.normalize(),
            Type::Text
            | Type::Integer
            | Type::Real
            | Type::Instant
            | Type::Reference
            | Type::ReferenceTo(_)
            | Type::Term => {}
        }
    }

    pub(crate) fn to_value(&self) -> Value {
        match self {
            Type::Text => Value::call("Text", vec![]),
            Type::Integer => Value::call("Integer", vec![]),
            Type::Real => Value::call("Real", vec![]),
            Type::Instant => Value::call("Instant", vec![]),
            Type::Reference => Value::call("Reference", vec![]),
            Type::ReferenceTo(to) => {
                Value::call("Reference", vec![("to".to_owned(), Value::str(to))])
            }
            Type::Enum(alternatives) => Value::call(
                "Enum",
                vec![(
                    "alternatives".to_owned(),
                    Value::Tuple(alternatives.iter().map(Value::str).collect()),
                )],
            ),
            Type::List(item) => Value::call("List", vec![("item".to_owned(), item.to_value())]),
            Type::Term => Value::call("Term", vec![]),
        }
    }
}

impl Register {
    fn from_value(value: Value) -> Result<Register, Refusal> {
        let mut register = call(value, &["Register"])?;
        let mut order = call(
            required(&mut register, "order").map_err(|e| grammar(e.to_string()))?,
            &["Discrete", "Total", "Machine", "Inclusion"],
        )?;
        Ok(Register {
            name: name(&mut register, "name")?,
            order: match order.name.as_str() {
                "Discrete" => Poset::Discrete,
                "Total" => match order.take("least") {
                    None => Poset::Total,
                    Some(least) => Poset::TotalFrom(Least::from_value(&least)?),
                },
                "Inclusion" => Poset::Inclusion,
                _ => Poset::Machine(each(&mut order, "covers", |pair| {
                    let pair = match pair {
                        Value::Tuple(items) => <[Value; 2]>::try_from(items).map_err(Value::Tuple),
                        other => Err(other),
                    };
                    match pair {
                        Ok([lower, upper]) => Ok((text(lower)?, text(upper)?)),
                        Err(pair) => Err(grammar(format!(
                            "a cover is a (lower, upper) pair, got {pair:?}"
                        ))),
                    }
                })?),
            },
            inflationary: bool_field(&mut register, "inflationary")
                .map_err(|e| grammar(e.to_string()))?,
            writes: each(&mut register, "writes", |value| {
                let mut write = call(value, &["Write"])?;
                Ok(Write {
                    event: name(&mut write, "event")?,
                    field: name(&mut write, "field")?,
                })
            })?,
        })
    }

    fn to_value(&self) -> Value {
        let order = match &self.order {
            Poset::Discrete => Value::call("Discrete", vec![]),
            Poset::Total => Value::call("Total", vec![]),
            Poset::TotalFrom(least) => {
                Value::call("Total", vec![("least".to_owned(), least.to_value())])
            }
            Poset::Inclusion => Value::call("Inclusion", vec![]),
            Poset::Machine(covers) => Value::call(
                "Machine",
                vec![(
                    "covers".to_owned(),
                    Value::Tuple(
                        covers
                            .iter()
                            .map(|(lower, upper)| {
                                Value::Tuple(vec![Value::str(lower), Value::str(upper)])
                            })
                            .collect(),
                    ),
                )],
            ),
        };
        let writes = self
            .writes
            .iter()
            .map(|write| {
                Value::call(
                    "Write",
                    vec![
                        ("event".to_owned(), Value::str(&write.event)),
                        ("field".to_owned(), Value::str(&write.field)),
                    ],
                )
            })
            .collect();
        Value::call(
            "Register",
            vec![
                ("name".to_owned(), Value::str(&self.name)),
                ("order".to_owned(), order),
                ("inflationary".to_owned(), Value::Bool(self.inflationary)),
                ("writes".to_owned(), Value::Tuple(writes)),
            ],
        )
    }
}
