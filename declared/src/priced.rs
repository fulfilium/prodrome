//! The terms that an entity's registers hold (SPEC §6, "The price of a
//! declared entity"): one fold over a value, and the candidates of each
//! register whose type holds terms. The crate `prodrome-reading` prices an
//! entity of a declared schema with them, by the path that prices a todo.

use std::collections::BTreeSet;

use prodrome_data::fold::Product;
use prodrome_term::term::Term;

use super::event::{Datum, Registers};
use super::Slot;

impl Datum {
    /// Every term that the value holds, in order: the value itself where it
    /// is a term, the terms of each item where it is a list, and none for a
    /// value of any other type.
    #[must_use]
    pub fn terms(&self) -> Vec<&Term> {
        match self {
            Datum::Term(term) => vec![term.term()],
            Datum::List(items) => items.iter().flat_map(Datum::terms).collect(),
            Datum::Text(_)
            | Datum::Integer(_)
            | Datum::Real(_)
            | Datum::Instant(_)
            | Datum::Reference(_)
            | Datum::Alternative(_) => Vec::new(),
        }
    }
}

impl Registers<'_> {
    /// The candidates of each register whose values hold terms
    /// ([`super::Declaration::holds_terms`]), in the order of the registers,
    /// each candidate as the terms that its value holds under the
    /// register's order. Where `self` holds no write to such a register, the
    /// register reads as in `first`. A candidate that is an empty list holds
    /// no term, and it is in the result as an empty vector.
    #[must_use]
    pub fn candidate_terms(&self, first: &Registers<'_>) -> Vec<Vec<Term>> {
        let slots: BTreeSet<Slot> = self
            .registers()
            .into_iter()
            .chain(first.registers())
            .collect();
        let mut candidates = Vec::new();
        for slot in slots {
            let now = self.reading(slot);
            let stamps = if now.is_empty() {
                first.reading(slot)
            } else {
                now
            };
            for stamp in stamps {
                let schema = stamp.event.schema();
                if !schema.holds_terms(slot) {
                    continue;
                }
                // The reading of a register holds only writes to it, so each
                // stamp gives the register a value.
                if let Some(datum) = stamp.event.written(slot) {
                    let value = schema.value(slot, datum).value();
                    candidates.push(value.terms().into_iter().cloned().collect());
                }
            }
        }
        candidates
    }
}
