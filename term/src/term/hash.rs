//! The hash of a term (SPEC §7.4): a fold with one step for each layer.
//!
//! ```text
//! hash(term) = memo::name(own(layer), [hash(child) for each child, in declaration order])
//! ```
//!
//! `own(layer)` encodes the layer's constructor and each of its fields that
//! is not a child, in the order of [`schema::fields`]. The encoding is total:
//! it holds every instant and span of its type, including those that the
//! literal print refuses. The hash identifies the syntax of a term, not its
//! meaning, and it is not an object's name. Law 99.

use chrono::{Datelike, Timelike};
use prodrome_data::event::Hash;
use prodrome_memo::{self as memo, Holder, Key, Lookup, Namer, Outcome};

use super::schema::{self, Fields, Slot};
use super::{Term, TermF};
use crate::fpl::{Delta, Instant};

impl Term {
    /// The hash of the term (SPEC §7.4), computed in one pass over its
    /// layers. Two equal terms have one hash, and two terms that hold no
    /// `nan` and have one hash are equal, except for a collision of SHA-256.
    #[must_use]
    pub fn hash(&self) -> Hash {
        let mut own = Vec::new();
        self.cata(|layer| name(&layer, itself, &mut own))
    }
}

/// A term with its hash at each node, the tree that [`memo::fold()`] folds.
#[derive(Debug, Clone)]
pub struct Hashed {
    hash: Hash,
    layer: Box<TermF<Hashed>>,
}

impl Hashed {
    /// The term with the hash of each of its subterms, in one pass.
    #[must_use]
    pub fn of(term: &Term) -> Hashed {
        let mut own = Vec::new();
        term.cata(|layer| Hashed {
            hash: name(&layer, Hashed::hash, &mut own),
            layer: Box::new(layer),
        })
    }

    /// The hash of this subterm, [`Term::hash`] of it.
    #[must_use]
    pub fn hash(&self) -> &Hash {
        &self.hash
    }

    /// The layer at this node, whose children carry their hashes.
    #[must_use]
    pub fn layer(&self) -> &TermF<Hashed> {
        &self.layer
    }
}

impl memo::Tree for Hashed {
    fn name(&self) -> &Hash {
        &self.hash
    }

    /// The children in the order of [`TermF::traverse`], which is the order
    /// in which `own` lists them and their hashes enter the name.
    fn children(&self) -> impl Iterator<Item = &Self> {
        self.layer.children().into_iter()
    }
}

/// The hash of a stored term, cached in `holder` under the name of this
/// function and the name of the object that holds the term, with what the
/// cache did.
///
/// The term of a stored event is a function of the event's object, so the
/// object's name is the argument's name. `term` must be the one term of the
/// object `object`. A key that holds two hashes is a finding: the hash is
/// computed, and neither held hash is used.
pub fn stored(term: &Term, object: &Hash, holder: &mut impl Holder<Hash>) -> (Hash, Outcome) {
    let key = Key {
        function: memo::name(
            b"prodrome-term Term::hash of an object's term, SPEC 7.4",
            [],
        ),
        argument: object.clone(),
    };
    match holder.get(&key) {
        Lookup::Hit(hash) => (hash, Outcome::Hit),
        Lookup::Finding(_) => (term.hash(), Outcome::Finding),
        Lookup::Miss => {
            let hash = term.hash();
            match holder.add(key, hash.clone()) {
                Ok(()) => (hash, Outcome::Computed),
                Err(_) => (hash, Outcome::Finding),
            }
        }
    }
}

/// The bytes `own(layer)`: the constructor's name, then each field of
/// [`schema::fields`] that is not a child, as SPEC §7.4 encodes it.
#[must_use]
pub fn own<A>(layer: &TermF<A>) -> Vec<u8> {
    let mut own = Vec::new();
    encode(layer, &mut own);
    own
}

/// Appends `own(layer)` to `own`, and gives the fields, whose children are
/// in the order of the encoding.
fn encode<'a, A>(layer: &'a TermF<A>, own: &mut Vec<u8>) -> Fields<&'a A> {
    let (constructor, fields) = schema::fields(layer);
    write_name(own, constructor);
    write_fields(own, &fields);
    fields
}

