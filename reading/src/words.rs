//! What a person reads of a price that calls a definition: the one
//! formatter of the command line's `show` and `list`, of the JSON of a row
//! (`prodrome-wire`), and so of the viewer.
//!
//! A CALL holds the hash of a body and its arguments (SPEC §7.5). A reader
//! prints a call by the name whose register reads its body now
//! ([`Named::head`]), and never prints the body: `claim(0.7, 0.4)`, and not
//! the 32 nodes of its expansion. So a person reads the word that they
//! wrote. A call whose body no name reads alone prints `or?(…)`, where the
//! name reads it in a conflict, and `#0d8901be(…)` otherwise, and the line
//! of [`Called`] says why.
//!
//! An argument prints as the words of `--arg` on the command line
//! ([`word`]): a number, an ISO instant, a span of whole days (`3d`) or
//! hours (`12h`), and a todo id. A term argument prints as the words that
//! write it: `0.7` for `Flat(value=0.7)`, the id for `Ref` (`todo:ID` where
//! the id reads as a number, [`number`]), and `STORE/TODO` for `RefIn`. Any
//! other argument prints as the term, with its calls by name. A subterm
//! with no call prints as its canonical print, so there is one printer of
//! terms, `print_literal`.

use std::fmt;

use prodrome_data::event::Hash;
use prodrome_data::literal::{print_literal, Value};
use prodrome_fpl::fpl::{self, First, Instant, Lack, Node, Prodrome, Stores};
use prodrome_term::term::{Bodies, Term, TermF, Unexpanded};

use crate::names::{Head, Named, Reads};

/// The prefix of the words of a reference to a todo of the term's own
/// prodrome whose id reads as a number: `todo:12` writes `Ref(todo='12')`
/// for a parameter of sort `term`, where `12` writes `Flat(value=12.0)`.
pub const TODO_PREFIX: &str = "todo:";

/// A text that a reader of `--arg` reads as a number: it starts with a
/// digit, a sign or a point, and parses as a float. So `inf` and `nan` are
/// todo ids, and `12` is a number.
#[must_use]
pub fn number(text: &str) -> Option<f64> {
    text.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.'))
        .then(|| text.parse::<f64>().ok())
        .flatten()
}

const MICROS_PER_HOUR: i128 = 3_600_000_000;
const MICROS_PER_DAY: i128 = 24 * MICROS_PER_HOUR;

/// A hash as a reader prints it in a line for a person: its first 8
/// characters and `…`.
#[must_use]
pub fn short(hash: &Hash) -> String {
    format!("{}…", &hash.as_str()[..8])
}

/// A term with each call by its name in `named`, the names of the term's
/// own prodrome: what `show` prints on its line `spec`. A term with no call
/// prints as its canonical print (SPEC §2).
#[derive(Debug, Clone, Copy)]
pub struct Shown<'a> {
    pub term: &'a Term,
    pub named: &'a Named,
}

impl fmt::Display for Shown<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&shown(&self.term.to_value(), self.named))
    }
}

