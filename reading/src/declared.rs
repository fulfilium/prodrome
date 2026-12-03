//! A declared schema (SPEC §6, "The price of a declared entity"): its price
//! and its binding for FPL. An entity of a declared schema is priced by the
//! terms that its registers hold, by the path that prices a todo:
//! [`crate::fold::flatten`] makes its function of time, and
//! [`crate::fold::stores`] makes it a node of the set of stores, so that the
//! walk, `lacks` and the loops of SPEC §7.2 read its references.

use prodrome_declared::{Declared, Key, Registers};
use prodrome_term::fpl::{self, Env, FplError};
use prodrome_term::term::Term;

use crate::schema::{Bind, History, Price};

/// An entity prices as `Least` over its candidates (law 34): one term for
/// each candidate of each register whose values hold terms. A candidate
/// that is a list of terms prices as `Least` over them, and as `Absent`
/// where the list is empty. An entity with no such register written has no
/// price.
impl Price for Declared {
    fn terms(registers: &Registers<'_>) -> Result<Vec<Term>, FplError> {
        Declared::moment(registers, &Registers::default(), None)
    }
}

/// A register that is not written yet reads as first written. Once a
/// register whose values hold terms is written, every later moment has a
/// candidate, so no moment prices as the head.
impl History for Declared {
    fn moment(
        now: &Registers<'_>,
        first: &Registers<'_>,
        _head: Option<&Term>,
    ) -> Result<Vec<Term>, FplError> {
        now.candidate_terms(first)
            .into_iter()
            .map(|terms| {
                if terms.is_empty() {
                    Ok(fpl::mk_absent())
                } else {
                    fpl::least_of(terms)
                }
            })
            .collect()
    }
}

/// A declared entity has no outcome and no tending, so a reference to it
/// binds nothing in the environment: an `After` or a `Recur` that names it
/// reads it as never resolved.
impl Bind for Declared {
    fn bind(_: &Key, _: &Registers<'_>, _: &mut Env) {}
}
