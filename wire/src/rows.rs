//! The rows of a DAG at one instant.

use std::borrow::Borrow;

use prodrome_dag::dag::Dag;
use prodrome_dag::policy::Policy;
use prodrome_dag::registers::Node;
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_reading::view::{entries, Entry};
use prodrome_todo::event::TodoEvent;
use prodrome_todo::payload::Payload;

/// The rows (§6.7) of a DAG, as the folds see them at one instant under one
/// policy.
///
/// One value holds the DAG, the instant and the rows that were folded from
/// them, so a printer cannot receive rows of one instant with another
/// instant's name, or rows of one DAG with the objects of another. `D` is how
/// the value holds the DAG: by reference, or by [`std::sync::Arc`].
pub struct Rows<D, P: Payload> {
    dag: D,
    nodes: Vec<Node<TodoEvent<P>>>,
    at: Datetime,
    entries: Vec<Entry<TodoEvent<P>>>,
}

impl<D: Borrow<Dag<TodoEvent<P>>>, P: Payload> Rows<D, P> {
    /// Fold the DAG at `at` under `policy`.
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
        let nodes = dag.borrow().nodes()?;
        let entries = entries(&nodes, at, policy)?;
        Ok(Rows {
            dag,
            nodes,
            at,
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
