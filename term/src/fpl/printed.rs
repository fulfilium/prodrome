//! The literal bridge: a term or a body as one expression of the grammar of
//! SPEC §2. The grammar's time records carry no arithmetic and `chrono`'s
//! do; they meet here.

use std::convert::Infallible;

use chrono::Duration;

use prodrome_data::event::Hash;
use prodrome_data::literal::{self, print_literal, Call, Finite, ProdromeError};

use super::{datetime_of, err, instant_of, us_of, Delta, FplError, Instant};
use crate::term::schema::{self, signatures, Field, FieldSource, Fields, Slot};
use crate::term::{Argument, Given, Hole, Term};

fn float_value(value: f64) -> literal::Value {
    literal::Value::Float(
        Finite::new(value).expect("a Term's floats are finite: every mk_* refuses the rest"),
    )
}

fn instant_value(t: Instant) -> literal::Value {
    literal::Value::Datetime(datetime_of(t).expect(
        "an instant of a term of the smart constructors is in the years 1..=9999; \
             a normal form is for evaluation and is not printed",
    ))
}

fn delta_value(d: Delta) -> literal::Value {
    literal::Value::Timedelta(
        literal::Timedelta::from_micros(us_of(d))
            .expect("a Term's spans passed admit_span, which is inside timedelta's range"),
    )
}

/// The value of a parameter, `Arg(index=…, sort=…)`.
pub(crate) fn hole_value(hole: &Hole) -> literal::Value {
    literal::Value::call(
        "Arg",
        vec![
            (
                "index".to_owned(),
                literal::Value::int(i64::from(hole.index.0)),
            ),
            ("sort".to_owned(), literal::Value::str(hole.sort.name())),
        ],
    )
}

/// How a print renders the children and the parameters of one stage.
pub(crate) struct Printer<A, H> {
    pub child: fn(&A) -> literal::Value,
    pub hole: fn(&H) -> literal::Value,
}

impl<A, H> Printer<A, H> {
    pub(crate) fn call_value(&self, name: &str, fields: Fields<&A, H>) -> literal::Value {
        literal::Value::call(
            name,
            fields
                .into_iter()
                .map(|(field, slot)| (field.to_owned(), self.slot_value(slot)))
                .collect(),
        )
    }

    fn slot_value(&self, slot: Slot<&A, H>) -> literal::Value {
        match slot {
            Slot::Real(value) => float_value(value),
            Slot::At(t) => instant_value(t),
            Slot::Span(d) => delta_value(d),
            Slot::Text(text) => literal::Value::Str(text),
            Slot::Nothing => literal::Value::None,
            Slot::Child(term) => (self.child)(term),
            Slot::Children(terms) => {
                literal::Value::Tuple(terms.into_iter().map(|term| (self.child)(term)).collect())
            }
            Slot::Rows(row, rows) => literal::Value::Tuple(
                rows.into_iter()
                    .map(|fields| self.call_value(row, fields))
                    .collect(),
            ),
            Slot::Hash(hash) => literal::Value::Str(hash.into_string()),
            Slot::Arguments(args) => {
                literal::Value::Tuple(args.into_iter().map(|arg| self.slot_value(arg)).collect())
            }
            Slot::Arg(hole) => (self.hole)(&hole),
        }
    }
}

/// A field of a call of the literal, `None` or left out being absent.
pub(crate) fn read_field<'a, T>(
    call: &'a Call,
    name: &'static str,
    decode: impl FnOnce(&'a literal::Value) -> Option<T>,
) -> Field<T> {
    Field::new(
        name,
        match call.field(name) {
            None | Some(literal::Value::None) => Ok(None),
            Some(value) => decode(value)
                .map(Some)
                .ok_or_else(|| FplError(format!("{}.{name} is malformed: {value:?}", call.name))),
        },
    )
}

pub(crate) fn real_of(value: &literal::Value) -> Option<f64> {
    match value {
        literal::Value::Float(value) => Some(value.get()),
        literal::Value::Int(int) => int.as_i64().map(|value| value as f64),
        _ => None,
    }
}

pub(crate) fn at_of(value: &literal::Value) -> Option<Instant> {
    match value {
        literal::Value::Datetime(at) => Some(instant_of(*at)),
        _ => None,
    }
}

pub(crate) fn span_of(value: &literal::Value) -> Option<Delta> {
    match value {
        literal::Value::Timedelta(d) => i64::try_from(d.total_micros())
            .ok()
            .map(Duration::microseconds),
        _ => None,
    }
}

pub(crate) fn hash_of(value: &literal::Value) -> Option<Hash> {
    value.as_str().and_then(|text| Hash::new(text).ok())
}

