//! The schemas at which a reader of one schema opens a store: the schema
//! alone, or the schema composed with the schema of definitions (SPEC §4, "A
//! composed schema", and §7.5).

use prodrome_dag::policy::Policy;
use prodrome_dag::registers::Node;
use prodrome_data::schema::both::{Both, Listed};
use prodrome_data::schema::side::Side;
use prodrome_data::schema::Schema;
use prodrome_fpl::fpl::Library;
use prodrome_term::definitions::Definitions;
use prodrome_todo::event::TodoEvent;
use prodrome_todo::payload::Payload;

use crate::fold;
use crate::names::Names;

/// A schema whose store a reader of the schema [`Sided::Side`] reads: the
/// events of `Side`, and the bodies that their calls call.
pub trait Sided: Schema {
    /// The schema whose events the reader reads.
    type Side: Schema;

    /// `event` as an event of `Side`, or `None` where it is an event of
    /// another schema.
    fn on_side(event: &Self) -> Option<&Self::Side>;

    /// The vocabulary of `Side` within `vocabulary`.
    fn side_vocabulary(vocabulary: &Self::Vocabulary) -> &<Self::Side as Schema>::Vocabulary;

    /// The nodes of `Side` among `nodes`, which come parents first, as
    /// [`prodrome_dag::dag::Dag::nodes`] gives them, and the bodies of each
    /// prodrome ([`fold::bodies`]).
    fn sides(nodes: Vec<Node<Self>>) -> (Vec<Node<Self::Side>>, Library);

    /// The names of the bodies of each prodrome among `nodes`, which come
    /// parents first, read under `policy` ([`Names::read`]).
    fn names(nodes: &[Node<Self>], policy: &impl Policy<Definitions>) -> Names;
}

/// A store of todos opened at the todo schema alone holds no `Defined`, so it
/// holds no body and no name.
impl<P: Payload> Sided for TodoEvent<P> {
    type Side = TodoEvent<P>;

    fn on_side(event: &Self) -> Option<&Self> {
        Some(event)
    }

    fn side_vocabulary(vocabulary: &Self::Vocabulary) -> &Self::Vocabulary {
        vocabulary
    }

    fn sides(nodes: Vec<Node<Self>>) -> (Vec<Node<Self>>, Library) {
        (nodes, Library::new())
    }

    fn names(_: &[Node<Self>], _: &impl Policy<Definitions>) -> Names {
        Names::default()
    }
}

/// A store of `A` with definitions reads the nodes of `A`
/// ([`Node::left`]), and the body of every `Defined`.
impl<A: Schema<Vocabulary: Listed>> Sided for Both<A, Definitions> {
    type Side = A;

    fn on_side(event: &Self) -> Option<&A> {
        match event.side() {
            Side::Left(event) => Some(event),
            Side::Right(_) => None,
        }
    }

    fn side_vocabulary(vocabulary: &Self::Vocabulary) -> &A::Vocabulary {
        vocabulary.left()
    }

    fn sides(nodes: Vec<Node<Self>>) -> (Vec<Node<A>>, Library) {
        let bodies = fold::bodies(&nodes);
        (Node::left(nodes), bodies)
    }

    fn names(nodes: &[Node<Self>], policy: &impl Policy<Definitions>) -> Names {
        Names::read(nodes, policy)
    }
}
