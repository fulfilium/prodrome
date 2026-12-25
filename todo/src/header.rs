//! What every event of the todo schema has in common (SPEC §4).
//!
//! `prodrome_data::schema::headed::Event` is the same product for a schema
//! of a program's own. A todo event is not an instance of it, because the two
//! readers refuse a wrong print in other words and in another order.

use prodrome_data::event::{Actor, TodoId};
use prodrome_data::literal::codec::{headed, Constructor};
use prodrome_data::literal::{Datetime, ProdromeError, Value};

/// Which todo an event is about, when it was, and who wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub todo: TodoId,
    /// The instant that the writer stamped: data, never an order, so no clock
    /// decides which event wins (SPEC §1).
    pub at: Datetime,
    pub actor: Actor,
}

impl Header {
    /// # Errors
    ///
    /// `todo` or `actor` is not valid, in that order.
    pub fn new(todo: &str, at: Datetime, actor: &str) -> Result<Header, ProdromeError> {
        Ok(Header {
            todo: TodoId::new(todo)?,
            at,
            actor: Actor::new(actor)?,
        })
    }

    /// The call of `body`'s constructor with the fields of this header first.
    pub(crate) fn print(&self, body: Constructor, values: Vec<Value>) -> Value {
        headed(
            vec![
                ("todo", Value::str(self.todo.as_str())),
                ("at", Value::Datetime(self.at)),
                ("actor", Value::str(self.actor.as_str())),
            ],
            body,
            values,
        )
    }
}