/// The rows of the tuple `items`, each a call of `row` read by `read`.
pub(crate) fn rows_of<'a, T>(
    items: &'a [literal::Value],
    row: &'static str,
    mut read: impl FnMut(&'a Call) -> Result<T, FplError>,
) -> Result<Vec<T>, FplError> {
    items
        .iter()
        .map(|item| match item.as_call() {
            Some(call) if call.name == row => read(call),
            _ => err(format!("expected a {row}(...), got {item:?}")),
        })
        .collect()
}

/// One argument of a call as its literal reads, with its term not yet
/// built: a constructor is a term, a number is a number, and each other
/// literal is the kind of its name.
pub(crate) fn argument_of(item: &literal::Value) -> Result<Argument<&literal::Value>, FplError> {
    let malformed = || FplError(format!("a call's argument is malformed: {item:?}"));
    match item {
        literal::Value::Call(_) => Ok(Argument::Term(item)),
        literal::Value::Float(_) | literal::Value::Int(_) => {
            real_of(item).map(Argument::Number).ok_or_else(malformed)
        }
        literal::Value::Datetime(at) => Ok(Argument::At(instant_of(*at))),
        literal::Value::Timedelta(_) => span_of(item).map(Argument::Span).ok_or_else(malformed),
        literal::Value::Str(entity) => Ok(Argument::Entity(entity.clone())),
        literal::Value::None | literal::Value::Bool(_) | literal::Value::Tuple(_) => {
            Err(malformed())
        }
    }
}

/// A call's fields, `None` or left out being absent.
struct CallSource<'a>(&'a Call);

impl FieldSource for CallSource<'_> {
    type Scalars = Given;
    type Child = Term;

    fn real(&mut self, name: &'static str) -> Field<f64> {
        read_field(self.0, name, real_of)
    }

    fn at(&mut self, name: &'static str) -> Field<Instant> {
        read_field(self.0, name, at_of)
    }

    fn span(&mut self, name: &'static str) -> Field<Delta> {
        read_field(self.0, name, span_of)
    }

    fn entity(&mut self, name: &'static str) -> Result<String, FplError> {
        self.text(name).or_default()
    }

    fn text(&mut self, name: &'static str) -> Field<String> {
        read_field(self.0, name, |value| value.as_str().map(str::to_owned))
    }

    fn hash(&mut self, name: &'static str) -> Field<Hash> {
        read_field(self.0, name, hash_of)
    }

    fn child(&mut self, name: &'static str) -> Field<Term> {
        read_field(self.0, name, Some).and_then(Term::from_value)
    }

    fn children(&mut self, name: &'static str) -> Field<Vec<Term>> {
        read_field(self.0, name, literal::Value::as_tuple)
            .and_then(|items| items.iter().map(Term::from_value).collect())
    }

    fn arguments(&mut self, name: &'static str) -> Field<Vec<Argument<Term>>> {
        read_field(self.0, name, literal::Value::as_tuple).and_then(|items| {
            items
                .iter()
                .map(|item| {
                    let arg = argument_of(item)?;
                    arg.traverse(|term| Term::from_value(term))
                })
                .collect()
        })
    }

    fn rows<T>(
        &mut self,
        name: &'static str,
        row: &'static str,
        mut read: impl FnMut(&mut Self) -> Result<T, FplError>,
    ) -> Field<Vec<T>> {
        read_field(self.0, name, literal::Value::as_tuple)
            .and_then(|items| rows_of(items, row, |call| read(&mut CallSource(call))))
    }
}

fn never(never: &Infallible) -> literal::Value {
    match *never {}
}

impl Term {
    /// The term as one expression of the grammar of SPEC §2.
    pub fn to_value(&self) -> literal::Value {
        let (kind, fields) = schema::fields(self.out());
        Printer {
            child: Term::to_value,
            hole: never,
        }
        .call_value(kind, fields)
    }

    /// The term that one expression of the grammar of SPEC §2 denotes, built
    /// by the smart constructors. A call is read in its literal form: the
    /// parse holds no body to check it against.
    pub fn from_value(value: &literal::Value) -> Result<Term, FplError> {
        let call = value
            .as_call()
            .ok_or_else(|| FplError(format!("expected a term constructor, got {value:?}")))?;
        schema::build(&call.name, &mut CallSource(call))
    }
}

/// A term in a field of a stored type: an optional spec, for one. The FPL
/// signature table ([`schema::fields`] and [`schema::build`]) gives the
/// print and the read, so the impl is written here and not derived.
impl literal::codec::Literal for Term {
    fn to_value(&self) -> literal::Value {
        Term::to_value(self)
    }

    fn from_value(value: &literal::Value) -> Result<Term, ProdromeError> {
        Ok(Term::from_value(value)?)
    }
}

/// The canonical print of a term (SPEC §2).
pub fn print_term(term: &Term) -> String {
    print_literal(&term.to_value())
}

/// The inverse of [`print_term`], through the smart constructors.
pub fn parse_term(text: &str) -> Result<Term, FplError> {
    Term::from_value(&literal::parse_literal(text, signatures())?)
}
