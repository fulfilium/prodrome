//! A body as one expression of the grammar of SPEC §2: its print and its
//! parse (`docs/design-kernel-definitions.md`, section 2).
//!
//! The parse reads text that any program may have written, so it finds the
//! refusals of all three rules of `mk_body`. It reports the first rule that
//! fails, in the rules' order: rule 1 over every parameter of the text,
//! then a parameter at a field of another sort (rule 2), then a name at an
//! entity field or a `RefIn` (rule 3).

use prodrome_data::event::Hash;
use prodrome_data::literal::codec::Literal;
use prodrome_data::literal::{self, print_literal, Call, ProdromeError};
use thiserror::Error;

use super::printed::{
    argument_of, at_of, hash_of, hole_value, read_field, real_of, rows_of, span_of, Printer,
};
use super::FplError;
use crate::term::body::sorts_of;
use crate::term::schema::{body_fields, signatures, written, Field, FieldSource, Listing, Written};
use crate::term::{
    mk_body, Argument, At, Body, BodyF, Draft, Hole, Holed, Inadmissible, KernelF, Number, Param,
    Sort, Span,
};

/// Why a text is not a body: it is not a body's literal, or `mk_body`
/// refuses the body that it writes.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BodyError {
    #[error(transparent)]
    Literal(#[from] FplError),
    #[error(transparent)]
    Inadmissible(#[from] Inadmissible),
}

/// The canonical print of a body (SPEC §2): the print of a term, with each
/// parameter as `Arg(index=…, sort=…)`.
#[must_use]
pub fn print_body(body: &Body) -> String {
    print_literal(&body.to_value())
}

/// The body that `text` writes, admitted by [`mk_body`].
///
/// # Errors
///
/// Returns [`BodyError::Literal`] where `text` is not the literal of a body,
/// and [`BodyError::Inadmissible`] with the first rule of `mk_body` that the
/// body breaks.
pub fn parse_body(text: &str) -> Result<Body, BodyError> {
    let value = literal::parse_literal(text, signatures()).map_err(FplError::from)?;
    Body::from_value(&value)
}

impl Body {
    /// The body as one expression of the grammar of SPEC §2.
    #[must_use]
    pub fn to_value(&self) -> literal::Value {
        self.draft().to_value()
    }

    /// The body that one expression of the grammar of SPEC §2 writes,
    /// admitted by [`mk_body`], as [`parse_body`] reads its text.
    ///
    /// # Errors
    ///
    /// [`parse_body`]'s, for the expression.
    pub fn from_value(value: &literal::Value) -> Result<Body, BodyError> {
        let mut holes = Vec::new();
        holes_of(value, &mut holes)?;
        sorts_of(holes)?;
        let mut refusal = None;
        let draft = draft_of(value, ROOT, &mut refusal);
        match (refusal, draft) {
            (Some(refusal), _) => Err(refusal.into()),
            (None, draft) => Ok(mk_body(draft?)?),
        }
    }
}

/// A body in a field of a stored type: the body of a `Defined`. The parse
/// admits the body through [`mk_body`], so an event whose body it refuses
/// does not parse.
impl Literal for Body {
    fn to_value(&self) -> literal::Value {
        Body::to_value(self)
    }

    fn from_value(value: &literal::Value) -> Result<Body, ProdromeError> {
        Body::from_value(value).map_err(|refusal| ProdromeError::invalid(refusal.to_string()))
    }
}

/// The place of the root of a body: the field `body` of the event that
/// holds it.
const ROOT: (&str, &str) = ("Defined", "body");

impl Draft {
    /// The body as one expression of the grammar of SPEC §2.
    pub fn to_value(&self) -> literal::Value {
        match body_fields(self.out()) {
            Listing::Construct(kind, fields) => Printer {
                child: Draft::to_value,
                hole: hole_value,
            }
            .call_value(kind, fields),
            Listing::Hole(hole) => hole_value(&hole),
        }
    }
}

/// Every parameter that `value` writes, in the order of the text.
fn holes_of(value: &literal::Value, holes: &mut Vec<Hole>) -> Result<(), FplError> {
    match value {
        literal::Value::Call(call) if call.name == "Arg" => holes.push(hole(call)?),
        literal::Value::Call(call) => {
            for (_, field) in &call.fields {
                holes_of(field, holes)?;
            }
        }
        literal::Value::Tuple(items) => {
            for item in items {
                holes_of(item, holes)?;
            }
        }
        literal::Value::None
        | literal::Value::Bool(_)
        | literal::Value::Int(_)
        | literal::Value::Float(_)
        | literal::Value::Str(_)
        | literal::Value::Datetime(_)
        | literal::Value::Timedelta(_) => {}
    }
    Ok(())
}

/// The parameter that the call `Arg(index=…, sort=…)` writes.
fn hole(call: &Call) -> Result<Hole, FplError> {
    let index = read_field(call, "index", |value| match value {
        literal::Value::Int(int) => int.as_i64().and_then(|index| u16::try_from(index).ok()),
        _ => None,
    });
    let sort = read_field(call, "sort", |value| value.as_str().and_then(Sort::named));
    Ok(Hole {
        index: Param(index.need()?),
        sort: sort.need()?,
    })
}

/// The parameter that `value` writes, where it is a call of `Arg`.
fn hole_of(value: &literal::Value) -> Result<Option<Hole>, FplError> {
    match value.as_call() {
        Some(call) if call.name == "Arg" => hole(call).map(Some),
        Some(_) | None => Ok(None),
    }
}

/// The draft that `value`, at the field `place` of a constructor, writes.
/// A refusal of rule 2 or 3 is noted in `refusal`, where it outranks the
/// refusal that is there, and a refusal of rule 2 ends the read.
fn draft_of(
    value: &literal::Value,
    place: (&str, &'static str),
    refusal: &mut Option<Inadmissible>,
) -> Result<Draft, FplError> {
    if let Some(hole) = hole_of(value)? {
        return match hole.sort {
            Sort::Term => Ok(Draft::new(BodyF::Arg(hole.index))),
            Sort::Unit | Sort::Real | Sort::Instant | Sort::Span | Sort::Entity => {
                Err(misplaced(refusal, place, hole))
            }
        };
    }
    let call = value
        .as_call()
        .ok_or_else(|| FplError(format!("expected a body constructor, got {value:?}")))?;
    let mut source = BodySource {
        call,
        refusal: None,
    };
    let layer = written(&call.name, &mut source);
    if let Some(found) = source.refusal {
        note(refusal, found);
    }
    let layer = match layer? {
        Written::Kernel(layer) => BodyF::Kernel(layer),
        Written::Ref(todo) => BodyF::Ref { todo },
        Written::RefIn { .. } => {
            name_refused(refusal, Inadmissible::RefIn);
            BodyF::Kernel(KernelF::Absent)
        }
        Written::Call { definition, args } => BodyF::Call { definition, args },
    };
    Ok(Draft::new(layer))
}

/// Notes a refusal of rule 2, which outranks one of rule 3, and gives the
/// error that ends the read.
fn misplaced(
    refusal: &mut Option<Inadmissible>,
    (constructor, field): (&str, &'static str),
    hole: Hole,
) -> FplError {
    let misplaced = Inadmissible::Misplaced {
        constructor: constructor.to_owned(),
        field,
        hole,
    };
    let error = FplError(misplaced.to_string());
    note(refusal, misplaced);
    error
}

/// Notes a refusal of rule 3.
fn name_refused(refusal: &mut Option<Inadmissible>, named: Inadmissible) {
    note(refusal, named);
}

/// Notes `found` in `refusal`, where it outranks the refusal there: a
/// refusal of rule 2 outranks one of rule 3, and of two refusals of one
/// rule, the first in the text stays.
fn note(refusal: &mut Option<Inadmissible>, found: Inadmissible) {
    let outranks = match (&*refusal, &found) {
        (None, _) => true,
        (
            Some(Inadmissible::Named { .. } | Inadmissible::RefIn),
            Inadmissible::Misplaced { .. },
        ) => true,
        (Some(_), _) => false,
    };
    if outranks {
        *refusal = Some(found);
    }
}

/// The fields of one constructor of a body: a literal, or a parameter of the
/// field's sort.
struct BodySource<'a> {
    call: &'a Call,
    refusal: Option<Inadmissible>,
}

impl BodySource<'_> {
    /// The field `name`: a literal that `literal` decodes, or a parameter
    /// that `holed` places, where its sort fits the field.
    fn read<T>(
        &mut self,
        name: &'static str,
        literal: impl FnOnce(&literal::Value) -> Option<T>,
        holed: impl FnOnce(Hole) -> Option<T>,
    ) -> Field<T> {
        let place = (self.call.name.as_str(), name);
        let hole = self.call.field(name).map(hole_of).transpose();
        match hole {
            Err(error) => Field::new(name, Err(error)),
            Ok(Some(Some(hole))) => match holed(hole) {
                Some(value) => Field::new(name, Ok(Some(value))),
                None => Field::new(name, Err(misplaced(&mut self.refusal, place, hole))),
            },
            Ok(Some(None) | None) => read_field(self.call, name, literal),
        }
    }
}

impl FieldSource for BodySource<'_> {
    type Scalars = Holed;
    type Child = Draft;

    fn real(&mut self, name: &'static str) -> Field<Number> {
        self.read(
            name,
            |value| real_of(value).map(Number::Lit),
            |hole| match hole.sort {
                Sort::Unit => Some(Number::Unit(hole.index)),
                Sort::Real => Some(Number::Real(hole.index)),
                Sort::Term | Sort::Instant | Sort::Span | Sort::Entity => None,
            },
        )
    }

    fn at(&mut self, name: &'static str) -> Field<At> {
        self.read(
            name,
            |value| at_of(value).map(At::Lit),
            |hole| (hole.sort == Sort::Instant).then_some(At::Arg(hole.index)),
        )
    }

    fn span(&mut self, name: &'static str) -> Field<Span> {
        self.read(
            name,
            |value| span_of(value).map(Span::Lit),
            |hole| (hole.sort == Sort::Span).then_some(Span::Arg(hole.index)),
        )
    }

    /// A parameter of sort `entity`. A literal name, or no value, is a
    /// refusal of rule 3; the read goes on with a parameter in its place,
    /// which no body keeps.
    fn entity(&mut self, name: &'static str) -> Result<Param, FplError> {
        let place = (self.call.name.as_str(), name);
        match self.call.field(name).map(hole_of).transpose()? {
            Some(Some(hole)) if hole.sort == Sort::Entity => Ok(hole.index),
            Some(Some(hole)) => Err(misplaced(&mut self.refusal, place, hole)),
            Some(None) | None => {
                name_refused(
                    &mut self.refusal,
                    Inadmissible::Named {
                        constructor: self.call.name.clone(),
                        field: name,
                    },
                );
                Ok(Param(0))
            }
        }
    }

    fn text(&mut self, name: &'static str) -> Field<String> {
        self.read(name, |value| value.as_str().map(str::to_owned), |_| None)
    }

    fn hash(&mut self, name: &'static str) -> Field<Hash> {
        read_field(self.call, name, hash_of)
    }

    fn child(&mut self, name: &'static str) -> Field<Draft> {
        let place = (self.call.name.as_str(), name);
        let refusal = &mut self.refusal;
        read_field(self.call, name, Some).and_then(|value| draft_of(value, place, refusal))
    }

    fn children(&mut self, name: &'static str) -> Field<Vec<Draft>> {
        let place = (self.call.name.as_str(), name);
        let refusal = &mut self.refusal;
        read_field(self.call, name, literal::Value::as_tuple).and_then(|items| {
            items
                .iter()
                .map(|item| draft_of(item, place, refusal))
                .collect()
        })
    }

    fn arguments(&mut self, name: &'static str) -> Field<Vec<Argument<Draft, Holed>>> {
        let place = (self.call.name.as_str(), name);
        let refusal = &mut self.refusal;
        read_field(self.call, name, literal::Value::as_tuple).and_then(|items| {
            items
                .iter()
                .map(|item| argument(item, place, refusal))
                .collect()
        })
    }

    fn rows<T>(
        &mut self,
        name: &'static str,
        row: &'static str,
        mut read: impl FnMut(&mut Self) -> Result<T, FplError>,
    ) -> Field<Vec<T>> {
        let refusal = &mut self.refusal;
        read_field(self.call, name, literal::Value::as_tuple).and_then(|items| {
            rows_of(items, row, |call| {
                let mut source = BodySource {
                    call,
                    refusal: None,
                };
                let read = read(&mut source);
                if let Some(found) = source.refusal {
                    note(refusal, found);
                }
                read
            })
        })
    }
}