/// The value of a term with each call by its name. The value is a term's
/// canonical value, so a `Call` is a call of SPEC §7.5.
fn shown(value: &Value, named: &Named) -> String {
    if !holds_call(value) {
        return print_literal(value);
    }
    match value {
        Value::Call(call) if call.name == "Call" => match parts(value) {
            Some((hash, args)) => format!(
                "{}({})",
                Spoken { hash: &hash, named },
                args.iter()
                    .map(|arg| word(arg).unwrap_or_else(|| shown(arg, named)))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            None => print_literal(value),
        },
        Value::Call(call) => {
            let fields: Vec<String> = call
                .fields
                .iter()
                .map(|(name, field)| format!("{name}={}", shown(field, named)))
                .collect();
            format!("{}({})", call.name, fields.join(", "))
        }
        Value::Tuple(items) => {
            let items: Vec<String> = items.iter().map(|item| shown(item, named)).collect();
            match items.as_slice() {
                [one] => format!("({one},)"),
                items => format!("({})", items.join(", ")),
            }
        }
        Value::None
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::Str(_)
        | Value::Datetime(_)
        | Value::Timedelta(_) => print_literal(value),
    }
}

/// Whether `value` holds the value of a call.
fn holds_call(value: &Value) -> bool {
    match value {
        Value::Call(call) => {
            call.name == "Call" || call.fields.iter().any(|(_, field)| holds_call(field))
        }
        Value::Tuple(items) => items.iter().any(holds_call),
        Value::None
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::Str(_)
        | Value::Datetime(_)
        | Value::Timedelta(_) => false,
    }
}

/// The hash and the argument values of the value of a call.
fn parts(value: &Value) -> Option<(Hash, &[Value])> {
    let call = value.as_call()?;
    let hash = Hash::new(call.field("definition")?.as_str()?).ok()?;
    match call.field("args")? {
        Value::Tuple(args) => Some((hash, args)),
        Value::None
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::Str(_)
        | Value::Datetime(_)
        | Value::Timedelta(_)
        | Value::Call(_) => None,
    }
}

/// The words that write the argument `value` of a call again, as `--arg`
/// takes them, or `None` where no words write it: a span that is not whole
/// hours, or a term that is not a `Flat`, a `Ref` or a `RefIn`.
///
/// The words do not say the argument's kind. The command line reads them by
/// the sort of the parameter, so `0.7` writes a number for a parameter of
/// sort `unit` and `Flat(value=0.7)` for one of sort `term`.
#[must_use]
pub fn word(value: &Value) -> Option<String> {
    match value {
        Value::Float(_) | Value::Int(_) => Some(print_literal(value)),
        Value::Datetime(at) => Some(fpl::iso(fpl::instant_of(*at))),
        Value::Timedelta(span) => {
            let micros = span.total_micros();
            if micros % MICROS_PER_DAY == 0 {
                Some(format!("{}d", micros / MICROS_PER_DAY))
            } else if micros % MICROS_PER_HOUR == 0 {
                Some(format!("{}h", micros / MICROS_PER_HOUR))
            } else {
                None
            }
        }
        Value::Str(entity) => Some(entity.clone()),
        Value::Call(call) => {
            let text = |field: &str| call.field(field).and_then(Value::as_str);
            match call.name.as_str() {
                "Flat" => call.field("value").map(print_literal),
                "Ref" => text("todo").map(|todo| match number(todo) {
                    Some(_) => format!("{TODO_PREFIX}{todo}"),
                    None => todo.to_owned(),
                }),
                "RefIn" => Some(format!("{}/{}", text("store")?, text("entity")?)),
                _ => None,
            }
        }
        Value::None | Value::Bool(_) | Value::Tuple(_) => None,
    }
}

/// The words of each argument of the call `term`, in order, or `None` where
/// `term` is no call or an argument has no words ([`word`]).
#[must_use]
pub fn words(term: &Term) -> Option<Vec<String>> {
    let value = term.to_value();
    let (_, args) = parts(&value)?;
    args.iter().map(word).collect()
}

/// The word for a call of the body `hash`: its name, its name and `?` in a
/// conflict, or `#` and the first 8 characters of the hash.
#[derive(Debug, Clone, Copy)]
pub struct Spoken<'a> {
    pub hash: &'a Hash,
    pub named: &'a Named,
}

impl fmt::Display for Spoken<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.named.head(self.hash) {
            Head::Name(name) => write!(f, "{name}"),
            Head::InConflict(name) => write!(f, "{name}?"),
            Head::Unnamed => write!(f, "#{}", &self.hash.as_str()[..8]),
        }
    }
}

/// A hash in a finding, with the name beside it where a name reads the
/// body: `1767cb11… (not)` in place of `1767cb11…`.
struct Beside<'a> {
    hash: &'a Hash,
    named: &'a Named,
}

impl fmt::Display for Beside<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.hash)?;
        match self.named.head(self.hash) {
            Head::Name(_) | Head::InConflict(_) => write!(
                f,
                " ({})",
                Spoken {
                    hash: self.hash,
                    named: self.named
                }
            ),
            Head::Unnamed => Ok(()),
        }
    }
}

/// A finding of a call that did not expand, in the library's words
/// ([`Unexpanded`]'s `Display`), with the name beside the hash where a name
/// reads the body.
#[derive(Debug, Clone, Copy)]
pub struct Finding<'a> {
    pub finding: &'a Unexpanded,
    pub named: &'a Named,
}

impl fmt::Display for Finding<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let beside = Beside {
            hash: self.finding.definition(),
            named: self.named,
        };
        write!(f, "{}", self.finding.shown(&beside))
    }
}

/// One body that a function calls, as `show`'s line `calls` says it: the
/// word of its calls, and what the names of the prodrome say of the body.
///
/// ```text
/// claim: 8d007a77…
/// either: 0d8901be…, also named: or
/// or?: or has 2 definitions: 0d8901be…, 5e0c9b1d…
/// #0d8901be: 0d8901be… was or until 2027-02-01T09:00:00; or now reads 5e0c9b1d…
/// #b804d11a: b804d11a… has no name under this reading; triage claims the name d1
/// #ca09899d: definition not held: no Defined of this store gives ca09899d…
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Called<'a> {
    pub hash: &'a Hash,
    pub named: &'a Named,
    pub bodies: &'a Bodies,
}

