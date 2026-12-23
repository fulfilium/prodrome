//! What a side tells a side that lists names (SPEC §9, law 263).

use std::collections::BTreeSet;

use super::Dag;
use prodrome_data::event::Hash;
use prodrome_data::literal::ProdromeError;
use prodrome_data::schema::Schema;

/// What a history tells a side that lists names ([`Dag::lack`]). Its
/// *sendable part* is each object that is whole and rests only on whole
/// objects. A husk is not whole, so that part is all that a stranger can
/// check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lack<'d> {
    /// The tips of the sendable part.
    pub hold: BTreeSet<Hash>,
    /// The other objects of the history: each husk, and each object that
    /// rests on one.
    pub unsendable: BTreeSet<Hash>,
    /// The objects of the sendable part that no listed name is or rests on,
    /// in the causal order of [`Dag::linearise`].
    pub objects: Vec<&'d Hash>,
}

impl<E: Schema> Dag<E> {
    /// What this history tells a side that lists `theirs`: what it can
    /// send, what it holds and cannot send, and what the other side lacks.
    /// A name in `theirs` speaks for everything that it rests on. A name
    /// that this DAG does not hold is passed over. With no husk, `hold` is
    /// [`Dag::tips`] and `unsendable` is empty.
    ///
    /// # Errors
    ///
    /// The errors of [`Dag::linearise`].
    pub fn lack<'n>(
        &self,
        theirs: impl IntoIterator<Item = &'n Hash>,
    ) -> Result<Lack<'_>, ProdromeError> {
        let order = self.linearise()?;
        let mut unsendable = self.above(self.husks().iter().cloned());
        // A husk that waits for a parent is no object of the history.
        unsendable.retain(|name| self.objects().contains_key(name));
        let mut sendable = self.reach()?;
        sendable.close(order.iter().filter(|name| !unsendable.contains(*name)));
        let mut beneath = self.reach()?;
        beneath.close(theirs);
        Ok(Lack {
            hold: sendable.tips(),
            objects: sendable
                .iter()
                .filter(|name| !beneath.contains(name))
                .collect(),
            unsendable,
        })
    }
}
