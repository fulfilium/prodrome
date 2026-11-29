//! The rows of a DAG at one instant.

use std::borrow::Borrow;

use prodrome_dag::dag::Dag;
use prodrome_dag::policy::Policy;
use prodrome_dag::registers::Node;
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_fpl::fpl::Stores;
use prodrome_reading::view::{entries_with, stores_with, Entry};
use prodrome_todo::event::TodoEvent;
use prodrome_todo::payload::Payload;

/// The rows (§6.7) of a DAG, as the folds see them at one instant under one
/// policy, with prices that read a set of stores.
///
/// One value holds the DAG, the instant, the set of stores and the rows that
/// were folded from them, so a printer cannot receive rows of one instant
/// with another instant's name, or rows of one DAG with the objects of
/// another. `D` is how the value holds the DAG: by reference, or by
/// [`std::sync::Arc`].
pub struct Rows<D, P: Payload> {
    dag: D,
    nodes: Vec<Node<TodoEvent<P>>>,
    at: Datetime,
    stores: Stores,
    entries: Vec<Entry<TodoEvent<P>>>,
}

impl<D: Borrow<Dag<TodoEvent<P>>>, P: Payload> Rows<D, P> {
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
        policy: &impl Policy<TodoEvent<P>>,
    ) -> Result<Self, ProdromeError> {
        Rows::with_stores(dag, at, policy, &Stores::new())
    }

    /// Fold the DAG at `at` under `policy`, with prices that read the
    /// prodromes of the DAG and the members of `others`
    /// ([`prodrome_reading::view::entries_with`]). The rows are the rows of
    /// the DAG alone. A qualified reference to a member of `others` reads
    /// that member, and a member whose prodrome the DAG holds is not used.
    ///
    /// # Errors
    ///
    /// Returns an error where a function of a row cannot be built
    /// ([`prodrome_reading::view::entries_with`]).
    pub fn with_stores(
        dag: D,
        at: Datetime,
        policy: &impl Policy<TodoEvent<P>>,
        others: &Stores,
    ) -> Result<Self, ProdromeError> {
        let nodes = dag.borrow().nodes()?;
        let stores = stores_with(&nodes, at, policy, others)?;
        // The set holds the DAG's own prodromes, which `entries_with` reads
        // from the nodes again, so the rows read exactly this set.
        let entries = entries_with(&nodes, at, policy, &stores)?;
        Ok(Rows {
            dag,
            nodes,
            at,
            stores,
            entries,
        })
    }

    /// The DAG that the rows were folded from.
    pub fn dag(&self) -> &Dag<TodoEvent<P>> {
        self.dag.borrow()
    }

    /// The objects of the DAG, in causal order.
    pub fn nodes(&self) -> &[Node<TodoEvent<P>>] {
        &self.nodes
    }

    /// The set of stores that every price of the rows reads
    /// ([`prodrome_reading::view::stores_with`]): the prodromes of the DAG,
    /// and the members of the other stores that the DAG does not hold.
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