/// One argument of a call in a body: a parameter of any sort, a term, or
/// the literal of a sort other than `entity`.
fn argument(
    item: &literal::Value,
    place: (&str, &'static str),
    refusal: &mut Option<Inadmissible>,
) -> Result<Argument<Draft, Holed>, FplError> {
    if let Some(hole) = hole_of(item)? {
        return Ok(match hole.sort {
            Sort::Term => Argument::Term(Draft::new(BodyF::Arg(hole.index))),
            Sort::Unit => Argument::Number(Number::Unit(hole.index)),
            Sort::Real => Argument::Number(Number::Real(hole.index)),
            Sort::Instant => Argument::At(At::Arg(hole.index)),
            Sort::Span => Argument::Span(Span::Arg(hole.index)),
            Sort::Entity => Argument::Entity(hole.index),
        });
    }
    Ok(match argument_of(item)? {
        Argument::Term(term) => Argument::Term(draft_of(term, place, refusal)?),
        Argument::Number(number) => Argument::Number(Number::Lit(number)),
        Argument::At(at) => Argument::At(At::Lit(at)),
        Argument::Span(span) => Argument::Span(Span::Lit(span)),
        Argument::Entity(_) => {
            name_refused(
                refusal,
                Inadmissible::Named {
                    constructor: place.0.to_owned(),
                    field: place.1,
                },
            );
            Argument::Entity(Param(0))
        }
    })
}
