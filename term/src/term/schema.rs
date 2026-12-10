use std::convert::Infallible;
use std::sync::OnceLock;

use prodrome_data::event::Hash;
use prodrome_data::literal::{Signature, Vocabulary};

use crate::fpl::{Delta, FplError, Instant, PRIORITY_POWER};
use crate::schedule::Schedule;

use super::body::BodyF;
use super::scalars::{Given, Hole, Holed, Scalars};
use super::{Argument, CurvePoint, KernelF, Member, Term, TermF};

/// One field of a layer. Every format renders and reads a layer's fields
/// through this type, so it is the one place where the fields are named.
/// `H` is what a field that holds a parameter shows: a [`Hole`] in a body,
/// and nothing in a term, whose `H` has no value.
#[derive(Debug, Clone, PartialEq)]
pub enum Slot<A, H = Infallible> {
    Real(f64),
    At(Instant),
    Span(Delta),
    Text(String),
    /// An optional field left unset.
    Nothing,
    Child(A),
    Children(Vec<A>),
    /// A tuple of records, each a `row` constructor with its own fields.
    Rows(&'static str, Vec<Fields<A, H>>),
    /// The hash of the body that a call names.
    Hash(Hash),
    /// The arguments of a call, each one leaf slot: a child, a number, an
    /// instant, a span, a text or a parameter.
    Arguments(Vec<Slot<A, H>>),
    /// A parameter of a body, at a field of its sort.
    Arg(H),
}

pub type Fields<A, H = Infallible> = Vec<(&'static str, Slot<A, H>)>;

impl<A, H> Slot<A, H> {
    pub fn holds_term(&self) -> bool {
        match self {
            Slot::Child(_) | Slot::Children(_) => true,
            Slot::Rows(_, rows) => rows.iter().flatten().any(|(_, slot)| slot.holds_term()),
            Slot::Arguments(args) => args.iter().any(Slot::holds_term),
            _ => false,
        }
    }
}

/// The listing of one layer: a constructor's name and its fields, in
/// declared order, or a parameter of sort `term`, which stands where a child
/// stands and has no fields.
#[derive(Debug, Clone, PartialEq)]
pub enum Listing<A, H> {
    Construct(&'static str, Fields<A, H>),
    Hole(H),
}

/// The constructor's name and its fields, in declared order.
pub fn fields<A>(layer: &TermF<A>) -> (&'static str, Fields<&A>) {
    use Slot::Text;
    match layer {
        TermF::Kernel(layer) => kernel_fields(layer),
        TermF::Ref {
            store: None,
            entity,
        } => ("Ref", vec![("todo", Text(entity.clone()))]),
        TermF::Ref {
            store: Some(store),
            entity,
        } => (
            "RefIn",
            vec![
                ("store", Text(store.clone())),
                ("entity", Text(entity.clone())),
            ],
        ),
        TermF::Call { definition, args } => call_fields::<A, Given>(definition, args),
    }
}

/// The listing of a layer of a body: the fields of the same constructor of
/// a term, with a [`Slot::Arg`] at each field that holds a parameter.
pub fn body_fields<A>(layer: &BodyF<A>) -> Listing<&A, Hole> {
    match layer {
        BodyF::Kernel(layer) => {
            let (name, fields) = kernel_fields(layer);
            Listing::Construct(name, fields)
        }
        BodyF::Ref { todo } => Listing::Construct("Ref", vec![("todo", Holed::entity_slot(todo))]),
        BodyF::Call { definition, args } => {
            let (name, fields) = call_fields::<A, Holed>(definition, args);
            Listing::Construct(name, fields)
        }
        BodyF::Arg(index) => Listing::Hole(Hole {
            index: *index,
            sort: super::Sort::Term,
        }),
    }
}

/// The fields of a call: the hash of its body and its arguments.
fn call_fields<'a, A, S: Scalars>(
    definition: &Hash,
    args: &'a [Argument<A, S>],
) -> (&'static str, Fields<&'a A, S::Hole>) {
    (
        "Call",
        vec![
            ("definition", Slot::Hash(*definition)),
            (
                "args",
                Slot::Arguments(
                    args.iter()
                        .map(|arg| match arg {
                            Argument::Term(term) => Slot::Child(term),
                            Argument::Number(number) => S::number_slot(number),
                            Argument::At(at) => S::at_slot(at),
                            Argument::Span(span) => S::span_slot(span),
                            Argument::Entity(entity) => S::entity_slot(entity),
                        })
                        .collect(),
                ),
            ),
        ],
    )
}

/// Each parameter of `listing`, in declaration order.
pub(crate) fn each_hole<A, H>(listing: &Listing<A, H>, visit: &mut impl FnMut(&H)) {
    fn slots<A, H>(fields: &Fields<A, H>, visit: &mut impl FnMut(&H)) {
        for (_, slot) in fields {
            slot_holes(slot, visit);
        }
    }
    fn slot_holes<A, H>(slot: &Slot<A, H>, visit: &mut impl FnMut(&H)) {
        match slot {
            Slot::Arg(hole) => visit(hole),
            Slot::Rows(_, rows) => rows.iter().for_each(|row| slots(row, visit)),
            Slot::Arguments(args) => args.iter().for_each(|arg| slot_holes(arg, visit)),
            Slot::Real(_)
            | Slot::At(_)
            | Slot::Span(_)
            | Slot::Text(_)
            | Slot::Nothing
            | Slot::Child(_)
            | Slot::Children(_)
            | Slot::Hash(_) => {}
        }
    }
    match listing {
        Listing::Construct(_, fields) => slots(fields, visit),
        Listing::Hole(hole) => visit(hole),
    }
}

/// The constructor's name and its fields, in declared order, for a layer of
/// the kernel at any stage.
pub fn kernel_fields<A, S: Scalars>(layer: &KernelF<A, S>) -> (&'static str, Fields<&A, S::Hole>) {
    use Slot::*;
    match layer {
        KernelF::Flat { value } => ("Flat", vec![("value", S::number_slot(value))]),
        KernelF::Decay {
            start,
            end,
            end_date,
            lead_up,
            start_date,
        } => (
            "Decay",
            vec![
                ("start", S::number_slot(start)),
                ("end", S::number_slot(end)),
                ("end_date", S::at_slot(end_date)),
                ("lead_up", S::span_slot(lead_up)),
                (
                    "start_date",
                    start_date.as_ref().map_or(Nothing, S::at_slot),
                ),
            ],
        ),
        KernelF::Curve { points } => (
            "Curve",
            vec![(
                "points",
                Rows(
                    "CurvePoint",
                    points
                        .iter()
                        .map(|point| {
                            vec![
                                ("at", S::at_slot(&point.at)),
                                ("value", S::number_slot(&point.value)),
                                ("label", Text(point.label.clone())),
                            ]
                        })
                        .collect(),
                ),
            )],
        ),
        KernelF::Conj { terms, p } => (
            "Conj",
            vec![
                ("terms", Children(terms.iter().collect())),
                ("p", S::number_slot(p)),
            ],
        ),
        KernelF::Least { terms } => ("Least", vec![("terms", Children(terms.iter().collect()))]),
        KernelF::Mean { members, p } => (
            "Mean",
            vec![
                (
                    "members",
                    Rows(
                        "Member",
                        members
                            .iter()
                            .map(|member| {
                                vec![
                                    ("weight", S::number_slot(&member.weight)),
                                    ("term", Child(&member.term)),
                                ]
                            })
                            .collect(),
                    ),
                ),
                ("p", S::number_slot(p)),
            ],
        ),
        KernelF::Offset { delta, term } => (
            "Offset",
            vec![("delta", S::number_slot(delta)), ("term", Child(term))],
        ),
        KernelF::Gate { gate, body } => {
            ("Gate", vec![("gate", Child(gate)), ("body", Child(body))])
        }
        KernelF::Shift { delta, term } => (
            "Shift",
            vec![("delta", S::span_slot(delta)), ("term", Child(term))],
        ),
        KernelF::Within { window, p, term } => (
            "Within",
            vec![
                ("window", S::span_slot(window)),
                ("p", S::number_slot(p)),
                ("term", Child(term)),
            ],
        ),
        KernelF::Importance { w, term } => (
            "Importance",
            vec![("w", S::number_slot(w)), ("term", Child(term))],
        ),
        KernelF::After {
            event,
            anchor,
            term,
            pending,
            needs,
        } => (
            "After",
            vec![
                ("event", S::entity_slot(event)),
                ("anchor", S::at_slot(anchor)),
                ("term", Child(term)),
                ("pending", Child(pending)),
                ("needs", needs.as_ref().map_or(Nothing, S::span_slot)),
            ],
        ),
        KernelF::Recur {
            todo,
            anchor,
            term,
            pending,
        } => (
            "Recur",
            vec![
                ("todo", S::entity_slot(todo)),
                ("anchor", S::at_slot(anchor)),
                ("term", Child(term)),
                ("pending", Child(pending)),
            ],
        ),
        KernelF::Periodic {
            period,
            anchor,
            term,
        } => (
            "Periodic",
            vec![
                ("period", S::span_slot(period)),
                ("anchor", S::at_slot(anchor)),
                ("term", Child(term)),
            ],
        ),
        KernelF::Piecewise(schedule) => (
            "Piecewise",
            vec![
                ("head", Child(schedule.head())),
                (
                    "pieces",
                    Rows(
                        "Piece",
                        schedule
                            .knots()
                            .iter()
                            .map(|(at, term)| vec![("at", S::at_slot(at)), ("term", Child(term))])
                            .collect(),
                    ),
                ),
            ],
        ),
        KernelF::OffsetBy { delta, term } => (
            "OffsetBy",
            vec![("delta", Child(delta)), ("term", Child(term))],
        ),
        KernelF::Absent => ("Absent", vec![]),
    }
}

/// A format's reader of the fields of one constructor, at one stage: a
/// term's reader reads values, and a body's reader reads a literal or a
/// parameter at each field.
pub trait FieldSource: Sized {
    /// The stage's fields.
    type Scalars: Scalars;
    /// The type of a child that the reader builds.
    type Child;

    fn real(&mut self, name: &'static str) -> Field<<Self::Scalars as Scalars>::Number>;
    fn at(&mut self, name: &'static str) -> Field<<Self::Scalars as Scalars>::At>;
    fn span(&mut self, name: &'static str) -> Field<<Self::Scalars as Scalars>::Span>;
    /// The name of an entity. A term's reader reads a missing name as the
    /// empty text, which every smart constructor of a named field refuses.
    ///
    /// # Errors
    ///
    /// Returns the reader's refusal of the field.
    fn entity(
        &mut self,
        name: &'static str,
    ) -> Result<<Self::Scalars as Scalars>::Entity, FplError>;
    fn text(&mut self, name: &'static str) -> Field<String>;
    fn hash(&mut self, name: &'static str) -> Field<Hash>;
    fn child(&mut self, name: &'static str) -> Field<Self::Child>;
    fn children(&mut self, name: &'static str) -> Field<Vec<Self::Child>>;
    fn arguments(&mut self, name: &'static str)
        -> Field<Vec<Argument<Self::Child, Self::Scalars>>>;
    fn rows<T>(
        &mut self,
        name: &'static str,
        row: &'static str,
        read: impl FnMut(&mut Self) -> Result<T, FplError>,
    ) -> Field<Vec<T>>;
}

/// One field as a format read it: absent, decoded, or refused.
pub struct Field<T> {
    name: &'static str,
    read: Result<Option<T>, FplError>,
}

impl<T> Field<T> {
    pub fn new(name: &'static str, read: Result<Option<T>, FplError>) -> Field<T> {
        Field { name, read }
    }

    pub fn and_then<U>(self, decode: impl FnOnce(T) -> Result<U, FplError>) -> Field<U> {
        Field::new(
            self.name,
            self.read.and_then(|read| read.map(decode).transpose()),
        )
    }

    pub(crate) fn need(self) -> Result<T, FplError> {
        self.read?
            .ok_or_else(|| FplError(format!("missing field {:?}", self.name)))
    }

    pub(crate) fn or(self, default: T) -> Result<T, FplError> {
        Ok(self.read?.unwrap_or(default))
    }

    pub(crate) fn maybe(self) -> Result<Option<T>, FplError> {
        self.read
    }
}

impl Field<String> {
    /// The text, or the empty text where the field is absent.
    ///
    /// # Errors
    ///
    /// Returns the reader's refusal of the field.
    pub fn or_default(self) -> Result<String, FplError> {
        self.or(String::new())
    }
}

/// One constructor as a literal writes it, with its fields read and not yet
/// checked: a layer of the kernel, a reference, a qualified reference or a
/// call. Each stage builds its own layer from it.
#[derive(Debug, Clone, PartialEq)]
pub enum Written<C, S: Scalars> {
    Kernel(KernelF<C, S>),
    Ref(S::Entity),
    RefIn {
        store: String,
        entity: String,
    },
    Call {
        definition: Hash,
        args: Vec<Argument<C, S>>,
    },
}

type Builder<F> =
    fn(&mut F) -> Result<Written<<F as FieldSource>::Child, <F as FieldSource>::Scalars>, FplError>;

/// Each constructor read in declared order; the defaults are what a
/// hand-written literal may leave out.
fn builders<F: FieldSource>() -> [(&'static str, Builder<F>); 20] {
    fn kernel<C, S: Scalars>(layer: KernelF<C, S>) -> Result<Written<C, S>, FplError> {
        Ok(Written::Kernel(layer))
    }
    [
        ("Flat", |s| {
            kernel(KernelF::Flat {
                value: s.real("value").need()?,
            })
        }),
        ("Decay", |s| {
            kernel(KernelF::Decay {
                start: s.real("start").need()?,
                end: s.real("end").need()?,
                end_date: s.at("end_date").need()?,
                lead_up: s
                    .span("lead_up")
                    .or(F::Scalars::literal_span(Delta::weeks(1)))?,
                start_date: s.at("start_date").maybe()?,
            })
        }),
        ("Curve", |s| {
            kernel(KernelF::Curve {
                points: s
                    .rows("points", "CurvePoint", |point| {
                        Ok(CurvePoint {
                            at: point.at("at").need()?,
                            value: point.real("value").need()?,
                            label: point.text("label").or_default()?,
                        })
                    })
                    .need()?,
            })
        }),
        ("Conj", |s| {
            kernel(KernelF::Conj {
                terms: s.children("terms").need()?,
                p: s.real("p").or(F::Scalars::literal_number(PRIORITY_POWER))?,
            })
        }),
        ("Least", |s| {
            kernel(KernelF::Least {
                terms: s.children("terms").need()?,
            })
        }),
        ("Mean", |s| {
            kernel(KernelF::Mean {
                members: s
                    .rows("members", "Member", |member| {
                        Ok(Member {
                            weight: member.real("weight").need()?,
                            term: member.child("term").need()?,
                        })
                    })
                    .need()?,
                p: s.real("p").need()?,
            })
        }),
        ("Offset", |s| {
            kernel(KernelF::Offset {
                delta: s.real("delta").need()?,
                term: s.child("term").need()?,
            })
        }),
        ("Gate", |s| {
            kernel(KernelF::Gate {
                gate: s.child("gate").need()?,
                body: s.child("body").need()?,
            })
        }),
        ("Shift", |s| {
            kernel(KernelF::Shift {
                delta: s.span("delta").need()?,
                term: s.child("term").need()?,
            })
        }),
        ("Within", |s| {
            kernel(KernelF::Within {
                window: s.span("window").need()?,
                p: s.real("p").need()?,
                term: s.child("term").need()?,
            })
        }),
        ("Importance", |s| {
            kernel(KernelF::Importance {
                w: s.real("w").need()?,
                term: s.child("term").need()?,
            })
        }),
        ("After", |s| {
            kernel(KernelF::After {
                event: s.entity("event")?,
                anchor: s.at("anchor").need()?,
                term: s.child("term").need()?,
                pending: s.child("pending").need()?,
                needs: s.span("needs").maybe()?,
            })
        }),
        ("Recur", |s| {
            kernel(KernelF::Recur {
                todo: s.entity("todo")?,
                anchor: s.at("anchor").need()?,
                term: s.child("term").need()?,
                pending: s.child("pending").need()?,
            })
        }),
        ("Periodic", |s| {
            kernel(KernelF::Periodic {
                period: s.span("period").need()?,
                anchor: s.at("anchor").need()?,
                term: s.child("term").need()?,
            })
        }),
        ("Piecewise", |s| {
            let head = s.child("head").need()?;
            let pieces = s
                .rows("pieces", "Piece", |piece| {
                    Ok((piece.at("at").need()?, piece.child("term").need()?))
                })
                .need()?;
            kernel(KernelF::Piecewise(Schedule::unchecked(head, pieces)))
        }),
        ("OffsetBy", |s| {
            kernel(KernelF::OffsetBy {
                delta: s.child("delta").need()?,
                term: s.child("term").need()?,
            })
        }),
        ("Ref", |s| Ok(Written::Ref(s.entity("todo")?))),
        ("RefIn", |s| {
            Ok(Written::RefIn {
                store: s.text("store").or_default()?,
                entity: s.text("entity").or_default()?,
            })
        }),
        ("Call", |s| {
            Ok(Written::Call {
                definition: s.hash("definition").need()?,
                args: s.arguments("args").need()?,
            })
        }),
        ("Absent", |_| kernel(KernelF::Absent)),
    ]
}

/// The constructor `kind`, with the fields that `source` reads, as it is
/// written and not yet checked.
///
/// # Errors
///
/// Refuses a `kind` that is not a constructor of SPEC §7, and a field that
/// `source` refuses.
pub fn written<F: FieldSource>(
    kind: &str,
    source: &mut F,
) -> Result<Written<F::Child, F::Scalars>, FplError> {
    let (_, builder) = builders::<F>()
        .into_iter()
        .find(|(name, _)| *name == kind)
        .ok_or_else(|| FplError(format!("{kind:?} is not one of SPEC §7's terms")))?;
    builder(source)
}

/// The constructor `kind`, built by its smart constructor from the fields
/// that `source` reads.
///
/// # Errors
///
/// Refuses what [`written`] refuses, and a term that its smart constructor
/// refuses.
pub fn build(
    kind: &str,
    source: &mut impl FieldSource<Scalars = Given, Child = Term>,
) -> Result<Term, FplError> {
    crate::fpl::term_of(written(kind, source)?)
}

/// The constructor names of SPEC §7 and their declared field order, as a
/// literal vocabulary.
pub struct Signatures(Vec<(&'static str, Vec<&'static str>)>);

impl Signatures {
    pub fn names(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.0.iter().map(|(name, _)| *name)
    }
}

impl Vocabulary for Signatures {
    fn signature(&self, name: &str) -> Option<Signature<'_>> {
        self.0
            .iter()
            .find(|(kind, _)| *kind == name)
            .map(|(_, fields)| Signature::Fields(fields))
    }
}

/// The signatures, which the first call records from the fields that each
/// builder reads, and the parameter `Arg(index, sort)` of a body.
pub fn signatures() -> &'static Signatures {
    static SIGNATURES: OnceLock<Signatures> = OnceLock::new();
    SIGNATURES.get_or_init(|| {
        let mut recorder = Recorder::default();
        for (kind, builder) in builders::<Recorder>() {
            recorder.open(kind);
            // Every field is read before a builder returns.
            let _ = builder(&mut recorder);
        }
        recorder.table.push(("Arg", vec!["index", "sort"]));
        Signatures(recorder.table)
    })
}

/// A source that answers every read with a placeholder and notes its name.
#[derive(Default)]
struct Recorder {
    table: Vec<(&'static str, Vec<&'static str>)>,
    open: usize,
}

impl Recorder {
    fn open(&mut self, kind: &'static str) {
        self.open = match self.table.iter().position(|(name, _)| *name == kind) {
            Some(at) => at,
            None => {
                self.table.push((kind, Vec::new()));
                self.table.len() - 1
            }
        };
    }

    fn note<T>(&mut self, name: &'static str, placeholder: T) -> Field<T> {
        self.table[self.open].1.push(name);
        Field::new(name, Ok(Some(placeholder)))
    }
}

impl FieldSource for Recorder {
    type Scalars = Given;
    type Child = ();

    fn real(&mut self, name: &'static str) -> Field<f64> {
        self.note(name, 0.0)
    }

    fn at(&mut self, name: &'static str) -> Field<Instant> {
        self.note(name, Instant::default())
    }

    fn span(&mut self, name: &'static str) -> Field<Delta> {
        self.note(name, Delta::zero())
    }

    fn entity(&mut self, name: &'static str) -> Result<String, FplError> {
        self.note(name, String::new()).need()
    }

    fn text(&mut self, name: &'static str) -> Field<String> {
        self.note(name, String::new())
    }

    fn hash(&mut self, name: &'static str) -> Field<Hash> {
        self.note(name, prodrome_memo::name(b"", []))
    }

    fn child(&mut self, name: &'static str) -> Field<()> {
        self.note(name, ())
    }

    fn children(&mut self, name: &'static str) -> Field<Vec<()>> {
        self.note(name, Vec::new())
    }

    fn arguments(&mut self, name: &'static str) -> Field<Vec<Argument<()>>> {
        self.note(name, Vec::new())
    }

    fn rows<T>(
        &mut self,
        name: &'static str,
        row: &'static str,
        mut read: impl FnMut(&mut Self) -> Result<T, FplError>,
    ) -> Field<Vec<T>> {
        let field = self.note(name, Vec::new());
        let parent = self.open;
        self.open(row);
        let _ = read(self);
        self.open = parent;
        field
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fpl::parse_term;

    /// `build` reads each constructor in the order `fields` writes it.
    #[test]
    fn the_signatures_are_the_fields_in_declared_order() {
        let at = "datetime(2026, 9, 1, 0, 0, 0)";
        let term = parse_term(&format!(
            "Conj(terms=(Flat(value=0.5), Decay(start=0.5, end=0.1, end_date={at}), \
             Curve(points=(CurvePoint(at={at}, value=0.2),)), Offset(delta=0.1, term=Absent()), \
             Gate(gate=Absent(), body=Ref(todo='a')), Shift(delta=timedelta(days=1), term=Absent()), \
             Within(window=timedelta(days=1), p=-1.0, term=Absent()), Importance(w=2.0, term=Absent()), \
             After(event='a', anchor={at}, term=Absent(), pending=Absent()), \
             Recur(todo='a', anchor={at}, term=Absent(), pending=Absent()), \
             Periodic(period=timedelta(days=7), anchor={at}, term=Absent()), \
             Piecewise(head=Absent(), pieces=(Piece(at={at}, term=Flat(value=0.5)),)), \
             OffsetBy(delta=Absent(), term=Absent()), Least(terms=(Absent(),)), \
             Mean(members=(Member(weight=2.0, term=Absent()),), p=-1.0), \
             RefIn(store='todos', entity='a')), p=-4.0)"
        ))
        .expect("a term");
        let mut seen = Vec::new();
        term.cata(|layer: TermF<()>| {
            let (kind, fields) = fields(&layer);
            seen.push((
                kind,
                fields.iter().map(|(name, _)| *name).collect::<Vec<_>>(),
            ));
        });
        seen.push(("CurvePoint", vec!["at", "value", "label"]));
        seen.push(("Piece", vec!["at", "term"]));
        seen.push(("Member", vec!["weight", "term"]));
        for (kind, names) in seen {
            assert_eq!(
                signatures().signature(kind),
                Some(Signature::Fields(&names[..])),
                "{kind}"
            );
        }
        assert_eq!(signatures().0.len(), 24);
    }
}
