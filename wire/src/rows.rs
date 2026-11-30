//! The rows of a DAG at one instant.

use std::borrow::Borrow;

use prodrome_dag::dag::Dag;
use prodrome_dag::policy::Policy;
use prodrome_dag::registers::Node;
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_fpl::fpl::Stores;
use prodrome_reading::fold::prodrome_of;
use prodrome_reading::names::Names;
use prodrome_reading::schema::Row;
use prodrome_reading::sides::Sided;
use prodrome_reading::view::{read_with, Entry, Read};
use prodrome_reading::words::Words;
use prodrome_term::definitions::Definitions;
use prodrome_todo::event::TodoEvent;
use prodrome_todo::payload::Payload;

/// The rows (§6.7) of a DAG, as the folds see them at one instant under one
/// policy, with prices that read a set of stores.
///
/// One value holds the DAG, the instant, the set of stores and the rows that
/// were folded from them, so a printer cannot receive rows of one instant
/// with another instant's name, or rows of one DAG with the objects of
/// another. `D` is how the value holds the DAG: by reference, or by
/// [`std::sync::Arc`]. `E` is the schema that the store was opened at: the
/// todo schema alone, or the todo schema composed with definitions
/// ([`Sided`]). The rows are the rows of the todo side, whose calls call the
/// bodies of the store's `Defined` events, and whose words name each call
/// by the names that the store's `Defined` events give under the policy.
pub struct Rows<D, E: Sided<Side: Row>> {
    dag: D,
    nodes: Vec<Node<E::Side>>,
    at: Datetime,
    stores: Stores,
    names: Names,
    entries: Vec<Entry<E::Side>>,
}

impl<D, E, P> Rows<D, E>
where
    D: Borrow<Dag<E>>,
    E: Sided<Side = TodoEvent<P>>,
    P: Payload,
{
    /// Fold the DAG at `at` under `policy`. `Rows::of` is
    /// [`Rows::with_stores`] with no other store.
    ///
    /// # Errors
    ///
    /// Returns an error where a function of a row cannot be built
    /// ([`prodrome_reading::view::entries`]).
    pub fn of(
        dag: D,
        at: Datetime,
        policy: &(impl Policy<TodoEvent<P>> + Policy<Definitions>),
    ) -> Result<Self, ProdromeError> {
        Rows::with_stores(dag, at, policy, &Stores::new())
    }

    /// Fold the DAG at `at` under `policy`, with prices that read the
    /// prodromes of the DAG and the members of `others`
    /// ([`prodrome_reading::view::entries_with`]). The rows are the rows of
    /// the DAG alone. A qualified reference to a member of `others` reads
    /// that member, and a member whose prodrome the DAG holds is not used.
    /// The names of the bodies are read under `policy` too
    /// ([`Sided::names`]).
    ///
    /// # Errors
    ///
    /// Returns an error where a function of a row cannot be built
    /// ([`prodrome_reading::view::entries_with`]).
    pub fn with_stores(
        dag: D,
        at: Datetime,
        policy: &(impl Policy<TodoEvent<P>> + Policy<Definitions>),
        others: &Stores,
    ) -> Result<Self, ProdromeError> {
        let all = dag.borrow().nodes()?;
        let names = E::names(&all, policy);
        let (nodes, bodies) = E::sides(all);
        let Read { set, entries } = read_with(&nodes, &bodies, at, policy, others)?;
        Ok(Rows {
            dag,
            nodes,
            at,
            stores: set,
            names,
            entries,
        })
    }

    /// The names of the bodies of each prodrome of the DAG, read under the
    /// policy of the reading.
    pub fn names(&self) -> &Names {
        &self.names
    }

    /// The words of a row of the prodrome that `entry` is of: its names, and
    /// the bodies and the limit of the set of stores.
    pub fn words(&self, entry: &Entry<TodoEvent<P>>) -> Words<'_> {
        let home = prodrome_of(entry.genesis.as_ref());
        let named = self.names.of(&home);
        Words::of(&self.stores, &home, named)
    }

    /// The DAG that the rows were folded from.
    pub fn dag(&self) -> &Dag<E> {
        self.dag.borrow()
    }

    /// The objects of the todo side of the DAG, in causal order.
    pub fn nodes(&self) -> &[Node<TodoEvent<P>>] {
        &self.nodes
    }

    /// The set of stores that every price of the rows reads
    /// ([`prodrome_reading::view::read_with`]): the prodromes of the DAG,
    /// and the members of the other stores that the DAG does not hold. Each
    /// prodrome of the DAG holds the bodies of its `Defined` events.
    pub fn stores(&self) -> &Stores {
        &self.stores
    }

    /// The instant of the reading.
    pub fn at(&self) -> Datetime {
        self.at
    }

    /// Every row of the DAG at the instant, the future's included, in the
    /// order of [`prodrome_reading::view::entries`].
    pub fn entries(&self) -> &[Entry<TodoEvent<P>>] {
        &self.entries
    }
}