impl fmt::Display for Called<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let hash = short(self.hash);
        let naming = self.named.naming(self.hash);
        write!(
            f,
            "{}: ",
            Spoken {
                hash: self.hash,
                named: self.named
            }
        )?;
        match naming.names.as_slice() {
            [] => {}
            [_, also @ ..] => {
                write!(f, "{hash}")?;
                if !also.is_empty() {
                    let also: Vec<String> = also.iter().map(ToString::to_string).collect();
                    write!(f, ", also named: {}", also.join(", "))?;
                }
            }
        }
        for (index, (name, hashes)) in naming.conflicts.iter().enumerate() {
            if index > 0 || !naming.names.is_empty() {
                f.write_str("; ")?;
            }
            let hashes: Vec<String> = hashes.iter().map(short).collect();
            write!(
                f,
                "{name} has {} definitions: {}",
                hashes.len(),
                hashes.join(", ")
            )?;
        }
        if !naming.names.is_empty() || !naming.conflicts.is_empty() {
            return Ok(());
        }
        if self.bodies.get(self.hash).is_none() {
            return write!(
                f,
                "definition not held: no Defined of this store gives {hash}"
            );
        }
        match (naming.was, naming.claims.first()) {
            (Some((name, until)), _) => {
                write!(f, "{hash} was {name} until {}", fpl::iso(until))?;
                match self.named.reads(name) {
                    Some(Reads::One(now)) => write!(f, "; {name} now reads {}", short(now)),
                    Some(Reads::Conflict(now)) => {
                        write!(f, "; {name} now has {} definitions", now.len())
                    }
                    Some(Reads::Claimed(_)) | None => Ok(()),
                }
            }
            (None, Some((name, actor))) => write!(
                f,
                "{hash} has no name under this reading; {actor} claims the name {name}"
            ),
            (None, None) => write!(f, "{hash} has no name"),
        }
    }
}

/// Each body that `term` calls, each once, in the order in which a walk
/// from the root meets its first call: the calls of the term and of its
/// term arguments, and not the calls inside a body.
#[must_use]
pub fn calls(term: &Term) -> Vec<&Hash> {
    let mut found: Vec<&Hash> = Vec::new();
    let mut walk = vec![term];
    while let Some(next) = walk.pop() {
        if let TermF::Call { definition, .. } = next.out() {
            if !found.contains(&definition) {
                found.push(definition);
            }
        }
        walk.extend(next.out().children().into_iter().rev());
    }
    found
}

/// The words of a reading of one prodrome: its names, and the set of stores
/// that its prices read, which holds the prodrome's bodies and the limit of
/// the gas of a call. A reader of the command line, of the wire and of the
/// viewer reads a call through one value of this type.
#[derive(Debug, Clone)]
pub struct Words<'a> {
    pub named: &'a Named,
    stores: &'a Stores,
    home: Prodrome,
}

/// A reference that a function reads, as the wire names it: by store, `None`
/// for the function's own prodrome, and by entity.
pub type Wait = (Option<String>, String);

impl<'a> Words<'a> {
    /// The words of the prodrome `home` of `stores`, with the names `named`.
    #[must_use]
    pub fn of(stores: &'a Stores, home: Prodrome, named: &'a Named) -> Words<'a> {
        Words {
            named,
            stores,
            home,
        }
    }

    /// The bodies of the prodrome.
    #[must_use]
    pub fn bodies(&self) -> &'a Bodies {
        self.stores.bodies(&self.home)
    }

    /// The limit of the gas of one call in the reading.
    #[must_use]
    pub fn limit(&self) -> u128 {
        self.stores.limit()
    }

    /// `term` with each call by its name.
    #[must_use]
    pub fn shown(&self, term: &'a Term) -> Shown<'a> {
        Shown {
            term,
            named: self.named,
        }
    }

    /// The line of `show` for one body that a function calls.
    #[must_use]
    pub fn called(&self, hash: &'a Hash) -> Called<'a> {
        Called {
            hash,
            named: self.named,
            bodies: self.bodies(),
        }
    }

    /// A finding, with the name beside the hash.
    #[must_use]
    pub fn finding(&self, finding: &'a Unexpanded) -> Finding<'a> {
        Finding {
            finding,
            named: self.named,
        }
    }

    /// The references in force of `term`, a function of the prodrome, at
    /// `at`: each node that the walk of the function steps to first, and
    /// each qualified reference that the set does not hold ([`fpl::steps`]),
    /// each once, in the walk's order. A reference inside a call is the one
    /// of its expansion, so a todo that an entity argument names is a wait.
    #[must_use]
    pub fn waits(&self, term: &Term, at: Instant) -> Vec<Wait> {
        let mut waits: Vec<Wait> = Vec::new();
        for first in fpl::steps(self.stores, term, &self.home, at) {
            let wait = match first {
                First::Step(step) => self.of_node(step.to),
                First::Lack(Lack::Entity(node)) => self.of_node(node),
                First::Lack(Lack::Store { store, entity }) => Some((Some(store), entity)),
            };
            if let Some(wait) = wait {
                if !waits.contains(&wait) {
                    waits.push(wait);
                }
            }
        }
        waits
    }

    /// A node as a wait: by its key in the home prodrome, and by genesis in
    /// another. A legacy chain outside the home has no name that a
    /// reference can give.
    fn of_node(&self, node: Node) -> Option<Wait> {
        match node.prodrome {
            prodrome if prodrome == self.home => Some((None, node.key)),
            Prodrome::Genesis(genesis) => Some((Some(genesis.as_str().to_owned()), node.key)),
            Prodrome::Legacy => None,
        }
    }
}