fn itself(hash: &Hash) -> &Hash {
    hash
}

/// The name of one layer, from the hash of each child that `hash_of` reads.
/// `own` is a buffer that the fold lends to each layer in turn.
fn name<A>(layer: &TermF<A>, hash_of: fn(&A) -> &Hash, own: &mut Vec<u8>) -> Hash {
    own.clear();
    let fields = encode(layer, own);
    let mut namer = Namer::new(own);
    each_child(&fields, &mut |child| namer.child(hash_of(child)));
    namer.finish()
}

/// Each child of `fields`, in the order in which `write_fields` writes its
/// tag.
fn each_child<'a, A>(fields: &Fields<&'a A>, visit: &mut impl FnMut(&'a A)) {
    for (_, slot) in fields {
        match slot {
            Slot::Child(child) => visit(child),
            Slot::Children(children) => children.iter().for_each(|child| visit(child)),
            Slot::Rows(_, rows) => rows.iter().for_each(|row| each_child(row, visit)),
            Slot::Real(_) | Slot::At(_) | Slot::Span(_) | Slot::Text(_) | Slot::Nothing => {}
        }
    }
}

fn write_fields<A>(own: &mut Vec<u8>, fields: &Fields<A>) {
    for (field, slot) in fields {
        write_name(own, field);
        match slot {
            Slot::Real(x) => {
                own.push(b'R');
                // `-0.0 == 0.0`, so the two are written alike.
                let x = if *x == 0.0 { 0.0 } else { *x };
                own.extend_from_slice(&x.to_be_bytes());
            }
            Slot::At(t) => write_instant(own, *t),
            Slot::Span(d) => {
                own.push(b'S');
                own.extend_from_slice(&nanoseconds(*d).to_be_bytes());
            }
            Slot::Text(text) => {
                own.push(b'T');
                write_count(own, text.len());
                own.extend_from_slice(text.as_bytes());
            }
            Slot::Nothing => own.push(b'N'),
            Slot::Child(_) => own.push(b'C'),
            Slot::Children(children) => {
                own.push(b'L');
                write_count(own, children.len());
            }
            Slot::Rows(row, rows) => {
                own.push(b'W');
                write_name(own, row);
                write_count(own, rows.len());
                rows.iter().for_each(|row| write_fields(own, row));
            }
        }
    }
}

/// A constructor's or a field's name: its length in one byte, then its
/// bytes. The names come from `schema::fields`, and each is ASCII and
/// shorter than 256 bytes, so the cast keeps the length.
#[allow(clippy::cast_possible_truncation)]
fn write_name(own: &mut Vec<u8>, name: &str) {
    own.push(name.len() as u8);
    own.extend_from_slice(name.as_bytes());
}

/// A length or a count, as 8 bytes big-endian: every `usize` fits.
fn write_count(own: &mut Vec<u8>, count: usize) {
    own.extend_from_slice(&(count as u64).to_be_bytes());
}

/// The whole nanoseconds from `0001-01-01T00:00:00` to `t`, each day 86,400
/// seconds, as tag `I`. An instant inside a leap second, whose nanosecond
/// field `chrono` holds at 10⁹ or more, is tag `J` with the count of the
/// instant 10⁹ nanoseconds earlier, so that it is not written as the first
/// second of the next day.
fn write_instant(own: &mut Vec<u8>, t: Instant) {
    const SECOND: u32 = 1_000_000_000;
    let (tag, nanosecond) = match t.nanosecond().checked_sub(SECOND) {
        Some(within_leap) => (b'J', within_leap),
        None => (b'I', t.nanosecond()),
    };
    let days = i128::from(t.date().num_days_from_ce()) - 1;
    let seconds = days * 86_400 + i128::from(t.num_seconds_from_midnight());
    own.push(tag);
    own.extend_from_slice(&(seconds * i128::from(SECOND) + i128::from(nanosecond)).to_be_bytes());
}

/// The whole nanoseconds of `d`, negative for a span into the past.
fn nanoseconds(d: Delta) -> i128 {
    i128::from(d.num_seconds()) * 1_000_000_000 + i128::from(d.subsec_nanos())
}
