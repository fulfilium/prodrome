//! The rows of a DAG at one instant.

use std::borrow::Borrow;

use prodrome_dag::dag::Dag;
use prodrome_dag::policy::Policy;
use prodrome_dag::registers::Node;
use prodrome_data::literal::{Datetime, ProdromeError};
use prodrome_fpl::fpl::Library;
use prodrome_reading::schema::Row;
use prodrome_reading::sides::Sided;
use prodrome_reading::view::{entries, Entry};
use prodrome_todo::event::TodoEvent;
use prodrome_todo::payload::Payload;

/// The rows (§6.7) of a DAG, as the folds see them at one instant under one
/// policy.
///
/// One value holds the DAG, the instant and the rows that were folded from
/// them, so a printer cannot receive rows of one instant with another
/// instant's name, or rows of one DAG with the objects of another. `D` is how
/// the value holds the DAG: by reference, or by [`std::sync::Arc`]. `E` is
/// the schema that the store was opened at: the todo schema alone, or the
/// todo schema composed with definitions ([`Sided`]). The rows are the rows
/// of the todo side, whose calls call the bodies of the store's `Defined`
/// events.
pub struct Rows<D, E: Sided<Side: Row>> {
    dag: D,
    nodes: Vec<Node<E::Side>>,
    bodies: Library,
    at: Datetime,
    entries: Vec<Entry<E::Side>>,
}

impl<D, E, P> Rows<D, E>
where
    D: Borrow<Dag<E>>,
    E: Sided<Side = TodoEvent<P>>,
    P: Payload,
{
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
        let (nodes, bodies) = E::sides(dag.borrow().nodes()?);
        let entries = entries(&nodes, &bodies, at, policy)?;
        Ok(Rows {
            dag,
            nodes,
            bodies,
            at,
            entries,
        })
    }

    /// The DAG that the rows were folded from.
    pub fn dag(&self) -> &Dag<E> {
        self.dag.borrow()
    }

    /// The objects of the todo side of the DAG, in causal order.
    pub fn nodes(&self) -> &[Node<TodoEvent<P>>] {
        &self.nodes
    }

    /// The bodies of each prodrome of the DAG.
    pub fn bodies(&self) -> &Library {
        &self.bodies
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
