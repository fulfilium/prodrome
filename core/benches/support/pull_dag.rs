//! The generated DAG of `benches/sync.rs` and `examples/frontier_pull.rs`:
//! sixteen writers, each with a chain of its own, and a merge every
//! hundredth object of a writer. A prefix of the objects, in the order that
//! `objects` lists them, is closed under parents.

use prodrome::event::{mk_created, mk_sealed, mk_woven, seal_hash, Envelope, Hash, TodoEvent};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;

pub type Event = TodoEvent<Todo>;

pub const WRITERS: usize = 16;
const MERGE_EVERY: usize = 100;

/// The first `count` generated objects, each with the number of the step
/// that wrote it: each writer's chain, joined to the next writer's chain at
/// every hundredth object of the writer.
pub fn objects(count: usize) -> Vec<(Hash, Envelope<Event>, usize)> {
    let mut heads: Vec<Option<Hash>> = vec![None; WRITERS];
    let mut objects = Vec::with_capacity(count);
    for n in 0..count {
        let writer = n % WRITERS;
        let step = n / WRITERS;
        let day = u32::try_from(1 + step % 28).expect("a day of the month");
        let at = Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant");
        let event: Event =
            mk_created(&format!("todo-{n}"), at, "ada", "", "").expect("a valid event");
        let other = heads[(writer + 1) % WRITERS];
        let object = match (heads[writer], other) {
            (Some(own), Some(other)) if step % MERGE_EVERY == MERGE_EVERY - 1 => {
                mk_woven(vec![own, other], Some(event)).expect("two distinct parents")
            }
            (own, _) => mk_sealed(own, event),
        };
        let name = seal_hash(&object);
        heads[writer] = Some(name);
        objects.push((name, object, n));
    }
    objects
}
